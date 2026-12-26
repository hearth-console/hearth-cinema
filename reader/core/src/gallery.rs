//! Reads the covers and the pages that the view shows, on threads of its own,
//! and the pages that come next before they are asked for.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::io;
use std::num::NonZero;
use std::str::FromStr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use hearth_kit::memo::Memo;
use hearth_kit::readers::{Count, Read, Readers};
use image::DynamicImage;
use tracing::warn;

use crate::novel::{Novels, Sight};
use crate::picture::{self, Picture};
use crate::room::{Place, Room};
use crate::shelf::{self, Cover, Key, ShelfId, Size};
use crate::shelves::Shelves;

/// For each shelf: one that does not answer keeps none of the others waiting. Most of
/// the time goes in waiting for the server. Two are left to the pages.
const READERS: Count = Count {
    threads: 6,
    others: 4,
};

/// How much memory the pictures may take, in bytes.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// The last covers, as their files hold them, which the home screen shows at
    /// several sizes.
    pub covers: usize,
    /// The pages that are seen, as their files hold them, to enlarge them at once.
    pub pages: usize,
    /// The pictures at their size on the screen.
    pub fitted: usize,
    /// What is decoded at once.
    pub decoded: u64,
    /// The largest picture that is decoded: a larger one cannot be read.
    pub largest: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            covers: 16 << 20,
            pages: 64 << 20,
            fitted: 64 << 20,
            decoded: 128 << 20,
            // More than any page takes, at eight bytes for each pixel.
            largest: 1 << 30,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Subject {
    Cover(ShelfId, Cover),
    Page(Key, usize),
    /// A page of a novel, which is drawn at one size.
    Text(Key, Sight),
}

impl Subject {
    fn shelf(&self) -> ShelfId {
        match self {
            Self::Cover(shelf, _) => *shelf,
            Self::Page(book, _) | Self::Text(book, _) => book.shelf,
        }
    }
}

/// A picture at a width in pixels, or some rows of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub subject: Subject,
    pub width: u32,
    /// The first row and how many there are; all of them without.
    pub rows: Option<(u32, u32)>,
    /// That of the text: red, green and blue.
    pub ink: [u8; 3],
}

/// The name that the view knows the pictures by.
pub const PROVIDER: &str = "reader";

/// The address of a picture in the view, without its width.
pub fn address(subject: &Subject) -> String {
    let path = match subject {
        Subject::Cover(shelf, Cover::Series(id)) => format!("series/{shelf}/{id}/0/"),
        Subject::Cover(shelf, Cover::Book(id)) => format!("book/{shelf}/{id}/0/"),
        Subject::Page(key, page) => format!("page/{}/{}/{page}/", key.shelf, key.id),
        Subject::Text(key, Sight { layout, part, page }) => {
            format!("text/{}/{}/{layout}-{part}-{page}/", key.shelf, key.id)
        }
    };
    format!("image://{PROVIDER}/{path}")
}

/// Something else than [`address`] made it.
#[derive(Debug, thiserror::Error)]
#[error("this is not the address of a picture")]
pub struct NotAddress;

impl FromStr for Asked {
    type Err = NotAddress;

    /// Reads what follows the provider in an [`address`], with the width after it,
    /// and then the rows if any, or the ink of a text.
    fn from_str(address: &str) -> Result<Self, NotAddress> {
        let parts: Vec<&str> = address.split('/').collect();
        let number = |text: &str| text.parse::<u32>().map_err(|_| NotAddress);
        let (&[kind, shelf, id, page, width], rows) =
            parts.split_first_chunk().ok_or(NotAddress)?;
        let shelf = shelf.parse().map_err(|_| NotAddress)?;
        let id = id.to_owned();
        let mut ink = [0; 3];
        if kind == "text"
            && let [colour] = rows
        {
            let colour = u32::from_str_radix(colour, 16).map_err(|_| NotAddress)?;
            let [_, red, green, blue] = colour.to_be_bytes();
            ink = [red, green, blue];
        }
        Ok(Self {
            ink,
            subject: match kind {
                "series" => Subject::Cover(shelf, Cover::Series(id)),
                "book" => Subject::Cover(shelf, Cover::Book(id)),
                "page" => Subject::Page(Key { shelf, id }, page.parse().map_err(|_| NotAddress)?),
                "text" => {
                    let mut parts = page.split('-');
                    let mut next = || parts.next().ok_or(NotAddress);
                    let sight = Sight {
                        layout: next()?.parse().map_err(|_| NotAddress)?,
                        part: next()?.parse().map_err(|_| NotAddress)?,
                        page: next()?.parse().map_err(|_| NotAddress)?,
                    };
                    Subject::Text(Key { shelf, id }, sight)
                }
                _ => return Err(NotAddress),
            },
            width: number(width)?,
            rows: match rows {
                [] | [_] if kind == "text" => None,
                [] => None,
                [top, height] => Some((number(top)?, number(height)?)),
                _ => return Err(NotAddress),
            },
        })
    }
}

/// Who waits for a picture.
pub trait Reply: Send {
    /// Whether it still does.
    fn is_wanted(&self) -> bool;
    /// Takes the pixels, as [`Picture::rows`] gives them; none when the picture
    /// is missing.
    fn finish(self: Box<Self>, width: u32, height: u32, pixels: &[u8]);
}

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error(transparent)]
    Shelf(#[from] shelf::Error),
    #[error(transparent)]
    Picture(#[from] picture::Error),
}

type Learn = Box<dyn Fn(Key, usize, Size) + Send + Sync>;

/// The threads end with it.
pub struct Gallery {
    inner: Arc<Inner>,
    /// Those of a server that is gone have nothing more to do.
    readers: Mutex<HashMap<ShelfId, Readers<Reading>>>,
}

/// What the threads of a shelf read.
struct Reading(Arc<Inner>);

struct Inner {
    shelves: Arc<Shelves>,
    novels: Arc<Novels>,
    covers: Memo<(ShelfId, Cover), Vec<u8>>,
    pages: Memo<(Key, usize), DynamicImage>,
    fitted: Memo<(Subject, u32), Picture>,
    room: Room,
    /// Told the size of each page that is read.
    learn: Learn,
}

impl Gallery {
    pub fn open(
        shelves: Arc<Shelves>,
        novels: Arc<Novels>,
        limits: Limits,
        learn: Learn,
    ) -> io::Result<Self> {
        let processors = thread::available_parallelism().map_or(1, NonZero::get);
        let inner = Inner {
            shelves,
            novels,
            covers: Memo::new(limits.covers, Vec::len),
            pages: Memo::new(limits.pages, |page| page.as_bytes().len()),
            fitted: Memo::new(limits.fitted, |picture| picture.pixels.len()),
            // One of the processors is left to the view.
            room: Room::new(limits.decoded, processors.saturating_sub(1), limits.largest),
            learn,
        };
        Ok(Self {
            inner: Arc::new(inner),
            readers: Mutex::default(),
        })
    }

    fn readers(&self) -> MutexGuard<'_, HashMap<ShelfId, Readers<Reading>>> {
        self.readers.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn show(&self, asked: Asked, reply: Box<dyn Reply>) {
        let mut readers = self.readers();
        match self.of(asked.subject.shelf(), &mut readers) {
            Ok(readers) => readers.ask((asked, reply)),
            Err(error) => {
                warn!(%error, "a picture is missing");
                reply.finish(0, 0, &[]);
            }
        }
    }

    /// The threads of a shelf, which start with the first picture.
    fn of<'a>(
        &self,
        shelf: ShelfId,
        readers: &'a mut HashMap<ShelfId, Readers<Reading>>,
    ) -> io::Result<&'a Readers<Reading>> {
        Ok(match readers.entry(shelf) {
            Entry::Occupied(readers) => readers.into_mut(),
            Entry::Vacant(place) => {
                place.insert(Readers::open(Reading(Arc::clone(&self.inner)), READERS)?)
            }
        })
    }

    /// Forgets the pictures of a shelf: others may have taken their places.
    pub fn forget(&self, shelf: ShelfId) {
        let inner = &self.inner;
        inner.covers.forget(|(of, _)| *of == shelf);
        inner.pages.forget(|(book, _)| book.shelf == shelf);
        inner.fitted.forget(|(subject, _)| subject.shelf() == shelf);
    }

    /// Reads these pages of a book, at these widths, when there is nothing else to
    /// do; and nothing any more of what was to be read before.
    pub fn prepare(&self, ahead: Option<(Key, Vec<(usize, u32)>)>) {
        let mut readers = self.readers();
        for readers in readers.values() {
            readers.prepare([]);
        }
        let Some((book, pages)) = ahead else {
            return;
        };
        match self.of(book.shelf, &mut readers) {
            Ok(readers) => {
                let pages = pages.into_iter();
                readers.prepare(pages.map(|(page, width)| (book.clone(), page, width)));
            }
            Err(error) => warn!(%error, "the next pages are not ready"),
        }
    }
}

impl Read for Reading {
    type Asked = (Asked, Box<dyn Reply>);
    /// A page of a book, and its width.
    type Ahead = (Key, usize, u32);

    fn is_first((asked, _): &Self::Asked) -> bool {
        !matches!(asked.subject, Subject::Cover(..))
    }

    fn is_wanted((_, reply): &Self::Asked) -> bool {
        reply.is_wanted()
    }

    fn answer(&self, (asked, reply): Self::Asked) {
        match self.0.fitted(&asked) {
            Ok(picture) => {
                let (top, height) = asked.rows.unwrap_or((0, picture.height));
                let height = height.min(picture.height.saturating_sub(top));
                reply.finish(picture.width, height, &picture.rows(top, height));
            }
            Err(error) => {
                if !matches!(error, Error::Shelf(shelf::Error::Unwanted)) {
                    warn!(%error, "a picture is missing");
                }
                reply.finish(0, 0, &[]);
            }
        }
    }

    fn prepare(&self, (book, page, width): Self::Ahead) {
        let key = (Subject::Page(book.clone(), page), width);
        let ready = self.0.fitted.get(&key, || {
            let (whole, _place) = self.0.read(&book, page)?;
            Ok::<_, Error>(picture::fit(&whole, width)?)
        });
        if let Err(error) = ready {
            warn!(%error, page, "a page is not ready");
        }
    }
}

impl Inner {
    fn read(&self, book: &Key, page: usize) -> Result<(DynamicImage, Place<'_>), Error> {
        let file = self.shelves.of(book.shelf)?.page(&book.id, page)?;
        let (picture, place) = picture::decode(&file, &self.room)?;
        let size = Size {
            width: picture.width(),
            height: picture.height(),
        };
        (self.learn)(book.clone(), page, size);
        Ok((picture, place))
    }

    fn fitted(&self, asked: &Asked) -> Result<Arc<Picture>, Error> {
        let key = (asked.subject.clone(), asked.width);
        match &asked.subject {
            Subject::Text(book, sight) => {
                let page = self.novels.draw(book, *sight, asked.ink, &self.room)?;
                Ok(Arc::new(page))
            }
            Subject::Page(book, page) => self.fitted.get(&key, || {
                let key = (book.clone(), *page);
                let whole = self
                    .pages
                    .get(&key, || self.read(book, *page).map(|(whole, _)| whole))?;
                Ok(picture::fit(&whole, asked.width)?)
            }),
            Subject::Cover(shelf, cover) => self.fitted.get(&key, || {
                let file = self.covers.get(&(*shelf, cover.clone()), || {
                    self.shelves.of(*shelf)?.cover(cover)
                })?;
                let (whole, _place) = picture::decode(&file, &self.room)?;
                Ok(picture::fit(&whole, asked.width)?)
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::mpsc::{self, RecvTimeoutError, Sender};
    use std::time::Duration;

    use super::*;
    use crate::copies::Store;
    use crate::drive::Drives;
    use crate::server::Places;
    use crate::shelf::Shelf;
    use crate::state::DRIVES;
    use hearth_kit::notes::Notes;

    struct Told(Sender<(u32, u32)>);

    impl Reply for Told {
        fn is_wanted(&self) -> bool {
            true
        }

        fn finish(self: Box<Self>, width: u32, height: u32, _: &[u8]) {
            let _ = self.0.send((width, height));
        }
    }

    #[test]
    fn a_page_that_was_prepared_is_not_read_again() -> Result<(), Box<dyn std::error::Error>> {
        let (drive, state) = (tempfile::tempdir()?, tempfile::tempdir()?);
        let directory = drive.path().join("Blake");
        fs::create_dir(&directory)?;
        for page in 0..3 {
            image::GrayImage::new(400, 600).save(directory.join(format!("{page}.png")))?;
        }
        let drives = Drives::new(DRIVES, Notes::open(state.path().join("places.json"))?);
        drives.show(&[drive.path().to_owned()]);
        let series = drives.latest(None)?.series;
        let book = drives.details(&series[0].key.id)?.books[0].key.clone();
        let (learns, learnt) = mpsc::channel();
        let shelves = Arc::new(Shelves::new(
            Arc::new(drives),
            Store::new(state.path().join("books")),
            Places::open(state.path().join("read.json"))?,
        ));
        let gallery = Gallery::open(
            Arc::clone(&shelves),
            Arc::new(Novels::new(shelves)),
            Limits::default(),
            Box::new(move |_, page, _| {
                let _ = learns.send(page);
            }),
        )?;

        gallery.prepare(Some((book.clone(), vec![(0, 200), (1, 100)])));
        let mut read = [learnt.recv()?, learnt.recv()?];
        read.sort_unstable();
        assert_eq!(read, [0, 1]);
        let (tells, told) = mpsc::channel();
        for (page, width) in [(0, 200), (1, 100)] {
            let asked = Asked {
                subject: Subject::Page(book.clone(), page),
                width,
                rows: None,
                ink: [0; 3],
            };
            gallery.show(asked, Box::new(Told(tells.clone())));
        }
        let mut shown = [told.recv()?, told.recv()?];
        shown.sort_unstable();
        assert_eq!(shown, [(100, 150), (200, 300)]);
        let more = learnt.recv_timeout(Duration::ZERO);
        assert_eq!(more, Err(RecvTimeoutError::Timeout));
        Ok(())
    }

    #[test]
    fn an_address_leads_to_its_picture() -> Result<(), NotAddress> {
        let key = Key {
            shelf: 2,
            id: "1f-2".to_owned(),
        };
        let subjects = [
            Subject::Page(key, 12),
            Subject::Cover(0, Cover::Series("a".to_owned())),
            Subject::Cover(1, Cover::Book("b".to_owned())),
        ];
        for subject in subjects {
            let address = address(&subject);
            let path = address.strip_prefix("image://reader/").ok_or(NotAddress)?;
            let whole: Asked = format!("{path}640").parse()?;
            assert_eq!(
                (&whole.subject, whole.width, whole.rows),
                (&subject, 640, None)
            );
            let part: Asked = format!("{path}640/2048/1024").parse()?;
            assert_eq!(part.rows, Some((2048, 1024)));
        }
        let sight = Sight {
            layout: 7,
            part: 3,
            page: 12,
        };
        let text = Subject::Text(
            Key {
                shelf: 0,
                id: "c".to_owned(),
            },
            sight,
        );
        let address = address(&text);
        let path = address.strip_prefix("image://reader/").ok_or(NotAddress)?;
        let asked: Asked = format!("{path}900/ff8000").parse()?;
        assert_eq!((asked.subject, asked.ink), (text, [255, 128, 0]));
        assert!("page/0/a/1".parse::<Asked>().is_err());
        assert!("film/0/a/1/640".parse::<Asked>().is_err());
        Ok(())
    }
}
