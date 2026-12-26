//! The novels that are read: their text is laid out in pages here, for the screen
//! and for what the reader chose.

pub mod reading;
pub mod text;

use std::collections::{HashMap, VecDeque};
use std::io::BufReader;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use hearth_novel::draw::{self, Pen};
use hearth_novel::epub::{self, Entry, Epub};
use hearth_novel::fonts::Fonts;
use hearth_novel::layout::{self, Laid, Settings, Sheet};
use tracing::warn;

use self::text::Typeface;
use crate::archive::Source;
use crate::picture::{self, Picture};
use crate::room::Room;
use crate::shelf::{Error, Key, Result, ShelfId};
use crate::shelves::Shelves;
use crate::state::Request;

/// A novel has no pages of its own: where the reader is in it is kept as one of so
/// many, and the first of them is 0.
pub const PAGES: usize = 1001;

static LITERATA: &[u8] = include_bytes!("../assets/literata/Literata.ttf");
static LITERATA_ITALIC: &[u8] = include_bytes!("../assets/literata/Literata-Italic.ttf");
/// That of the interface.
pub static MANROPE: &[u8] = include_bytes!("../../../kit-ui/assets/manrope/Manrope.ttf");

/// How many parts stay laid out: the one that is read, and those beside it.
const MOST_LAID: usize = 3;

pub type Text = Epub<BufReader<Box<dyn Source>>>;

/// What is known of a novel once it is open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outline {
    /// The place of each of its parts among all those that the file lists.
    pub parts: Vec<u32>,
    pub contents: Vec<Entry>,
}

/// How the text is laid out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub typeface: Typeface,
    pub settings: Settings,
    pub sheet: Sheet,
}

/// What tells the pages of a part from one another.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Part {
    /// The character that each page starts with. There is always one.
    pub starts: Vec<usize>,
    /// In characters.
    pub length: usize,
    /// Where the entries of the contents lead in it, by their index.
    pub entries: Vec<(usize, usize)>,
}

/// What comes of a layout.
#[derive(Debug)]
pub enum Told {
    /// A part is laid out.
    Part(usize, Part),
    /// The file cannot be read any more: no other part comes.
    Stopped,
}

/// False when nobody listens any more.
pub type Tell = Box<dyn Fn(Told) -> bool + Send>;

/// The page of a novel, by its place in a layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sight {
    pub layout: Request,
    pub part: usize,
    pub page: usize,
}

pub struct Novels {
    shelves: Arc<Shelves>,
    /// Those that are read or waited for, and what draws them once they are open.
    held: Mutex<HashMap<Key, Option<Arc<Desk>>>>,
}

/// What draws the pages of a novel.
struct Desk {
    language: String,
    tools: Mutex<Tools>,
    /// Never held for long, unlike the tools.
    pages: Mutex<Pages>,
}

/// Those that draw one page at a time.
struct Tools {
    /// `None` while its drive may be unplugged.
    text: Option<Text>,
    /// Those of the last layout.
    typeface: Typeface,
    fonts: Fonts,
    pen: Pen,
}

#[derive(Default)]
struct Pages {
    layout: Option<(Request, Layout)>,
    /// The last parts that were asked for.
    laid: VecDeque<(usize, Arc<Laid>)>,
    /// Ends the thread that lays out the whole book.
    is_given_up: Arc<AtomicBool>,
}

impl From<epub::Error> for Error {
    fn from(error: epub::Error) -> Self {
        match error {
            epub::Error::File(error) => Self::File(error),
            epub::Error::Protected => Self::Unsupported(error.to_string()),
            epub::Error::Damaged(_) => Self::Damaged(error.to_string()),
        }
    }
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Opens the file of a novel.
pub fn open(file: Box<dyn Source>) -> Result<Text> {
    Ok(Epub::open(BufReader::new(file))?)
}

/// The regular one first. Manrope has no italic letters: they are slanted, and those
/// of Literata are not among them.
fn fonts(typeface: Typeface) -> Result<Fonts> {
    let files: &[&[u8]] = match typeface {
        Typeface::Literata => &[LITERATA, LITERATA_ITALIC],
        Typeface::Manrope => &[MANROPE, LITERATA],
    };
    Fonts::new(files.iter().map(|file| Arc::from(*file)))
        .ok_or_else(|| Error::Unsupported("there is no typeface".to_owned()))
}

impl Novels {
    pub fn new(shelves: Arc<Shelves>) -> Self {
        Self {
            shelves,
            held: Mutex::default(),
        }
    }

    /// Somebody will read this book, or gives it up with [`Self::close`].
    pub fn hold(&self, book: &Key) {
        lock(&self.held).entry(book.clone()).or_default();
    }

    pub fn close(&self, book: &Key) {
        if let Some(desk) = lock(&self.held).remove(book).flatten() {
            lock(&desk.pages).give_up();
        }
    }

    /// The drives can be unmounted; what is laid out stays to be seen. It waits for
    /// the page that is being drawn.
    pub fn let_go(&self, shelf: ShelfId) {
        let held = lock(&self.held);
        let desks = held.iter().filter(|(book, _)| book.shelf == shelf);
        let desks: Vec<Arc<Desk>> = desks.filter_map(|(_, desk)| desk.clone()).collect();
        drop(held);
        for desk in &desks {
            lock(&desk.pages).give_up();
        }
        for desk in &desks {
            lock(&desk.tools).text = None;
        }
    }

    /// Opens a book that is held.
    pub fn open(&self, book: &Key, file: Box<dyn Source>) -> Result<Outline> {
        let text = open(file)?;
        let numbers = text.numbers.iter();
        let numbers = numbers.map(|number| u32::try_from(*number).unwrap_or(u32::MAX));
        let outline = Outline {
            parts: numbers.collect(),
            contents: text.contents.clone(),
        };
        let desk = Desk {
            language: text.about.language.clone(),
            tools: Mutex::new(Tools {
                text: Some(text),
                typeface: Typeface::default(),
                fonts: fonts(Typeface::default())?,
                pen: Pen::default(),
            }),
            pages: Mutex::default(),
        };
        // It may have been given up in the meantime, and even opened again.
        if let Some(place) = lock(&self.held).get_mut(book) {
            place.get_or_insert_with(|| Arc::new(desk));
        }
        Ok(outline)
    }

    fn desk(&self, book: &Key) -> Result<Arc<Desk>> {
        let held = lock(&self.held);
        held.get(book).cloned().flatten().ok_or(Error::Unwanted)
    }

    fn file(&self, book: &Key) -> Result<Text> {
        open(self.shelves.of(book.shelf)?.novel(&book.id)?)
    }

    /// Lays out these parts of a book, in this order, on a thread of its own. Those
    /// that are laid out already stay when the request is the same as before.
    pub fn lay(
        self: &Arc<Self>,
        request: Request,
        book: Key,
        layout: Layout,
        parts: Vec<usize>,
        tell: Tell,
    ) -> Result<()> {
        let desk = self.desk(&book)?;
        let is_given_up = {
            let mut pages = lock(&desk.pages);
            pages.give_up();
            if pages.layout.is_none_or(|(last, _)| last != request) {
                pages.layout = Some((request, layout));
                pages.laid.clear();
            }
            pages.is_given_up = Arc::default();
            Arc::clone(&pages.is_given_up)
        };
        let novels = Arc::clone(self);
        thread::Builder::new()
            .name("layout".to_owned())
            .spawn(move || {
                let is_wanted = || !is_given_up.load(Ordering::Relaxed);
                let done = novels.file(&book).and_then(|text| {
                    let lay = |part, laid| tell(Told::Part(part, laid));
                    desk.lay_all(text, (request, layout), &parts, &is_wanted, &lay)
                });
                if let Err(error) = done
                    && is_wanted()
                {
                    warn!(%error, "the pages of a novel are not all counted");
                    tell(Told::Stopped);
                }
            })?;
        Ok(())
    }

    /// Draws a page, with the ink of this colour on nothing.
    pub fn draw(&self, book: &Key, sight: Sight, ink: [u8; 3], room: &Room) -> Result<Picture> {
        let desk = self.desk(book)?;
        let mut tools = lock(&desk.tools);
        let laid = match desk.laid(&mut tools, sight) {
            Err(Error::File(_)) => {
                // Its drive may be there again.
                tools.text = Some(self.file(book)?);
                desk.laid(&mut tools, sight)?
            }
            laid => laid?,
        };
        let Tools {
            text, fonts, pen, ..
        } = &mut *tools;
        let page = draw::draw(&laid, sight.page, fonts, pen);
        let mut picture = Picture::inked(page.width, page.height, &page.ink, ink);
        for placed in &page.pictures {
            let text = match text {
                Some(text) => text,
                None => text.insert(self.file(book)?),
            };
            let file = match text.file(&placed.name) {
                Err(epub::Error::File(error)) => return Err(error.into()),
                file => file.map_err(Error::from),
            };
            let drawn = file.and_then(|file| {
                let size = (placed.width, placed.height);
                let drawn = picture::decode(&file, room)
                    .and_then(|(whole, _place)| picture::resized(&whole, size));
                drawn.map_err(|error| Error::Damaged(error.to_string()))
            });
            match drawn {
                Ok(it) => picture.put(&it, (placed.x, placed.y)),
                Err(error) => warn!(%error, "a picture of a novel is not shown"),
            }
        }
        Ok(picture)
    }
}

impl Tools {
    fn set_in(&mut self, typeface: Typeface) -> Result<()> {
        if self.typeface != typeface {
            self.fonts = fonts(typeface)?;
            self.typeface = typeface;
        }
        Ok(())
    }
}

impl Pages {
    fn give_up(&self) {
        self.is_given_up.store(true, Ordering::Relaxed);
    }

    fn keep(&mut self, request: Request, part: usize, laid: Arc<Laid>) {
        if self.layout.is_some_and(|(last, _)| last == request) {
            self.laid.retain(|(known, _)| *known != part);
            self.laid.push_back((part, laid));
            if self.laid.len() > MOST_LAID {
                self.laid.pop_front();
            }
        }
    }
}

impl Desk {
    /// Lays out these parts of a file of its own: the pages are drawn at the same
    /// time.
    fn lay_all(
        &self,
        mut text: Text,
        (request, layout): (Request, Layout),
        parts: &[usize],
        is_wanted: &dyn Fn() -> bool,
        tell: &dyn Fn(usize, Part) -> bool,
    ) -> Result<()> {
        let mut fonts = fonts(layout.typeface)?;
        for &part in parts {
            if !is_wanted() {
                return Ok(());
            }
            let chapter = match text.chapter(part) {
                Ok(chapter) => chapter,
                Err(epub::Error::File(error)) => return Err(error.into()),
                // One that is damaged does not hide the others.
                Err(error) => {
                    warn!(%error, part, "a part of a novel is not shown");
                    Default::default()
                }
            };
            let Layout {
                settings, sheet, ..
            } = layout;
            let laid = layout::lay(
                &chapter,
                &mut fonts,
                sheet,
                settings,
                &self.language,
                is_wanted,
            );
            let Some(laid) = laid else {
                return Ok(());
            };
            let entries = text.contents.iter().enumerate();
            let entries = entries.filter(|(_, entry)| entry.part == part);
            let told = Part {
                starts: (0..laid.page_count())
                    .map(|page| laid.start(page))
                    .collect(),
                length: chapter.length,
                entries: entries
                    .map(|(index, entry)| {
                        let anchor = entry.anchor.as_ref();
                        let place = anchor.and_then(|anchor| chapter.anchors.get(anchor));
                        (index, place.copied().unwrap_or_default())
                    })
                    .collect(),
            };
            {
                // The first ones are those that are read next.
                let mut pages = lock(&self.pages);
                if pages.laid.len() < MOST_LAID {
                    pages.keep(request, part, Arc::new(laid));
                }
            }
            if !tell(part, told) {
                return Ok(());
            }
        }
        Ok(())
    }

    /// The part of a page, laid out again if it was a while ago.
    fn laid(&self, tools: &mut Tools, sight: Sight) -> Result<Arc<Laid>> {
        let (request, layout, laid) = {
            let pages = lock(&self.pages);
            let layout = pages.layout.filter(|(last, _)| *last == sight.layout);
            let (request, layout) = layout.ok_or(Error::Unwanted)?;
            let laid = pages.laid.iter().find(|(part, _)| *part == sight.part);
            (request, layout, laid.map(|(_, laid)| Arc::clone(laid)))
        };
        let Layout {
            typeface,
            settings,
            sheet,
        } = layout;
        tools.set_in(typeface)?;
        if let Some(laid) = laid {
            return Ok(laid);
        }
        let gone = || Error::File(std::io::ErrorKind::NotFound.into());
        let chapter = match tools.text.as_mut().ok_or_else(gone)?.chapter(sight.part) {
            Err(epub::Error::Damaged(_)) => Default::default(),
            chapter => chapter?,
        };
        let fonts = &mut tools.fonts;
        let laid = layout::lay(&chapter, fonts, sheet, settings, &self.language, || true);
        let laid = Arc::new(laid.ok_or(Error::Unwanted)?);
        lock(&self.pages).keep(request, sight.part, Arc::clone(&laid));
        Ok(laid)
    }
}

#[cfg(test)]
mod tests {
    use std::fs::{self, File};
    use std::io::Write;
    use std::path::Path;
    use std::sync::mpsc;

    use super::text::{Sheets, Text as Choices};
    use super::*;
    use crate::copies::Store;
    use crate::drive::Drives;
    use crate::server::Places;
    use crate::shelf::{Cover, Progress, Shelf, Spot};
    use crate::state::DRIVES;
    use hearth_kit::notes::Notes;

    type TestResult<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

    const PACKAGE: &str = r##"<package xmlns:dc="dc"><metadata>
        <dc:title>Songs</dc:title><dc:creator>Blake</dc:creator><dc:language>en</dc:language>
        </metadata><manifest>
        <item id="a" href="a.xhtml"/><item id="b" href="b.xhtml"/><item id="c" href="c.xhtml"/>
        <item id="p" href="p.png" properties="cover-image"/>
        <item id="n" href="n.xhtml" properties="nav"/></manifest>
        <spine><itemref idref="a"/><itemref idref="b"/><itemref idref="c"/></spine></package>"##;
    const CONTENTS: &str = r##"<nav><ol><li><a href="b.xhtml">Two</a></li>
        <li><a href="b.xhtml#x">Three</a></li></ol></nav>"##;

    fn write_book(path: &Path) -> TestResult {
        let text = "<p>Tyger Tyger, burning bright, in the forests of the night.</p>".repeat(200);
        let marked = format!("{text}<p id=\"x\">Little lamb</p>{text}");
        let mut picture = std::io::Cursor::new(Vec::new());
        image::GrayImage::new(40, 60).write_to(&mut picture, image::ImageFormat::Png)?;
        let container = r#"<container><rootfile full-path="p.opf"/></container>"#;
        let files: [(&str, &[u8]); 7] = [
            ("META-INF/container.xml", container.as_bytes()),
            ("p.opf", PACKAGE.as_bytes()),
            ("n.xhtml", CONTENTS.as_bytes()),
            ("a.xhtml", br#"<p><img src="p.png"/></p>"#),
            ("b.xhtml", marked.as_bytes()),
            // More than any book has: it is damaged.
            ("c.xhtml", &vec![b' '; (8 << 20) + 1]),
            ("p.png", &picture.into_inner()),
        ];
        let mut book = zip::ZipWriter::new(File::create(path)?);
        for (name, content) in files {
            book.start_file(name, zip::write::SimpleFileOptions::default())?;
            book.write_all(content)?;
        }
        book.finish()?;
        Ok(())
    }

    #[test]
    fn a_novel_is_read_from_a_drive_that_comes_and_goes() -> TestResult {
        let (drive, state) = (tempfile::tempdir()?, tempfile::tempdir()?);
        let path = drive.path().join("Songs.epub");
        write_book(&path)?;
        let places = Notes::open(state.path().join("places.json"))?;
        let drives = Arc::new(Drives::new(DRIVES, places));
        drives.show(&[drive.path().to_owned()]);
        let series = drives.latest(None)?.series;
        let details = drives.details(&series[0].key.id)?;
        assert_eq!(details.authors, ["Blake"]);
        let book = details.books[0].key.clone();
        assert!(!drives.cover(&Cover::Book(book.id.clone()))?.is_empty());
        let shelves = Arc::new(Shelves::new(
            Arc::clone(&drives),
            Store::new(state.path().join("books")),
            Places::open(state.path().join("read.json"))?,
        ));
        let novels = Arc::new(Novels::new(shelves));
        let file = || drives.novel(&book.id);

        // One that is given up while it is opened is not held.
        novels.open(&book, file()?)?;
        assert!(novels.desk(&book).is_err());
        novels.hold(&book);
        let outline = novels.open(&book, file()?)?;
        assert_eq!((outline.parts, outline.contents.len()), (vec![0, 1, 2], 2));

        let layout = Sheets::new(&Choices::default(), (800.0, 600.0), 1.0, true).layout();
        let set = |request, layout, parts: &[usize]| -> TestResult<Vec<(usize, Part)>> {
            let (tells, told) = mpsc::channel();
            let tell = move |it| tells.send(it).is_ok();
            novels.lay(request, book.clone(), layout, parts.into(), Box::new(tell))?;
            let part = |it| match it {
                Told::Part(part, laid) => Ok((part, laid)),
                Told::Stopped => Err("it stopped".into()),
            };
            told.iter().map(part).collect()
        };
        let lay = |request, parts: &[usize]| set(request, layout, parts);
        let laid = lay(5, &[1, 2, 0])?;
        let order: Vec<usize> = laid.iter().map(|(part, _)| *part).collect();
        assert_eq!(order, [1, 2, 0]);
        let (_, text) = &laid[0];
        assert!(text.starts.len() > 10);
        assert_eq!(text.entries, [(0, 0), (1, 200 * 57)]);
        assert_eq!(laid[1].1.starts, [0]);

        let room = Room::new(1 << 20, 1, 1 << 20);
        let draw = |layout, part, page| {
            let sight = Sight { layout, part, page };
            novels.draw(&book, sight, [255, 0, 0], &room)
        };
        let picture = draw(5, 1, 3)?;
        assert_eq!((picture.width, picture.height), (layout.sheet.width, 600));
        let pixels = picture.rows(0, 600);
        assert!(pixels.as_chunks().0.contains(&[255, 0, 0, 255]));
        // The same page in another typeface, and back.
        let text = picture.rows(0, 600);
        let typeface = Typeface::Manrope;
        set(6, Layout { typeface, ..layout }, &[1])?;
        assert!(draw(6, 1, 3)?.rows(0, 600) != text);
        lay(5, &[1, 2, 0])?;
        assert!(draw(5, 1, 3)?.rows(0, 600) == text);
        // The picture of the first part is black, and hides the paper.
        let pixels = draw(5, 0, 0)?.rows(0, 600);
        assert!(pixels.as_chunks().0.contains(&[0, 0, 0, 255]));
        // One that is damaged is empty, and those of another layout are not drawn.
        assert!(draw(5, 2, 0)?.rows(0, 600).iter().all(|it| *it == 0));
        assert!(matches!(draw(4, 1, 0), Err(Error::Unwanted)));
        // One that was slow to open does not take the place of the one that is read.
        novels.open(&book, file()?)?;
        draw(5, 1, 3)?;

        // What is laid out stays to be seen without its drive.
        let away = drive.path().join("away");
        fs::rename(&path, &away)?;
        novels.let_go(DRIVES);
        draw(5, 1, 4)?;
        assert!(draw(5, 0, 0).is_err());
        assert!(lay(5, &[0]).is_err_and(|error| error.to_string() == "it stopped"));
        draw(5, 1, 4)?;
        fs::rename(&away, &path)?;
        draw(5, 0, 0)?;

        // Nothing goes on once it is closed, or its drive may be gone.
        type End<'a> = &'a dyn Fn();
        let ends: [End; 2] = [&|| novels.let_go(DRIVES), &|| novels.close(&book)];
        for end in ends {
            let (tells, told) = mpsc::channel();
            let (goes_on, waits) = mpsc::channel::<()>();
            let tell = move |it| tells.send(it).is_ok() && waits.recv().is_ok();
            novels.lay(5, book.clone(), layout, vec![0, 1, 2], Box::new(tell))?;
            told.recv()?;
            end();
            goes_on.send(())?;
            assert!(told.recv().is_err());
        }

        let spot = Some(Spot::new(1, 300, 600));
        let progress = Progress {
            page: 400,
            spot,
            ..Progress::default()
        };
        drives.mark(&book.id, progress)?;
        let kept = &drives.started()?[0];
        assert_eq!((kept.progress.spot, kept.pages), (spot, PAGES));
        assert!(draw(5, 1, 4).is_err());
        Ok(())
    }
}
