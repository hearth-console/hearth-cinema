//! What the application does with what happens: a finger, the pictures that come,
//! what the servers answer.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use anyhow::Context;
use hearth_design::text_entry::{self, Arrangement, Input};
use hearth_ink::canvas::{Canvas, Rect};
use hearth_ink::text::Writer;
use hearth_ink::touch::{Finger, Gesture, Phase, Places, Touch, Way};
use hearth_reader_core::copies::Store;
use hearth_reader_core::drive::Drives;
use hearth_reader_core::gallery::Limits;
use hearth_reader_core::novel::MANROPE;
use hearth_reader_core::novel::reading::{Control, Novel, Over};
use hearth_reader_core::novel::text::{Text, Theme};
use hearth_reader_core::reading::{Display, Paged};
use hearth_reader_core::session::Session;
use hearth_reader_core::shelf::Key;
use hearth_reader_core::state::{DRIVES, News, Page, Preferences, Sign, State, Subject};
use hearth_reader_core::worker::Kept;
use jiff::Zoned;

use crate::action::{Action, Side};
use crate::device::{Device, Event, Light, MOST_LIGHT, Network, Refresh};
use crate::paint::{DRAWN_FOR, Painter, share_at};
use crate::pictures::{Came, Pictures};
use crate::screen::{self, List, Scene, Strip, keyboard};
use crate::status::{self, Now};
use crate::words::Words;

/// How far a finger goes before it is no tap any more.
const FAR: i32 = 40;

/// The covers come one after the other: the ink moves once for several.
const GATHER: Duration = Duration::from_millis(300);
/// So does what the servers tell.
const GATHER_NEWS: Duration = Duration::from_millis(50);
/// How long a page is awaited before the reader is told.
const PATIENCE: Duration = Duration::from_secs(1);
const MINUTE: Duration = Duration::from_secs(60);

/// How many pages leave something of them in the ink before it is cleaned.
const PAGES_BEFORE_CLEAN: usize = 8;

/// Told once each, on the way down.
const LOW_BATTERY: [u8; 2] = [15, 5];

/// There is little memory, and the ink shows few pictures at once.
const LIMITS: Limits = Limits {
    covers: 4 << 20,
    pages: 24 << 20,
    fitted: 24 << 20,
    decoded: 48 << 20,
    largest: 96 << 20,
};

pub enum Happening {
    Device(Event),
    News(News),
    Came(Came),
}

/// The lists that are open, one over the other, each where the reader left it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Listed {
    Home,
    Grid(Subject),
    Series(Key),
    Reading,
    Contents,
    Servers,
    Other,
}

#[derive(Default)]
struct Lists(Vec<(Listed, List)>);

impl Listed {
    fn of(state: &State) -> Self {
        match state.page() {
            Page::Home => Self::Home,
            Page::Grid => state
                .grid()
                .map_or(Self::Other, |it| Self::Grid(it.subject.clone())),
            Page::Series => state
                .series()
                .map_or(Self::Other, |it| Self::Series(it.series.key.clone())),
            Page::Reading => match state.novel().and_then(Novel::over) {
                Some(Over::Contents(_)) => Self::Contents,
                _ => Self::Reading,
            },
            Page::Servers => Self::Servers,
            Page::Asking | Page::Settings => Self::Other,
        }
    }
}

impl Lists {
    /// That of this page. Those that were over it are closed.
    fn open(&mut self, listed: Listed) -> &mut List {
        let at = match self.0.iter().position(|(it, _)| *it == listed) {
            Some(at) => at,
            None => {
                self.0.push((listed, List::default()));
                self.0.len() - 1
            }
        };
        self.0.truncate(at + 1);
        &mut self.0[at].1
    }
}

/// What the finger is on until it leaves the screen.
#[derive(Debug, Clone, Copy)]
enum Held {
    Keyboard,
    /// A slider, and its place.
    Slider(Rect, Action),
}

pub struct App<D> {
    device: D,
    words: &'static Words,
    writer: Writer,
    session: Session,
    pictures: Pictures,
    now: Now,
    lists: Lists,
    strip: Strip,
    /// What the reader is told of the battery, and the last level that was told.
    notice: Option<u8>,
    warned: Option<u8>,
    finger: Finger,
    held: Option<Held>,
    /// What is on the screen, and what answers there.
    seen: Canvas,
    /// The last page that was whole, without what is over it.
    page: Canvas,
    places: Places<Action>,
    /// Which one it is, and since when the next is awaited.
    listed: Listed,
    awaited: Option<Instant>,
    is_told_to_wait: bool,
    pages: usize,
    /// When it is to be drawn again.
    next: Option<Instant>,
    /// Whether all of it is to be shown anew.
    is_lost: bool,
    is_asleep: bool,
    minute: Instant,
}

/// What was kept in this directory by the last run.
pub fn open(kept: &Path, locale: &str) -> anyhow::Result<Session> {
    let store = Store::new(kept.join("downloads"));
    let kept = Kept::new(kept.to_owned());
    let places = kept
        .places()
        .context("cannot read where the books were left")?;
    let drives = Arc::new(Drives::new(DRIVES, places));
    let mut text = Text::default();
    text.theme = Theme::Light;
    let preferences = Preferences {
        // The screen is as narrow as a page.
        pairs: false,
        arrangement: Arrangement::of_locale(locale),
        text,
    };
    let session = Session::open(kept, store, drives, preferences);
    session.context("cannot read what was kept")
}

/// The time that the reader reads on a clock.
fn time() -> String {
    Zoned::now().strftime("%H:%M").to_string()
}

impl<D: Device> App<D> {
    /// Shows the books of these directories, and those of the server.
    pub fn start(
        device: D,
        words: &'static Words,
        mut session: Session,
        directories: Vec<PathBuf>,
        happen: &Sender<Happening>,
    ) -> anyhow::Result<Self> {
        let writer = Writer::new([MANROPE.into()]);
        let writer = writer.context("the typeface of the interface cannot be read")?;
        let news = happen.clone();
        let learn = Arc::new(move |it| news.send(Happening::News(it)).is_ok());
        let gallery = session.start(directories, LIMITS, learn)?;
        let pictures = happen.clone();
        // Once the application has ended, nobody waits for them any more.
        let tell = Arc::new(move |came| {
            pictures.send(Happening::Came(came)).ok();
        });
        let size = device.size();
        session.act(|state| {
            state.resize((f64::from(size.0), f64::from(size.1)), 1.0);
            state.rest();
        });
        let mut app = Self {
            now: Now {
                status: device.status(),
                light: device.light(),
                time: time(),
                is_open: false,
            },
            words,
            writer,
            session,
            pictures: Pictures::new(gallery, tell),
            lists: Lists::default(),
            strip: Strip::default(),
            notice: None,
            warned: None,
            finger: Finger::new(FAR * i32::from(size.0) / DRAWN_FOR),
            held: None,
            seen: Canvas::new(size.0, size.1),
            page: Canvas::new(size.0, size.1),
            places: Places::default(),
            listed: Listed::Home,
            awaited: None,
            is_told_to_wait: false,
            pages: 0,
            next: Some(Instant::now()),
            is_lost: true,
            is_asleep: false,
            minute: Instant::now(),
            device,
        };
        app.look_at_status();
        Ok(app)
    }

    /// Until the reader leaves, or the system wants the screen back.
    pub fn run(mut self, happenings: &Receiver<Happening>) -> io::Result<()> {
        loop {
            let wait = self.wait();
            let first = match happenings.recv_timeout(wait) {
                Ok(happening) => Some(happening),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            };
            for happening in first.into_iter().chain(happenings.try_iter()) {
                if !self.hear(happening) {
                    return Ok(());
                }
            }
            self.keep_time();
            if self.session.state.has_left() {
                return Ok(());
            }
            if !self.is_asleep && self.next.is_some_and(|next| next <= Instant::now()) {
                self.next = None;
                self.draw()?;
            }
        }
    }

    fn wait(&self) -> Duration {
        let now = Instant::now();
        let minute = self.minute + MINUTE;
        if self.is_asleep {
            // Nothing is drawn until it wakes.
            return minute.saturating_duration_since(now);
        }
        let patience = self.awaited.filter(|_| !self.is_told_to_wait);
        let typing = self.session.state.typing_deadline_ms().map(|deadline| {
            let left = deadline.saturating_sub(self.session.now_ms());
            now + Duration::from_millis(left)
        });
        let next = [
            self.next,
            patience.map(|since| since + PATIENCE),
            typing,
            Some(minute),
        ];
        let next = next.into_iter().flatten().min().unwrap_or(now);
        next.saturating_duration_since(now)
    }

    fn draw_in(&mut self, delay: Duration) {
        let at = Instant::now() + delay;
        self.next = Some(self.next.map_or(at, |next| next.min(at)));
    }

    /// False when the application is to end.
    fn hear(&mut self, happening: Happening) -> bool {
        match happening {
            Happening::Device(Event::Quit) => return false,
            Happening::Device(Event::Touch(touch)) => self.touch(touch),
            Happening::Device(Event::Status) => {
                self.look_at_status();
                self.draw_in(Duration::ZERO);
            }
            Happening::Device(Event::Asleep) => (self.is_asleep, self.held) = (true, None),
            Happening::Device(Event::Awake) => {
                (self.is_asleep, self.is_lost) = (false, true);
                self.look_at_status();
                self.draw_in(Duration::ZERO);
            }
            Happening::News(news) => self.learn(news),
            Happening::Came(came) => {
                if self.pictures.take(came) {
                    let is_read = self.session.state.page() == Page::Reading;
                    self.draw_in(if is_read { Duration::ZERO } else { GATHER });
                }
            }
        }
        true
    }

    fn learn(&mut self, news: News) {
        if matches!(news, News::Drives { .. }) {
            self.pictures.forget(DRIVES);
        }
        self.session.learn(news);
        self.change(|_| {});
        self.draw_in(GATHER_NEWS);
    }

    /// Does what the reader asks, and shows it at once.
    fn act(&mut self, act: impl FnOnce(&mut State)) {
        self.change(act);
        self.draw_in(Duration::ZERO);
    }

    /// Changes the state, and moves as it says.
    fn change(&mut self, change: impl FnOnce(&mut State)) {
        self.session.act(|state| {
            change(state);
            state.rest();
        });
        let screen = i32::from(self.device.size().1);
        for sign in self.session.state.take_signs() {
            match sign {
                Sign::Place(page) => self.strip.go_to(page),
                Sign::Leap(down) => {
                    let strip = &mut self.strip;
                    self.session.act(|state| {
                        state.with_pictures(|reading| strip.leap(reading, down, screen));
                    });
                }
                Sign::Nudge(_) | Sign::Start => {}
            }
        }
    }

    // Time.

    fn keep_time(&mut self) {
        let now = Instant::now();
        if now >= self.minute + MINUTE {
            self.minute = now;
            self.device.look();
            self.now.time = time();
            self.draw_in(Duration::ZERO);
        }
        let deadline = self.session.state.typing_deadline_ms();
        if deadline.is_some_and(|deadline| deadline <= self.session.now_ms()) {
            self.type_in(Input::Tick);
        }
        if let Some(since) = self.awaited
            && !self.is_told_to_wait
            && now >= since + PATIENCE
        {
            self.is_told_to_wait = true;
            self.draw_in(Duration::ZERO);
        }
    }

    fn look_at_status(&mut self) {
        let network = self.now.status.network;
        self.now.status = self.device.status();
        let is_connected = |network| network == Network::Connected;
        if is_connected(self.now.status.network) && !is_connected(network) {
            self.pictures.retry();
            self.act(State::reconnect);
        }
        self.now.time = time();
        if self.held.is_none() {
            self.now.light = self.device.light();
        }
        let Some(level) = self
            .now
            .status
            .battery
            .filter(|_| !self.now.status.is_charging)
        else {
            (self.notice, self.warned) = (None, None);
            return;
        };
        let reached = LOW_BATTERY.into_iter().filter(|low| level <= *low).min();
        if reached.is_some() && reached != self.warned {
            self.notice = Some(level);
        }
        self.warned = reached;
    }

    // The finger.

    fn touch(&mut self, touch: Touch) {
        if self.is_asleep {
            return;
        }
        self.device.stay_awake();
        let action = self.places.at(touch.x, touch.y);
        if touch.phase == Phase::Down {
            self.held = action.and_then(|(place, action)| match action {
                Action::Keyboard => Some(Held::Keyboard),
                Action::Brightness | Action::Warmth | Action::Seek => {
                    Some(Held::Slider(place, *action))
                }
                _ => None,
            });
        }
        match self.held {
            Some(Held::Keyboard) => return self.press_key(touch),
            Some(Held::Slider(place, action)) => return self.slide(place, action, touch),
            None => {}
        }
        match self.finger.follow(touch) {
            Some(Gesture::Tap(x, y)) => {
                if let Some((_, action)) = self.places.at(x, y) {
                    self.answer(*action);
                }
            }
            Some(Gesture::Swipe(way)) => self.swipe(way),
            None => {}
        }
    }

    fn press_key(&mut self, touch: Touch) {
        let keys = keyboard::place(self.device.size());
        let share = |at: i32, from: i32, size: i32| f64::from(at - from) / f64::from(size.max(1));
        self.type_in(Input::Touch {
            finger: 0,
            phase: match touch.phase {
                Phase::Down => text_entry::Phase::Down,
                Phase::Move => text_entry::Phase::Moved,
                Phase::Up => text_entry::Phase::Up,
            },
            x: share(touch.x, keys.x, keys.width),
            y: share(touch.y, keys.y, keys.height),
        });
    }

    fn type_in(&mut self, input: Input) {
        self.session.type_in(input);
        self.draw_in(Duration::ZERO);
    }

    fn slide(&mut self, place: Rect, action: Action, touch: Touch) {
        let share = share_at(place, self.device.size().0.into(), touch.x);
        if action == Action::Seek {
            // The pages are not drawn on the way.
            if touch.phase == Phase::Up {
                self.act(|state| seek(state, share));
            }
            return;
        }
        let step = (share * f64::from(MOST_LIGHT)).round() as u8;
        let light = match action {
            Action::Warmth => Light {
                warmth: step,
                ..self.now.light
            },
            _ => Light {
                brightness: step,
                ..self.now.light
            },
        };
        if light != self.now.light {
            self.now.light = light;
            self.device.set_light(light);
            self.draw_in(Duration::ZERO);
        }
    }

    fn is_covered(&self) -> bool {
        let state = &self.session.state;
        self.now.is_open || state.dialog().is_some() || state.is_opening()
    }

    /// A finger that goes to the left, or up, brings what follows.
    fn swipe(&mut self, way: Way) {
        if self.is_covered() {
            return;
        }
        match (Listed::of(&self.session.state), way) {
            (Listed::Reading, Way::Left) => self.aside(Side::Right),
            (Listed::Reading, Way::Right) => self.aside(Side::Left),
            (Listed::Reading, Way::Up | Way::Down) if self.is_bare() => self.act(|state| {
                state.with_pictures(|reading| {
                    if reading.display() == Display::Strip {
                        reading.go(way == Way::Up);
                    }
                });
            }),
            (Listed::Reading, _) => {}
            _ => self.go_through_list(matches!(way, Way::Left | Way::Up)),
        }
    }

    fn go_through_list(&mut self, forward: bool) {
        self.lists.open(Listed::of(&self.session.state)).go(forward);
        self.draw_in(Duration::ZERO);
    }

    /// Whether a book is read, with nothing over its page.
    fn is_bare(&self) -> bool {
        let state = &self.session.state;
        let is_page = match (state.novel(), state.reading()) {
            (Some(novel), _) => novel.over().is_none(),
            (_, Some(reading)) => reading.control().is_none() && !reading.has_ended(),
            _ => false,
        };
        is_page && !self.is_covered()
    }

    /// Goes to what this side of the page stands for.
    fn aside(&mut self, side: Side) {
        if self.is_bare() {
            self.act(|state| state.with_pages(|pages| pages.go_aside(side == Side::Right)));
        }
    }

    fn answer(&mut self, action: Action) {
        // It was seen.
        self.notice = None;
        match action {
            Action::Nothing
            | Action::Keyboard
            | Action::Brightness
            | Action::Warmth
            | Action::Seek => {}
            Action::Status => {
                self.now.is_open = !self.now.is_open;
                self.device.look();
                self.now.time = time();
                self.draw_in(Duration::ZERO);
            }
            Action::Airplane => {
                let is_off = self.now.status.network == Network::Off;
                self.device.set_airplane(!is_off);
                self.look_at_status();
                self.draw_in(Duration::ZERO);
            }
            Action::Notice => self.draw_in(Duration::ZERO),
            Action::Choose(row, column) => self.act(|state| state.choose(row, column)),
            Action::Top(top) => self.act(|state| state.choose_top(top)),
            Action::Options(book) => self.act(|state| state.choose_long(book)),
            Action::Back => self.act(State::choose_back),
            Action::Quit => self.act(State::choose_quit),
            Action::Aside(side) => self.aside(side),
            Action::Controls => self.act(|state| state.with_pages(|pages| pages.toggle_controls())),
            Action::Contents => self.act(|state| open_over(state, Control::Contents)),
            Action::Text => self.act(|state| open_over(state, Control::Text)),
            Action::Set(change) => self.act(|state| {
                state.with_novel(|novel| {
                    let mut text = *novel.text();
                    change.change(&mut text);
                    novel.set_text(text);
                });
            }),
            // The first answer changes nothing.
            Action::Dismiss => self.act(|state| state.choose(0, 0)),
            Action::LastPage => self.act(|state| state.with_pages(|pages| pages.come_back())),
            Action::CancelTyping => self.type_in(Input::Cancel),
            Action::ListNext => self.go_through_list(true),
            Action::ListPrevious => self.go_through_list(false),
        }
    }

    // The screen.

    fn draw(&mut self) -> io::Result<()> {
        let listed = Listed::of(&self.session.state);
        let is_bare = self.is_bare();
        let mut scene = Scene {
            state: &self.session.state,
            pictures: &mut self.pictures,
            now: &self.now,
            words: self.words,
            list: self.lists.open(listed.clone()),
            strip: &mut self.strip,
            page: &mut self.page,
            is_told_to_wait: self.is_told_to_wait,
        };
        let mut paint = Painter::new(self.device.size(), &mut self.writer);
        let is_whole = screen::draw(&mut paint, &mut scene);
        self.pictures.tidy();
        if is_whole {
            (self.awaited, self.is_told_to_wait) = (None, false);
        } else {
            self.awaited.get_or_insert_with(Instant::now);
        }
        // Elsewhere the level is at the top of the screen.
        if let Some(level) = self.notice.filter(|_| is_bare) {
            status::low_battery(&mut paint, level, self.words);
        }
        let (canvas, places) = paint.finish();
        self.places = places;
        let was_read = self.listed == Listed::Reading;
        if is_whole {
            self.listed = listed;
        }
        let area = if self.is_lost {
            Some(canvas.bounds())
        } else {
            canvas.changed(&self.seen)
        };
        if let Some(area) = area {
            let refresh = self.refresh(area, was_read);
            self.device.show(&canvas, area, refresh)?;
            (self.seen, self.is_lost) = (canvas, false);
        }
        Ok(())
    }

    /// How the ink is to move for what changed.
    fn refresh(&mut self, area: Rect, was_read: bool) -> Refresh {
        let screen = self.seen.bounds();
        if self.is_lost {
            self.pages = 0;
            return Refresh::Clean;
        }
        if 2 * area.height < screen.height || 2 * area.width < screen.width {
            return Refresh::Part;
        }
        self.pages += 1;
        // A book is opened and closed on clean paper.
        if self.pages >= PAGES_BEFORE_CLEAN || was_read != (self.listed == Listed::Reading) {
            self.pages = 0;
            return Refresh::Clean;
        }
        Refresh::Page
    }
}

/// Opens this from the controls of a novel, whatever is over its page.
fn open_over(state: &mut State, control: Control) {
    state.with_novel(|novel| {
        if !matches!(novel.over(), Some(Over::Controls(_))) {
            novel.toggle_controls();
        }
        if novel.over().is_none() {
            novel.toggle_controls();
        }
        let column = novel.buttons().iter().position(|it| *it == control);
        if let Some(column) = column {
            novel.choose(0, column);
        }
    });
}

/// Goes to this share of the book, from the left of the slider.
fn seek(state: &mut State, share: f64) {
    let at = |count: usize, share: f64| (share * count.saturating_sub(1) as f64).round() as usize;
    state.with_pictures(|reading| {
        let share = if reading.goes_left() {
            1.0 - share
        } else {
            share
        };
        reading.seek_to(at(reading.spread_count(), share));
    });
    state.with_novel(|novel| {
        if let Some((_, count)) = novel.spreads() {
            novel.seek_to(at(count, share));
        }
    });
}
