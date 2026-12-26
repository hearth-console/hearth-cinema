//! Which page of the application is open, what has the focus on it, and what
//! the reader asks for, without Qt, files or servers.

mod home;
mod typing;

use std::collections::HashMap;

use hearth_controller::buttons::{Button, Repeat};
use hearth_design::navigation::Direction;
use hearth_design::text_entry::Arrangement;
use hearth_kit::grid::{self, LEAP, Step};
use hearth_kit::mounts::Access;
use hearth_kit::servers::{self, Linked};
use jiff::Timestamp;

use crate::copies::{Copied, Copy};
use crate::marks::Choice;
use crate::novel;
use crate::novel::reading::Novel;
use crate::novel::text::{Sheets, Text};
use crate::reading::{Beside, Control, Habit, Paged, Reading, Wish};
use crate::server::{self, Account, Found, Password};
use crate::shelf::{
    self, Book, Category, CategoryKind, Details, Inside, Mark, Pages, Part, Progress, Series,
    ShelfId, Size, Spot,
};

pub use home::{About, Featured, Home, Notice, Row, Top};
use home::{Led, notice};
pub use typing::{Asking, Question, Trouble};

/// The shelf of the drives, which is always there.
pub const DRIVES: ShelfId = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    /// All the series of a library, or those that a search found.
    Grid,
    Series,
    Reading,
    /// The reader types.
    Asking,
    Settings,
    /// The servers that are linked.
    Servers,
}

/// Tells the answers to one question from those to the one before.
pub type Request = u64;

/// What the state asks of the threads.
#[derive(Debug, Clone, PartialEq)]
pub enum Order {
    /// The rows of the home screen that come from this shelf.
    Home(Request, ShelfId),
    /// The rows of the genres of a server, which come after the others.
    Genres(Request, ShelfId),
    /// What the home screen tells of a series.
    About(shelf::Key),
    Part {
        request: Request,
        shelf: ShelfId,
        category: Option<Category>,
        part: usize,
    },
    Search {
        request: Request,
        shelf: ShelfId,
        words: String,
    },
    Details(Request, shelf::Key),
    /// Open a book, as it was left.
    Pages {
        request: Request,
        book: Book,
    },
    /// The reader is at this place, after that of the server whose mark is
    /// `seen`.
    Mark {
        book: shelf::Key,
        progress: Progress,
        seen: Option<Mark>,
    },
    /// The same, which they chose over any other.
    Choose {
        book: shelf::Key,
        choice: Choice,
        seen: Option<Mark>,
    },
    /// The reader is done with this book.
    Close(shelf::Key),
    /// Says so once all the marks before are made, for a book of this shelf.
    Settle(ShelfId),
    Find {
        request: Request,
        address: String,
    },
    SignIn {
        request: Request,
        found: Found,
        name: String,
        password: Password,
    },
    /// Read from the server of this account too, in the place of another if there is
    /// one `before`.
    Link {
        account: Account,
        before: Option<ShelfId>,
    },
    SignOut(ShelfId),
    /// Call this server like this, or as it is by itself.
    Rename(ShelfId, Option<String>),
    /// Keep these books of a series on this device.
    Copy(Details, Vec<shelf::Key>),
    /// Remove these books of a series from it.
    Uncopy(shelf::Key, Vec<shelf::Key>),
    /// Remove all those of this series, whether they are there yet or not.
    UncopySeries(shelf::Key),
    /// Lay out these parts of a novel, in this order, on these sheets, whose sizes
    /// are those of the view. The request is that of the last one for its rest.
    Lay {
        request: Request,
        book: shelf::Key,
        sheets: Sheets,
        parts: Vec<usize>,
    },
    /// Keep what the reader chose for this series.
    Habit(shelf::Key, Habit),
    Keep(Preferences),
}

impl Order {
    /// The shelf that is to answer, for what takes the time that it takes.
    pub(crate) fn is_about(&self) -> Option<ShelfId> {
        match self {
            Self::Home(_, shelf)
            | Self::Genres(_, shelf)
            | Self::Part { shelf, .. }
            | Self::Search { shelf, .. } => Some(*shelf),
            Self::About(key) | Self::Details(_, key) => Some(key.shelf),
            _ => None,
        }
    }
}

/// What came of the orders.
#[derive(Debug)]
pub enum News {
    /// A drive came or went. Those that remain may still be closed to the
    /// application.
    Drives {
        is_plugged: bool,
    },
    Home(Request, ShelfId, shelf::Result<HomeRows>),
    Genres(Request, Vec<(Category, Part)>),
    About(shelf::Key, About),
    /// The number of a part, and what it holds.
    Part(Request, usize, shelf::Result<Part>),
    /// What was found on a shelf, and what is wrong with it if it does not answer.
    Search(Request, ShelfId, Vec<Series>, Option<shelf::Error>),
    Details(Request, shelf::Result<Inside>),
    Pages(Request, shelf::Key, shelf::Result<Opened>),
    /// What came of the layout of a novel.
    Laid(Request, novel::Told),
    Settled(ShelfId),
    Found(Request, server::Result<Found>),
    SignedIn(Request, server::Result<Account>),
    /// The server of this account is there, in the place of those that it `replaced`.
    Linked {
        shelf: ShelfId,
        replaced: Vec<ShelfId>,
        account: Account,
    },
    /// What is kept on this device of the books of a server.
    Copies(ShelfId, Copied),
    /// How far the books are copied that are to be.
    Copying(ShelfId, HashMap<shelf::Key, Copy>),
    /// The size of a page of the book that is read.
    Size(shelf::Key, usize, Size),
}

/// What there is in a book.
#[derive(Debug)]
pub enum Opened {
    /// Pictures, and how the series was read last.
    Pictures(Pages, Habit),
    /// A novel, and where the reader is in it when the book did not say.
    Novel(novel::Outline, Option<Spot>),
}

/// What one shelf brings to the home screen.
#[derive(Debug, Clone, Default)]
pub struct HomeRows {
    pub started: Vec<Book>,
    pub latest: Vec<(Option<Category>, Part)>,
}

/// What the reader chose for all the books.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Preferences {
    /// Whether two pages are side by side where there is room.
    pub pairs: bool,
    pub arrangement: Arrangement,
    /// How novels are shown.
    #[serde(default)]
    pub text: Text,
}

/// What does not answer a press by what it draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    /// There is nothing this way.
    Nudge(Option<Direction>),
    Place(usize),
    Leap(bool),
    /// The page of the menu goes back to its start.
    Start,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    /// All that a shelf has, or one of its categories.
    Category(ShelfId, Option<Category>),
    Search(String),
}

#[derive(Debug)]
pub struct Grid {
    pub subject: Subject,
    /// The last that asked for its parts.
    request: Request,
    pub series: Vec<Series>,
    /// How many parts of the library are there.
    parts: usize,
    pub waiting: bool,
    /// What is wrong with a shelf that does not answer.
    pub trouble: Option<(ShelfId, Notice)>,
    /// What each shelf found, while they are searched.
    found: Vec<(ShelfId, Option<Vec<Series>>)>,
    pub focus: usize,
    /// How far down the view was the series that a finger chose.
    pub left_at: Option<f64>,
}

impl Grid {
    fn is_of(&self, shelf: ShelfId, category: Option<&Category>) -> bool {
        matches!(&self.subject, Subject::Category(of, its) if (*of, its.as_ref()) == (shelf, category))
    }
}

#[derive(Debug)]
pub struct SeriesPage {
    /// What is known before the server answers.
    pub series: Series,
    /// The last that asked for its details.
    request: Request,
    pub details: Option<Details>,
    pub trouble: Option<Notice>,
    /// The book that has the focus, or else a button.
    pub focus: Option<usize>,
    /// Which of the buttons: that which reads, or that which keeps the books on
    /// this device.
    pub button: usize,
}

impl Grid {
    /// The series that a shelf found come among those of the others, in the order of
    /// the shelves.
    fn learn_found(&mut self, shelf: ShelfId, series: Vec<Series>) {
        let held = self.series.get(self.focus).map(|held| held.key.clone());
        for (_, found) in self.found.iter_mut().filter(|(id, _)| *id == shelf) {
            *found = Some(series.clone());
        }
        self.waiting = self.found.iter().any(|(_, found)| found.is_none());
        let found = self.found.iter().filter_map(|(_, found)| found.as_ref());
        self.series = found.flatten().cloned().collect();
        let same = self
            .series
            .iter()
            .position(|it| Some(&it.key) == held.as_ref());
        self.focus = same.unwrap_or_default();
    }
}

impl SeriesPage {
    /// Whether its books come from a server, and can be kept on this device.
    pub fn has_copies(&self) -> bool {
        let details = self.details.as_ref();
        self.series.key.shelf != DRIVES && details.is_some_and(|it| !it.books.is_empty())
    }
}

/// A question that a dialog asks. Its first button changes nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialog {
    Quit,
    /// What can be done with this server.
    Server(ShelfId),
    SignOut(ShelfId),
    /// Whether another account takes the place of this server, whose books are not
    /// the same.
    Replace(ShelfId),
    /// Whether the system may be asked to open the drives to the application.
    Drives,
    /// What can be done with the book that has the focus, which may be kept on
    /// this device if it is `on_server`.
    Book {
        on_server: bool,
    },
    /// Whether copies are to be removed from this device: those of the series that
    /// is open, or that of the book that has the focus.
    Removal {
        of_series: bool,
    },
    /// From where to go on with a book, which was read both here and elsewhere.
    Places,
    /// The book cannot be opened, which is all there is to say.
    Unreadable(Unreadable),
}

/// The copies of the books of a series that are left to read, or of all of them
/// once there is none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Copies {
    /// Some were not asked for, or could not be made.
    Missing,
    /// Some are still to come.
    Pending,
    Whole,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unreadable {
    Damaged,
    Unsupported,
    Refused,
    Unreachable,
    Failed,
}

impl Dialog {
    /// Whether it is about the book that has the focus.
    fn is_about_book(self) -> bool {
        matches!(self, Self::Book { .. } | Self::Removal { of_series: false })
    }

    /// What leads from a button to the one before, and to the one after: they are
    /// one under the other when they are choices, and not an answer.
    fn ways(self) -> (Button, Button) {
        match self {
            Self::Book { .. } | Self::Server(_) | Self::Places => (Button::Up, Button::Down),
            _ => (Button::Left, Button::Right),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    Servers,
    Pairs,
    /// Whether the application may read them.
    Drives,
    /// Those of the application.
    Updates,
}

/// Whether it is still to come.
fn is_awaited(copy: Copy) -> bool {
    matches!(copy, Copy::Waiting | Copy::Part(..))
}

#[derive(Debug)]
pub struct State {
    /// The page of the menu, and those that are open over it, the one that is seen
    /// last. Never empty.
    pages: Vec<Page>,
    /// The focus is in the menu, and not in its page. The home has its own.
    is_in_menu: bool,
    /// In the order in which they were linked.
    servers: Vec<(ShelfId, Linked<Account>)>,
    preferences: Preferences,
    pub home: Home,
    /// Those that are open, the one that is seen last.
    grids: Vec<Grid>,
    series: Option<SeriesPage>,
    /// The book that is read: one of these at most is there.
    reading: Option<Reading>,
    novel: Option<Novel>,
    /// The book that is to be read once its pages are known.
    opening: Option<(Request, Book)>,
    /// The last that was made of a server.
    request: Request,
    asking: Option<Asking>,
    /// `None` where every application may read the drives.
    access: Option<Access>,
    /// Shows the updates, where the application updates itself.
    show_updates: Option<fn()>,
    /// A drive was plugged in that the application may not read, and the reader
    /// was not asked about it yet.
    has_closed_drive: bool,
    pub setting: usize,
    /// The server that has the focus among them, or the button after the last.
    pub server: usize,
    dialog: Option<(Dialog, usize)>,
    /// The book that was left at two places, while the reader is asked.
    divided: Option<Book>,
    /// How many cards are side by side on the page that is seen.
    columns: usize,
    screen: (f64, f64),
    /// How many pixels of the screen there are in each of the view.
    density: f64,
    has_left: bool,
    orders: Vec<Order>,
    signs: Vec<Sign>,
    /// Changes with what the books of a series are, or with the series of a grid that
    /// were there already; not when others come, nor with the focus.
    edition: i32,
}

impl State {
    pub fn new(servers: Vec<(ShelfId, Linked<Account>)>, preferences: Preferences) -> Self {
        let mut state = Self {
            pages: vec![Page::Home],
            is_in_menu: false,
            servers,
            preferences,
            home: Home::default(),
            grids: Vec::new(),
            series: None,
            reading: None,
            novel: None,
            opening: None,
            request: 0,
            asking: None,
            access: None,
            show_updates: None,
            has_closed_drive: false,
            setting: 0,
            server: 0,
            dialog: None,
            divided: None,
            columns: 1,
            screen: (1920.0, 1080.0),
            density: 1.0,
            has_left: false,
            orders: Vec::new(),
            signs: Vec::new(),
            edition: 0,
        };
        state.load_home();
        state.home.arrange(&state.shelves());
        state
    }

    pub fn page(&self) -> Page {
        self.pages.last().copied().unwrap_or(Page::Home)
    }

    /// The page of the menu, under all the others.
    pub fn root(&self) -> Page {
        self.pages.first().copied().unwrap_or(Page::Home)
    }

    /// How many pages are over that of the menu.
    pub fn above(&self) -> usize {
        self.pages.len() - 1
    }

    /// The entry of the menu whose page is open. That of a library may be gone.
    pub fn section(&self) -> Option<usize> {
        let tops = &self.home.tops;
        tops.iter().position(|top| match (self.root(), top) {
            (Page::Home, Top::Home) | (Page::Settings, Top::Settings) => true,
            (Page::Grid, Top::Category(shelf, category)) => self
                .library()
                .is_some_and(|grid| grid.is_of(*shelf, category.as_ref())),
            _ => false,
        })
    }

    /// Whether the focus is in the menu: a page with nothing in it leaves it there.
    pub fn is_in_menu(&self) -> bool {
        match self.root() {
            Page::Home => self.home.row.is_none(),
            _ => self.is_in_menu || self.library().is_some_and(|grid| grid.series.is_empty()),
        }
    }

    /// The grid that is a page of the menu.
    pub fn library(&self) -> Option<&Grid> {
        self.grids.first().filter(|_| self.root() == Page::Grid)
    }

    pub fn servers(&self) -> &[(ShelfId, Linked<Account>)] {
        &self.servers
    }

    /// Of the server of this shelf, if it is one.
    pub fn account(&self, shelf: ShelfId) -> Option<&Account> {
        let mut servers = self.servers.iter();
        let (_, linked) = servers.find(|(id, _)| *id == shelf)?;
        Some(&linked.account)
    }

    /// What each server is called, in their order.
    pub fn server_names(&self) -> Vec<String> {
        let all: Vec<_> = self.servers.iter().map(|(_, linked)| linked).collect();
        servers::names(&all)
    }

    /// What the server of this shelf is called, if it is one.
    pub fn server_name(&self, shelf: ShelfId) -> Option<String> {
        let place = self.servers.iter().position(|(id, _)| *id == shelf)?;
        self.server_names().into_iter().nth(place)
    }

    /// What tells the server of this shelf from the others, when there are several.
    pub fn server_among(&self, shelf: ShelfId) -> Option<String> {
        self.server_name(shelf).filter(|_| self.servers.len() > 1)
    }

    /// The name of a category, with that of its server when another has one like it.
    pub fn category_name(&self, shelf: ShelfId, category: &Category) -> String {
        let server = self.server_name(shelf);
        let server = server.filter(|_| self.home.is_shared(shelf, category));
        match server {
            Some(server) => format!("{} · {server}", category.name),
            None => category.name.clone(),
        }
    }

    /// What is wrong with a server that does not answer.
    pub fn trouble(&self, shelf: ShelfId) -> Option<Notice> {
        self.home.trouble.get(&shelf).copied()
    }

    /// Whether a shelf is still to say what it has.
    pub fn is_awaited(&self, shelf: ShelfId) -> bool {
        self.home.awaited.contains_key(&shelf)
    }

    pub fn preferences(&self) -> Preferences {
        self.preferences
    }

    pub fn grids(&self) -> &[Grid] {
        &self.grids
    }

    pub fn grid(&self) -> Option<&Grid> {
        self.grids.last()
    }

    pub fn series(&self) -> Option<&SeriesPage> {
        self.series.as_ref()
    }

    pub fn reading(&self) -> Option<&Reading> {
        self.reading.as_ref()
    }

    pub fn novel(&self) -> Option<&Novel> {
        self.novel.as_ref()
    }

    /// The book that is read, whatever it is made of.
    fn paged(&self) -> Option<&dyn Paged> {
        let novel = self.novel.as_ref().map(|novel| novel as &dyn Paged);
        novel.or(self.reading.as_ref().map(|reading| reading as &dyn Paged))
    }

    fn paged_mut(&mut self) -> Option<&mut dyn Paged> {
        match &mut self.novel {
            Some(novel) => Some(novel),
            None => self
                .reading
                .as_mut()
                .map(|reading| reading as &mut dyn Paged),
        }
    }

    /// Whether there may be more on the home screen in a moment.
    pub fn is_home_awaited(&self) -> bool {
        !self.home.awaited.is_empty()
    }

    /// Whether a book is about to be read.
    pub fn is_opening(&self) -> bool {
        self.opening.is_some()
    }

    pub fn asking(&self) -> Option<&Asking> {
        self.asking.as_ref()
    }

    /// The dialog over the page, and the button that has the focus.
    pub fn dialog(&self) -> Option<(Dialog, usize)> {
        self.dialog
    }

    pub fn is_typing(&self) -> bool {
        self.page() == Page::Asking && self.dialog.is_none()
    }

    pub fn has_left(&self) -> bool {
        self.has_left
    }

    pub fn edition(&self) -> i32 {
        self.edition
    }

    /// The cards that are there show something else.
    fn change_books(&mut self) {
        self.edition = self.edition.wrapping_add(1);
    }

    pub fn take_orders(&mut self) -> Vec<Order> {
        std::mem::take(&mut self.orders)
    }

    pub fn take_signs(&mut self) -> Vec<Sign> {
        std::mem::take(&mut self.signs)
    }

    /// The next book of the series, or the one before.
    pub fn beside(&self, beside: Beside) -> Option<&Book> {
        let books = &self.series.as_ref()?.details.as_ref()?.books;
        let key = &self.paged()?.book().key;
        let index = books.iter().position(|book| book.key == *key)?;
        let index = match beside {
            Beside::Previous => index.checked_sub(1),
            Beside::Next => index.checked_add(1),
        };
        books.get(index?)
    }

    fn shelves(&self) -> Vec<ShelfId> {
        let servers = self.servers.iter().map(|(shelf, _)| *shelf);
        servers.chain([DRIVES]).collect()
    }

    // What arrives.

    fn is_server(&self, shelf: ShelfId) -> bool {
        self.account(shelf).is_some()
    }

    fn load_home(&mut self) {
        for shelf in self.shelves() {
            self.load_row(shelf);
        }
    }

    fn load_row(&mut self, shelf: ShelfId) {
        let request = self.next_request();
        self.home.awaited.insert(shelf, request);
        self.orders.push(Order::Home(request, shelf));
    }

    /// Asks again for the series that is open.
    fn load_details(&mut self) {
        let request = self.next_request();
        if let Some(page) = &mut self.series {
            page.request = request;
            let key = page.series.key.clone();
            self.orders.push(Order::Details(request, key));
        }
    }

    pub fn learn(&mut self, news: News) {
        match news {
            News::Drives { is_plugged } => {
                self.has_closed_drive = is_plugged && self.can_ask_for_drives();
                if !is_plugged && matches!(self.dialog, Some((Dialog::Drives, _))) {
                    self.dialog = None;
                }
                self.ask_about_drive();
                self.load_row(DRIVES);
                self.load_drives();
                // Its drive may be there again.
                if let Some(novel) = &mut self.novel
                    && novel.book.key.shelf == DRIVES
                {
                    novel.lay_rest();
                }
            }
            News::Home(request, shelf, brought) => self.learn_home(request, shelf, brought),
            News::Part(request, part, result) => self.learn_part(request, part, result),
            News::Search(request, shelf, found, failure) => {
                let mut grids = self.grids.iter_mut();
                if let Some(grid) = grids.find(|grid| grid.request == request) {
                    grid.learn_found(shelf, found);
                    let trouble = failure.as_ref().map(|error| (shelf, notice(error)));
                    grid.trouble = grid.trouble.or(trouble);
                    self.change_books();
                }
            }
            News::Genres(request, genres) => {
                let mut asked = self.home.genres_asked.iter();
                if let Some((&shelf, _)) = asked.find(|(_, asked)| **asked == request) {
                    self.home.genres.insert(shelf, genres);
                    self.home.arrange(&self.shelves());
                }
            }
            News::About(series, about) => {
                let told = self.home.told.entry(series).or_default();
                told.about = Some(about);
            }
            News::Details(request, details) => self.learn_details(request, details),
            News::Pages(request, key, pages) => self.learn_pages(request, &key, pages),
            News::Laid(layout, told) => {
                if let Some(novel) = &mut self.novel {
                    novel.learn(layout, told);
                }
            }
            News::Settled(shelf) => {
                if self.page() != Page::Reading && self.shelves().contains(&shelf) {
                    self.load_row(shelf);
                    let series = self.series.as_ref();
                    if series.is_some_and(|page| page.series.key.shelf == shelf) {
                        self.load_details();
                    }
                }
            }
            News::Found(request, found) => self.learn_found(request, found),
            News::SignedIn(request, account) => self.learn_account(request, account),
            News::Linked {
                shelf,
                replaced,
                account,
            } => self.link(shelf, &replaced, account),
            News::Copies(shelf, copied) => {
                if self.is_server(shelf) {
                    self.change_books();
                    self.home.copied.insert(shelf, copied);
                    self.home.arrange(&self.shelves());
                }
            }
            News::Copying(shelf, states) => {
                if self.is_server(shelf) {
                    self.change_books();
                    self.home.copied.entry(shelf).or_default().states = states;
                }
            }
            News::Size(book, page, size) => {
                if let Some(reading) = &mut self.reading
                    && reading.book.key == book
                {
                    reading.learn(page, size);
                }
            }
        }
        self.obey_reading();
    }

    /// The focus rests where it is on the home screen: there is time to tell more
    /// about it.
    pub fn rest(&mut self) {
        let featured = self.home.featured().map(|it| it.series().clone());
        if let Some(series) = featured {
            let told = self.home.told.entry(series.clone()).or_default();
            if !std::mem::replace(&mut told.is_asked, true) {
                self.orders.push(Order::About(series));
            }
        }
    }

    /// Asks again for all that the drives have, where it is shown.
    fn load_drives(&mut self) {
        let subject = Subject::Category(DRIVES, None);
        let request = self.next_request();
        for grid in self.grids.iter_mut().filter(|it| it.subject == subject) {
            (grid.request, grid.parts, grid.waiting) = (request, 0, true);
            self.orders.push(Order::Part {
                request,
                shelf: DRIVES,
                category: None,
                part: 0,
            });
        }
    }

    fn learn_home(&mut self, request: Request, shelf: ShelfId, brought: shelf::Result<HomeRows>) {
        if self.home.awaited.get(&shelf) != Some(&request) {
            return;
        }
        self.home.awaited.remove(&shelf);
        match brought {
            Ok(rows) => {
                self.home.brought.insert(shelf, rows);
                self.home.trouble.remove(&shelf);
                if shelf != DRIVES {
                    let request = self.next_request();
                    self.home.genres_asked.insert(shelf, request);
                    self.orders.push(Order::Genres(request, shelf));
                }
                // It may tell otherwise now.
                let told = self.home.told.iter_mut();
                let its_own = told.filter(|(key, _)| key.shelf == shelf);
                its_own.for_each(|(_, told)| told.is_asked = false);
            }
            // What it brought before is still there to see.
            Err(error) => {
                if shelf != DRIVES {
                    self.home.trouble.insert(shelf, notice(&error));
                }
            }
        }
        self.home.arrange(&self.shelves());
    }

    fn learn_part(&mut self, request: Request, part: usize, result: shelf::Result<Part>) {
        // One that is under others is seen again.
        let awaits = |grid: &&mut Grid| grid.request == request;
        let Some(grid) = self.grids.iter_mut().find(awaits) else {
            return;
        };
        match result {
            Ok(listed) => {
                // The drives may have changed since they were asked before.
                let before = if part == 0 {
                    std::mem::take(&mut grid.series)
                } else {
                    Vec::new()
                };
                grid.parts = part + 1;
                grid.waiting = listed.more;
                grid.series.extend(listed.series);
                // The focus stays on its series, whatever comes around it.
                let held = before.get(grid.focus);
                let same = held.and_then(|held| {
                    let mut series = grid.series.iter();
                    series.position(|one| one.key == held.key)
                });
                let last = grid.series.len().saturating_sub(1);
                grid.focus = same.unwrap_or(grid.focus.min(last));
                if grid.waiting
                    && let Subject::Category(shelf, category) = grid.subject.clone()
                {
                    self.orders.push(Order::Part {
                        request,
                        shelf,
                        category,
                        part: grid.parts,
                    });
                }
                if !before.is_empty() {
                    self.change_books();
                }
            }
            Err(error) => {
                grid.waiting = false;
                let Subject::Category(shelf, _) = grid.subject else {
                    return;
                };
                grid.trouble = Some((shelf, notice(&error)));
            }
        }
    }

    fn learn_details(&mut self, request: Request, inside: shelf::Result<Inside>) {
        let is_read = self.paged().is_some();
        let page = self.series.as_mut();
        let Some(page) = page.filter(|page| page.request == request) else {
            return;
        };
        match inside {
            // What was taken for a series is a library.
            Ok(Inside::Series(name))
                if page.details.is_none() && self.opening.is_none() && !is_read =>
            {
                let shelf::Key { shelf, id } = page.series.key.clone();
                let kind = CategoryKind::Library;
                self.go_back();
                self.open_category(shelf, Some(Category { kind, id, name }));
            }
            Ok(Inside::Books(details)) => {
                // The focus stays on its book, whatever comes around it.
                let before = page.details.as_ref().map_or(&[][..], |it| &it.books);
                let held = page.focus.and_then(|focus| before.get(focus));
                let same = held.and_then(|held| {
                    let mut books = details.books.iter();
                    books.position(|book| book.key == held.key)
                });
                let last = details.books.len().checked_sub(1);
                if page.focus.is_some() && same.is_none() {
                    self.dialog.take_if(|(dialog, _)| dialog.is_about_book());
                }
                page.focus = same.or(page.focus.and_then(|focus| Some(focus.min(last?))));
                page.series = details.series.clone();
                page.trouble = None;
                page.details = Some(details);
                self.change_books();
                self.link_books();
            }
            // What is there already stays to be seen.
            Err(error) if page.details.is_none() => page.trouble = Some(notice(&error)),
            Ok(Inside::Series(_)) | Err(_) => {}
        }
    }

    /// Tells the book that is read which are beside it.
    fn link_books(&mut self) {
        let has_previous = self.beside(Beside::Previous).is_some();
        let has_next = self.beside(Beside::Next).is_some();
        if let Some(reading) = self.paged_mut() {
            reading.link(has_previous, has_next);
        }
    }

    fn learn_pages(&mut self, request: Request, key: &shelf::Key, opened: shelf::Result<Opened>) {
        let Some((_, book)) = self.opening.take_if(|(last, _)| *last == request) else {
            let reading = self.paged().map(Paged::book);
            let mut held = reading
                .into_iter()
                .chain(self.opening.iter().map(|it| &it.1));
            // The reader gave it up, and may have opened it again since.
            if held.all(|book| book.key != *key) {
                self.orders.push(Order::Close(key.clone()));
            }
            return;
        };
        let is_empty = |opened: &Opened| match opened {
            Opened::Pictures(pages, _) => pages.sizes.is_empty(),
            Opened::Novel(outline, _) => outline.parts.is_empty(),
        };
        let opened = match opened {
            Ok(opened) if !is_empty(&opened) => opened,
            Ok(_) => {
                self.end_opening(book);
                return self.ask(Dialog::Unreadable(Unreadable::Damaged));
            }
            Err(error) => {
                self.end_opening(book);
                return self.ask(Dialog::Unreadable(match error {
                    shelf::Error::Damaged(_) => Unreadable::Damaged,
                    shelf::Error::Unsupported(_) => Unreadable::Unsupported,
                    shelf::Error::Server(server::Error::Refused) => Unreadable::Refused,
                    shelf::Error::Server(server::Error::Unreachable(_)) => Unreadable::Unreachable,
                    _ => Unreadable::Failed,
                }));
            }
        };
        let details = self.series.as_ref().and_then(|page| page.details.as_ref());
        let flow = details.and_then(|details| details.flow);
        let before = self.paged().map(|paged| paged.book().key.clone());
        if let Some(before) = before.filter(|before| *before != book.key) {
            self.orders.push(Order::Close(before));
        }
        let Preferences { pairs, text, .. } = self.preferences;
        (self.reading, self.novel) = match opened {
            Opened::Pictures(pages, habit) => {
                let reading = Reading::new(book, pages, flow, habit, pairs, self.screen);
                (Some(reading), None)
            }
            Opened::Novel(outline, spot) => {
                let mut book = book;
                book.progress.spot = book.progress.spot.or(spot);
                let novel = Novel::new(book, outline, text, pairs, (self.screen, self.density));
                (None, Some(novel))
            }
        };
        self.link_books();
        if self.page() != Page::Reading {
            self.pages.push(Page::Reading);
        }
    }

    fn give_up_book(&mut self) {
        if let Some((_, book)) = self.opening.take() {
            self.end_opening(book);
        }
    }

    /// The book does not come.
    fn end_opening(&mut self, book: Book) {
        self.orders.push(Order::Close(book.key));
        // What its series is may have been told meanwhile, to no use.
        if self.series.as_ref().is_some_and(|it| it.details.is_none()) {
            self.load_details();
        }
    }

    fn forget_server(&mut self, shelf: ShelfId) {
        self.servers.retain(|(id, _)| *id != shelf);
        self.home.forget(shelf);
    }

    // What the reader does.

    pub fn press(&mut self, button: Button) {
        self.press_there(button);
        self.ask_about_drive();
    }

    fn press_there(&mut self, button: Button) {
        if let Some((dialog, focus)) = self.dialog {
            return self.press_dialog(dialog, focus, button);
        }
        if self.opening.is_some() {
            // Only the last choice is taken back.
            if button == Button::Back {
                self.give_up_book();
            }
            return;
        }
        if self.above() == 0 && self.is_in_menu() {
            return self.press_menu(button);
        }
        match self.page() {
            Page::Home => self.press_home(button),
            Page::Grid => self.press_grid(button),
            Page::Series => self.press_series(button),
            Page::Reading => {
                if let Some(reading) = self.paged_mut() {
                    reading.press(button);
                }
                self.obey_reading();
            }
            Page::Settings => self.press_settings(button),
            Page::Servers => self.press_servers(button),
            Page::Asking => {}
        }
    }

    /// A press that a button held down repeats.
    pub fn repeat(&mut self, repeat: Repeat) {
        let is_covered = self.dialog.is_some() || self.opening.is_some();
        match self.paged_mut() {
            Some(reading) if !is_covered => {
                reading.repeat(repeat);
                self.obey_reading();
            }
            _ => self.press(repeat.button),
        }
    }

    /// The button is up.
    pub fn release(&mut self, button: Button) {
        if let Some(reading) = self.paged_mut() {
            reading.release(button);
        }
    }

    pub fn resize(&mut self, screen: (f64, f64), density: f64) {
        (self.screen, self.density) = (screen, density);
        // Even under a dialog, or while another book opens.
        if let Some(reading) = self.paged_mut() {
            reading.resize(screen, density);
        }
        self.obey_reading();
    }

    pub fn set_columns(&mut self, columns: usize) {
        self.columns = columns.max(1);
    }

    /// How far down the grid is the series that a finger chooses, for when the grid is
    /// seen again.
    pub fn leave_at(&mut self, at: f64) {
        if let Some(grid) = self.grids.last_mut() {
            grid.left_at = Some(at);
        }
    }

    /// Does something with the pages, if a book is read and nothing is over it.
    pub fn with_pages(&mut self, act: impl FnOnce(&mut dyn Paged)) {
        if self.dialog.is_none()
            && self.opening.is_none()
            && let Some(reading) = self.paged_mut()
        {
            act(reading);
            self.obey_reading();
        }
    }

    /// The same, if they are pictures.
    pub fn with_pictures(&mut self, act: impl FnOnce(&mut Reading)) {
        if self.dialog.is_none()
            && self.opening.is_none()
            && let Some(reading) = &mut self.reading
        {
            act(reading);
            self.obey_reading();
        }
    }

    /// The same, if they are those of a novel.
    pub fn with_novel(&mut self, act: impl FnOnce(&mut Novel)) {
        if self.dialog.is_none()
            && self.opening.is_none()
            && let Some(novel) = &mut self.novel
        {
            act(novel);
            self.obey_reading();
        }
    }

    /// A finger touched an element: the cards by their row and column, and the
    /// buttons of what is over the page by their column.
    pub fn choose(&mut self, row: usize, column: usize) {
        if let Some((dialog, _)) = self.dialog {
            if column < self.answers(dialog) {
                self.dialog = Some((dialog, column));
                self.press(Button::Confirm);
            }
            return;
        }
        if self.opening.is_some() {
            return;
        }
        match self.page() {
            Page::Home => {
                let home = &mut self.home;
                if home.rows.get(row).is_some_and(|it| column < it.len()) {
                    home.row = Some(row);
                    home.columns[row] = column;
                    self.press(Button::Confirm);
                }
            }
            Page::Grid => {
                if let Some(grid) = self.grids.last_mut()
                    && column < grid.series.len()
                {
                    grid.focus = column;
                    self.is_in_menu = false;
                    self.press(Button::Confirm);
                }
            }
            Page::Series => {
                if let Some(page) = &mut self.series {
                    let books = page.details.as_ref().map_or(0, |it| it.books.len());
                    if row > 0 && column >= books {
                        return;
                    }
                    page.focus = (row > 0).then_some(column);
                    if row == 0 {
                        page.button = column;
                    }
                    self.press(Button::Confirm);
                }
            }
            Page::Settings => {
                if row < self.settings().len() {
                    self.setting = row;
                    self.is_in_menu = false;
                    self.press(Button::Confirm);
                }
            }
            Page::Servers => {
                if row <= self.servers.len() {
                    self.server = row;
                    self.press(Button::Confirm);
                }
            }
            Page::Reading => self.with_pages(|reading| reading.choose(row, column)),
            Page::Asking => {}
        }
    }

    /// A finger touched an entry of the menu: that of the page that is open leads
    /// to its start.
    pub fn choose_top(&mut self, top: usize) {
        let is_covered = self.above() > 0 || self.dialog.is_some() || self.opening.is_some();
        if is_covered || top >= self.home.tops.len() {
            return;
        }
        if self.section() != Some(top) {
            self.home.go_to_top(top);
            self.press_top();
            return self.ask_about_drive();
        }
        self.is_in_menu = false;
        self.setting = 0;
        self.signs.push(Sign::Start);
        match self.root() {
            Page::Home => self.home.go_to_start(),
            _ => {
                if let Some(grid) = self.grids.first_mut() {
                    grid.focus = 0;
                }
            }
        }
    }

    /// A finger touched the button that quits, among the settings.
    pub fn choose_quit(&mut self) {
        if self.page() == Page::Settings && self.dialog.is_none() {
            self.ask(Dialog::Quit);
        }
    }

    /// The gesture of the system that goes back: the other pages of the menu lead to
    /// the home screen, which it leaves.
    pub fn go_back_or_leave(&mut self) {
        if self.is_home_seen() {
            self.has_left = true;
        } else if self.above() == 0 && self.dialog.is_none() {
            self.go_home();
        } else {
            self.press(Button::Back);
        }
    }

    /// Goes from another page of the menu to the home screen.
    fn go_home(&mut self) {
        self.open_page_of_menu(Page::Home);
        self.home.open_page();
        self.ask_about_drive();
    }

    /// Whether nothing is over the home screen.
    fn is_home_seen(&self) -> bool {
        self.page() == Page::Home && self.dialog.is_none() && self.opening.is_none()
    }

    /// A finger touched the button that goes back, which is only there when
    /// the reader can see it.
    pub fn choose_back(&mut self) {
        match self.page() {
            _ if self.opening.is_some() => self.give_up_book(),
            Page::Reading => self.with_pages(|reading| reading.leave()),
            Page::Asking => {}
            Page::Home => {}
            _ if self.above() == 0 && self.dialog.is_none() => self.go_home(),
            _ => self.press(Button::Back),
        }
    }

    /// A finger was left on a book: what can be done with it is shown.
    pub fn choose_long(&mut self, column: usize) {
        if self.page() == Page::Series && self.dialog.is_none() && self.opening.is_none() {
            if let Some(page) = &mut self.series {
                page.focus = Some(column);
            }
            self.press(Button::Menu);
        }
    }

    fn obey_reading(&mut self) {
        let Some(reading) = self.paged_mut() else {
            return;
        };
        let Book {
            key: book,
            series,
            mark: seen,
            ..
        } = reading.book().clone();
        for wish in reading.take_wishes() {
            match wish {
                Wish::Mark(progress) => {
                    self.note(&book, progress);
                    self.orders.push(Order::Mark {
                        book: book.clone(),
                        progress,
                        seen,
                    });
                }
                Wish::Keep(habit) => self.orders.push(Order::Habit(series.clone(), habit)),
                Wish::Open(beside) => {
                    if let Some(book) = self.beside(beside).cloned() {
                        self.open(book);
                    }
                }
                Wish::Leave => return self.close_book(),
                Wish::Nudge(direction) => self.signs.push(Sign::Nudge(Some(direction))),
                Wish::Place(page) => self.signs.push(Sign::Place(page)),
                Wish::Leap(down) => self.signs.push(Sign::Leap(down)),
                Wish::Lay(sheets, parts) => {
                    let request = self.next_request();
                    if let Some(novel) = &mut self.novel {
                        novel.expect(request);
                    }
                    self.lay(sheets, parts);
                }
                Wish::LayRest(sheets, parts) => self.lay(sheets, parts),
                Wish::KeepText(text) => {
                    self.preferences.text = text;
                    self.orders.push(Order::Keep(self.preferences));
                }
            }
        }
    }

    fn lay(&mut self, sheets: Sheets, parts: Vec<usize>) {
        if let Some(novel) = &self.novel {
            self.orders.push(Order::Lay {
                request: novel.layout(),
                book: novel.book.key.clone(),
                sheets,
                parts,
            });
        }
    }

    /// Remembers it on the page of the series, before the server does.
    fn note(&mut self, key: &shelf::Key, progress: Progress) {
        let details = self.series.as_mut().and_then(|page| page.details.as_mut());
        let books = details.map(|details| &mut details.books);
        if let Some(book) = books.and_then(|books| books.iter_mut().find(|it| it.key == *key)) {
            book.progress = progress;
            book.left_here = None;
            self.change_books();
        }
    }

    fn close_book(&mut self) {
        let Some(book) = self.paged().map(|reading| reading.book().key.clone()) else {
            return;
        };
        (self.reading, self.novel) = (None, None);
        self.pages.retain(|page| *page != Page::Reading);
        // On what comes next, whatever was opened.
        if let Some(page) = &mut self.series {
            page.focus = None;
            page.button = 0;
        }
        if self.page() == Page::Home {
            self.home.led = Led::Rows;
            self.home.row = self.home.rows.first().map(|_| 0);
            if let Some(column) = self.home.columns.first_mut() {
                *column = 0;
            }
        }
        let shelf = book.shelf;
        self.orders.push(Order::Close(book));
        self.orders.push(Order::Settle(shelf));
    }

    fn open(&mut self, book: Book) {
        if let Some(here) = book.left_here {
            let reached = |it: Progress| (it.finished, it.page);
            let furthest = if reached(here) > reached(book.progress) {
                1
            } else {
                2
            };
            self.divided = Some(book);
            self.dialog = Some((Dialog::Places, furthest));
            return;
        }
        let request = self.next_request();
        self.orders.push(Order::Pages {
            request,
            book: book.clone(),
        });
        self.opening = Some((request, book));
    }

    fn open_series(&mut self, series: Series) {
        self.series = Some(SeriesPage {
            series,
            request: 0,
            details: None,
            trouble: None,
            focus: None,
            button: 0,
        });
        self.load_details();
        self.pages.push(Page::Series);
    }

    fn nudge(&mut self, button: Button) {
        let direction = match button {
            Button::Up => Direction::Up,
            Button::Down => Direction::Down,
            Button::Left => Direction::Left,
            Button::Right => Direction::Right,
            _ => return,
        };
        self.signs.push(Sign::Nudge(Some(direction)));
    }

    fn go_back(&mut self) {
        if self.above() == 0 {
            return;
        }
        match self.pages.pop() {
            Some(Page::Grid) => {
                self.grids.pop();
            }
            Some(Page::Series) => self.series = None,
            Some(Page::Asking) => self.asking = None,
            _ => {}
        }
    }

    /// Opens a page of the menu, in place of another.
    fn open_page_of_menu(&mut self, page: Page) {
        self.pages = vec![page];
        self.grids.clear();
        self.is_in_menu = false;
    }

    /// Goes from the menu to the page that is open. False when there is nothing.
    fn enter_page(&mut self) -> bool {
        self.is_in_menu = false;
        match self.root() {
            Page::Home => self.home.go_to_rows(),
            _ => !self.is_in_menu(),
        }
    }

    /// Goes from the page that is open to its entry of the menu.
    fn go_to_menu(&mut self) {
        self.home.go_to_entry(self.section());
        self.is_in_menu = true;
    }

    /// Goes from the first line of the page that is open to the menu over it.
    fn rise(&mut self) {
        self.go_to_menu();
        if self.is_upright() {
            self.home.go_to_search();
        }
    }

    fn press_menu(&mut self, button: Button) {
        let upright = self.is_upright();
        let home = &mut self.home;
        let beside = home.beside(home.top, upright);
        match button {
            Button::Left if home.top > beside.start => {
                home.go_to_top(home.top - 1);
                self.is_in_menu = true;
            }
            Button::Right if home.top + 1 < beside.end => {
                home.go_to_top(home.top + 1);
                self.is_in_menu = true;
            }
            Button::Down if beside.start == 0 && self.enter_page() => {}
            Button::Up if beside.start > 0 && self.enter_page() => {}
            // Nothing is between the two ends of the menu yet.
            Button::Down if beside.start == 0 && upright => self.go_to_menu(),
            Button::Up if beside.start > 0 => self.rise(),
            Button::Confirm => self.press_top(),
            Button::Back if self.root() == Page::Home => self.ask(Dialog::Quit),
            Button::Back => {
                self.open_page_of_menu(Page::Home);
                self.go_to_menu();
            }
            _ => self.nudge(button),
        }
    }

    fn press_home(&mut self, button: Button) {
        let upright = self.is_upright();
        let home = &mut self.home;
        let Some(row) = home.row else {
            return;
        };
        home.led = Led::Rows;
        let column = home.columns[row];
        match button {
            Button::Up if row == 0 => self.rise(),
            Button::Up => home.row = Some(row - 1),
            Button::Down if row + 1 < home.rows.len() => home.row = Some(row + 1),
            Button::Down if upright => self.go_to_menu(),
            Button::Previous if row > 0 => home.row = Some(row.saturating_sub(LEAP)),
            Button::Next if row + 1 < home.rows.len() => {
                home.row = Some((row + LEAP).min(home.rows.len() - 1));
            }
            Button::Left if column > 0 => home.columns[row] -= 1,
            Button::Right if column + 1 < home.rows[row].len() => home.columns[row] += 1,
            Button::Confirm => self.open_card(row, column),
            Button::Back => self.go_to_menu(),
            _ => self.nudge(button),
        }
    }

    fn press_top(&mut self) {
        if self.section() == Some(self.home.top) {
            self.is_in_menu = false;
            if self.root() == Page::Home {
                self.home.open_page();
            }
            return;
        }
        match self.home.tops[self.home.top].clone() {
            Top::Category(shelf, category) => self.open_category(shelf, category),
            Top::Search => self.ask_text(Question::Search),
            Top::Home => {
                self.open_page_of_menu(Page::Home);
                self.home.open_page();
                return;
            }
            Top::Settings => {
                self.setting = 0;
                self.open_page_of_menu(Page::Settings);
            }
        }
        self.home.led = Led::Top;
    }

    fn open_card(&mut self, row: usize, column: usize) {
        match &self.home.rows[row] {
            Row::Started(books) => {
                let book = books[column].clone();
                // The books beside it, and which way it is read.
                self.open_series(Series {
                    key: book.series.clone(),
                    title: book.series_title.clone(),
                    unread: None,
                });
                self.open(book);
            }
            Row::Copies(series) => {
                let series = series[column].clone();
                self.open_series(series);
            }
            Row::Latest(shelf, category, part) => match part.series.get(column) {
                Some(series) => {
                    let series = series.clone();
                    self.open_series(series);
                }
                None => {
                    let (shelf, category) = (*shelf, category.clone());
                    self.open_category(shelf, category);
                }
            },
            Row::Link => self.ask_server(None),
            Row::Notice(server, Notice::SignInAgain) => self.ask_server(Some(*server)),
            Row::Notice(server, Notice::Unreachable | Notice::Failed) => {
                self.load_server_again(*server);
            }
        }
    }

    fn load_server_again(&mut self, server: ShelfId) {
        self.home.trouble.remove(&server);
        self.load_row(server);
        self.home.arrange(&self.shelves());
    }

    /// The device has a network again: the home of a server that did not answer, or
    /// has not yet, is asked for again.
    pub fn reconnect(&mut self) {
        let away: Vec<ShelfId> = self.servers.iter().map(|(shelf, _)| *shelf).collect();
        for server in away {
            if self.is_awaited(server) || self.trouble(server) == Some(Notice::Unreachable) {
                self.load_server_again(server);
            }
        }
    }

    /// All the series of a category: a page of the menu, if it has it.
    fn open_category(&mut self, shelf: ShelfId, category: Option<Category>) {
        let top = Top::Category(shelf, category.clone());
        let entry = self.home.tops.iter().position(|it| *it == top);
        if self.above() == 0 && entry.is_some() {
            self.open_page_of_menu(Page::Grid);
            self.home.go_to_entry(entry);
        } else {
            self.pages.push(Page::Grid);
        }
        let request = self.open_grid(Subject::Category(shelf, category.clone()));
        self.orders.push(Order::Part {
            request,
            shelf,
            category,
            part: 0,
        });
    }

    /// Leaves its page to be opened, and its series to be asked for.
    fn open_grid(&mut self, subject: Subject) -> Request {
        let request = self.next_request();
        self.grids.push(Grid {
            subject,
            request,
            series: Vec::new(),
            parts: 0,
            waiting: true,
            trouble: None,
            found: Vec::new(),
            focus: 0,
            left_at: None,
        });
        request
    }

    fn press_grid(&mut self, button: Button) {
        let columns = self.columns;
        let is_upright = self.is_upright();
        let is_in_library = self.above() == 0;
        let Some(grid) = self.grids.last_mut() else {
            return;
        };
        if button == Button::Confirm {
            if let Some(series) = grid.series.get(grid.focus).cloned() {
                self.open_series(series);
            }
            return;
        }
        match walk(grid.focus, grid.series.len(), columns, button) {
            Some(focus) => grid.focus = focus,
            None if button == Button::Back => self.leave_page(),
            None if button == Button::Up && is_in_library => self.rise(),
            None if button == Button::Down && is_upright && is_in_library => self.go_to_menu(),
            None => self.nudge(button),
        }
    }

    /// Goes from a page to the one before, or to the menu that it is of.
    fn leave_page(&mut self) {
        if self.above() == 0 {
            self.go_to_menu();
        } else {
            self.go_back();
        }
    }

    fn is_upright(&self) -> bool {
        self.screen.1 > self.screen.0
    }

    fn press_series(&mut self, button: Button) {
        let columns = self.columns;
        // The two buttons are one over the other there, and else side by side.
        let is_upright = self.is_upright();
        let (onward, back) = if is_upright {
            (Button::Down, Button::Up)
        } else {
            (Button::Right, Button::Left)
        };
        let Some(page) = &mut self.series else {
            return;
        };
        if button == Button::Back {
            return self.go_back();
        }
        let Some(details) = &page.details else {
            return;
        };
        let count = details.books.len();
        let has_copies = page.has_copies();
        match (button, page.focus) {
            (Button::Confirm, None) if page.button == 1 => self.toggle_copies(),
            (it, None) if it == onward && page.button == 0 && has_copies => page.button = 1,
            (it, None) if it == back && page.button == 1 => page.button = 0,
            (Button::Menu, Some(focus)) if focus < count => {
                self.ask(Dialog::Book {
                    on_server: has_copies,
                });
            }
            (Button::Confirm, focus) => {
                let index = focus.or_else(|| details.next());
                if let Some(book) = index.and_then(|index| details.books.get(index)) {
                    let book = book.clone();
                    self.open(book);
                }
            }
            (Button::Down, None) if count > 0 => page.focus = Some(0),
            (Button::Up, Some(focus)) if focus < columns => page.focus = None,
            (_, Some(focus)) => match walk(focus, count, columns, button) {
                Some(focus) => page.focus = Some(focus),
                None => self.nudge(button),
            },
            _ => self.nudge(button),
        }
    }

    fn book_with_focus(&self) -> Option<shelf::Key> {
        let page = self.series.as_ref()?;
        let book = page.details.as_ref()?.books.get(page.focus?)?;
        Some(book.key.clone())
    }

    /// How far a book is copied to this device, if it is to be.
    pub fn copy(&self, book: &shelf::Key) -> Option<Copy> {
        let copied = self.home.copied.get(&book.shelf)?;
        copied.states.get(book).copied()
    }

    /// The books of the series that is open which are to be copied yet: those that
    /// are left to read, or all of them once there is none.
    fn to_copy(&self) -> Vec<shelf::Key> {
        let details = self.series.as_ref().and_then(|page| page.details.as_ref());
        let books = details.map_or(&[][..], |details| &details.books);
        let is_all_read = books.iter().all(|book| book.progress.finished);
        let wanted = books
            .iter()
            .filter(|book| is_all_read || !book.progress.finished);
        let left = wanted.filter(|book| matches!(self.copy(&book.key), None | Some(Copy::Failed)));
        left.map(|book| book.key.clone()).collect()
    }

    /// The books of the series that is open which have a copy like this.
    fn copied(&self, is_like: impl Fn(Copy) -> bool) -> Vec<shelf::Key> {
        let details = self.series.as_ref().and_then(|page| page.details.as_ref());
        let keys = details.into_iter().flat_map(|details| &details.books);
        let copied = keys.filter(|book| self.copy(&book.key).is_some_and(&is_like));
        copied.map(|book| book.key.clone()).collect()
    }

    /// Of the series that is open.
    pub fn copies(&self) -> Copies {
        if !self.to_copy().is_empty() {
            Copies::Missing
        } else if !self.copied(is_awaited).is_empty() {
            Copies::Pending
        } else {
            Copies::Whole
        }
    }

    /// How many books of the series that is open are whole on this device.
    pub fn whole_copies(&self) -> usize {
        self.copied(|copy| copy == Copy::Whole).len()
    }

    /// Copies the series to this device, gives up what is not there yet, or asks
    /// whether to remove it.
    fn toggle_copies(&mut self) {
        match self.copies() {
            Copies::Missing => self.copy_books(self.to_copy()),
            Copies::Pending => self.uncopy(self.copied(is_awaited)),
            Copies::Whole => self.ask(Dialog::Removal { of_series: true }),
        }
    }

    fn toggle_copy(&mut self, book: shelf::Key) {
        match self.copy(&book) {
            None => self.copy_books(vec![book]),
            Some(Copy::Whole) => self.ask(Dialog::Removal { of_series: false }),
            Some(_) => self.uncopy(vec![book]),
        }
    }

    fn copy_books(&mut self, books: Vec<shelf::Key>) {
        let details = self.series.as_ref().and_then(|page| page.details.clone());
        if let Some(details) = details {
            let shelf = details.series.key.shelf;
            let copied = self.home.copied.entry(shelf).or_default();
            let waiting = books.iter().map(|book| (book.clone(), Copy::Waiting));
            copied.states.extend(waiting);
            copied.lacks_room = false;
            self.orders.push(Order::Copy(details, books));
            self.change_books();
        }
    }

    fn uncopy_series(&mut self) {
        if let Some(page) = &self.series {
            let books = page.details.iter().flat_map(|details| &details.books);
            let series = page.series.key.clone();
            if let Some(copied) = self.home.copied.get_mut(&series.shelf) {
                books.for_each(|book| {
                    copied.states.remove(&book.key);
                });
            }
            self.orders.push(Order::UncopySeries(series));
            self.change_books();
        }
    }

    /// Whether books of the series that is open wait for more room on this device.
    pub fn lacks_room(&self) -> bool {
        let details = self.series.as_ref().and_then(|page| page.details.as_ref());
        let mut books = details.into_iter().flat_map(|details| &details.books);
        let is_awaited = |book: &Book| self.copy(&book.key).is_some_and(is_awaited);
        let shelf = self.series.as_ref().map(|page| page.series.key.shelf);
        let copied = shelf.and_then(|shelf| self.home.copied.get(&shelf));
        copied.is_some_and(|copied| copied.lacks_room) && books.any(is_awaited)
    }

    fn uncopy(&mut self, books: Vec<shelf::Key>) {
        if let Some(page) = &self.series {
            let series = page.series.key.clone();
            if let Some(copied) = self.home.copied.get_mut(&series.shelf) {
                copied.states.retain(|book, _| !books.contains(book));
            }
            self.orders.push(Order::Uncopy(series, books));
            self.change_books();
        }
    }

    /// Marks a book as read, or takes the mark off.
    fn toggle_read(&mut self, index: usize) {
        let details = self.series.as_ref().and_then(|page| page.details.as_ref());
        let Some(book) = details.and_then(|details| details.books.get(index)) else {
            return;
        };
        let (key, seen) = (book.key.clone(), book.mark);
        let progress = if book.progress.finished {
            Progress::default()
        } else {
            Progress {
                page: book.pages.saturating_sub(1),
                finished: true,
                at: Some(Timestamp::now()),
                spot: None,
            }
        };
        self.note(&key, progress);
        let shelf = key.shelf;
        self.orders.push(Order::Choose {
            book: key,
            choice: Choice::Here(progress),
            seen,
        });
        self.orders.push(Order::Settle(shelf));
    }

    fn press_settings(&mut self, button: Button) {
        match button {
            Button::Up if self.setting > 0 => self.setting -= 1,
            Button::Down if self.setting + 1 < self.settings().len() => self.setting += 1,
            Button::Back => self.go_to_menu(),
            Button::Up => self.rise(),
            Button::Down if self.is_upright() => self.go_to_menu(),
            Button::Confirm => match self.settings()[self.setting] {
                Setting::Servers if self.servers.is_empty() => self.ask_server(None),
                Setting::Servers => {
                    self.server = 0;
                    self.pages.push(Page::Servers);
                }
                Setting::Drives => self.ask_for_drives(),
                Setting::Updates => {
                    if let Some(show) = self.show_updates {
                        show();
                    }
                }
                Setting::Pairs => {
                    self.preferences.pairs = !self.preferences.pairs;
                    self.orders.push(Order::Keep(self.preferences));
                }
            },
            _ => self.nudge(button),
        }
    }

    fn press_servers(&mut self, button: Button) {
        match button {
            Button::Up if self.server > 0 => self.server -= 1,
            Button::Down if self.server < self.servers.len() => self.server += 1,
            Button::Back => self.go_back(),
            Button::Confirm => match self.servers.get(self.server) {
                Some((shelf, _)) => self.ask(Dialog::Server(*shelf)),
                None => self.ask_server(None),
            },
            _ => self.nudge(button),
        }
    }

    /// Those that there are on this system.
    pub fn settings(&self) -> Vec<Setting> {
        let has_drives = self.access.is_some_and(|access| access.ask.is_some());
        [
            (Setting::Servers, true),
            (Setting::Pairs, true),
            (Setting::Drives, has_drives),
            (Setting::Updates, self.show_updates.is_some()),
        ]
        .into_iter()
        .filter_map(|(setting, is_there)| is_there.then_some(setting))
        .collect()
    }

    /// The application updates itself, and `show` opens what tells of it.
    pub fn offer_updates(&mut self, show: fn()) {
        self.show_updates = Some(show);
    }

    /// The system only lets the application read the drives as this tells.
    pub fn limit_drives(&mut self, access: Access) {
        self.access = Some(access);
    }

    /// Whether the application may read the drives. `None` where all may.
    pub fn may_read_drives(&self) -> Option<bool> {
        self.access.map(|access| access.is_given)
    }

    fn can_ask_for_drives(&self) -> bool {
        self.access
            .is_some_and(|access| !access.is_given && access.ask.is_some())
    }

    /// Asks about the drive that was plugged in, once the home screen is seen.
    fn ask_about_drive(&mut self) {
        if self.has_closed_drive && self.is_home_seen() {
            self.has_closed_drive = false;
            self.ask(Dialog::Drives);
        }
    }

    /// The book that the reader is asked about, and where it was left here.
    pub fn divided(&self) -> Option<(&Book, Progress)> {
        let book = self.divided.as_ref()?;
        let is_asked = matches!(self.dialog, Some((Dialog::Places, _)));
        Some((book, book.left_here.filter(|_| is_asked)?))
    }

    /// Opens the book at one of its two places.
    fn open_divided(&mut self, is_here: bool) {
        let Some(mut book) = self.divided.take() else {
            return;
        };
        let here = book.left_here.take().filter(|_| is_here);
        let choice = here.map_or(Choice::Elsewhere(book.progress), Choice::Here);
        book.progress = here.unwrap_or(book.progress);
        self.note(&book.key, book.progress);
        self.orders.push(Order::Choose {
            book: book.key.clone(),
            choice,
            seen: book.mark,
        });
        self.open(book);
    }

    /// The application starts again once it is allowed to read them.
    fn ask_for_drives(&self) {
        if let Some(ask) = self.access.and_then(|access| access.ask) {
            ask();
        }
    }

    // What stands over the page.

    fn ask(&mut self, dialog: Dialog) {
        self.dialog = Some((dialog, 0));
    }

    /// The copy of a book that failed can be removed, or tried again.
    fn answers(&self, dialog: Dialog) -> usize {
        let is_failed = || {
            let copy = self.book_with_focus().and_then(|book| self.copy(&book));
            copy == Some(Copy::Failed)
        };
        match dialog {
            Dialog::Quit
            | Dialog::SignOut(_)
            | Dialog::Replace(_)
            | Dialog::Drives
            | Dialog::Removal { .. } => 2,
            Dialog::Book { on_server: true } => 3 + usize::from(is_failed()),
            Dialog::Book { on_server: false } => 2,
            Dialog::Server(_) => 4,
            Dialog::Places => 3,
            Dialog::Unreadable(_) => 1,
        }
    }

    fn press_dialog(&mut self, dialog: Dialog, focus: usize, button: Button) {
        let (before, after) = dialog.ways();
        match button {
            _ if button == before && focus > 0 => self.dialog = Some((dialog, focus - 1)),
            _ if button == after && focus + 1 < self.answers(dialog) => {
                self.dialog = Some((dialog, focus + 1));
            }
            Button::Back => self.dialog = None,
            Button::Confirm => {
                self.dialog = None;
                match dialog {
                    Dialog::Quit if focus == 1 => self.has_left = true,
                    Dialog::Server(server) => match focus {
                        1 => self.ask_name(server),
                        2 => self.ask_server(Some(server)),
                        3 => self.ask(Dialog::SignOut(server)),
                        _ => {}
                    },
                    Dialog::SignOut(server) if focus == 1 => {
                        self.forget_server(server);
                        self.home.arrange(&self.shelves());
                        self.orders.push(Order::SignOut(server));
                    }
                    Dialog::Replace(server) if focus == 1 => self.replace(server),
                    Dialog::Drives if focus == 1 => self.ask_for_drives(),
                    Dialog::Places if focus > 0 => self.open_divided(focus == 1),
                    Dialog::Removal { of_series: true } if focus == 1 => self.uncopy_series(),
                    Dialog::Removal { of_series: false } if focus == 1 => {
                        self.uncopy(self.book_with_focus().into_iter().collect());
                    }
                    Dialog::Book { .. } => {
                        let index = self.series.as_ref().and_then(|page| page.focus);
                        match (index, self.book_with_focus(), focus) {
                            (Some(index), _, 1) => self.toggle_read(index),
                            (_, Some(book), 2) => self.toggle_copy(book),
                            (_, Some(book), 3) => self.copy_books(vec![book]),
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
            _ => self.nudge(button),
        }
    }

    /// What has the focus among the controls of the pages, by its column.
    pub fn control_column(&self) -> Option<usize> {
        let reading = self.reading.as_ref()?;
        let control = reading.control()?;
        if control == Control::Position {
            return None;
        }
        reading.buttons().iter().position(|it| *it == control)
    }
}

/// Where a button leads in a grid of `count` cards.
fn walk(focus: usize, count: usize, columns: usize, button: Button) -> Option<usize> {
    let step = match button {
        Button::Up => Step::Up,
        Button::Down => Step::Down,
        Button::Left => Step::Left,
        Button::Right => Step::Right,
        Button::Previous => Step::Previous,
        Button::Next => Step::Next,
        _ => return None,
    };
    grid::walk(focus, count, columns, step)
}

#[cfg(test)]
mod tests;
