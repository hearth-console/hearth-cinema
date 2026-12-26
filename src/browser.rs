//! The state of the `Browser` QObject: the pages of titles, read from the disk
//! at once and then from the server.

mod companion;
mod downloads;
mod drive;
mod list;
mod marks;
mod people;
mod playing;
mod search;
mod settings;
mod title;
mod touch;
mod tv;

use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};
use std::{fs, io, mem, thread};

use cxx_qt::{CxxQtThread, CxxQtType, Threading};
use hearth_controller::Change;
use hearth_controller::buttons::{Button, Device};
use hearth_kit::files;
use hearth_kit::jellyfin::Account;
use hearth_kit::notes::Notes;
use hearth_kit::worker::Worker;
use hearth_kit_ui::confirm::Confirm;
use hearth_kit_ui::described::{Describe, Described, number};
use hearth_kit_ui::updates;
use jiff::{Timestamp, Zoned};
use tracing::{error, warn};

use self::people::PeopleRead;
use self::playing::Beside;
use crate::BUTTONS;
use crate::bridge::browser::ffi::{About as ViewAbout, Browser, EpisodesRead, Page as ViewPage};
use crate::bridge::linker::ffi::Linker;
use crate::bridge::player::ffi::{Button as ViewButton, Player};
use crate::browse::{Browse, Page, Wish};
use crate::companions::Companions;
use crate::directories::Directories;
use crate::downloads::Downloads;
use crate::drive::Drive;
use crate::home::{About, Row};
use crate::jellyfin::{self, APPLICATION, Server};
use crate::library::{self, Episode, EpisodeVideo, Library, Started, Title};
use crate::mounts::Gate;
use crate::owed::{LeftHere, Owed};
use crate::pictures::{self, Kind, SharedOrigins};
use crate::places::Places;
use crate::playback::{Course, Dial, Next};
use crate::preferences::Kept;
use crate::settings::Settings;
use crate::source::{
    ChoiceOf, Choices, FindCourse, Following, Left, NextVideo, OnServer, Source, Video,
};
use crate::tracks::Wishes;
use crate::twins::{self, Twins};

const MINUTE: f64 = 60.0;
/// Stands for the viewer while no account is linked.
const ANYONE: &str = "anyone";
/// How many episodes follow each other by themselves while the viewer presses
/// nothing: they may sleep.
const MOST_UNATTENDED: u32 = 3;

/// What is on the disk of each viewer; nothing when it cannot be read.
pub struct Remembered {
    /// The voices and the subtitles chosen for each title.
    pub choices: Option<Choices>,
    /// Where they are in the videos of the drives.
    pub places: Option<Arc<Places>>,
    /// What the servers were not told of where they are.
    pub owed: Option<Arc<Owed>>,
    /// What they like in all of them.
    pub preferences: Option<Notes<Kept>>,
    /// Who watches with them.
    pub companions: Option<Arc<Companions>>,
}

pub struct BrowserRust {
    /// `None` until a server is linked, or once it refuses the last account.
    account: Option<Account>,
    /// The server of the last account.
    known: Option<hearth_kit::jellyfin::Server>,
    /// The voices and the subtitles chosen for each title.
    choices: Option<Choices>,
    /// Where each viewer is in the videos of the drives.
    places: Option<Arc<Places>>,
    /// What the server was not told of where the viewer is.
    owed: Option<Arc<Owed>>,
    /// What the server gave, with what the viewer did since.
    on_server: Library,
    people: PeopleRead,
    /// `None` until they are opened, or when they cannot be.
    downloads: Option<Downloads>,
    /// The videos that are whole, as they are shown.
    downloaded: Vec<String>,
    /// Changes with all that is told of the downloads.
    downloads_edition: i32,
    /// `None` until the drives are read.
    drive: Option<Drive>,
    /// What is on the drives and on the server too.
    twins: Twins,
    /// The series among them whose episodes were asked for since the library was
    /// read.
    twins_asked: HashSet<String>,
    drives_gate: Arc<Gate>,
    /// A drive is there, which the application may not read.
    is_drive_closed: bool,
    /// What each viewer likes, on the disk.
    preferences: Option<Notes<Kept>>,
    companions: Option<Arc<Companions>>,
    /// What this one likes.
    kept: Kept,
    browse: Browse,
    /// `None` when the viewer does not choose the button that confirms.
    confirm: Option<Confirm>,
    /// Boxed, or the state could not be changed once pinned.
    player: Box<CxxQtThread<Player>>,
    linker: Box<CxxQtThread<Linker>>,
    linking: bool,
    pictures_from: SharedOrigins,
    kept_in: Directories,
    /// Tells the server where the viewer is in the films.
    teller: Arc<Worker>,
    /// Keeps the library on the disk.
    keeper: Worker,
    /// Counts the times the library was asked for, or changed here since: an
    /// answer to an earlier one is out of date.
    asked: u64,
    /// The last one has no answer yet.
    reading: bool,
    /// The same for the episodes of the series whose page is shown.
    episodes_asked: u64,
    episodes: EpisodesRead,
    /// The same for what the channels show.
    programmes_asked: u64,
    programmes_reading: bool,
    playing: bool,
    /// Counts the videos that were played.
    plays: u64,
    /// The episodes that the player shows beside the one that plays.
    beside: Beside,
    /// A channel plays. The player knows the channels by their place, which
    /// another library could change: none is read until the viewer is back.
    on_channel: bool,
    /// A library is due then.
    reading_postponed: bool,
    /// How many episodes have followed each other without the viewer.
    unattended: u32,
    failed: bool,
    offline: bool,
    /// How many times pictures that were missing came back: they are read again
    /// at their new address.
    returns: u32,
    /// The titles of this account have not been shown yet.
    awaited: bool,
    edition: i32,
    started: Instant,
}

impl BrowserRust {
    pub fn new(
        account: Option<Account>,
        kept_in: Directories,
        settings: Settings,
        Remembered {
            choices,
            places,
            owed,
            preferences,
            companions,
        }: Remembered,
        player: CxxQtThread<Player>,
        linker: CxxQtThread<Linker>,
    ) -> io::Result<Self> {
        let mut new = Self {
            account: None,
            known: None,
            kept: Kept::default(),
            choices,
            places,
            owed,
            on_server: Library::default(),
            people: PeopleRead::default(),
            downloads: None,
            downloaded: Vec::new(),
            downloads_edition: 0,
            drive: None,
            twins: Twins::new(),
            twins_asked: HashSet::new(),
            drives_gate: Arc::default(),
            is_drive_closed: false,
            preferences,
            companions,
            browse: Browse::new(settings),
            confirm: None,
            player: Box::new(player),
            linker: Box::new(linker),
            linking: false,
            pictures_from: SharedOrigins::default(),
            kept_in,
            teller: Arc::new(Worker::new("teller")?),
            keeper: Worker::new("keeper")?,
            asked: 0,
            reading: false,
            on_channel: false,
            reading_postponed: false,
            episodes_asked: 0,
            episodes: EpisodesRead::Done,
            programmes_asked: 0,
            programmes_reading: false,
            playing: false,
            plays: 0,
            beside: Beside::default(),
            unattended: 0,
            failed: false,
            offline: false,
            returns: 0,
            awaited: true,
            edition: 0,
            started: Instant::now(),
        };
        new.be(account);
        Ok(new)
    }

    pub fn set_confirm(&mut self, confirm: Confirm) {
        self.confirm = Some(confirm);
    }

    /// Where the pictures are read from, whoever watches.
    pub fn pictures_from(&self) -> SharedOrigins {
        Arc::clone(&self.pictures_from)
    }

    /// Closed while something plays.
    pub fn drives_gate(&self) -> Arc<Gate> {
        Arc::clone(&self.drives_gate)
    }

    /// Shows what this viewer has on their server, once it is read.
    fn be(&mut self, account: Option<Account>) {
        if let Some(account) = &account {
            self.known = Some(account.server(APPLICATION));
        }
        self.pictures_from
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .server = account.as_ref().map(Server::of);
        if let Some(downloads) = &self.downloads {
            downloads.be(account.clone());
        }
        self.on_server = Library::default();
        self.people = PeopleRead::default();
        self.account = account;
        let preferences = self.preferences.as_ref();
        let kept = preferences.and_then(|it| it.of(self.viewer()));
        self.kept = kept.unwrap_or_default();
        self.renew_companion();
    }

    fn viewer(&self) -> &str {
        let account = self.account.as_ref();
        account.map_or(ANYONE, |account| &account.session.viewer)
    }

    /// Where something about this title or this video is remembered.
    fn note_of(&self, of: &str) -> String {
        format!("{}/{of}", self.viewer())
    }

    fn now(&self) -> Duration {
        self.started.elapsed()
    }

    fn library_file(&self) -> PathBuf {
        self.kept_in.cache.join("library.json")
    }

    /// Shows what can be watched: on the server, unless it is away, on the
    /// console and on the drives.
    fn show(&mut self) {
        let on_drives = self.on_drives();
        self.twins = twins::find(&self.on_server, &on_drives);
        let mut library = match &self.downloads {
            Some(downloads) if self.is_away() => downloads.library(&self.on_server),
            Some(downloads) => {
                let mut library = self.on_server.clone();
                downloads.complete(&mut library);
                library
            }
            None => self.on_server.clone(),
        };
        self.show_copied_pictures();
        twins::unite(&mut library, on_drives, &self.on_server, self.twins.clone());
        if self.account.is_none() {
            ANYONE.clone_into(&mut library.viewer.id);
        }
        if self.companion().is_none() {
            library.companion = None;
        }
        if self.kept.follow_twins(&library.twins) {
            self.write_preferences();
        }
        self.kept.list_in(&mut library);
        self.kept.set_aside_in(&mut library);
        let (day, seed) = today(self.viewer());
        self.browse.show(library, day, seed);
        self.renew_preferences();
        self.renew_companion();
    }

    /// What the content of the page depends on, beside the library.
    fn shown(&self) -> (Page, usize, String) {
        let browse = &self.browse;
        let text = browse.search().text().to_owned();
        (browse.page(), browse.depth(), text)
    }

    fn row_at(&self, row: i32) -> Option<&Row> {
        self.browse.rows().get(usize::try_from(row).ok()?)
    }

    fn item(&self, row: i32, column: i32) -> Option<usize> {
        let items = &self.row_at(row)?.items;
        items.get(usize::try_from(column).ok()?).copied()
    }

    /// What is under way, in the row of [`About::Started`].
    fn started(&self, column: i32) -> Option<&Started> {
        let row = self
            .browse
            .rows()
            .iter()
            .find(|row| row.about == About::Started)?;
        let item = *row.items.get(usize::try_from(column).ok()?)?;
        self.browse.library().started.get(item)
    }

    fn title(&self, row: i32, column: i32) -> Option<&Title> {
        if self.row_at(row)?.about == About::Started {
            self.browse.library().title(&self.started(column)?.title)
        } else {
            self.browse.library().titles.get(self.item(row, column)?)
        }
    }

    /// Where the view finds a picture, once its width is added.
    fn address(&self, kind: Kind, of: &str, version: &str) -> String {
        address(self.returns, kind, of, version)
    }

    fn describe(&self, title: &Title) -> Described {
        let mut described = Described::default();
        described.put_text("id", &title.id);
        described.put_text("name", &title.name);
        described.put_text("synopsis", &title.synopsis);
        described.put_text_if("genre", title.genres.first().map(String::as_str));
        if let Some(year) = title.year {
            described.put("year", &i32::from(year));
        }
        if let (library::Kind::Film, Some(length)) = (title.kind, title.length) {
            described.put("minutes", &minutes(length));
        }
        let pictures = &title.pictures;
        for (name, kind, version) in [
            ("poster", Kind::Poster, &pictures.poster),
            ("backdrop", Kind::Backdrop, &pictures.backdrop),
            ("logo", Kind::Logo, &pictures.logo),
        ] {
            let address = version.as_ref().map(|it| self.address(kind, &title.id, it));
            described.put_text_if(name, address.as_deref());
        }
        described
    }

    /// The episode, how much of the video is watched, and what is left.
    fn describe_started(&self, described: &mut Described, started: &Started) {
        if let Some(episode) = &started.episode {
            described.put_text("episodeName", &episode.name);
            if let Some((season, number)) = episode.place() {
                described.put("season", &season);
                described.put("episode", &number);
            }
        }
        if let Some(length) = started.length.filter(|length| *length > 0.0) {
            let progress = (started.position / length).clamp(0.0, 1.0);
            described.put("progress", &progress);
            let left = minutes(length - started.position);
            described.put("minutesLeft", &left);
        }
    }

    fn wishes(&self, title: &str) -> Wishes {
        let library = self.browse.library();
        Wishes {
            console: self.browse.settings.console().cloned(),
            original: library
                .title(title)
                .and_then(|title| title.original_language.clone()),
            taste: self.browse.settings.preferences.taste.clone(),
            ..Wishes::default()
        }
    }

    /// The title that the player shows.
    fn name_of(&self, started: &Started) -> String {
        let title = self.browse.library().title(&started.title);
        let name = title.map(|title| title.name.clone());
        let episode = started.episode.as_ref().map(name_of_episode);
        name_of([name.as_ref(), episode.as_ref()])
    }

    /// What the viewer chose for a title or a channel.
    fn choice_of(&self, title: &str) -> Option<ChoiceOf> {
        self.choices.as_ref().map(|choices| ChoiceOf {
            choices: Arc::clone(choices),
            title: self.note_of(title),
        })
    }

    /// Finds what is in a video, and the episode that follows it: `account` is
    /// where, for one that is not on a drive. What is `known` of a copy needs no
    /// server.
    fn find_course(
        &self,
        account: Option<Account>,
        started: &Started,
        known: Option<Course>,
        viewer: CxxQtThread<Browser>,
    ) -> FindCourse {
        let mut is_away = self.is_away();
        let account = account.filter(|_| !is_away);
        let on_drives = self.episodes_on_drives(started);
        // Those that are here may not follow each other.
        let mut all = self.on_server.episodes(&started.title).to_vec();
        library::join_episodes(&mut all, self.browse.library().episodes(&started.title));
        library::join_episodes(&mut all, &on_drives);
        let downloads = self.downloads.as_ref();
        let mut here = downloads.map(Downloads::done).unwrap_or_default();
        here.extend(on_drives.iter().map(|it| it.video.clone()));
        here.extend(self.twins.values().cloned());
        let (returns, starts) = (
            self.returns,
            if self.browse.settings.preferences.taste.stops {
                Next::Chosen
            } else if self.unattended < MOST_UNATTENDED {
                Next::Alone
            } else {
                Next::Attended
            },
        );
        let Started { title, video, .. } = started.clone();
        let is_episode = started.episode.is_some();
        let (owed, plays) = (self.owed.clone(), self.plays);
        Box::new(move || {
            let has_course = known.is_some();
            let (mut course, mut episodes) = (known.unwrap_or_default(), all);
            let mut learnt = None;
            if let Some(account) = account {
                let (server, session) = (Server::of(&account), &account.session);
                if !has_course {
                    match server.course(session, &video) {
                        Ok(known) => course = known,
                        Err(error) => warn!(%error, "the credits of the film are not known"),
                    }
                }
                if is_episode {
                    // The episode just left may be among them.
                    if let Some(owed) = owed {
                        owed.tell(&server, session);
                    }
                    match server.episodes(session, &title) {
                        Ok(read) => {
                            episodes.clone_from(&read);
                            library::join_episodes(&mut episodes, &on_drives);
                            learnt = Some(read);
                        }
                        Err(error) => {
                            warn!(%error, "the next episode is the one that was known");
                            is_away = error.is_absence() && !here.is_empty();
                        }
                    }
                }
            }
            let follower = viewer.clone();
            let copy = on_drives.iter().find(|it| it.video == video);
            let is_current =
                |it: &EpisodeVideo| it.video == video || copy.is_some_and(|copy| copy.is_same(it));
            let next = episodes.iter().find(|it| is_current(it));
            let next = next
                .and_then(|current| library::episode_after(&episodes, &current.video))
                .filter(|next| !is_away || here.contains(&next.video));
            let next = next.map(|next| {
                let started = next.start(&title);
                let still = next.episode.still.as_ref();
                NextVideo {
                    title: name_of_episode(&next.episode),
                    still: still.map(|still| address(returns, Kind::Still, &next.video, still)),
                    play: Box::new(move |attended| {
                        // Nothing to play once the window has closed.
                        let _ = follower.queue(move |browser| browser.go_on(&started, attended));
                    }),
                }
            });
            course.next = next.is_some().then_some(starts);
            if is_away {
                episodes.retain(|it| here.contains(&it.video));
            }
            let current = episodes.iter().position(is_current);
            course.dial = current.map(|current| Dial {
                count: episodes.len(),
                current,
            });
            if is_episode {
                let beside = Beside {
                    series: title,
                    episodes,
                };
                // Nothing to show once the window has closed.
                let _ = viewer.queue(move |browser| browser.put_beside(plays, beside, learnt));
            }
            Following {
                course,
                next,
                tune: Some(Box::new(move |place| {
                    // Nothing to play once the window has closed.
                    let _ = viewer.queue(move |browser| browser.jump(place));
                })),
            }
        })
    }
}

/// When the day started here, and a number of its own for each viewer.
fn today(viewer: &str) -> (Timestamp, u64) {
    let now = Zoned::now();
    let day = now.start_of_day().unwrap_or(now).timestamp();
    let mut hasher = DefaultHasher::new();
    (viewer, day.as_second()).hash(&mut hasher);
    (day, hasher.finish())
}

impl Browser {
    pub fn page(&self) -> ViewPage {
        match self.rust().browse.page() {
            Page::Settings => ViewPage::Settings,
            Page::Search => ViewPage::Search,
            Page::Home => ViewPage::Home,
            Page::Films => ViewPage::Films,
            Page::Series => ViewPage::Series,
            Page::Tv => ViewPage::Tv,
            Page::MyList => ViewPage::MyList,
        }
    }

    pub fn menu(&self) -> i32 {
        self.rust().browse.menu().map_or(-1, |page| page as i32)
    }

    pub fn row(&self) -> i32 {
        number(self.rust().browse.row())
    }

    pub fn column(&self) -> i32 {
        self.column_of(self.row())
    }

    pub fn ticking(&self) -> bool {
        self.rust().browse.ticking() && !self.playing() && !self.linking()
    }

    pub fn playing(&self) -> bool {
        self.rust().playing
    }

    pub fn linked(&self) -> bool {
        self.rust().account.is_some()
    }

    pub fn linking(&self) -> bool {
        self.rust().linking
    }

    pub fn awaited(&self) -> bool {
        self.rust().awaited
    }

    pub fn failed(&self) -> bool {
        self.rust().failed
    }

    pub fn offline(&self) -> bool {
        self.rust().offline
    }

    pub fn edition(&self) -> i32 {
        self.rust().edition
    }

    pub fn is_empty(&self) -> bool {
        self.rust().browse.is_empty()
    }

    pub fn grid_count(&self) -> i32 {
        let grid = self.rust().browse.grid();
        grid.map_or(0, |grid| number(grid.items().len()))
    }

    pub fn grid_place(&self) -> i32 {
        let grid = self.rust().browse.grid();
        grid.map_or(0, |grid| number(grid.place()))
    }

    pub fn grid_at(&self, place: i32) -> Described {
        let state = self.rust();
        let title = state.browse.grid().and_then(|grid| {
            let item = *grid.items().get(usize::try_from(place).ok()?)?;
            state.browse.library().titles.get(item)
        });
        title.map_or_else(Described::default, |title| state.describe(title))
    }

    pub fn row_count(&self) -> i32 {
        number(self.rust().browse.rows().len())
    }

    pub fn row_at(&self, row: i32) -> Described {
        let state = self.rust();
        let mut described = Described::default();
        let Some(row) = state.row_at(row) else {
            return described;
        };
        described.put("about", &about(&row.about).repr);
        described.put("count", &number(row.items.len()));
        let subject = match &row.about {
            About::Genre(genre) => Some(genre),
            About::Like(id) => state.browse.library().title(id).map(|title| &title.name),
            About::Together => state.browse.settings.companion.as_ref(),
            _ => None,
        };
        described.put_text_if("subject", subject.map(String::as_str));
        described
    }

    pub fn column_of(&self, row: i32) -> i32 {
        usize::try_from(row).map_or(0, |row| number(self.rust().browse.column(row)))
    }

    pub fn title_at(&self, row: i32, column: i32) -> Described {
        let state = self.rust();
        state
            .title(row, column)
            .map_or_else(Described::default, |title| state.describe(title))
    }

    pub fn started_at(&self, column: i32) -> Described {
        let mut described = Described::default();
        let state = self.rust();
        let Some(started) = state.started(column) else {
            return described;
        };
        let still = match started.episode.as_ref().and_then(|it| it.still.as_ref()) {
            Some(still) => Some(state.address(Kind::Still, &started.video, still)),
            None => state
                .browse
                .library()
                .title(&started.title)
                .and_then(|title| {
                    let version = title.pictures.backdrop.as_ref()?;
                    Some(state.address(Kind::Backdrop, &title.id, version))
                }),
        };
        described.put_text_if("still", still.as_deref());
        state.describe_started(&mut described, started);
        described
    }

    pub fn press(self: Pin<&mut Self>, button: ViewButton) {
        if let Some(button) = button.meaning() {
            self.handle(Device::Keyboard, Change::Pressed(button));
        }
    }

    pub fn release(self: Pin<&mut Self>, button: ViewButton) {
        if let Some(button) = button.meaning() {
            self.handle(Device::Keyboard, Change::Released(button));
        }
    }

    pub fn handle(mut self: Pin<&mut Self>, device: Device, change: Change) {
        let (Change::Pressed(button) | Change::Released(button)) = change;
        let types = self.linking() && !self.playing();
        // The options open over the pages, not over what plays, which may have
        // come since the button was pressed.
        let is_released = matches!(change, Change::Released(_));
        let is_elsewhere = self.playing() || self.linking();
        let is_options = button == Button::Menu && (is_released || !is_elsewhere);
        let is_ours = BUTTONS.contains(&button) || is_options;
        if !types && !is_ours {
            return;
        }
        let asks = self.asks_for_drives();
        if self.playing() {
            // The player lasts as long as the window.
            let _ = self
                .rust()
                .player
                .queue(move |player| player.handle(device, change));
        } else if self.linking() && !(asks && matches!(change, Change::Pressed(_))) {
            // So does the linker.
            let _ = self
                .rust()
                .linker
                .queue(move |linker| linker.handle(device, change));
        }
        if !is_ours {
            return;
        }
        let elsewhere = self.playing() || self.linking();
        let now = self.rust().now();
        if !asks && (elsewhere || self.failed()) {
            self.as_mut()
                .rust_mut()
                .browse
                .overhear(device, change, now);
            if !elsewhere {
                match change {
                    Change::Pressed(Button::Confirm) => self.load(),
                    Change::Pressed(Button::Back) => self.left(),
                    _ => {}
                }
            }
            return;
        }
        if change == Change::Pressed(Button::Confirm) {
            self.as_mut().confirmed();
        }
        self.browse(|browse, now| match change {
            Change::Pressed(button) => browse.press(device, button, now),
            Change::Released(button) => browse.release(device, button, now),
        });
    }

    /// Does something on the pages, and what the viewer then asks for.
    fn browse(mut self: Pin<&mut Self>, act: impl FnOnce(&mut Browse, Duration) -> Option<Wish>) {
        let now = self.rust().now();
        let page = self.rust().shown();
        let mut state = self.as_mut().rust_mut();
        let guide_moved = state.pass_time();
        let wish = act(&mut state.browse, now);
        self.as_mut().changed();
        if guide_moved || self.rust().shown() != page {
            self.as_mut().renew();
        }
        match wish {
            Some(Wish::Leave) => self.left(),
            Some(Wish::Play(started)) => {
                self.as_mut().rust_mut().unattended = 0;
                self.play(started);
            }
            Some(Wish::PlayFrom(started)) => {
                self.as_mut().rust_mut().unattended = 0;
                self.start(&started, true);
            }
            Some(Wish::Watch(channel)) => self.watch(channel),
            Some(Wish::Programmes) => self.ask_programmes(),
            Some(Wish::Episodes(series)) => self.ask_episodes(series),
            Some(Wish::Prefer) => self.keep_preferences(),
            Some(Wish::ConfirmWith(button)) => {
                if let Some(confirm) = &self.rust().confirm {
                    confirm.choose(button);
                }
            }
            Some(Wish::LetRead(is_agreed)) => self.let_read(is_agreed),
            Some(Wish::AskForDrives) => self.ask_for_drives(),
            Some(Wish::ShowUpdates) => updates::show(),
            Some(Wish::Relink) => {
                let known = self.rust().known.clone();
                self.link_with(move |linker, browser| linker.change(browser, known.as_ref()));
            }
            Some(Wish::Invite) => self.invite(),
            Some(Wish::BeAlone) => self.keep_companion(None),
            Some(Wish::Download(videos)) => self.download(&videos),
            Some(Wish::Remove(videos)) => self.remove_downloads(&videos),
            Some(Wish::List { title, is_listed }) => self.keep_in_list(title, is_listed),
            Some(Wish::SetAside(title)) => self.set_aside(title),
            Some(Wish::Mark { object, is_watched }) => self.mark(&object, is_watched),
            None => {}
        }
    }

    pub fn tick(mut self: Pin<&mut Self>) {
        let now = self.rust().now();
        let page = self.rust().shown();
        if self.as_mut().rust_mut().browse.tick(now) {
            self.as_mut().changed();
            if self.rust().shown() != page {
                self.renew();
            }
        }
    }

    /// Plays a video, or asks from where when the viewer left it at two places.
    fn play(mut self: Pin<&mut Self>, started: Started) {
        let here = match self.rust().left(&started) {
            None => return self.start(&started, false),
            // The library may be older.
            Some(LeftHere::Last(position)) => {
                let started = Started {
                    position,
                    ..started
                };
                return self.start(&started, false);
            }
            Some(LeftHere::Apart(here)) => here,
        };
        if self.rust().playing {
            self.as_mut().come_back();
        }
        self.as_mut().rust_mut().browse.ask_place(started, here);
        self.changed();
    }

    /// The viewer may have chosen the place, whatever the others are.
    fn start(mut self: Pin<&mut Self>, started: &Started, is_chosen: bool) {
        self.as_mut().rust_mut().plays += 1;
        let viewer = self.qt_thread();
        let state = self.rust();
        let file = state.file(&started.video);
        let (copy, local) = state.local(started).unzip();
        let known = match (&file, &local) {
            // The server does not have this one.
            (Some(_), _) => Some(Course::default()),
            (None, local) => local.as_ref().and_then(|local| local.course.clone()),
        };
        let title = state.browse.library().title(&started.title);
        let is_on_server = title.is_some_and(|title| !title.on_drive);
        let account = state.account.clone().filter(|_| is_on_server);
        let video = Video {
            title: state.name_of(started),
            start: started.position,
            wishes: state.wishes(&started.title),
            choices: state.choice_of(&started.title),
            subtitles_size: state.browse.settings.preferences.subtitles_size,
            find_course: state.find_course(account.clone(), started, known, viewer.clone()),
        };
        let source = if let Some(file) = file {
            self.source_on_drive(file, started, video)
        } else if let Some(account) = account.filter(|_| !started.on_drive) {
            let id = copy.unwrap_or_else(|| started.video.clone());
            let on_server = OnServer {
                server: Server::of(&account),
                session: account.session,
                mark: state.on_server.marks.get(&id).copied(),
                id,
                length: started.length,
                owed: state.owed.clone(),
                is_chosen,
            };
            let played = started.clone();
            let teller = Arc::clone(&state.teller);
            Source::on_server(on_server, video, local, teller, move |left| {
                // Nothing to show once the window has closed.
                let _ = viewer.queue(move |browser| browser.leave(played, left));
            })
        } else {
            // The drive of the next episode is gone.
            self.come_back();
            return;
        };
        self.show_player(source);
    }

    fn show_player(mut self: Pin<&mut Self>, source: Source) {
        let mut state = self.as_mut().rust_mut();
        if let Some(downloads) = &state.downloads {
            downloads.hold(source.file.is_none());
        }
        // The player lasts as long as the window.
        let _ = state.player.queue(move |player| player.play(source));
        state.playing = true;
        state.drives_gate.close(true);
        self.changed();
    }

    /// Plays the episode that follows the one just left.
    fn go_on(mut self: Pin<&mut Self>, started: &Started, attended: bool) {
        let mut state = self.as_mut().rust_mut();
        state.unattended = if attended { 0 } else { state.unattended + 1 };
        self.play(started.clone());
    }

    pub fn come_back(mut self: Pin<&mut Self>) {
        let mut state = self.as_mut().rust_mut();
        state.playing = false;
        state.drives_gate.close(false);
        if let Some(downloads) = &state.downloads {
            downloads.hold(false);
        }
        state.on_channel = false;
        let is_postponed = mem::take(&mut state.reading_postponed);
        state.ask_about_drives();
        self.as_mut().changed();
        if is_postponed {
            self.ask();
        }
    }

    /// The viewer has left a video of the server: the page knows at once, and
    /// then the server gives what comes next.
    fn leave(mut self: Pin<&mut Self>, played: Started, left: Left) {
        let played = Started {
            date: Some(Timestamp::now()),
            ..played
        };
        let mut state = self.as_mut().rust_mut();
        state.episodes_asked += 1;
        if state.browse.series().is_some() {
            // They are read right after the library.
            state.episodes = EpisodesRead::Pending;
        }
        if !matches!(left, Left::Unplayed) {
            state.leave_copies_of(&played.title);
            state.leave_copies_of(&played.video);
        }
        let library = &mut state.on_server;
        match left {
            Left::Unplayed => {}
            Left::At(position) => library.leave(played, Some(position)),
            Left::AtTheEnd => library.leave(played, None),
        }
        self.as_mut().show();
        self.keep();
        self.ask();
    }

    /// Asks the server for something, on a thread of its own, once it knows what
    /// the viewer did.
    fn once_told(&self, account: Account, ask: impl FnOnce(&Account) + Send + 'static) {
        let owed = self.rust().owed.clone();
        self.rust().teller.run(move || {
            if let Some(owed) = owed {
                owed.tell(&Server::of(&account), &account.session);
            }
            thread::spawn(move || ask(&account));
        });
    }

    /// Asks the viewer for the server and the account. The server is not asked
    /// for anything else until then.
    fn link(self: Pin<&mut Self>) {
        let known = self.rust().known.clone();
        let returns = !self.rust().has_nothing();
        self.link_with(move |linker, browser| linker.begin(browser, known, returns));
    }

    fn link_with(
        mut self: Pin<&mut Self>,
        begin: impl FnOnce(Pin<&mut Linker>, Box<CxxQtThread<Self>>) + Send + 'static,
    ) {
        let mut state = self.as_mut().rust_mut();
        state.linking = true;
        state.asked += 1;
        state.episodes_asked += 1;
        state.programmes_asked += 1;
        state.programmes_reading = false;
        let browser = Box::new(self.qt_thread());
        // It lasts as long as the window.
        let _ = self
            .rust()
            .linker
            .queue(move |linker| begin(linker, browser));
        self.changed();
    }

    /// The viewer keeps the account they have, or leaves without one.
    pub fn stop_linking(mut self: Pin<&mut Self>, returns: bool) {
        if !returns {
            self.left();
            return;
        }
        if self.rust().has_nothing() {
            // The drive that they had is gone.
            self.link();
            return;
        }
        self.as_mut().rust_mut().linking = false;
        self.as_mut().changed();
        self.ask();
    }

    /// The viewer has linked an account, maybe that of someone else.
    pub fn enter(mut self: Pin<&mut Self>, account: Account) {
        let mut state = self.as_mut().rust_mut();
        let file = state.kept_in.account();
        let (linked, library) = (account.clone(), state.library_file());
        if let Some(owed) = &state.owed {
            owed.welcome(&account.session);
        }
        state.keeper.run(move || {
            if let Err(error) = files::keep(&file, &linked) {
                warn!(%error, "the account is not kept");
            }
            match fs::remove_file(&library) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    warn!(%error, "the library of the last account is still kept");
                }
                _ => {}
            }
        });
        state.browse.start_over();
        state.be(Some(account));
        state.linking = false;
        state.failed = false;
        state.offline = false;
        state.returns += 1;
        state.awaited = true;
        state.edition = 0;
        state.ask_about_drives();
        self.as_mut().edition_changed();
        self.as_mut().changed();
        if self.rust().has_drive() {
            self.as_mut().show();
        }
        self.ask();
    }

    /// Reads the library, from the disk and then from the server.
    pub fn load(mut self: Pin<&mut Self>) {
        if self.rust().account.is_none() {
            // The drives come by themselves.
            return;
        }
        self.as_mut().rust_mut().failed = false;
        self.as_mut().changed();
        let kept = files::read(&self.rust().library_file()).unwrap_or_else(|error| {
            warn!(%error, "the library kept is lost");
            None
        });
        if let Some(library) = kept {
            self.as_mut().rust_mut().on_server = library;
            self.as_mut().show();
        }
        self.refresh();
    }

    /// Reads the library again from the server.
    pub fn refresh(self: Pin<&mut Self>) {
        if !self.rust().reading {
            self.ask();
        }
    }

    /// The viewer may have gone on elsewhere meanwhile.
    pub fn wake(mut self: Pin<&mut Self>) {
        if self.playing() {
            self.as_mut().rust_mut().reading_postponed = true;
        } else {
            self.refresh();
        }
    }

    /// Any answer still to come is out of date.
    fn ask(mut self: Pin<&mut Self>) {
        let mut state = self.as_mut().rust_mut();
        let Some(account) = state.account.clone().filter(|_| !state.linking) else {
            return;
        };
        if state.on_channel {
            state.reading_postponed = true;
            return;
        }
        state.reading = true;
        state.asked += 1;
        let asked = state.asked;
        let viewer = self.qt_thread();
        let companion = self.rust().companion();
        let companions = self.rust().companions.clone();
        self.once_told(account, move |account| {
            let read = Server::of(account).library(&account.session);
            let companion = companion.filter(|_| read.is_ok());
            // Nothing to show once the window has closed.
            let _ = viewer.queue(move |browser| browser.receive(asked, read));
            if let Some(companion) = companion {
                let shared = Server::of(&companion).companion(&companion.session);
                let _ = viewer.queue(move |browser| browser.hear_companion(asked, shared));
            }
            if let Some(companions) = companions {
                companions.end_sessions();
            }
        });
    }

    /// Reads the episodes of a series from the server.
    pub(super) fn ask_episodes(mut self: Pin<&mut Self>, series: String) {
        if self.rust().is_on_drive(&series) || self.rust().is_away() {
            // They came with it.
            let mut state = self.as_mut().rust_mut();
            state.episodes_asked += 1;
            state.episodes = EpisodesRead::Done;
            self.changed();
            return;
        }
        let mut state = self.as_mut().rust_mut();
        let Some(account) = state.account.clone().filter(|_| !state.linking) else {
            return;
        };
        state.episodes = EpisodesRead::Pending;
        state.episodes_asked += 1;
        let asked = state.episodes_asked;
        self.as_mut().changed();
        let viewer = self.qt_thread();
        self.once_told(account, move |account| {
            let read = Server::of(account).episodes(&account.session, &series);
            // Nothing to show once the window has closed.
            let _ = viewer.queue(move |browser| browser.receive_episodes(asked, series, read));
        });
    }

    /// Reads from the server the episodes of the series that are on a drive too:
    /// what the viewer goes on with can be on either.
    fn ask_twins(mut self: Pin<&mut Self>) {
        let mut state = self.as_mut().rust_mut();
        let can_ask = !state.linking && !state.is_away();
        let Some(account) = state.account.clone().filter(|_| can_ask) else {
            return;
        };
        let opened = state.browse.series();
        let series: Vec<_> = twins::to_read(&state.on_server, &state.twins)
            .filter(|&it| opened.as_deref() != Some(it) && !state.twins_asked.contains(it))
            .map(ToOwned::to_owned)
            .collect();
        if series.is_empty() {
            return;
        }
        state.twins_asked.extend(series.iter().cloned());
        let asked = state.asked;
        let viewer = self.qt_thread();
        self.once_told(account, move |account| {
            let server = Server::of(account);
            let mut read = Vec::new();
            for series in series {
                match server.episodes(&account.session, &series) {
                    Ok(episodes) => read.push((series, episodes)),
                    Err(error) => {
                        warn!(%error, "what follows in a series is only known in part");
                        if error.is_absence() {
                            break;
                        }
                    }
                }
            }
            // Nothing to show once the window has closed.
            let _ = viewer.queue(move |browser| browser.receive_twins(asked, read));
        });
    }

    fn receive_twins(mut self: Pin<&mut Self>, asked: u64, read: Vec<(String, Vec<EpisodeVideo>)>) {
        if self.rust().asked != asked || read.is_empty() {
            return;
        }
        let mut state = self.as_mut().rust_mut();
        for (series, episodes) in read {
            state.on_server.learn(series, episodes);
        }
        self.as_mut().show();
        self.keep();
    }

    /// Only what is on the console and on the drives can be watched.
    fn lose_server(mut self: Pin<&mut Self>) {
        let mut state = self.as_mut().rust_mut();
        let was_away = state.is_away();
        state.offline = true;
        if state.is_away() && !was_away {
            self.show();
        }
    }

    fn miss_episodes(mut self: Pin<&mut Self>, series: &str) {
        let mut state = self.as_mut().rust_mut();
        // Those of the copies are all there.
        state.episodes = if state.is_away() {
            EpisodesRead::Done
        } else {
            EpisodesRead::Failed
        };
        state.browse.settle(series);
        self.as_mut().changed();
        self.renew();
    }

    /// The server gave the episodes of a series.
    fn learn_episodes(mut self: Pin<&mut Self>, series: String, episodes: Vec<EpisodeVideo>) {
        let mut state = self.as_mut().rust_mut();
        state.on_server.learn(series.clone(), episodes);
        state.show();
        state.browse.settle(&series);
        self.as_mut().changed();
        self.as_mut().renew();
        self.keep();
    }

    fn receive_episodes(
        mut self: Pin<&mut Self>,
        asked: u64,
        series: String,
        read: jellyfin::Result<Vec<EpisodeVideo>>,
    ) {
        let mut state = self.as_mut().rust_mut();
        if state.episodes_asked != asked {
            return;
        }
        match read {
            Ok(episodes) => {
                state.episodes = EpisodesRead::Done;
                self.learn_episodes(series, episodes);
            }
            Err(jellyfin::Error::Refused) => self.sign_out(),
            Err(error) => {
                error!(%error, "cannot read the episodes of a series");
                // Another failure can be that of this series alone.
                if error.is_absence() {
                    self.as_mut().lose_server();
                }
                self.miss_episodes(&series);
            }
        }
    }

    fn show(mut self: Pin<&mut Self>) {
        let mut state = self.as_mut().rust_mut();
        state.show();
        state.awaited = false;
        self.as_mut().changed();
        self.renew();
    }

    /// Pictures that were missing can be read.
    pub fn show_pictures_again(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().returns += 1;
        self.renew();
    }

    fn renew(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().edition += 1;
        self.edition_changed();
    }

    fn receive(mut self: Pin<&mut Self>, asked: u64, read: jellyfin::Result<Library>) {
        if self.rust().asked != asked {
            return;
        }
        let mut state = self.as_mut().rust_mut();
        state.reading = false;
        match read {
            Ok(mut library) => {
                if state.offline {
                    state.offline = false;
                    if let Some(downloads) = &state.downloads {
                        downloads.resume();
                    }
                }
                state.failed = false;
                library.fill_from(mem::take(&mut state.on_server));
                state.on_server = library;
                self.as_mut().show();
                self.keep();
                self.as_mut().tell_taste();
                self.tell_list();
                self.as_mut().ask_people();
                self.as_mut().rust_mut().twins_asked.clear();
                self.as_mut().ask_twins();
                if let Some(series) = self.rust().browse.series() {
                    self.ask_episodes(series);
                } else if self.rust().browse.page() == Page::Tv {
                    self.ask_programmes();
                }
            }
            Err(jellyfin::Error::Refused) => self.sign_out(),
            Err(error) => {
                error!(%error, "cannot read the library");
                self.as_mut().lose_server();
                let mut state = self.as_mut().rust_mut();
                state.failed = state.awaited;
                let series = state.browse.series();
                if let Some(series) = series.filter(|series| !state.is_on_drive(series)) {
                    self.as_mut().miss_episodes(&series);
                }
                self.changed();
            }
        }
    }

    /// The server does not know this session any more.
    fn sign_out(mut self: Pin<&mut Self>) {
        warn!("the viewer was signed out");
        let mut state = self.as_mut().rust_mut();
        state.be(None);
        state.offline = false;
        // What is on the drives can still be watched.
        self.as_mut().show();
        self.link();
    }

    /// Keeps what the pages need when the server is off.
    fn keep(&self) {
        let state = self.rust();
        if state.account.is_none() {
            return;
        }
        let library = state.on_server.clone();
        let (file, directory) = (state.library_file(), state.kept_in.pictures());
        state.keeper.run(move || {
            let kept = files::keep(&file, &library).and_then(|()| {
                match pictures::tidy(&directory, &library) {
                    Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
                    tidied => tidied,
                }
            });
            if let Err(error) = kept {
                warn!(%error, "the library is not kept");
            }
        });
    }
}

fn address(returns: u32, kind: Kind, of: &str, version: &str) -> String {
    let name = pictures::prefix(kind, of, version);
    format!("image://picture/{returns}/{name}-")
}

/// What is known of it, from the widest to the closest.
fn name_of(parts: [Option<&String>; 2]) -> String {
    let known = parts.into_iter().flatten().filter(|part| !part.is_empty());
    known.map(String::as_str).collect::<Vec<_>>().join(" · ")
}

fn name_of_episode(episode: &Episode) -> String {
    match episode.place() {
        Some((season, number)) if episode.name.is_empty() => format!("S{season} E{number}"),
        Some((season, number)) => format!("S{season} E{number} · {}", episode.name),
        None => episode.name.clone(),
    }
}

fn about(about: &About) -> ViewAbout {
    match about {
        About::Started => ViewAbout::Started,
        About::Together => ViewAbout::Together,
        About::New => ViewAbout::New,
        About::Downloaded => ViewAbout::OnConsole,
        About::OnDrive => ViewAbout::OnDrive,
        About::Like(_) => ViewAbout::Like,
        About::Genre(_) => ViewAbout::Genre,
        About::ShortFilms => ViewAbout::ShortFilms,
        About::NeverWatched => ViewAbout::NeverWatched,
        About::WatchedLongAgo => ViewAbout::WatchedLongAgo,
        About::AllFilms => ViewAbout::AllFilms,
        About::AllSeries => ViewAbout::AllSeries,
    }
}

fn minutes(seconds: f64) -> i32 {
    (seconds / MINUTE).round().max(1.0) as i32
}
