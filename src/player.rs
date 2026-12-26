//! What the window shows of the playback, and what it asks of it.

use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QList, QString};
use hearth_controller::buttons::{Button, Device};
use hearth_controller::labels::Labels;
use hearth_controller::{Change, Hand};
use hearth_design::bridge::ffi::ButtonLabels;
use hearth_kit_ui::described::{Describe, Described, number};
use hearth_kit_ui::keys::Command;
use tracing::error;

use crate::bridge::player::ffi::{Button as ViewButton, Control as ViewControl, Player};
use crate::clock;
use crate::film::{Film, Height, Opened, Report};
use crate::language::Names;
use crate::playback::{self, Control, Offer, OpenList, Order, Playback, Touch};
use crate::source::{Following, NextVideo, Source, Tune};
use crate::thumbnails::{self, Event, Thumbnails};
use crate::tracks::{List, Purpose, Row, Tracks};

/// Stands for a position that there is none of.
const NOWHERE: f64 = -1.0;
/// Stands for a time that does not come.
const NEVER: i32 = -1;

/// Where the view finds the thumbnails, which each film has its own of.
pub type Shelf = Arc<Mutex<Arc<Thumbnails>>>;

pub struct PlayerRust {
    film: Film,
    names: Names,
    /// The controller that the hints show.
    hand: Hand,
    source: Option<Source>,
    next: Option<NextVideo>,
    /// Opens another episode.
    tune: Option<Tune>,
    /// Counts the films: what was looked for an earlier one is out of date.
    opened: u64,
    height: Height,
    /// Whether films can be drawn; `None` until the window has tried.
    drawable: Option<bool>,
    /// Those of the film that plays.
    thumbnails: Shelf,
    playback: Playback,
    title: QString,
    /// The film has a picture.
    visible: bool,
    failed: bool,
}

impl PlayerRust {
    /// `names` are those of the languages.
    pub fn new(film: Film, names: Names) -> Self {
        Self {
            film,
            names,
            hand: Hand::default(),
            source: None,
            next: None,
            tune: None,
            opened: 0,
            height: Height::default(),
            drawable: None,
            thumbnails: Shelf::default(),
            playback: Playback::default(),
            title: QString::default(),
            visible: false,
            failed: false,
        }
    }

    pub fn film(&self) -> &Film {
        &self.film
    }

    pub fn shelf(&self) -> &Shelf {
        &self.thumbnails
    }

    fn thumbnails(&self) -> Arc<Thumbnails> {
        Arc::clone(
            &self
                .thumbnails
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        )
    }

    /// Nothing plays any more.
    fn close(&mut self) {
        self.source = None;
        self.next = None;
        self.tune = None;
        self.opened += 1;
        self.playback = Playback::default();
        self.title = QString::default();
        self.visible = false;
        self.failed = false;
        *self
            .thumbnails
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Arc::default();
    }

    fn keep(&mut self, place: Option<f64>) {
        if let (Some(source), Some(place)) = (&mut self.source, place) {
            source.memory.keep(place);
        }
    }

    /// Keeps the place of a film that is left, unless only its credits are.
    fn remember_place(&mut self) {
        if !self.playback.is_watched() {
            let place = self.playback.place();
            self.keep(place);
        } else if let Some(source) = &mut self.source {
            source.memory.finish(self.playback.end());
        }
    }

    /// Keeps what the viewer has just chosen in a list.
    fn remember(&mut self) {
        let choice = self.playback.tracks().choice();
        if let Some(source) = &mut self.source
            && self.playback.is_open()
            && source.wishes.choice != *choice
        {
            source.wishes.choice.clone_from(choice);
            source.memory.choose(choice);
        }
    }

    fn now(&self) -> Duration {
        clock::now()
    }
}

impl Player {
    pub fn button_labels(&self) -> i32 {
        match self.rust().hand.labels {
            Labels::Position => ButtonLabels::Position,
            Labels::Xbox => ButtonLabels::Xbox,
            Labels::PlayStation => ButtonLabels::PlayStation,
            Labels::Nintendo => ButtonLabels::Nintendo,
            Labels::Remote => ButtonLabels::Remote,
        }
        .repr
    }

    pub fn confirms_right(&self) -> bool {
        self.rust().hand.confirms_right
    }

    pub fn take_hand(mut self: Pin<&mut Self>, hand: Hand) {
        self.as_mut().rust_mut().hand = hand;
        self.hand_changed();
    }

    pub fn title(&self) -> QString {
        self.rust().title.clone()
    }

    pub fn failed(&self) -> bool {
        self.rust().failed
    }

    pub fn visible(&self) -> bool {
        self.rust().visible
    }

    pub fn waiting(&self) -> bool {
        self.rust().playback.is_late()
    }

    pub fn live(&self) -> bool {
        let source = self.rust().source.as_ref();
        source.is_some_and(|source| source.tuner.is_some())
    }

    pub fn length(&self) -> f64 {
        self.rust().playback.length()
    }

    pub fn start(&self) -> f64 {
        self.rust().playback.start()
    }

    pub fn has_episodes(&self) -> bool {
        self.rust().playback.has_others() && !self.live()
    }

    pub fn current(&self) -> i32 {
        self.rust().playback.current().map_or(-1, number)
    }

    pub fn chosen(&self) -> i32 {
        self.rust().playback.chosen().map_or(-1, number)
    }

    pub fn behind(&self, position: f64) -> f64 {
        let behind = self.rust().playback.behind(position);
        behind.unwrap_or_default()
    }

    pub fn position(&self) -> f64 {
        self.rust().playback.position()
    }

    pub fn target(&self) -> f64 {
        self.rust().playback.target().unwrap_or(NOWHERE)
    }

    pub fn mark(&self) -> f64 {
        self.rust().playback.mark().unwrap_or(NOWHERE)
    }

    pub fn seekable(&self) -> bool {
        self.rust().playback.seekable()
    }

    pub fn paused(&self) -> bool {
        self.rust().playback.paused()
    }

    pub fn is_playing(&self) -> bool {
        self.rust().playback.is_playing()
    }

    pub fn ticking(&self) -> bool {
        self.rust().playback.ticking()
    }

    pub fn focus(&self) -> ViewControl {
        match self.rust().playback.focus() {
            None => ViewControl::NoControl,
            Some(Control::Bar) => ViewControl::Bar,
            Some(Control::SkipIntro) => ViewControl::SkipIntro,
            Some(Control::Restart) => ViewControl::Restart,
            Some(Control::Next) => ViewControl::Next,
            Some(Control::GoLive) => ViewControl::GoLive,
            Some(Control::Episodes) => ViewControl::Episodes,
            Some(Control::Channels) => ViewControl::Channels,
            Some(Control::Tracks(list)) => list_control(list),
        }
    }

    pub fn offer(&self) -> ViewControl {
        match self.rust().playback.offer() {
            None => ViewControl::NoControl,
            Some(Offer::SkipIntro) => ViewControl::SkipIntro,
            Some(Offer::Next(_)) => ViewControl::Next,
        }
    }

    pub fn declines(&self) -> bool {
        matches!(self.rust().playback.offer(), Some(Offer::Next(offer)) if offer.declines)
    }

    pub fn next_in(&self) -> i32 {
        match self.rust().playback.offer() {
            Some(Offer::Next(offer)) => offer
                .left
                .and_then(|left| i32::try_from(left).ok())
                .unwrap_or(NEVER),
            _ => NEVER,
        }
    }

    pub fn in_intro(&self) -> bool {
        self.rust().playback.is_in_intro()
    }

    pub fn has_next(&self) -> bool {
        self.rust().playback.has_next()
    }

    pub fn next_title(&self) -> QString {
        let next = self.rust().next.as_ref();
        next.map(|next| QString::from(&next.title))
            .unwrap_or_default()
    }

    pub fn next_still(&self) -> QString {
        let next = self.rust().next.as_ref();
        next.and_then(|next| next.still.as_ref())
            .map(QString::from)
            .unwrap_or_default()
    }

    pub fn list(&self) -> ViewControl {
        self.open_list()
            .map_or(ViewControl::NoControl, |open| list_control(open.list))
    }

    pub fn second_list(&self) -> bool {
        self.open_list()
            .is_some_and(|open| open.list == List::SecondSubtitles)
    }

    pub fn list_row(&self) -> i32 {
        self.open_list().map_or(0, |open| number(open.row))
    }

    pub fn list_count(&self) -> i32 {
        self.open_list()
            .map_or(0, |open| number(self.rust().playback.rows(open).len()))
    }

    fn open_list(&self) -> Option<OpenList> {
        self.rust().playback.open_list()
    }

    pub fn has_subtitles(&self) -> bool {
        self.rust().playback.tracks().has(List::Subtitles)
    }

    pub fn has_voices(&self) -> bool {
        self.rust().playback.tracks().has(List::Voices)
    }

    pub fn missing_voices(&self) -> QString {
        let state = self.rust();
        state
            .playback
            .tracks()
            .missing_voices()
            .map(|language| state.names.name(language).into())
            .unwrap_or_default()
    }

    pub fn list_row_at(&self, row: i32) -> Described {
        let state = self.rust();
        let mut described = Described::default();
        let Some(open) = state.playback.open_list() else {
            return described;
        };
        let rows = state.playback.rows(open);
        let Some(row) = usize::try_from(row).ok().and_then(|row| rows.get(row)) else {
            return described;
        };
        let tracks = state.playback.tracks();
        described.put("current", &tracks.is_current(open.list, *row));
        let track = match row {
            Row::NoSubtitles => {
                described.put("noSecond", &(open.list == List::SecondSubtitles));
                return described;
            }
            Row::SecondSubtitles => {
                described.put("second", &true);
                let second = tracks.second_track();
                described.put("chosen", &second.is_some());
                let language = second.and_then(|track| track.language.as_ref());
                let name = language.map(|it| state.names.name(it));
                described.put_text_if("language", name.as_deref());
                return described;
            }
            Row::ClearVoices => {
                described.put("clearVoices", &true);
                described.put("chosen", &tracks.has_clear_voices());
                return described;
            }
            Row::AllLanguages => {
                described.put("allLanguages", &true);
                return described;
            }
            Row::Track(track) => tracks.track(open.list, *track),
        };
        let Some(track) = track else {
            return described;
        };
        let language = track.language.as_ref().map(|it| state.names.name(it));
        described.put_text_if("language", language.as_deref());
        if language.is_none() || tracks.has_a_twin(open.list, track, &state.names) {
            described.put_text("title", &track.title);
        }
        described.put("original", &tracks.is_original(track));
        described.put("impaired", &(track.purpose == Purpose::Impaired));
        described.put("commentary", &(track.purpose == Purpose::Commentary));
        described.put("channels", &(track.channels as i32));
        described
    }

    pub fn scenes(&self) -> QList<f64> {
        self.rust().playback.scenes().iter().copied().collect()
    }

    pub fn thumbnail_count(&self) -> i32 {
        i32::try_from(self.rust().thumbnails().count()).unwrap_or(i32::MAX)
    }

    pub fn thumbnail_at(&self, position: f64) -> i32 {
        i32::try_from(thumbnails::index_at(position)).unwrap_or(i32::MAX)
    }

    pub fn has_thumbnail(&self, index: i32) -> bool {
        usize::try_from(index).is_ok_and(|index| self.rust().thumbnails().get(index).is_some())
    }

    pub fn scene_at(&self, position: f64) -> i32 {
        self.rust()
            .playback
            .scene(position)
            .and_then(|scene| i32::try_from(scene).ok())
            .unwrap_or_default()
    }

    pub fn clock(&self, seconds: f64) -> QString {
        playback::clock(seconds).into()
    }

    /// Follows the films, from the start on.
    pub fn follow_films(mut self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        let followed = self.as_mut().rust_mut().film.follow(move |report| {
            // Nothing is left to follow once the window has closed.
            let _ = thread.queue(move |player| player.follow(report));
        });
        if let Err(error) = followed {
            error!(%error, "no film can be played");
            self.set_drawable(false);
        }
    }

    /// Plays this from now on, once it can be drawn.
    pub fn play(mut self: Pin<&mut Self>, source: Source) {
        let mut state = self.as_mut().rust_mut();
        state.close();
        state.source = Some(source);
        self.as_mut().changed();
        self.as_mut().find_course();
        self.open();
    }

    /// Looks for the course of the film, which does not wait for it.
    fn find_course(mut self: Pin<&mut Self>) {
        let mut state = self.as_mut().rust_mut();
        let opened = state.opened;
        let find = state
            .source
            .as_mut()
            .and_then(|source| source.find_course.take());
        let Some(find) = find else {
            return;
        };
        let thread = self.qt_thread();
        thread::spawn(move || {
            let Following { course, next, tune } = find();
            // Nothing plays once the window has closed.
            let _ = thread.queue(move |mut player| {
                if player.rust().opened == opened {
                    let mut state = player.as_mut().rust_mut();
                    state.playback.follows(course);
                    state.next = next;
                    state.tune = tune;
                    player.as_mut().put_subtitles();
                    player.changed();
                }
            });
        });
    }

    /// Looks for what libmpv reads, before the film opens.
    fn find_reading(mut self: Pin<&mut Self>) {
        let mut state = self.as_mut().rust_mut();
        let opened = state.opened;
        let source = state.source.as_mut();
        let Some(find) = source.and_then(|source| source.find_reading.take()) else {
            return;
        };
        let thread = self.qt_thread();
        thread::spawn(move || {
            let reading = find();
            // Nothing plays once the window has closed.
            let _ = thread.queue(move |mut player| {
                let mut state = player.as_mut().rust_mut();
                if state.opened != opened {
                    return;
                }
                let Some(reading) = reading else {
                    player.fail();
                    return;
                };
                if let Some(source) = &mut state.source {
                    source.reading = Some(reading);
                }
                player.open();
            });
        });
    }

    pub fn set_drawable(mut self: Pin<&mut Self>, drawable: bool) {
        self.as_mut().rust_mut().drawable = Some(drawable);
        self.open();
    }

    /// The film stopped before its end. One of a server is opened again until it
    /// goes on.
    fn miss(mut self: Pin<&mut Self>) {
        let now = self.rust().now();
        let mut state = self.as_mut().rust_mut();
        let is_distant = state.source.as_ref().is_some_and(|it| it.file.is_none());
        let wait = is_distant.then(|| state.playback.misses(now)).flatten();
        let Some(wait) = wait else {
            return self.fail();
        };
        let opened = state.opened;
        self.as_mut().changed();
        let thread = self.qt_thread();
        thread::spawn(move || {
            thread::sleep(wait);
            // Nothing plays once the window has closed.
            let _ = thread.queue(move |player| {
                if player.rust().opened == opened {
                    player.open();
                }
            });
        });
    }

    fn open(self: Pin<&mut Self>) {
        if self.rust().source.is_none() {
            return;
        }
        match self.rust().drawable {
            None => return,
            Some(false) => {
                self.fail();
                return;
            }
            Some(true) => {}
        }
        let state = self.rust();
        let Some(source) = &state.source else {
            return;
        };
        let Some(reading) = &source.reading else {
            self.find_reading();
            return;
        };
        let film = &state.film;
        let place = state.playback.is_away().then(|| state.playback.position());
        let opened = film.size_subtitles(source.subtitles_size).and_then(|()| {
            film.open(
                &reading.location,
                &reading.subtitles,
                place.unwrap_or(source.start),
                source.tuner.is_some(),
            )
        });
        if let Err(error) = opened {
            error!(%error, "cannot open the film");
            self.fail();
        }
    }

    fn fail(mut self: Pin<&mut Self>) {
        let mut state = self.as_mut().rust_mut();
        let place = state.playback.place();
        state.keep(place);
        if let Some(source) = &mut state.source {
            source.memory.fail();
        }
        state.playback = Playback::default();
        state.visible = false;
        state.failed = true;
        if let Err(error) = state.film.obey(Order::Leave) {
            error!(%error, "the film did not stop");
        }
        self.changed();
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

    pub fn handle(self: Pin<&mut Self>, device: Device, change: Change) {
        self.act(|playback, now| match change {
            Change::Pressed(button) => playback.press(device, button, now),
            Change::Released(button) => playback.release(device, button, now),
        });
    }

    pub fn command(self: Pin<&mut Self>, command: Command) {
        self.act(|playback, now| playback.command(command, now));
    }

    pub fn touch_film(self: Pin<&mut Self>) {
        self.touch(Touch::Film);
    }

    pub fn touch_control(self: Pin<&mut Self>, control: ViewControl) {
        if let Some(control) = control.meaning() {
            self.touch(Touch::Control(control));
        }
    }

    pub fn touch_bar(self: Pin<&mut Self>, position: f64) {
        self.touch(Touch::Seek(position));
    }

    pub fn leave_bar(self: Pin<&mut Self>) {
        self.touch(Touch::SeekEnd);
    }

    pub fn cancel_bar(self: Pin<&mut Self>) {
        self.touch(Touch::SeekCancel);
    }

    pub fn touch_list(self: Pin<&mut Self>) {
        self.touch(Touch::Scroll);
    }

    pub fn touch_place(self: Pin<&mut Self>, place: i32) {
        let Ok(place) = usize::try_from(place) else {
            return;
        };
        let is_list = self.open_list().is_some();
        self.touch(if is_list {
            Touch::Row(place)
        } else {
            Touch::Dial(place)
        });
    }

    pub fn decline(self: Pin<&mut Self>) {
        self.touch(Touch::Decline);
    }

    pub fn touch_back(self: Pin<&mut Self>) {
        self.touch(Touch::Back);
    }

    fn touch(self: Pin<&mut Self>, touch: Touch) {
        self.act(|playback, now| playback.touch(touch, now));
    }

    /// Does something to the film. Between two videos, it is for neither.
    fn act(mut self: Pin<&mut Self>, act: impl FnOnce(&mut Playback, Duration) -> Vec<Order>) {
        if self.rust().source.is_none() {
            return;
        }
        let now = self.rust().now();
        let orders = act(&mut self.as_mut().rust_mut().playback, now);
        self.as_mut().rust_mut().remember();
        self.obey(orders);
    }

    pub fn suspend(mut self: Pin<&mut Self>) {
        self.as_mut().command(Command::Pause);
        let mut state = self.as_mut().rust_mut();
        // The application may be ended before it is shown again.
        if !state.playback.is_watched() {
            let place = state.playback.place();
            state.keep(place);
        }
    }

    /// What time alone changes over the film.
    fn shown(&self) -> impl PartialEq + use<> {
        (
            self.target(),
            self.focus(),
            self.list(),
            self.list_row(),
            self.chosen(),
            self.offer(),
            self.next_in(),
            // A channel goes on while it is paused.
            self.live().then(|| self.length() as i64),
        )
    }

    pub fn tick(mut self: Pin<&mut Self>) {
        let now = self.rust().now();
        let before = self.shown();
        let orders = self.as_mut().rust_mut().playback.tick(now);
        if !orders.is_empty() || before != self.shown() {
            self.obey(orders);
        }
    }

    fn obey(mut self: Pin<&mut Self>, orders: Vec<Order>) {
        for order in orders {
            if order.leaves() {
                self.as_mut().rust_mut().remember_place();
            }
            // It takes them once it is open again.
            let is_heard = order.leaves() || !self.rust().playback.is_away();
            if is_heard && let Err(error) = self.rust().film.obey(order) {
                error!(?order, %error, "the film did not obey");
                if matches!(order, Order::Seek(_)) {
                    self.as_mut().rust_mut().playback.refused();
                }
            }
            match order {
                Order::Leave => {
                    self.as_mut().rust_mut().close();
                    self.as_mut().left();
                }
                Order::Next => self.as_mut().go_on(),
                Order::Tune(place) => self.as_mut().tune(place),
                _ => {}
            }
        }
        let state = self.rust();
        let playback = &state.playback;
        state
            .thumbnails()
            .want(playback.target().unwrap_or(playback.position()));
        self.as_mut().put_subtitles();
        self.as_mut().position_changed();
        self.changed();
    }

    /// Leaves the film for the one that follows.
    fn go_on(mut self: Pin<&mut Self>) {
        let mut state = self.as_mut().rust_mut();
        let attended = state.playback.attended();
        let next = state.next.take();
        state.close();
        match next {
            Some(next) => (next.play)(attended),
            None => self.left(),
        }
    }

    /// Leaves the episode or the channel for another, or the channel for itself.
    fn tune(mut self: Pin<&mut Self>, place: usize) {
        let mut state = self.as_mut().rust_mut();
        let source = state.source.as_mut();
        let tuner = source.and_then(|source| source.tuner.take());
        let tune = tuner.map(|tuner| tuner.tune).or(state.tune.take());
        state.close();
        match tune {
            Some(tune) => tune(place),
            None => self.left(),
        }
    }

    fn put_subtitles(mut self: Pin<&mut Self>) {
        let playback = &self.rust().playback;
        let height = if playback.target().is_some() {
            Height::Hidden
        } else if playback.open_list().is_some() || playback.chosen().is_some() {
            Height::Top
        } else if playback.focus().is_some()
            || playback.paused()
            || matches!(playback.offer(), Some(Offer::Next(_)))
        {
            Height::Middle
        } else {
            Height::Bottom
        };
        if height == self.rust().height {
            return;
        }
        match self.rust().film.put_subtitles(height) {
            Ok(()) => self.as_mut().rust_mut().height = height,
            Err(error) => error!(%error, "the subtitles did not move"),
        }
    }

    fn make_thumbnails(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        let state = self.rust();
        let Some(source) = &state.source else {
            return;
        };
        let file = source.file.clone().map(thumbnails::of_file);
        let Some(open) = file.or_else(|| source.sheets.clone()) else {
            return;
        };
        let length = state.playback.length();
        let made = state.thumbnails().make(open, length, move |event| {
            // Nothing shows it once the window has closed.
            let _ = thread.queue(move |player| match event {
                Event::Opened => player.changed(),
                Event::Made(index) => {
                    player.thumbnail_made(i32::try_from(index).unwrap_or(i32::MAX));
                }
            });
        });
        if let Err(error) = made {
            error!(%error, "the seek bar has no thumbnails");
        }
    }

    fn begin(mut self: Pin<&mut Self>, mut film: Opened, now: Duration) {
        let mut state = self.as_mut().rust_mut();
        if state.playback.is_away() {
            let orders = state.playback.reopened();
            return self.obey(orders);
        }
        let Some(source) = &state.source else {
            return;
        };
        let reading = source.reading.as_ref();
        let known = reading.map_or(&[][..], |reading| &reading.subtitles);
        for track in &mut film.subtitles {
            let known = known
                .iter()
                .find(|known| track.file.as_ref() == Some(&known.location));
            if let Some(known) = known {
                known.describe(track);
            }
        }
        let tracks = Tracks::new(film.voices, film.subtitles, source.wishes.clone());
        let (start, title) = (source.start, source.title.clone());
        let dial = source.tuner.as_ref().map(|tuner| tuner.dial);
        state.title = title.unwrap_or(film.title).into();
        let orders = if let Some(dial) = dial {
            state.playback.tuned(dial, tracks, now)
        } else {
            state
                .playback
                .opened(start, film.seekable, film.scenes, tracks, now)
        };
        self.obey(orders);
    }

    fn follow(mut self: Pin<&mut Self>, report: Report) {
        // The film was left while the report was on its way.
        if self.rust().source.is_none() {
            return;
        }
        let now = self.rust().now();
        match report {
            Report::Opened(film) => self.begin(film, now),
            // What was received of it tells nothing of a channel.
            Report::Lasts(_) if self.live() => {}
            Report::Lasts(length) => {
                self.as_mut().rust_mut().playback.lasts(length);
                self.as_mut().make_thumbnails();
                self.changed();
            }
            Report::Keeps(kept) if self.live() => {
                self.as_mut().rust_mut().playback.keeps(kept, now);
                self.changed();
            }
            Report::Keeps(_) => {}
            Report::Reached(position) => {
                let before = (self.mark(), self.shown(), self.in_intro());
                let mut state = self.as_mut().rust_mut();
                state.playback.reached(position);
                let place = state.playback.due_place();
                state.keep(place);
                self.as_mut().position_changed();
                if before != (self.mark(), self.shown(), self.in_intro()) {
                    self.as_mut().put_subtitles();
                    self.changed();
                }
            }
            Report::Arrived => {
                let mut state = self.as_mut().rust_mut();
                state.playback.arrived(now);
                state.visible = true;
                self.as_mut().position_changed();
                self.changed();
            }
            Report::Starved(is_starved) => {
                self.as_mut().rust_mut().playback.starves(is_starved);
                self.changed();
            }
            Report::Ended => {
                if self.rust().playback.is_over() {
                    let mut state = self.as_mut().rust_mut();
                    let end = state.playback.end();
                    if let Some(source) = &mut state.source {
                        source.memory.finish(end);
                    }
                    if state.playback.goes_on() {
                        self.as_mut().go_on();
                    } else {
                        state.close();
                        self.as_mut().left();
                    }
                    self.changed();
                } else if let Some(order) = self.rust().playback.rejoin() {
                    self.obey(vec![order]);
                } else {
                    self.miss();
                }
            }
            Report::Failed => self.miss(),
        }
    }
}

fn list_control(list: List) -> ViewControl {
    match list {
        List::Subtitles | List::SecondSubtitles => ViewControl::Subtitles,
        List::Voices => ViewControl::Voices,
    }
}

impl ViewControl {
    fn meaning(self) -> Option<Control> {
        Some(match self {
            Self::Bar => Control::Bar,
            Self::SkipIntro => Control::SkipIntro,
            Self::Restart => Control::Restart,
            Self::Next => Control::Next,
            Self::GoLive => Control::GoLive,
            Self::Episodes => Control::Episodes,
            Self::Channels => Control::Channels,
            Self::Subtitles => Control::Tracks(List::Subtitles),
            Self::Voices => Control::Tracks(List::Voices),
            _ => return None,
        })
    }
}

impl ViewButton {
    /// The button of a controller that a key stands for.
    pub fn meaning(self) -> Option<Button> {
        match self {
            Self::Up => Some(Button::Up),
            Self::Down => Some(Button::Down),
            Self::Left => Some(Button::Left),
            Self::Right => Some(Button::Right),
            Self::Confirm => Some(Button::Confirm),
            Self::Back => Some(Button::Back),
            Self::Menu => Some(Button::Menu),
            _ => None,
        }
    }
}
