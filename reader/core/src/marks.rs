//! Where the reader is in the books of a server, until the server knows it: it
//! may be off, or refuse the reader until they sign in again.

use std::io;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use hearth_kit::notes::Notes;
use hearth_kit::owed;
use jiff::{SignedDuration, Timestamp};
use tracing::{info, warn};

use crate::retry;
use crate::server;
use crate::shelf::{self, Book, Mark, Progress, Shelf, ShelfId};
use crate::shelves::Shelves;

/// Told that the server heard something, on the thread that tells it.
type Heard = Box<dyn Fn() + Send>;

/// Those that one server is owed. The thread that tells it ends with this, once it has
/// told the last.
pub struct Marks {
    owed: Arc<Owed>,
    more: Sender<()>,
}

/// What a reader answered, who left a book at two places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// To go on where they left it on this device.
    Here(Progress),
    /// Where the server says.
    Elsewhere(Progress),
}

/// What the server knows of a book.
enum Told {
    /// The place that it was owed, which it tells like this.
    Known(Progress),
    /// Another place since, which stays.
    Elsewhere,
}

struct Teller {
    server: ShelfId,
    shelves: Arc<Shelves>,
    owed: Arc<Owed>,
    heard: Heard,
    /// Dropped last.
    _done: Sender<()>,
}

type Debt = owed::Debt<Progress, Mark>;
pub type Known = owed::Known<Progress, Mark>;

/// By the lasting names of the books.
pub struct Owed {
    marks: Mutex<owed::Owed<Progress, Mark>>,
    /// The last places in the novels, which most servers do not keep as exactly.
    novels: Mutex<Notes<Progress>>,
}

impl Owed {
    pub fn new(marks: Notes<Known>, novels: Notes<Progress>) -> Self {
        Self {
            marks: Mutex::new(owed::Owed::new(marks)),
            novels: Mutex::new(novels),
        }
    }

    fn marks(&self) -> MutexGuard<'_, owed::Owed<Progress, Mark>> {
        self.marks.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn novels(&self) -> MutexGuard<'_, Notes<Progress>> {
        self.novels.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn keep(&self, book: &str, progress: Progress, seen: Option<Mark>) -> io::Result<()> {
        let mut marks = self.marks();
        let turn = marks.turn();
        let kept = marks.note(book, progress, seen, turn);
        kept.and(self.keep_exact(book, progress))
    }

    fn choose(&self, book: &str, choice: Choice, seen: Option<Mark>) -> io::Result<()> {
        let (place, progress) = match choice {
            Choice::Here(progress) => (Some(progress), progress),
            Choice::Elsewhere(progress) => (None, progress),
        };
        let mut marks = self.marks();
        let kept = marks.choose(book, place, seen);
        kept.and(self.keep_exact(book, progress))
    }

    /// Changed with the marks: whoever calls this holds them.
    fn keep_exact(&self, book: &str, progress: Progress) -> io::Result<()> {
        let mut novels = self.novels();
        if progress.spot.is_some() {
            novels.keep(book, progress)
        } else if novels.of(book).is_some() {
            novels.forget(book)
        } else {
            Ok(())
        }
    }

    /// Forgets the marks of the books whose names start like this.
    pub fn forget_all(&self, start: &str) -> io::Result<()> {
        let forgotten = self.marks().forget_all(start);
        forgotten.and(self.novels().forget_all(start))
    }

    /// Completes what the server tells of these books with what it has not heard,
    /// or does not keep.
    pub fn recall(&self, shelves: &Shelves, books: &mut [Book]) {
        for book in books {
            let name = shelves.lasting_name(&book.key);
            let shelf = shelves.of(book.key.shelf);
            let (Some(name), Ok(shelf)) = (name, shelf) else {
                continue;
            };
            let Some(debt) = self.marks().of(&name) else {
                let last = self.novels().of(&name);
                let last = last.filter(|last| shelf.keeps(*last, book.progress));
                book.progress = last.unwrap_or(book.progress);
                continue;
            };
            if debt.is_last(book.mark.as_ref()) || is_same(&*shelf, debt.place, book.progress) {
                book.progress = debt.place;
            } else {
                book.left_here = Some(debt.place);
            }
        }
    }
}

/// Whether the reader would come back to the same place.
fn is_same(shelf: &dyn Shelf, place: Progress, told: Progress) -> bool {
    place.finished && told.finished
        || (place.page, place.finished) == (told.page, told.finished)
        || place.spot.is_some() && shelf.keeps(place, told)
}

impl Marks {
    /// `done` is closed once the thread has ended.
    pub fn open(
        owed: Arc<Owed>,
        shelves: Arc<Shelves>,
        server: ShelfId,
        heard: Heard,
        done: Sender<()>,
    ) -> io::Result<Self> {
        let teller = Teller {
            server,
            shelves,
            owed: Arc::clone(&owed),
            heard,
            _done: done,
        };
        let (more, asked) = mpsc::channel();
        thread::Builder::new()
            .name("marks".to_owned())
            .spawn(move || retry::until_done(&asked, || teller.tell()))?;
        Ok(Self { owed, more })
    }

    /// Keeps the mark of a book, and has the server told. Pages are turned
    /// faster than a server answers: only the last mark of a book counts. `seen`
    /// is that of the place that the server gave when the book was opened.
    pub fn keep(&self, book: &str, progress: Progress, seen: Option<Mark>) -> io::Result<()> {
        let kept = self.owed.keep(book, progress, seen);
        // The thread lasts as long as this.
        let _ = self.more.send(());
        kept
    }

    /// The reader has seen what the server tells of a book, and wants this place.
    pub fn choose(&self, book: &str, choice: Choice, seen: Option<Mark>) -> io::Result<()> {
        let kept = self.owed.choose(book, choice, seen);
        // As above.
        let _ = self.more.send(());
        kept
    }
}

impl Teller {
    /// Tells the server all that it has not heard; false when something is left for
    /// later.
    fn tell(&self) -> bool {
        let owed: Vec<String> = self.owed.marks().names().map(str::to_owned).collect();
        // The reader may have signed out in the meantime.
        let Ok(shelf) = self.shelves.of(self.server) else {
            return true;
        };
        let mut is_all_told = true;
        let mut has_heard = false;
        for name in owed {
            // It is for another server.
            let Some(book) = self.shelves.book(self.server, &name) else {
                continue;
            };
            let Some(debt) = self.owed.marks().of(&name) else {
                continue;
            };
            let told = match self.tell_of(&*shelf, &book, &name, &debt) {
                Err(error) => {
                    warn!(%error, "the server does not know where the reader is");
                    if shelf.libraries().is_err() {
                        return self.end(has_heard, false);
                    }
                    if !is_final(&error) {
                        is_all_told = false;
                        continue;
                    }
                    None
                }
                Ok(Told::Elsewhere) => continue,
                Ok(Told::Known(known)) => Some(known),
            };
            has_heard = true;
            if let Err(error) = self.settle(&name, debt.place, told) {
                warn!(%error, "the server will be told again where the reader is");
            }
        }
        self.end(has_heard, is_all_told)
    }

    /// Tells the server of a place, unless the reader went on elsewhere since.
    fn tell_of(
        &self,
        shelf: &dyn Shelf,
        book: &str,
        name: &str,
        debt: &Debt,
    ) -> shelf::Result<Told> {
        let known = shelf.told(book)?;
        if debt.is_last(known.mark().as_ref()) {
            if let Some(mark) = debt.place.mark() {
                // It may take it without an answer.
                let suspected = self.owed.marks().suspect(name, mark);
                if let Err(error) = suspected {
                    warn!(%error, "the reader may be asked where they are");
                }
            }
            shelf.mark(book, after(debt.place, known.at))?;
            return Ok(Told::Known(shelf.told(book)?));
        }
        Ok(if is_same(shelf, debt.place, known) {
            Told::Known(known)
        } else {
            info!("the reader went on with a book elsewhere");
            Told::Elsewhere
        })
    }

    /// The server has this place, as it tells it; or has the book no more.
    fn settle(&self, name: &str, place: Progress, known: Option<Progress>) -> io::Result<()> {
        let mut marks = self.owed.marks();
        let paid = marks.pay(name, &place, known.and_then(|known| known.mark()));
        // The reader may have turned a page in the meantime.
        let exact = known.filter(|_| place.spot.is_some() && marks.of(name).is_none());
        paid.and(match exact {
            // The server may say another time than this device.
            Some(known) => {
                let at = known.at.or(place.at);
                self.owed.keep_exact(name, Progress { at, ..place })
            }
            None => Ok(()),
        })
    }

    fn end(&self, has_heard: bool, is_all_told: bool) -> bool {
        if has_heard {
            (self.heard)();
        }
        is_all_told
    }
}

/// The same place, left after the one that the server knows: the clock of this
/// device may be behind, and servers refuse what is older.
fn after(place: Progress, known: Option<Timestamp>) -> Progress {
    let next = known.and_then(|known| known.checked_add(SignedDuration::from_secs(1)).ok());
    Progress {
        at: place.at.max(place.at.and(next)),
        ..place
    }
}

/// Whether the server would never answer otherwise: it does not have the book
/// any more.
fn is_final(error: &shelf::Error) -> bool {
    matches!(
        error,
        shelf::Error::Gone
            | shelf::Error::Server(server::Error::Failed(ureq::Error::StatusCode(
                400 | 404 | 410
            )))
    )
}
