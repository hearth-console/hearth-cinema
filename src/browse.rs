//! Where the viewer is among the titles: the pages of the menu, the rows of
//! each, and the pages of the titles opened from them. Directions only move the
//! focus; the confirm button opens. The menu at the top is reached by going
//! back from anywhere on a page.

use std::time::Duration;

use hearth_controller::Change;
use hearth_controller::buttons::{Button, Buttons, Device};
use hearth_kit_ui::confirm::ConfirmButton;
use jiff::Timestamp;

use crate::grid::Grid;
use crate::guide::Guide;
use crate::home::{About, Row, rows};
use crate::library::{Kind, Library, Object, Started};
use crate::question::Question;
use crate::search::{self, Search};
use crate::settings::{Done, Settings};
use crate::title_page::{Action, Outcome, Part, Target, TitlePage};

/// The entries of the menu, from left to right.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Page {
    /// Behind the name of the viewer. It has no titles.
    Settings,
    Search,
    #[default]
    Home,
    Films,
    Series,
    /// The television, only when there are channels.
    Tv,
    /// The titles that the viewer put in it.
    MyList,
}

impl Page {
    pub const ALL: [Self; 7] = [
        Self::Settings,
        Self::Search,
        Self::Home,
        Self::Films,
        Self::Series,
        Self::Tv,
        Self::MyList,
    ];

    /// The rows of the page.
    fn rows(self, library: &Library, day: Timestamp, seed: u64) -> Vec<Row> {
        let only = match self {
            Self::Settings | Self::Search | Self::Tv | Self::MyList => return Vec::new(),
            Self::Home => None,
            Self::Films => Some(Kind::Film),
            Self::Series => Some(Kind::Series),
        };
        rows(library, only, day, seed)
    }
}

/// What can be touched. The dialogs and the pages of titles are over the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    Menu(Page),
    /// A title of a row.
    Card {
        row: usize,
        column: usize,
    },
    /// The title that the home is about, without its page.
    Feature,
    /// A title of the grid of the page.
    Cell(usize),
    Key(usize),
    Idea(usize),
    /// A part of the line of a channel.
    Programme {
        channel: usize,
        cell: usize,
    },
    Setting(usize),
    /// A value of the setting whose list is open.
    Value(usize),
    OfTitle(Target),
    /// An answer to the question that is asked, by its place.
    Answer(usize),
}

/// What the viewer asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Wish {
    Play(Started),
    /// The same, from the place that they chose between two.
    PlayFrom(Started),
    /// The channel at this place of the guide.
    Watch(usize),
    /// What the channels show, on the page shown from now on.
    Programmes,
    /// The episodes of this series, whose page is shown from now on.
    Episodes(String),
    /// The viewer changed their preferences.
    Prefer,
    /// Another button is to confirm.
    ConfirmWith(ConfirmButton),
    /// The answer to whether the application may read the drives.
    LetRead(bool),
    /// The system is to ask it, or to show what the viewer answered.
    AskForDrives,
    /// The page of the updates is to open.
    ShowUpdates,
    /// Another account is to be linked.
    Relink,
    /// Someone is to watch with the viewer, or nobody any more.
    Invite,
    BeAlone,
    /// This title is in the list from now on, or no more.
    List {
        title: String,
        is_listed: bool,
    },
    /// The viewer does not want to be reminded to go on with this title.
    SetAside(String),
    /// The viewer says that they have watched this, or not.
    Mark {
        object: Object,
        is_watched: bool,
    },
    /// Copy these videos to the console, or remove the copies.
    Download(Vec<Started>),
    /// Remove these copies: the viewer has confirmed it.
    Remove(Vec<String>),
    Leave,
}

/// Of a touch: no button is down, so nothing repeats it.
const FINGER: Device = Device::Keyboard;

/// A question that comes by itself hears nothing for so long: what the viewer
/// presses then was meant for what it covers.
const UNHEARD: Duration = Duration::from_millis(600);

/// A finger that touches the same spot again this soon meant the page before.
const TWICE: Duration = Duration::from_millis(300);

/// The viewer is asked whether some copies are to be removed.
#[derive(Debug)]
pub struct Removal {
    videos: Vec<String>,
    pub question: Question,
}

/// The menu of what has the focus, while it is open.
#[derive(Debug)]
pub struct Options {
    object: Object,
    /// What it says of the object, below the entry that closes it: watched, or
    /// not.
    choices: Vec<bool>,
    /// 0 closes it.
    place: usize,
}

impl Options {
    pub fn object(&self) -> &Object {
        &self.object
    }

    pub fn choices(&self) -> &[bool] {
        &self.choices
    }

    pub fn place(&self) -> usize {
        self.place
    }
}

/// The viewer is asked whether all the episodes of a series, or of one of its
/// seasons, were watched or not.
#[derive(Debug)]
pub struct Marking {
    pub object: Object,
    pub is_watched: bool,
    pub question: Question,
}

/// The viewer went on with a video elsewhere, and here while the server was
/// away: they are asked from where to go on, or not to.
#[derive(Debug)]
pub struct Places {
    /// From where the server says.
    started: Started,
    /// Where the viewer left it on this device, in seconds.
    here: f64,
    /// The answer that has the focus.
    answer: usize,
}

/// The viewer is asked whether the application may read the drives.
#[derive(Debug)]
struct DrivesQuestion {
    question: Question,
    heard_from: Duration,
}

impl Places {
    /// Not to play, from the place here, or from the one of the server.
    const ANSWERS: usize = 3;

    /// Here, then elsewhere.
    pub fn both(&self) -> [f64; 2] {
        [self.here, self.started.position]
    }

    pub fn answer(&self) -> usize {
        self.answer
    }

    /// The place among the answers, once the viewer gives it.
    fn press(&mut self, button: Button) -> Option<usize> {
        match button {
            Button::Confirm => return Some(self.answer),
            Button::Back => return Some(0),
            Button::Up => self.answer = self.answer.saturating_sub(1),
            Button::Down => self.answer = (self.answer + 1).min(Self::ANSWERS - 1),
            _ => {}
        }
        None
    }
}

impl Removal {
    pub fn count(&self) -> usize {
        self.videos.len()
    }
}

#[derive(Debug, Default)]
struct Rows {
    rows: Vec<Row>,
    row: usize,
    /// The title that has the focus in each row.
    columns: Vec<usize>,
}

impl Rows {
    fn point(&mut self, row: usize, column: usize) -> bool {
        let is_there = self.rows.get(row).is_some_and(|it| column < it.items.len());
        if is_there {
            self.row = row;
            self.columns[row] = column;
        }
        is_there
    }
}

#[derive(Debug)]
pub struct Browse {
    library: Library,
    page: Page,
    /// The entry of the menu that the viewer went to.
    menu: Option<usize>,
    pages: [Rows; Page::ALL.len()],
    /// The pages of titles, each opened from the one before.
    opened: Vec<TitlePage>,
    removal: Option<Removal>,
    places: Option<Places>,
    options: Option<Options>,
    marking: Option<Marking>,
    /// Over everything else.
    drives: Option<DrivesQuestion>,
    pub settings: Settings,
    search: Search,
    list: Grid,
    pub guide: Guide,
    buttons: Buttons,
    /// When a finger is heard again after it opened or closed something.
    touched_from: Duration,
    /// The window is higher than wide, and laid out for it.
    upright: bool,
}

impl Default for Browse {
    fn default() -> Self {
        Self {
            library: Library::default(),
            page: Page::default(),
            menu: None,
            pages: Default::default(),
            opened: Vec::new(),
            removal: None,
            places: None,
            options: None,
            marking: None,
            drives: None,
            settings: Settings::default(),
            search: Search::default(),
            list: Grid::default(),
            guide: Guide::default(),
            buttons: Buttons::default(),
            touched_from: Duration::ZERO,
            upright: false,
        }
    }
}

impl Browse {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            ..Self::default()
        }
    }

    /// Forgets the viewer, for another one in the same window.
    pub fn start_over(&mut self) {
        let upright = self.upright;
        let columns = [Page::Search, Page::MyList].map(|page| (page, self.columns_of(page)));
        *self = Self::new(self.settings.of_another());
        self.turn(upright);
        for (page, columns) in columns {
            self.set_columns(page, columns);
        }
    }

    fn columns_of(&self, page: Page) -> usize {
        self.grid_of(page).map_or(1, Grid::columns)
    }

    /// How many titles the window has room for side by side, on a page that has no
    /// rows.
    pub fn set_columns(&mut self, page: Page, columns: usize) {
        match page {
            Page::Search => self.search.set_columns(columns),
            Page::MyList => self.list.set_columns(columns),
            _ => {}
        }
    }

    pub fn is_upright(&self) -> bool {
        self.upright
    }

    /// The window has turned.
    pub fn turn(&mut self, upright: bool) {
        self.upright = upright;
        self.search.upright = upright;
        for page in &mut self.opened {
            page.turn(upright);
        }
    }

    /// Shows a library, new or read again. The focus stays on its title, or
    /// near it when it is gone. `day` and `seed` are those of [`rows`].
    pub fn show(&mut self, library: Library, day: Timestamp, seed: u64) {
        for (page, shown) in Page::ALL.into_iter().zip(&mut self.pages) {
            let rows = page.rows(&library, day, seed);
            let kept = |row: &Row| {
                let before = shown.rows.iter().position(|old| old.about == row.about)?;
                Some((before, shown.columns[before]))
            };
            let columns = rows
                .iter()
                .map(|row| {
                    let (before, column) = kept(row)?;
                    let title = library.twin_of(id(&self.library, &shown.rows[before], column)?);
                    let same = (0..row.items.len())
                        .find(|&column| id(&library, row, column) == Some(title));
                    Some(same.unwrap_or(column.min(row.items.len() - 1)))
                })
                .map(Option::unwrap_or_default)
                .collect();
            let row = shown
                .rows
                .get(shown.row)
                .and_then(|focused| rows.iter().position(|row| row.about == focused.about))
                .unwrap_or(shown.row.min(rows.len().saturating_sub(1)));
            *shown = Rows { rows, row, columns };
        }
        self.opened
            .retain_mut(|page| page.renew(&self.library, &library));
        let is_gone = |object: &Object| library.title(object.title()).is_none();
        self.options.take_if(|it| is_gone(&it.object));
        self.marking.take_if(|it| is_gone(&it.object));
        self.search.renew(&self.library, &library);
        self.list.renew(listed(&library), &self.library, &library);
        self.guide
            .renew(library.channels.clone().unwrap_or_default());
        if !self.is_shown(self.page) {
            self.page = Page::default();
            self.menu = None;
        }
        if self.menu().is_some_and(|page| !self.is_shown(page)) {
            self.menu = None;
        }
        self.library = library;
    }

    /// The episodes of a series are shown, or cannot be read.
    pub fn settle(&mut self, series: &str) {
        for page in &mut self.opened {
            if page.title() == series {
                page.settle(&self.library);
            }
        }
    }

    /// The page of a title, over the others.
    pub fn title_page(&self) -> Option<&TitlePage> {
        self.opened.last()
    }

    pub fn ask_removal(&mut self, videos: Vec<String>) {
        self.removal = Some(Removal {
            videos,
            question: Question { is_agreed: false },
        });
    }

    /// Asks where to go on: at `here`, or where `started` does. The furthest
    /// place has the focus.
    pub fn ask_place(&mut self, started: Started, here: f64) {
        let answer = if here > started.position { 1 } else { 2 };
        self.places = Some(Places {
            started,
            here,
            answer,
        });
    }

    pub fn places(&self) -> Option<&Places> {
        self.places.as_ref()
    }

    pub fn options(&self) -> Option<&Options> {
        self.options.as_ref()
    }

    pub fn marking(&self) -> Option<&Marking> {
        self.marking.as_ref()
    }

    /// Whether what has the focus has options.
    pub fn has_options(&self) -> bool {
        if self.is_asked() {
            return false;
        }
        match self.opened.last() {
            Some(page) if page.part() == Part::Actions => {
                page.actions(&self.library).contains(&Action::More)
            }
            _ => self.focused_object().is_some(),
        }
    }

    fn focused_object(&self) -> Option<Object> {
        if let Some(page) = self.opened.last() {
            return page.focused(&self.library);
        }
        if self.entry().is_some() || self.settings.values().is_some() {
            return None;
        }
        let title = match self.page {
            Page::Settings | Page::Tv => None,
            Page::Search if !self.search.is_in_found() => None,
            Page::Search => self.search.found().title(&self.library),
            Page::MyList => self.list.title(&self.library),
            _ => {
                let row = self.rows().get(self.row())?;
                if row.about == About::Started {
                    let item = *row.items.get(self.column(self.row()))?;
                    let started = self.library.started.get(item)?;
                    let title = started.title.clone();
                    return Some(match started.episode {
                        Some(_) => Object::Episode {
                            title,
                            video: started.video.clone(),
                        },
                        None => Object::Title(title),
                    });
                }
                self.focused()
            }
        };
        title.map(|title| Object::Title(title.to_owned()))
    }

    fn open_options(&mut self) {
        if let Some(page) = self.opened.last_mut() {
            if page.close_further() {
                return;
            }
            if page.part() == Part::Actions {
                page.open_further(&self.library);
                return;
            }
        }
        let Some(object) = self.focused_object() else {
            return;
        };
        let (can_watch, can_unwatch) = self.library.can_mark(&object);
        let choices = [(true, can_watch), (false, can_unwatch)]
            .into_iter()
            .filter_map(|(is_watched, offered)| offered.then_some(is_watched))
            .collect();
        self.options = Some(Options {
            object,
            choices,
            place: 0,
        });
    }

    /// The viewer says so, once they agree when it is about many episodes.
    fn mark(&mut self, object: Object, is_watched: bool) -> Option<Wish> {
        let is_series = |id: &str| {
            let title = self.library.title(id);
            title.is_some_and(|title| title.kind == Kind::Series)
        };
        let is_many = match &object {
            Object::Title(title) => is_series(title),
            Object::Season { .. } => true,
            Object::Episode { .. } => false,
        };
        if !is_many {
            return Some(Wish::Mark { object, is_watched });
        }
        self.marking = Some(Marking {
            object,
            is_watched,
            question: Question { is_agreed: false },
        });
        None
    }

    pub fn ask_about_drives(&mut self, now: Duration) {
        self.drives.get_or_insert(DrivesQuestion {
            question: Question { is_agreed: true },
            heard_from: now + UNHEARD,
        });
    }

    pub fn drop_drives_question(&mut self) {
        self.drives = None;
    }

    pub fn drives_question(&self) -> Option<Question> {
        self.drives.as_ref().map(|drives| drives.question)
    }

    pub fn removal(&self) -> Option<&Removal> {
        self.removal.as_ref()
    }

    /// How many pages of titles are opened, one from the other.
    pub fn depth(&self) -> usize {
        self.opened.len()
    }

    pub fn library(&self) -> &Library {
        &self.library
    }

    pub fn page(&self) -> Page {
        self.page
    }

    pub fn menu(&self) -> Option<Page> {
        self.entry().map(|entry| Page::ALL[entry])
    }

    /// The entry of the menu that has the focus: a page without a title leaves
    /// it there.
    fn entry(&self) -> Option<usize> {
        self.menu.or(self.is_empty().then_some(self.page as usize))
    }

    /// Whether the menu has this page.
    pub fn is_shown(&self, page: Page) -> bool {
        page != Page::Tv || !self.guide.is_empty()
    }

    /// Whether the page has nothing that could have the focus.
    pub fn is_empty(&self) -> bool {
        match self.page {
            Page::Settings => false,
            Page::Search => self.library.titles.is_empty(),
            Page::Tv => self.guide.is_empty(),
            Page::MyList => self.list.is_empty(),
            _ => self.rows().is_empty(),
        }
    }

    pub fn search(&self) -> &Search {
        &self.search
    }

    /// The titles of a page that has no rows.
    pub fn grid(&self) -> Option<&Grid> {
        self.grid_of(self.page)
    }

    fn grid_of(&self, page: Page) -> Option<&Grid> {
        match page {
            Page::Search => Some(self.search.found()),
            Page::MyList => Some(&self.list),
            _ => None,
        }
    }

    pub fn rows(&self) -> &[Row] {
        &self.shown().rows
    }

    /// The row of the page that has the focus, or gets it back from the menu.
    pub fn row(&self) -> usize {
        self.shown().row
    }

    /// The title of a row that has the focus, or gets it back.
    pub fn column(&self, row: usize) -> usize {
        self.shown().columns.get(row).copied().unwrap_or_default()
    }

    fn shown(&self) -> &Rows {
        &self.pages[self.page as usize]
    }

    fn shown_mut(&mut self) -> &mut Rows {
        &mut self.pages[self.page as usize]
    }

    pub fn press(&mut self, device: Device, button: Button, now: Duration) -> Option<Wish> {
        if self.buttons.press(device, button, now) {
            self.act(device, button, now)
        } else {
            None
        }
    }

    pub fn release(&mut self, device: Device, button: Button, now: Duration) -> Option<Wish> {
        let acting = self.buttons.release(device, button, now)?;
        self.act(device, acting, now)
    }

    /// A finger touched this: it gets the focus, and is confirmed.
    pub fn touch(&mut self, spot: Spot, now: Duration) -> Option<Wish> {
        self.touch_once(now, |browse| {
            if spot == Spot::Feature {
                browse.start_feature()
            } else if browse.point(spot) {
                browse.act(FINGER, Button::Confirm, now)
            } else {
                None
            }
        })
    }

    /// A finger stayed on this: it gets the focus, and its options open.
    pub fn hold(&mut self, spot: Spot, now: Duration) -> Option<Wish> {
        self.touch_once(now, |browse| {
            if browse.point(spot) {
                browse.act(FINGER, Button::Menu, now)
            } else {
                None
            }
        })
    }

    /// A finger touched the button that goes back.
    pub fn touch_back(&mut self, now: Duration) -> Option<Wish> {
        self.touch_once(now, |browse| browse.go_back(now))
    }

    /// A finger that taps twice does not touch what the first tap brought under it.
    fn touch_once(
        &mut self,
        now: Duration,
        touch: impl FnOnce(&mut Self) -> Option<Wish>,
    ) -> Option<Wish> {
        if now < self.touched_from {
            return None;
        }
        let covers = self.covers();
        let wish = touch(self);
        if self.covers() != covers {
            self.touched_from = now + TWICE;
        }
        wish
    }

    /// How many pages and questions are over the one of the menu.
    fn covers(&self) -> usize {
        let is_listing = self.opened.last().is_some_and(TitlePage::is_listing);
        let is_choosing = self.settings.values().is_some();
        self.opened.len()
            + usize::from(self.options.is_some())
            + usize::from(is_listing)
            + usize::from(is_choosing)
            + usize::from(self.is_asked())
    }

    /// The title that a page is about for a finger: its first one, whatever was
    /// touched since.
    pub fn feature(&self) -> Option<&str> {
        id(&self.library, self.rows().first()?, 0)
    }

    /// The title that has the focus in the rows.
    fn focused(&self) -> Option<&str> {
        let row = self.rows().get(self.row())?;
        id(&self.library, row, self.column(self.row()))
    }

    fn start_feature(&mut self) -> Option<Wish> {
        let is_covered =
            self.is_asked() || !self.opened.is_empty() || self.settings.values().is_some();
        if is_covered {
            return None;
        }
        let title = self.feature()?.to_owned();
        self.menu = None;
        match self.library.next(&title) {
            Some(next) => Some(Wish::Play(next)),
            None => self.open(title),
        }
    }

    /// Goes back without a stop at the menu, which a finger reaches anywhere.
    pub fn go_back(&mut self, now: Duration) -> Option<Wish> {
        let is_over =
            self.is_asked() || !self.opened.is_empty() || self.settings.values().is_some();
        if is_over {
            return self.act(FINGER, Button::Back, now);
        }
        if self.page == Page::Home {
            return Some(Wish::Leave);
        }
        self.page = Page::Home;
        self.menu = None;
        None
    }

    fn is_asked(&self) -> bool {
        self.drives.is_some()
            || self.removal.is_some()
            || self.places.is_some()
            || self.options.is_some()
            || self.marking.is_some()
    }

    /// Gives the focus to a spot, if it is there and nothing covers it.
    fn point(&mut self, spot: Spot) -> bool {
        if let Spot::Answer(answer) = spot {
            if let Some(places) = self.places.as_mut().filter(|_| self.drives.is_none()) {
                let is_there = answer < Places::ANSWERS;
                if is_there {
                    places.answer = answer;
                }
                return is_there;
            }
            if let Some(options) = self.options.as_mut().filter(|_| self.drives.is_none()) {
                let is_there = answer <= options.choices.len();
                if is_there {
                    options.place = answer;
                }
                return is_there;
            }
            let drives = self.drives.as_mut().map(|it| &mut it.question);
            let question = drives
                .or(self.removal.as_mut().map(|it| &mut it.question))
                .or(self.marking.as_mut().map(|it| &mut it.question));
            let is_asked = question.is_some();
            if let Some(question) = question {
                question.is_agreed = answer > 0;
            }
            return is_asked;
        }
        if self.is_asked() {
            return false;
        }
        if self.settings.values().is_some() {
            return matches!(spot, Spot::Value(value) if self.settings.point(value));
        }
        if let Some(page) = self.opened.last_mut() {
            return matches!(spot, Spot::OfTitle(target) if page.point(target, &self.library));
        }
        if let Spot::Menu(page) = spot {
            let is_there = self.is_shown(page);
            if is_there {
                self.menu = Some(page as usize);
            }
            return is_there;
        }
        let is_there = match (self.page, spot) {
            (Page::Settings, Spot::Setting(place)) => self.settings.point(place),
            (Page::Search, Spot::Key(key)) => self.search.point(search::Part::Keys, key),
            (Page::Search, Spot::Idea(idea)) => self.search.point(search::Part::Ideas, idea),
            (Page::Search, Spot::Cell(place)) => self.search.point(search::Part::Found, place),
            (Page::MyList, Spot::Cell(place)) => self.list.point(place),
            (Page::Tv, Spot::Programme { channel, cell }) => {
                self.menu = None;
                self.guide.point(channel, cell)
            }
            (_, Spot::Card { row, column }) => self.shown_mut().point(row, column),
            _ => false,
        };
        if is_there {
            self.menu = None;
        }
        is_there
    }

    /// The keyboard of the system gives the whole text of the search.
    pub fn search_for(&mut self, text: &str) {
        if self.page == Page::Search && self.opened.is_empty() && !self.is_asked() {
            self.menu = None;
            self.search.retype(text, &self.library);
        }
    }

    /// A button is pressed or let go while something else has the focus.
    pub fn overhear(&mut self, device: Device, change: Change, now: Duration) {
        match change {
            Change::Pressed(button) => {
                self.buttons.press(device, button, now);
            }
            Change::Released(button) => {
                self.buttons.release(device, button, now);
            }
        }
    }

    /// Whether a direction is held: [`Self::tick`] is due.
    pub fn ticking(&self) -> bool {
        self.buttons.repeats()
    }

    /// Repeats a direction that is held, which never leaves the page, or the
    /// key that erases. Tells whether it did.
    pub fn tick(&mut self, now: Duration) -> bool {
        let mut repeated = false;
        while let Some(repeat) = self.buttons.due(now) {
            if self.is_asked() {
                continue;
            }
            match self.opened.last_mut() {
                Some(page) => page.move_focus(repeat.button, true, &self.library),
                None if repeat.button == Button::Confirm => {
                    self.search.confirm(&self.library);
                }
                None => self.move_focus(repeat.button),
            }
            repeated = true;
        }
        repeated
    }

    fn act(&mut self, device: Device, button: Button, now: Duration) -> Option<Wish> {
        if let Some(drives) = &mut self.drives {
            if now < drives.heard_from {
                return None;
            }
            let is_agreed = drives.question.press(button)?;
            self.drives = None;
            return Some(Wish::LetRead(is_agreed));
        }
        if let Some(removal) = &mut self.removal {
            let is_agreed = removal.question.press(button)?;
            let Removal { videos, .. } = self.removal.take()?;
            return is_agreed.then_some(Wish::Remove(videos));
        }
        if let Some(marking) = &mut self.marking {
            let is_agreed = marking.question.press(button)?;
            let Marking {
                object, is_watched, ..
            } = self.marking.take()?;
            return is_agreed.then_some(Wish::Mark { object, is_watched });
        }
        if let Some(options) = &mut self.options {
            match button {
                Button::Up => options.place = options.place.saturating_sub(1),
                Button::Down => {
                    options.place = (options.place + 1).min(options.choices.len());
                }
                Button::Back | Button::Menu => self.options = None,
                Button::Confirm => {
                    let Options {
                        object,
                        choices,
                        place,
                    } = self.options.take()?;
                    let is_watched = *choices.get(place.checked_sub(1)?)?;
                    return self.mark(object, is_watched);
                }
                _ => {}
            }
            return None;
        }
        if let Some(places) = &mut self.places {
            let answer = places.press(button)?;
            let Places { started, here, .. } = self.places.take()?;
            return match answer {
                0 => None,
                1 => Some(Wish::PlayFrom(Started {
                    position: here,
                    ..started
                })),
                _ => Some(Wish::PlayFrom(started)),
            };
        }
        if button == Button::Menu {
            self.open_options();
            return None;
        }
        if let Some(page) = self.opened.last_mut() {
            match button {
                Button::Confirm => {
                    return match page.confirm(&self.library)? {
                        Outcome::Play(started) => Some(Wish::Play(started)),
                        Outcome::PlayFrom(started) => Some(Wish::PlayFrom(started)),
                        Outcome::Open(title) => self.open(title),
                        Outcome::List { title, is_listed } => {
                            self.library.list(&title, is_listed);
                            Some(Wish::List { title, is_listed })
                        }
                        Outcome::SetAside(title) => Some(Wish::SetAside(title)),
                        Outcome::Mark { object, is_watched } => self.mark(object, is_watched),
                        Outcome::Download(videos) => Some(Wish::Download(videos)),
                    };
                }
                Button::Back => {
                    if !page.back() {
                        self.opened.pop();
                        // Not before, or a title taken off and put back would
                        // lose its place.
                        let listed = listed(&self.library);
                        self.list.renew(listed, &self.library, &self.library);
                        return self.wanted();
                    }
                }
                direction => {
                    page.move_focus(direction, false, &self.library);
                    self.buttons.repeat(device);
                }
            }
            return None;
        }
        match (button, self.entry()) {
            (Button::Confirm, Some(entry)) => {
                self.page = Page::ALL[entry];
                self.menu = None;
                (self.page == Page::Tv).then(|| {
                    self.guide.go_to_now();
                    Wish::Programmes
                })
            }
            (Button::Confirm, None) => {
                if self.page == Page::Search && self.search.repeats() {
                    self.buttons.repeat(device);
                }
                self.confirm()
            }
            (Button::Back, Some(_)) if self.page == Page::Home => Some(Wish::Leave),
            (Button::Back, Some(_)) => {
                self.page = Page::Home;
                self.menu = Some(Page::Home as usize);
                None
            }
            (Button::Back, None) => {
                let is_left =
                    self.settings.back() || self.page == Page::Search && self.search.leave_found();
                if !is_left {
                    self.menu = Some(self.page as usize);
                }
                None
            }
            (Button::Up, None) if self.is_at_top() => {
                self.menu = Some(self.page as usize);
                None
            }
            (Button::Down, Some(_)) => {
                self.menu = None;
                None
            }
            (direction, _) => {
                self.move_focus(direction);
                self.buttons.repeat(device);
                None
            }
        }
    }

    /// Whether the menu is right above the focus.
    fn is_at_top(&self) -> bool {
        match self.page {
            Page::Settings => self.settings.values().is_none() && self.settings.row() == 0,
            Page::Search => self.search.is_at_top(),
            Page::Tv => self.guide.is_at_top(),
            Page::MyList => self.list.is_at_top(),
            _ => self.row() == 0,
        }
    }

    fn open(&mut self, title: String) -> Option<Wish> {
        let mut page = TitlePage::new(&self.library, title);
        page.turn(self.upright);
        self.opened.push(page);
        self.wanted()
    }

    /// What the page of a title that is now shown needs.
    fn wanted(&self) -> Option<Wish> {
        self.series().map(Wish::Episodes)
    }

    /// The series whose page is shown.
    pub fn series(&self) -> Option<String> {
        let page = self.title_page()?;
        page.is_series(&self.library)
            .then(|| page.title().to_owned())
    }

    fn confirm(&mut self) -> Option<Wish> {
        if self.page == Page::Settings {
            return match self.settings.confirm(&self.library)? {
                Done::Preferred => Some(Wish::Prefer),
                Done::Confirms(button) => Some(Wish::ConfirmWith(button)),
                Done::Invites => Some(Wish::Invite),
                Done::Alone => Some(Wish::BeAlone),
                Done::AsksForDrives => Some(Wish::AskForDrives),
                Done::SeesUpdates => Some(Wish::ShowUpdates),
                Done::LeftAccount => Some(Wish::Relink),
            };
        }
        if self.page == Page::Search {
            let title = self.search.confirm(&self.library)?;
            return self.open(title);
        }
        if self.page == Page::Tv {
            return Some(Wish::Watch(self.guide.place()));
        }
        if self.page == Page::MyList {
            let title = self.list.title(&self.library)?.to_owned();
            return self.open(title);
        }
        let title = self.focused()?.to_owned();
        self.open(title)
    }

    fn move_focus(&mut self, button: Button) {
        if let Some(entry) = self.entry() {
            let mut shown = (0..Page::ALL.len()).filter(|&entry| self.is_shown(Page::ALL[entry]));
            let next = match button {
                Button::Left => shown.rfind(|&other| other < entry),
                Button::Right => shown.find(|&other| other > entry),
                _ => None,
            };
            self.menu = Some(next.unwrap_or(entry));
            return;
        }
        match self.page {
            Page::Settings => return self.settings.move_focus(button),
            Page::Search => return self.search.move_focus(button),
            Page::Tv => return self.guide.move_focus(button),
            Page::MyList => return self.list.move_focus(button),
            _ => {}
        }
        let shown = self.shown_mut();
        step(
            &mut shown.row,
            shown.rows.len(),
            button,
            Button::Up,
            Button::Down,
        );
        if let (Some(row), Some(column)) =
            (shown.rows.get(shown.row), shown.columns.get_mut(shown.row))
        {
            step(column, row.items.len(), button, Button::Left, Button::Right);
        }
    }
}

fn step(place: &mut usize, count: usize, button: Button, back: Button, forth: Button) {
    if button == back {
        *place = place.saturating_sub(1);
    } else if button == forth && *place + 1 < count {
        *place += 1;
    }
}

fn listed(library: &Library) -> Vec<usize> {
    let titles = library.titles.iter().enumerate();
    titles
        .filter(|(_, title)| title.is_listed)
        .map(|(item, _)| item)
        .collect()
}

/// The title at a place of a row, which outlives the library read again.
fn id<'a>(library: &'a Library, row: &Row, column: usize) -> Option<&'a str> {
    let item = *row.items.get(column)?;
    Some(match row.about {
        About::Started => &library.started.get(item)?.title,
        _ => &library.titles.get(item)?.id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BUTTONS;
    use crate::language::Names;
    use crate::library::{Episode, EpisodeVideo, Pictures, Title, Watched};
    use crate::title_page::{Aim, Part};
    use crate::tv::Channel;
    use hearth_kit_ui::letter_pad::LetterPad;

    const PAD: Device = Device::Controller(0);

    fn library(titles: usize) -> Library {
        Library {
            titles: (0..titles)
                .map(|index| Title {
                    id: index.to_string(),
                    kind: if index % 3 == 0 {
                        Kind::Series
                    } else {
                        Kind::Film
                    },
                    name: String::new(),
                    year: None,
                    synopsis: String::new(),
                    genres: vec![["Action", "Comedy"][index % 2].to_owned()],
                    length: None,
                    added: Some(Timestamp::UNIX_EPOCH),
                    watched: Watched::Never,
                    pictures: Pictures::default(),
                    original_language: None,
                    is_listed: false,
                    on_drive: false,
                    is_downloaded: false,
                })
                .collect(),
            // The library has every title under way.
            started: (1..titles.min(2))
                .map(|index| Started {
                    title: index.to_string(),
                    video: index.to_string(),
                    episode: None,
                    position: 60.0,
                    length: None,
                    date: None,
                    on_drive: false,
                })
                .collect(),
            ..Library::default()
        }
    }

    fn episode(season: u32, number: u32) -> EpisodeVideo {
        EpisodeVideo {
            video: format!("{season}-{number}"),
            episode: Episode {
                name: String::new(),
                season: Some(season),
                number: Some(number),
                still: None,
            },
            synopsis: String::new(),
            length: None,
            position: 0.0,
            watched: false,
            date: None,
            on_drive: false,
        }
    }

    struct Viewer {
        browse: Browse,
        now: Duration,
    }

    impl Viewer {
        fn of(titles: usize) -> Self {
            let mut browse = Browse::default();
            browse.show(library(titles), Timestamp::UNIX_EPOCH, 1);
            Self {
                browse,
                now: Duration::ZERO,
            }
        }

        fn press(&mut self, button: Button) -> Option<Wish> {
            self.now += Duration::from_millis(200);
            let wish = self.browse.press(PAD, button, self.now);
            self.browse
                .release(PAD, button, self.now + Duration::from_millis(80));
            wish
        }

        fn touch(&mut self, spot: Spot) -> Option<Wish> {
            self.now += Duration::from_millis(400);
            self.browse.touch(spot, self.now)
        }

        fn touch_back(&mut self) -> Option<Wish> {
            self.now += Duration::from_millis(400);
            self.browse.touch_back(self.now)
        }

        fn learn(&mut self, series: &str, episodes: Vec<EpisodeVideo>) {
            let mut library = self.browse.library().clone();
            library.episodes.insert(series.to_owned(), episodes);
            self.browse.show(library, Timestamp::UNIX_EPOCH, 1);
            self.browse.settle(series);
        }

        /// The title whose page is opened, by its place in the library.
        fn opened(&self) -> Option<usize> {
            let page = self.browse.title_page()?;
            let mut titles = self.browse.library().titles.iter();
            titles.position(|title| title.id == page.title())
        }
    }

    #[test]
    fn the_window_stays_upright_for_another_viewer() {
        let mut viewer = Viewer::of(30);
        viewer.browse.turn(true);
        viewer.browse.start_over();
        assert!(viewer.browse.is_upright());
        assert!(viewer.browse.search.upright);
    }

    #[test]
    fn a_title_is_opened_and_a_film_under_way_goes_on() {
        let mut viewer = Viewer::of(30);
        let started = viewer.browse.library().started[0].clone();
        assert_eq!(viewer.press(Button::Confirm), None);
        assert_eq!(viewer.press(Button::Confirm), Some(Wish::Play(started)));
        viewer.press(Button::Back);
        viewer.press(Button::Down);
        viewer.press(Button::Right);
        viewer.press(Button::Confirm);
        assert_eq!(viewer.opened(), Some(viewer.browse.rows()[1].items[1]));
        viewer.press(Button::Back);
        assert_eq!(viewer.opened(), None);
        assert_eq!((viewer.browse.row(), viewer.browse.column(1)), (1, 1));
    }

    #[test]
    fn a_title_found_opens_and_going_back_finds_the_search_as_it_was() {
        let mut viewer = Viewer::of(30);
        viewer.browse.set_columns(Page::Search, 4);
        viewer.press(Button::Back);
        viewer.press(Button::Left);
        viewer.press(Button::Confirm);
        assert_eq!(viewer.browse.page(), Page::Search);
        viewer.press(Button::Confirm);
        assert_eq!(viewer.browse.search().text(), "a");
        // The key that erases, for as long as it is held.
        viewer.press(Button::Up);
        viewer.press(Button::Right);
        viewer.browse.press(PAD, Button::Confirm, viewer.now);
        assert!(viewer.browse.ticking());
        viewer.browse.release(PAD, Button::Confirm, viewer.now);
        assert_eq!(viewer.browse.search().text(), "");

        viewer.press(Button::Right);
        viewer.press(Button::Down);
        viewer.press(Button::Confirm);
        assert_eq!(viewer.browse.depth(), 1);
        viewer.press(Button::Back);
        assert_eq!(viewer.browse.depth(), 0);
        assert_eq!(viewer.browse.search().found().place(), 4);
    }

    #[test]
    fn a_finger_opens_what_it_touches() {
        let mut viewer = Viewer::of(30);
        let card = Spot::Card { row: 1, column: 2 };
        viewer.touch(card);
        assert_eq!(viewer.browse.depth(), 1);
        assert_eq!((viewer.browse.row(), viewer.browse.column(1)), (1, 2));

        // What is under the page of the title cannot be touched.
        viewer.touch(Spot::Menu(Page::Films));
        viewer.touch(card);
        assert_eq!(viewer.browse.page(), Page::Home);
        assert_eq!(viewer.browse.depth(), 1);

        viewer.touch(Spot::OfTitle(Target::Alike(0)));
        assert_eq!(viewer.browse.depth(), 2);
        viewer.touch(Spot::OfTitle(Target::Alike(1000)));
        assert_eq!(viewer.browse.depth(), 2);
    }

    #[test]
    fn a_finger_that_touches_twice_opens_one_page() {
        let mut viewer = Viewer::of(30);
        viewer.touch(Spot::Card { row: 1, column: 2 });
        let alike = Spot::OfTitle(Target::Alike(0));
        let soon = viewer.now + Duration::from_millis(150);
        assert_eq!(viewer.browse.touch(alike, soon), None);
        assert_eq!(viewer.browse.depth(), 1);
        viewer.touch(alike);
        assert_eq!(viewer.browse.depth(), 2);
    }

    #[test]
    fn a_finger_that_touches_back_twice_closes_one_page() {
        let mut viewer = Viewer::of(30);
        viewer.touch(Spot::Card { row: 1, column: 2 });
        viewer.touch(Spot::OfTitle(Target::Alike(0)));
        assert_eq!(viewer.browse.depth(), 2);
        viewer.touch_back();
        let again = viewer.now + Duration::from_millis(150);
        viewer.browse.touch_back(again);
        assert_eq!(viewer.browse.depth(), 1);
    }

    #[test]
    fn the_home_stays_about_the_same_title_under_a_finger() {
        let mut viewer = Viewer::of(30);
        let title = viewer.browse.feature().map(str::to_owned);
        viewer.touch(Spot::Card { row: 1, column: 2 });
        assert_eq!(viewer.browse.depth(), 1);
        assert_eq!(viewer.browse.feature().map(str::to_owned), title);
        viewer.touch_back();
        assert_eq!(viewer.browse.feature().map(str::to_owned), title);
    }

    #[test]
    fn the_lines_stay_as_the_window_cut_them_for_another_viewer() {
        let mut viewer = Viewer::of(30);
        viewer.browse.set_columns(Page::MyList, 3);
        viewer.browse.start_over();
        assert_eq!(viewer.browse.list.columns(), 3);
    }

    #[test]
    fn a_finger_plays_what_the_home_is_about() {
        let mut viewer = Viewer::of(30);
        let title = viewer.browse.feature().map(str::to_owned);
        let next = title
            .as_deref()
            .and_then(|it| viewer.browse.library().next(it));
        // Its page is opened when it is not known what to play of it.
        let wish = viewer.touch(Spot::Feature);
        assert_eq!(wish, next.clone().map(Wish::Play));
        assert_eq!(viewer.browse.depth(), usize::from(next.is_none()));

        viewer.browse.ask_removal(vec!["1".to_owned()]);
        assert_eq!(viewer.touch(Spot::Feature), None);
    }

    #[test]
    fn a_finger_goes_back_without_a_stop_at_the_menu() {
        let mut viewer = Viewer::of(30);
        viewer.touch(Spot::Menu(Page::Films));
        viewer.touch(Spot::Card { row: 0, column: 0 });
        assert_eq!(viewer.touch_back(), None);
        assert_eq!(viewer.browse.depth(), 0);
        assert_eq!(viewer.browse.page(), Page::Films);
        assert_eq!(viewer.touch_back(), None);
        assert_eq!(viewer.browse.page(), Page::Home);
        assert_eq!(viewer.touch_back(), Some(Wish::Leave));
    }

    #[test]
    fn a_finger_only_answers_the_question_that_covers_the_rest() {
        let mut viewer = Viewer::of(30);
        assert_eq!(viewer.touch(Spot::Answer(1)), None);
        let copies = vec!["1".to_owned()];
        viewer.browse.ask_removal(copies.clone());
        viewer.touch(Spot::Card { row: 0, column: 0 });
        assert_eq!(viewer.browse.depth(), 0);
        assert_eq!(viewer.touch(Spot::Answer(1)), Some(Wish::Remove(copies)));
    }

    #[test]
    fn a_finger_chooses_an_episode_of_any_season() {
        let mut viewer = Viewer::of(30);
        viewer.browse.open("0".to_owned());
        let episodes = vec![episode(1, 1), episode(1, 2), episode(2, 1)];
        viewer.learn("0", episodes);
        viewer.touch(Spot::OfTitle(Target::Season(1)));
        let page = viewer.browse.title_page();
        assert_eq!(page.map(TitlePage::part), Some(Part::Episodes));
        let second = Target::Episode {
            season: 0,
            place: 1,
            aim: Aim::Episode,
        };
        let Some(Wish::Play(started)) = viewer.touch(Spot::OfTitle(second)) else {
            panic!("nothing plays");
        };
        assert_eq!(started.video, "1-2");
    }

    #[test]
    fn a_finger_types_and_opens_the_settings() {
        let mut viewer = Viewer::of(30);
        viewer.touch(Spot::Menu(Page::Search));
        viewer.touch(Spot::Key(2));
        assert_eq!(viewer.browse.search().text(), "a");
        viewer.touch(Spot::Key(1));
        assert_eq!(viewer.browse.search().text(), "");

        viewer.touch(Spot::Menu(Page::Settings));
        assert_eq!(viewer.browse.page(), Page::Settings);
        viewer.touch(Spot::Setting(1));
        assert_eq!(viewer.browse.settings.row(), 1);
    }

    #[test]
    fn copies_are_removed_once_the_viewer_agrees() {
        let mut viewer = Viewer::of(30);
        let copies = vec!["1".to_owned()];
        viewer.browse.ask_removal(copies.clone());
        assert_eq!(viewer.press(Button::Confirm), None);
        assert!(viewer.browse.removal().is_none());
        viewer.browse.ask_removal(copies.clone());
        viewer.press(Button::Right);
        assert_eq!(viewer.press(Button::Back), None);
        assert!(viewer.browse.removal().is_none());
        viewer.browse.ask_removal(copies.clone());
        viewer.press(Button::Right);
        assert_eq!(viewer.press(Button::Confirm), Some(Wish::Remove(copies)));
        assert_eq!(viewer.browse.menu(), None);
    }

    #[test]
    fn the_viewer_chooses_between_two_places() {
        let mut viewer = Viewer::of(30);
        let started = |position| Started {
            position,
            ..viewer.browse.library().started[0].clone()
        };
        let (here, elsewhere) = (started(300.0), started(900.0));
        let ask = |viewer: &mut Viewer| viewer.browse.ask_place(elsewhere.clone(), 300.0);
        ask(&mut viewer);
        let furthest = viewer.press(Button::Confirm);
        assert_eq!(furthest, Some(Wish::PlayFrom(elsewhere.clone())));
        ask(&mut viewer);
        viewer.press(Button::Up);
        assert_eq!(
            viewer.press(Button::Confirm),
            Some(Wish::PlayFrom(here.clone()))
        );
        ask(&mut viewer);
        assert_eq!(viewer.touch(Spot::Answer(1)), Some(Wish::PlayFrom(here)));
        for refused in [Spot::Answer(0), Spot::Answer(3)] {
            ask(&mut viewer);
            assert_eq!(viewer.touch(refused), None);
            assert_eq!(viewer.press(Button::Back), None);
            assert!(viewer.browse.places().is_none());
        }
    }

    #[test]
    fn a_question_about_the_drives_only_takes_the_presses_meant_for_it() {
        let mut viewer = Viewer::of(30);
        let other = Device::Controller(9);
        let start = Duration::from_secs(1000);
        // A controller lies under something.
        let stuck = Change::Pressed(Button::Down);
        viewer.browse.overhear(other, stuck, start);
        viewer.browse.ask_about_drives(start);
        let answer = |browse: &mut Browse, device, button, after| {
            let now = start + Duration::from_millis(after);
            let wish = browse.press(device, button, now);
            browse.release(device, button, now);
            wish
        };
        let browse = &mut viewer.browse;
        assert_eq!(answer(browse, PAD, Button::Back, 300), None);
        assert_eq!(answer(browse, other, Button::Confirm, 2000), None);
        assert!(browse.drives_question().is_some());
        let agreed = answer(browse, PAD, Button::Confirm, 3000);
        assert_eq!(agreed, Some(Wish::LetRead(true)));
        assert!(browse.drives_question().is_none());

        browse.ask_about_drives(start);
        assert_eq!(answer(browse, PAD, Button::Left, 4000), None);
        let refused = answer(browse, PAD, Button::Confirm, 5000);
        assert_eq!(refused, Some(Wish::LetRead(false)));
    }

    #[test]
    fn the_list_has_what_was_put_in_it() {
        let mut viewer = Viewer::of(30);
        let list_film = |viewer: &mut Viewer| {
            viewer.press(Button::Right);
            viewer.press(Button::Right);
            viewer.press(Button::Confirm)
        };
        let title = viewer.browse.library().titles[viewer.browse.rows()[1].items[1]].clone();
        assert_eq!(title.kind, Kind::Film);
        viewer.press(Button::Down);
        viewer.press(Button::Right);
        viewer.press(Button::Confirm);
        let wish = |is_listed| {
            let title = title.id.clone();
            Some(Wish::List { title, is_listed })
        };
        assert_eq!(list_film(&mut viewer), wish(true));

        for button in [Button::Back, Button::Back] {
            viewer.press(button);
        }
        for _ in 0..3 {
            viewer.press(Button::Right);
        }
        viewer.press(Button::Confirm);
        assert_eq!(viewer.browse.page(), Page::MyList);
        assert_eq!(viewer.browse.menu(), None);
        assert_eq!(viewer.browse.list.items().len(), 1);
        viewer.press(Button::Confirm);
        assert_eq!(viewer.browse.depth(), 1);
        assert_eq!(list_film(&mut viewer), wish(false));
        assert_eq!(viewer.press(Button::Confirm), wish(true));
        assert_eq!(viewer.press(Button::Confirm), wish(false));
        viewer.press(Button::Back);
        assert_eq!(viewer.browse.menu(), Some(Page::MyList));
    }

    #[test]
    fn the_television_is_in_the_menu_when_there_are_channels() {
        let mut viewer = Viewer::of(30);
        viewer.press(Button::Back);
        for _ in 0..3 {
            viewer.press(Button::Right);
        }
        assert_eq!(viewer.browse.menu(), Some(Page::MyList));
        let mut library = library(30);
        let channels = ["one", "two"]
            .map(|id| Channel {
                id: id.to_owned(),
                number: None,
                name: id.to_owned(),
                logo: None,
            })
            .to_vec();
        library.channels = Some(channels);
        viewer
            .browse
            .show(library.clone(), Timestamp::UNIX_EPOCH, 1);
        viewer.press(Button::Left);
        assert_eq!(viewer.browse.menu(), Some(Page::Tv));
        assert_eq!(viewer.press(Button::Confirm), Some(Wish::Programmes));
        viewer.press(Button::Down);
        assert_eq!(viewer.press(Button::Confirm), Some(Wish::Watch(1)));
        viewer.press(Button::Up);
        viewer.press(Button::Up);
        assert_eq!(viewer.browse.menu(), Some(Page::Tv));

        library.channels = Some(Vec::new());
        viewer.browse.show(library, Timestamp::UNIX_EPOCH, 1);
        assert_eq!(viewer.browse.page(), Page::Home);
        assert_eq!(viewer.browse.menu(), None);
    }

    #[test]
    fn a_title_opens_from_another_and_going_back_undoes_it() {
        let mut viewer = Viewer::of(30);
        viewer.press(Button::Down);
        viewer.press(Button::Confirm);
        let first = viewer.opened();
        while viewer.browse.title_page().map(TitlePage::part) != Some(Part::Alike) {
            viewer.press(Button::Down);
        }
        viewer.press(Button::Right);
        viewer.press(Button::Confirm);
        assert_eq!(viewer.browse.depth(), 2);
        assert_ne!(viewer.opened(), first);
        viewer.press(Button::Back);
        assert_eq!(viewer.opened(), first);
        let page = viewer.browse.title_page();
        assert_eq!(
            page.map(|page| (page.part(), page.column())),
            Some((Part::Alike, 1))
        );
    }

    #[test]
    fn the_page_of_a_series_wants_its_episodes() {
        let mut viewer = Viewer::of(30);
        while viewer.browse.rows()[viewer.browse.row()].about != About::AllSeries {
            viewer.press(Button::Down);
        }
        let Some(Wish::Episodes(series)) = viewer.press(Button::Confirm) else {
            panic!("no episodes are wanted");
        };
        assert_eq!(viewer.press(Button::Confirm), None);
        let episode = episode(1, 1);
        let started = episode.start(&series);
        viewer.learn(&series, vec![episode]);
        assert_eq!(viewer.press(Button::Confirm), Some(Wish::Play(started)));

        while viewer.browse.title_page().map(TitlePage::part) != Some(Part::Alike) {
            viewer.press(Button::Down);
        }
        viewer.press(Button::Confirm);
        let back = viewer.press(Button::Back);
        assert_eq!(back, Some(Wish::Episodes(series.clone())));

        let mut without = library(30);
        without.titles.retain(|title| title.id != series);
        viewer.browse.show(without, Timestamp::UNIX_EPOCH, 1);
        assert_eq!(viewer.opened(), None);
        assert!(viewer.browse.library().episodes.is_empty());
    }

    #[test]
    fn a_button_let_go_over_something_else_does_nothing() {
        let mut viewer = Viewer::of(30);
        let now = viewer.now;
        viewer.browse.press(PAD, Button::Down, now);
        let soon = now + Duration::from_millis(100);
        assert_eq!(viewer.browse.press(PAD, Button::Confirm, soon), None);
        viewer
            .browse
            .overhear(PAD, Change::Released(Button::Down), soon);
        viewer
            .browse
            .overhear(PAD, Change::Released(Button::Confirm), soon);
        assert_eq!((viewer.browse.row(), viewer.opened()), (1, None));
        assert!(!viewer.browse.ticking());
        viewer.press(Button::Down);
        assert_eq!(viewer.browse.row(), 2);
    }

    #[test]
    fn each_row_and_each_page_keeps_its_place() {
        let mut viewer = Viewer::of(30);
        viewer.press(Button::Down);
        viewer.press(Button::Right);
        viewer.press(Button::Right);
        viewer.press(Button::Down);
        assert_eq!(viewer.browse.column(2), 0);
        viewer.press(Button::Up);
        assert_eq!(viewer.browse.column(1), 2);

        viewer.press(Button::Back);
        assert_eq!(viewer.browse.menu(), Some(Page::Home));
        viewer.press(Button::Right);
        assert_eq!(viewer.browse.page(), Page::Home, "moving opens nothing");
        viewer.press(Button::Confirm);
        assert_eq!(viewer.browse.page(), Page::Films);
        assert_eq!((viewer.browse.menu(), viewer.browse.row()), (None, 0));

        viewer.press(Button::Up);
        viewer.press(Button::Back);
        assert_eq!(viewer.browse.page(), Page::Home);
        viewer.press(Button::Down);
        assert_eq!((viewer.browse.row(), viewer.browse.column(1)), (1, 2));
    }

    #[test]
    fn only_the_menu_of_the_home_leaves() {
        let mut viewer = Viewer::of(30);
        assert_eq!(viewer.press(Button::Back), None);
        viewer.press(Button::Right);
        viewer.press(Button::Confirm);
        assert_eq!(viewer.press(Button::Back), None);
        assert_eq!(viewer.press(Button::Back), None);
        assert_eq!(viewer.browse.page(), Page::Home);
        assert_eq!(viewer.press(Button::Back), Some(Wish::Leave));
    }

    #[test]
    fn a_direction_held_repeats_and_stops_at_the_first_row() {
        let mut viewer = Viewer::of(200);
        let now = viewer.now;
        viewer.browse.press(PAD, Button::Down, now);
        viewer.browse.tick(now + Duration::from_secs(1));
        assert!(viewer.browse.row() > 2);
        viewer.browse.release(PAD, Button::Down, now);
        viewer.browse.press(PAD, Button::Up, now);
        viewer.browse.tick(now + Duration::from_secs(10));
        assert_eq!((viewer.browse.row(), viewer.browse.menu()), (0, None));
    }

    #[test]
    fn the_focus_stays_on_its_title_when_the_library_is_read_again() {
        let mut viewer = Viewer::of(30);
        while viewer.browse.rows()[viewer.browse.row()].about != About::AllFilms {
            viewer.press(Button::Down);
        }
        viewer.press(Button::Right);
        viewer.press(Button::Right);
        viewer.press(Button::Confirm);
        let title = viewer.opened().unwrap_or_default();
        viewer.press(Button::Back);
        let mut library = library(30);
        library.started.clear();
        let removed = library.titles.remove(1);
        assert_ne!(removed.id, title.to_string());
        viewer
            .browse
            .show(library.clone(), Timestamp::UNIX_EPOCH, 2);
        viewer.press(Button::Confirm);
        assert_eq!(viewer.opened(), Some(title - 1));

        viewer.press(Button::Back);
        let mut film = library.titles.remove(title - 1);
        library.twins.insert(film.id, "film".to_owned());
        film.id = "film".to_owned();
        library.titles.push(film);
        viewer
            .browse
            .show(library.clone(), Timestamp::UNIX_EPOCH, 2);
        viewer.press(Button::Confirm);
        assert_eq!(viewer.opened(), Some(library.titles.len() - 1));
    }

    #[test]
    fn the_settings_are_behind_the_viewer_in_the_menu() {
        let mut viewer = Viewer::of(3);
        for button in [Button::Up, Button::Left, Button::Left, Button::Confirm] {
            assert_eq!(viewer.press(button), None);
        }
        viewer.press(Button::Confirm);
        assert!(viewer.browse.settings.values().is_none(), "not known yet");
        let mut known = library(3);
        known.viewer.id = "sam".to_owned();
        viewer.browse.show(known, Timestamp::UNIX_EPOCH, 1);
        assert_eq!(viewer.browse.page(), Page::Settings);
        assert_eq!(viewer.browse.menu(), None);

        assert_eq!(viewer.press(Button::Confirm), None);
        assert!(viewer.browse.settings.values().is_some());
        viewer.press(Button::Up);
        assert_eq!(viewer.browse.menu(), None, "a list hides the menu");
        viewer.press(Button::Down);
        assert_eq!(viewer.press(Button::Confirm), Some(Wish::Prefer));
        assert!(viewer.browse.settings.values().is_none());
        for _ in 0..4 {
            viewer.press(Button::Down);
        }
        assert_eq!(viewer.press(Button::Confirm), Some(Wish::Relink));
        for _ in 0..5 {
            viewer.press(Button::Up);
        }
        assert_eq!(viewer.browse.menu(), Some(Page::Settings));
        viewer.press(Button::Down);

        viewer.press(Button::Confirm);
        viewer.press(Button::Back);
        assert!(viewer.browse.settings.values().is_none());
        assert_eq!(viewer.browse.menu(), None);
        viewer.press(Button::Back);
        assert_eq!(viewer.browse.menu(), Some(Page::Settings));
        viewer.press(Button::Down);
        viewer.press(Button::Up);
        assert_eq!(viewer.browse.menu(), Some(Page::Settings));
        viewer.press(Button::Back);
        assert_eq!(viewer.browse.page(), Page::Home);
    }

    #[test]
    fn the_button_that_confirms_is_chosen_before_anyone_is_known() {
        let mut viewer = Viewer::of(3);
        viewer.browse.settings = Settings::new(
            None,
            Names::default(),
            Some(ConfirmButton::Printed),
            None,
            false,
        );
        for button in [Button::Up, Button::Left, Button::Left, Button::Confirm] {
            viewer.press(button);
        }
        for _ in 0..4 {
            viewer.press(Button::Down);
        }
        viewer.press(Button::Confirm);
        viewer.press(Button::Down);
        let chosen = Some(Wish::ConfirmWith(ConfirmButton::Bottom));
        assert_eq!(viewer.press(Button::Confirm), chosen);
        viewer.press(Button::Down);
        assert_eq!(viewer.press(Button::Confirm), Some(Wish::Relink));
    }

    #[test]
    fn the_focus_stays_on_its_row_when_two_are_like_a_title() {
        let watched = |day: i64| Watched::Whole(Timestamp::from_second(day * 86_400).ok());
        let day = Timestamp::from_second(10 * 86_400).unwrap_or_default();
        let mut kept = 0;
        for seed in 0..100 {
            let mut titles = library(200);
            titles.titles[4].watched = watched(8);
            titles.titles[5].watched = watched(9);
            let mut browse = Browse::default();
            browse.show(titles.clone(), day, seed);
            let is_like = |row: &Row| matches!(row.about, About::Like(_));
            let Some(row) = browse.rows().iter().position(is_like) else {
                continue;
            };
            for step in 0..row {
                let now = Duration::from_secs(step as u64);
                browse.press(PAD, Button::Down, now);
                browse.release(PAD, Button::Down, now + Duration::from_millis(80));
            }
            let about = browse.rows()[row].about.clone();
            let mut added = library(1).titles.remove(0);
            added.id = "new".to_owned();
            titles.titles.insert(0, added);
            browse.show(titles, day, seed);
            if browse.rows().iter().any(|row| row.about == about) {
                assert_eq!(browse.rows()[browse.row()].about, about);
                kept += 1;
            }
        }
        assert!(kept > 50, "{kept}");
    }

    #[test]
    fn a_page_without_a_title_leaves_the_menu_until_one_comes() {
        let mut viewer = Viewer::of(0);
        let empty = Library::default();
        viewer.browse.show(empty, Timestamp::UNIX_EPOCH, 1);
        assert_eq!(viewer.browse.menu(), Some(Page::Home));
        for button in [Button::Down, Button::Confirm] {
            assert_eq!(viewer.press(button), None);
            assert_eq!(viewer.browse.menu(), Some(Page::Home));
        }
        viewer.browse.show(library(30), Timestamp::UNIX_EPOCH, 1);
        assert_eq!(viewer.browse.menu(), None);
    }

    #[test]
    fn a_stuck_button_does_not_drive_the_page() {
        let mut viewer = Viewer::of(200);
        let now = viewer.now;
        viewer.browse.press(PAD, Button::Down, now);
        viewer.now += Duration::from_secs(5);
        let row = viewer.browse.row();
        for _ in 0..10 {
            for button in [Button::Confirm, Button::Back, Button::Right] {
                assert_eq!(viewer.press(button), None);
            }
        }
        assert_eq!((viewer.browse.row(), viewer.browse.menu()), (row, None));
        let other = Device::Controller(1);
        assert!(
            viewer
                .browse
                .press(other, Button::Confirm, viewer.now)
                .is_some()
        );
    }

    #[test]
    fn the_options_of_a_card_say_that_it_was_watched() {
        let mut viewer = Viewer::of(3);
        viewer.press(Button::Down);
        assert!(viewer.browse.has_options());
        viewer.press(Button::Menu);
        let choices = |viewer: &Viewer| viewer.browse.options().map(|it| it.choices().to_vec());
        assert!(choices(&viewer).is_some_and(|it| !it.is_empty()));
        // The first entry closes them.
        assert_eq!(viewer.press(Button::Confirm), None);
        assert_eq!(choices(&viewer), None);
        viewer.press(Button::Menu);
        viewer.press(Button::Down);
        let wish = viewer.press(Button::Confirm);
        assert!(matches!(wish, Some(Wish::Mark { .. })), "{wish:?}");
    }

    #[test]
    fn presses_at_random_keep_the_focus_on_something() {
        let mut viewer = Viewer::of(60);
        let mut state = 1_u32;
        for _ in 0..20_000 {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let draw = (state >> 16) as usize;
            let button = *BUTTONS.get(draw % 8).unwrap_or(&Button::Menu);
            let wish = viewer.press(button);
            if draw.is_multiple_of(97) {
                let titles = draw % 61;
                viewer
                    .browse
                    .show(library(titles), Timestamp::UNIX_EPOCH, draw as u64);
            }
            if let Some(Wish::Episodes(series)) = &wish {
                let episodes = (0..draw % 7).map(|place| episode(place as u32 / 3, place as u32));
                viewer.learn(series, episodes.collect());
            }
            let browse = &viewer.browse;
            match wish {
                Some(Wish::Leave) => assert_eq!(browse.page(), Page::Home),
                Some(_) => assert_eq!(browse.menu(), None),
                None => {}
            }
            if let Some(page) = browse.title_page() {
                assert!(browse.library().title(page.title()).is_some());
                match page.part() {
                    Part::Alike => assert!(page.column() < page.alike().len()),
                    Part::Seasons | Part::Episodes => {
                        assert!(!browse.library().episodes(page.title()).is_empty());
                    }
                    Part::Actions => {}
                }
            }
            match browse.page() {
                _ if browse.menu().is_some() => {}
                Page::Settings => {}
                Page::Search => {
                    let search = browse.search();
                    match search.part() {
                        search::Part::Keys => assert!(search.key() < LetterPad::keys().count()),
                        search::Part::Ideas => assert!(search.idea() < search.ideas().len()),
                        search::Part::Found => {
                            assert!(search.found().place() < search.found().items().len())
                        }
                    }
                }
                Page::MyList => assert!(browse.list.place() < browse.list.items().len()),
                _ => {
                    let row = &browse.rows()[browse.row()];
                    assert!(browse.column(browse.row()) < row.items.len());
                }
            }
        }
    }
}
