//! What the reader of a book sees and does, without Qt: the pages on the
//! screen, the way through them, and the controls over them.

use hearth_controller::buttons::{Button, Repeat};
use hearth_design::navigation::Direction;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::novel::text::{Sheets, Text};
use crate::shelf::{Book, Flow, Pages, Progress, Size};
use crate::spread::{self, Placed, Rect, Spreads};

const LEAST_ZOOM: f64 = 1.0;
const MOST_ZOOM: f64 = 4.0;
/// What a press of a trigger multiplies the zoom by: three make it almost three
/// times as large.
const ZOOM_STEP: f64 = 1.4;
/// What a direction moves of a page that is larger than the screen, as a share
/// of the screen.
const PAN_STEP: f64 = 0.2;
/// From one part of a large page to the next, this share of the screen stays.
const OVERLAP: f64 = 0.08;
/// A page this much higher than wide is a piece of a strip.
const STRIP_SHAPE: f64 = 2.4;
/// How wide a strip is, as a share of the height of the screen.
const STRIP_WIDTH: f64 = 0.9;
/// How many spreads a direction held for long goes through at once.
const LONG_STEP: usize = 5;

/// How the pages are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Display {
    One,
    Two,
    /// One under the other, without a gap.
    Strip,
}

/// What the reader chose for a series. Without a choice, the books decide.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Habit {
    pub display: Option<Display>,
    /// Whether the first page of a pair is on the right.
    pub right_to_left: Option<bool>,
    /// As [`spread::paired`].
    #[serde(default)]
    pub shifted: bool,
}

/// What the controls hold, from the first to the last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    /// Where the reader is in the book, over the others.
    Position,
    Previous,
    Next,
    Display,
    RightToLeft,
    Shift,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Wish {
    /// Keep where the reader is.
    Mark(Progress),
    Keep(Habit),
    /// Open the book after this one, or the one before.
    Open(Beside),
    Leave,
    /// Show that there is nothing further.
    Nudge(Direction),
    /// Bring this page to the top of the strip.
    Place(usize),
    /// Move the strip by most of a screen; down when true.
    Leap(bool),
    /// Lay out these parts of a novel on these sheets, in this order.
    Lay(Sheets, Vec<usize>),
    /// Lay out these parts as well, on the same sheets.
    LayRest(Sheets, Vec<usize>),
    KeepText(Text),
}

/// What is common to all that is read by pages, whatever they are made of.
pub trait Paged {
    fn book(&self) -> &Book;
    /// Tells whether there is a book before this one, and one after.
    fn link(&mut self, has_previous: bool, has_next: bool);
    fn take_wishes(&mut self) -> Vec<Wish>;

    fn press(&mut self, button: Button);
    /// A press that a button held down repeats.
    fn repeat(&mut self, repeat: Repeat);
    /// The button is up.
    fn release(&mut self, button: Button);
    /// The size of the view, and how many pixels of the screen there are in each of
    /// its own.
    fn resize(&mut self, screen: (f64, f64), density: f64);

    /// A finger touched what is over the pages, by its row and its column.
    fn choose(&mut self, row: usize, column: usize);
    /// Goes on, or back, to what a side of the screen stands for.
    fn go_aside(&mut self, right: bool);
    /// Turns a page.
    fn turn(&mut self, forward: bool);
    fn toggle_controls(&mut self);
    /// Goes straight to a spread.
    fn seek_to(&mut self, spread: usize);
    /// Back to the last page, from what comes after it.
    fn come_back(&mut self);
    /// Closes the book, from the controls or from its end: where only pages are
    /// shown, nothing that a finger does is meant to.
    fn leave(&mut self);
    /// From the end of the book.
    fn go_on(&mut self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Beside {
    Previous,
    Next,
}

#[derive(Debug)]
pub struct Reading {
    pub book: Book,
    pages: Pages,
    /// What the series tells.
    flow: Option<Flow>,
    habit: Habit,
    /// Whether two pages may be side by side without being asked for.
    pairs: bool,
    /// Whether there is a book before, and one after.
    has_previous: bool,
    has_next: bool,
    screen: (f64, f64),
    spreads: Spreads,
    spread: usize,
    /// The first page that is seen.
    page: usize,
    zoom: f64,
    /// Where the corner of the screen is on the enlarged spread.
    corner: (f64, f64),
    /// What has the focus while the controls are shown.
    controls: Option<Control>,
    /// The last page is turned.
    has_ended: bool,
    /// Which way the strip moves while a direction is held.
    heading: Option<bool>,
    /// Changes when the pages may have moved on the screen.
    edition: i32,
    wishes: Vec<Wish>,
}

impl Reading {
    /// Opens a book where it was left; at its start once it is finished.
    pub fn new(
        book: Book,
        pages: Pages,
        flow: Option<Flow>,
        habit: Habit,
        pairs: bool,
        screen: (f64, f64),
    ) -> Self {
        let last = pages.sizes.len().saturating_sub(1);
        let page = if book.progress.finished {
            0
        } else {
            book.progress.page.min(last)
        };
        let mut reading = Self {
            book,
            pages,
            flow,
            habit,
            pairs,
            has_previous: false,
            has_next: false,
            screen,
            spreads: Spreads::new(),
            spread: 0,
            page,
            zoom: LEAST_ZOOM,
            corner: (0.0, 0.0),
            controls: None,
            has_ended: false,
            heading: None,
            edition: 0,
            wishes: Vec::new(),
        };
        reading.arrange();
        reading.wishes.push(Wish::Place(page));
        // A book that is only opened stays as it was, unless that shows all of it.
        if reading.is_last_seen() {
            reading.mark();
        }
        reading
    }

    pub fn page_count(&self) -> usize {
        self.pages.sizes.len()
    }

    pub fn sizes(&self) -> &[Option<Size>] {
        &self.pages.sizes
    }

    pub fn page(&self) -> usize {
        self.page
    }

    pub fn spread_count(&self) -> usize {
        self.spreads.len()
    }

    pub fn spread(&self) -> usize {
        self.spread
    }

    /// The pages that are seen, but in a strip.
    pub fn seen(&self) -> &[usize] {
        self.spreads.get(self.spread).map_or(&[], Vec::as_slice)
    }

    /// The pages that are seen and those of the spreads that follow, up to so
    /// many, with their widths on the screen. Only those that are seen are as
    /// large as they are enlarged: large pages take a lot of memory.
    pub fn ahead(&self, spreads: usize) -> Vec<(usize, f64)> {
        let mut ahead = Vec::new();
        for spread in self.spread..=self.spread + spreads {
            let zoom = if spread == self.spread {
                self.zoom
            } else {
                1.0
            };
            let placed = self.placed(spread).into_iter();
            ahead.extend(placed.map(|Placed { page, at }| match self.display() {
                Display::Strip => (page, self.strip_width()),
                _ => (page, at.width * zoom),
            }));
        }
        ahead
    }

    /// As wide as a book that is held, unless it is enlarged.
    pub fn strip_width(&self) -> f64 {
        let (width, height) = self.screen;
        (STRIP_WIDTH * height * self.zoom).min(width).round()
    }

    /// A strip is never wider than the screen.
    fn most_zoom(&self) -> f64 {
        let (width, height) = self.screen;
        match self.display() {
            Display::Strip => (width / (STRIP_WIDTH * height)).clamp(LEAST_ZOOM, MOST_ZOOM),
            Display::One | Display::Two => MOST_ZOOM,
        }
    }

    /// Where each page of a spread is, before it is enlarged.
    pub fn placed(&self, spread: usize) -> Vec<Placed> {
        let pages = self.spreads.get(spread).map_or(&[][..], Vec::as_slice);
        spread::place(
            pages,
            &self.pages.sizes,
            self.is_right_to_left(),
            self.screen,
        )
    }

    pub fn zoom(&self) -> f64 {
        self.zoom
    }

    pub fn corner(&self) -> (f64, f64) {
        self.corner
    }

    pub fn control(&self) -> Option<Control> {
        self.controls
    }

    pub fn has_ended(&self) -> bool {
        self.has_ended
    }

    pub fn heading(&self) -> Option<bool> {
        self.heading
    }

    pub fn is_shifted(&self) -> bool {
        self.habit.shifted
    }

    pub fn is_right_to_left(&self) -> bool {
        let told = self.flow.or(self.pages.flow);
        self.habit
            .right_to_left
            .unwrap_or(told == Some(Flow::RightToLeft))
    }

    pub fn display(&self) -> Display {
        if let Some(display) = self.habit.display {
            return display;
        }
        let is_strip =
            self.flow.or(self.pages.flow) == Some(Flow::Down) || self.is_made_of_strips();
        if is_strip {
            Display::Strip
        } else if self.pairs && spread::has_room_for_two(self.screen) {
            Display::Two
        } else {
            Display::One
        }
    }

    /// Whether most of the pages are too high to be anything else.
    fn is_made_of_strips(&self) -> bool {
        let known = self.pages.sizes.iter().flatten();
        let high = known
            .clone()
            .filter(|size| f64::from(size.height) > STRIP_SHAPE * f64::from(size.width));
        2 * high.count() > known.count()
    }

    /// The controls that have something to do, but the first, in their order.
    pub fn buttons(&self) -> Vec<Control> {
        let display = self.display();
        [
            (Control::Previous, self.has_previous),
            (Control::Next, self.has_next),
            (Control::Display, true),
            (Control::RightToLeft, display != Display::Strip),
            (Control::Shift, display == Display::Two),
        ]
        .into_iter()
        .filter_map(|(control, is_there)| is_there.then_some(control))
        .collect()
    }

    /// Cuts the book in spreads anew, and stays on the same page.
    fn arrange(&mut self) {
        self.spreads = match self.display() {
            Display::Two => spread::paired(&self.pages.sizes, self.habit.shifted),
            Display::One | Display::Strip => spread::alone(self.page_count()),
        };
        self.spread = self.spread_of(self.page);
        self.zoom = self.zoom.min(self.most_zoom());
        self.keep_in_sight();
        self.edition = self.edition.wrapping_add(1);
    }

    pub fn edition(&self) -> i32 {
        self.edition
    }

    /// The page at the middle of the screen, and which point of it, as shares of
    /// its sides.
    fn middle(&self) -> Option<(usize, (f64, f64))> {
        let x = (self.corner.0 + self.screen.0 / 2.0) / self.zoom;
        let y = (self.corner.1 + self.screen.1 / 2.0) / self.zoom;
        let away = |at: &Rect| (at.x - x).max(x - at.x - at.width);
        let placed = self.placed(self.spread).into_iter();
        placed
            .min_by(|a, b| away(&a.at).total_cmp(&away(&b.at)))
            .map(|Placed { page, at }| (page, ((x - at.x) / at.width, (y - at.y) / at.height)))
    }

    /// Brings a point of a page of this spread to the middle of the screen.
    fn look_at(&mut self, page: usize, (x, y): (f64, f64)) {
        let placed = self.placed(self.spread);
        if let Some(Placed { at, .. }) = placed.iter().find(|it| it.page == page) {
            self.corner = (
                (at.x + x * at.width) * self.zoom - self.screen.0 / 2.0,
                (at.y + y * at.height) * self.zoom - self.screen.1 / 2.0,
            );
            self.keep_in_sight();
        }
    }

    fn spread_of(&self, page: usize) -> usize {
        let holds = |spread: &Vec<usize>| spread.contains(&page);
        self.spreads.iter().position(holds).unwrap_or_default()
    }

    /// The size of a page, once its picture is read. Tells whether it changes
    /// anything.
    pub fn learn(&mut self, page: usize, size: Size) -> bool {
        match self.pages.sizes.get_mut(page) {
            Some(known) if known.is_none() => {
                *known = Some(size);
                self.arrange();
                true
            }
            _ => false,
        }
    }

    fn is_last_seen(&self) -> bool {
        self.seen().last() == Some(&self.page_count().saturating_sub(1))
    }

    fn mark(&mut self) {
        let last = self.page_count().saturating_sub(1);
        let is_last = self.is_last_seen();
        self.book.progress = Progress {
            page: if is_last { last } else { self.page },
            finished: is_last,
            at: Some(Timestamp::now()),
            spot: None,
        };
        self.wishes.push(Wish::Mark(self.book.progress));
    }

    fn press_at_end(&mut self, button: Button) {
        match button {
            Button::Confirm | Button::Next => self.go_on(),
            Button::Back => self.wishes.push(Wish::Leave),
            Button::Up | Button::Previous => self.has_ended = false,
            Button::Left if !self.is_right_to_left() => self.has_ended = false,
            Button::Right if self.is_right_to_left() => self.has_ended = false,
            _ => {}
        }
    }

    fn press_pages(&mut self, button: Button) {
        let is_strip = self.display() == Display::Strip;
        match button {
            Button::Back => self.wishes.push(Wish::Leave),
            Button::Menu | Button::Context | Button::Action => self.toggle_controls(),
            Button::Confirm | Button::Next => self.go(true),
            Button::Previous => self.go(false),
            Button::LeftTrigger => self.set_zoom(self.zoom / ZOOM_STEP),
            Button::RightTrigger => self.set_zoom(self.zoom * ZOOM_STEP),
            Button::Up | Button::Down if is_strip => self.heading = Some(button == Button::Down),
            Button::Left if is_strip => self.go(false),
            Button::Right if is_strip => self.go(true),
            Button::Up | Button::Down if !self.is_enlarged() => self.toggle_controls(),
            Button::Up => self.pan(0.0, -PAN_STEP),
            Button::Down => self.pan(0.0, PAN_STEP),
            Button::Left => self.step(-1.0),
            Button::Right => self.step(1.0),
        }
    }

    fn is_enlarged(&self) -> bool {
        self.zoom > LEAST_ZOOM
    }

    /// Goes left or right: over a large page, and then to the next one.
    fn step(&mut self, side: f64) {
        let before = self.corner;
        if self.is_enlarged() {
            self.pan(side * PAN_STEP, 0.0);
        }
        if self.corner == before {
            self.turn((side > 0.0) != self.is_right_to_left());
        }
    }

    fn pan(&mut self, x: f64, y: f64) {
        self.drag(x * self.screen.0, y * self.screen.1);
    }

    /// Moves over a large page, by pixels of the screen.
    pub fn drag(&mut self, x: f64, y: f64) {
        self.corner.0 += x;
        self.corner.1 += y;
        self.keep_in_sight();
    }

    /// The corner that shows a spread as well as this one, without the black
    /// around it.
    fn within(&self, spread: usize, corner: (f64, f64)) -> (f64, f64) {
        let placed = self.placed(spread);
        let (Some(first), Some(last)) = (
            placed.iter().map(|it| it.at.x).reduce(f64::min),
            placed
                .iter()
                .map(|it| it.at.x + it.at.width)
                .reduce(f64::max),
        ) else {
            return (0.0, 0.0);
        };
        let top = placed[0].at.y;
        let bottom = top + placed[0].at.height;
        let axis = |corner: f64, from: f64, to: f64, screen: f64| {
            let (from, to) = (from * self.zoom, to * self.zoom);
            if to - from <= screen {
                (from + to - screen) / 2.0
            } else {
                corner.clamp(from, to - screen)
            }
        };
        (
            axis(corner.0, first, last, self.screen.0),
            axis(corner.1, top, bottom, self.screen.1),
        )
    }

    fn keep_in_sight(&mut self) {
        self.corner = self.within(self.spread, self.corner);
    }

    /// Whether a large page goes on further on the left, and on the right.
    pub fn goes_on(&self) -> (bool, bool) {
        let further = |way: f64| {
            let (x, y) = self.corner;
            (self.within(self.spread, (x + way, y)).0 - x).abs() > 0.5
        };
        (further(-1.0), further(1.0))
    }

    /// The parts of a spread that are read one after the other, each by its
    /// corner. There is only one unless it is enlarged.
    fn parts(&self, spread: usize) -> Vec<(f64, f64)> {
        let mut parts = Vec::new();
        for Placed { at, .. } in self.placed(spread) {
            let (width, height) = (at.width * self.zoom, at.height * self.zoom);
            let columns = stops(width, self.screen.0);
            let mut columns: Vec<f64> = columns.iter().map(|x| at.x * self.zoom + x).collect();
            if self.is_right_to_left() {
                columns.reverse();
            }
            for y in stops(height, self.screen.1) {
                for x in &columns {
                    let part = self.within(spread, (*x, at.y * self.zoom + y));
                    // Two pages that fit on the screen are read at once.
                    if parts.last() != Some(&part) {
                        parts.push(part);
                    }
                }
            }
        }
        parts
    }

    /// The part that is seen, or almost.
    fn part(&self, parts: &[(f64, f64)]) -> usize {
        let far = |part: &(f64, f64)| (part.0 - self.corner.0).hypot(part.1 - self.corner.1);
        let near = |(_, a): &(usize, &(f64, f64)), (_, b): &(usize, &(f64, f64))| {
            far(a).total_cmp(&far(b))
        };
        parts
            .iter()
            .enumerate()
            .min_by(near)
            .map_or(0, |(index, _)| index)
    }

    /// Where the corner of the screen is when a spread comes to be read.
    pub fn start(&self, spread: usize) -> (f64, f64) {
        self.parts(spread).first().copied().unwrap_or_default()
    }

    fn go_to_start(&mut self) {
        self.corner = self.start(self.spread);
    }

    /// Goes to what comes after what is seen, or before.
    pub fn go(&mut self, forward: bool) {
        if self.display() == Display::Strip {
            self.wishes.push(Wish::Leap(forward));
            return;
        }
        let parts = self.parts(self.spread);
        let part = self.part(&parts);
        let next = if forward {
            part.checked_add(1)
        } else {
            part.checked_sub(1)
        };
        match next.and_then(|next| parts.get(next)) {
            Some(corner) => self.corner = *corner,
            None => {
                self.turn(forward);
                if !forward && !self.has_ended {
                    self.corner = self.parts(self.spread).last().copied().unwrap_or_default();
                }
            }
        }
    }

    /// The side where the pages go.
    fn towards(&self, forward: bool) -> Direction {
        if forward == self.is_right_to_left() {
            Direction::Left
        } else {
            Direction::Right
        }
    }

    /// Shows a spread from its start.
    pub fn show(&mut self, spread: usize) {
        let Some(page) = self.spreads.get(spread).and_then(|pages| pages.first()) else {
            return;
        };
        if spread == self.spread {
            return;
        }
        (self.spread, self.page) = (spread, *page);
        self.go_to_start();
        self.mark();
    }

    /// The strip moved, and this page is now at its middle.
    pub fn see(&mut self, page: usize) {
        if self.display() == Display::Strip && page != self.page && page < self.page_count() {
            (self.spread, self.page) = (page, page);
            self.mark();
        }
    }

    /// The strip is at its end, and the reader goes on.
    pub fn end(&mut self) {
        self.heading = None;
        self.controls = None;
        self.has_ended = true;
    }

    pub fn set_zoom(&mut self, zoom: f64) {
        let middle = (self.screen.0 / 2.0, self.screen.1 / 2.0);
        self.zoom_at(zoom, middle);
    }

    /// Enlarges the pages, and keeps in its place what is under this point of
    /// the screen.
    pub fn zoom_at(&mut self, zoom: f64, (x, y): (f64, f64)) {
        let zoom = zoom.clamp(LEAST_ZOOM, self.most_zoom());
        // Not quite the size of the screen is nothing that anyone wants.
        let zoom = if zoom < 1.05 { LEAST_ZOOM } else { zoom };
        if zoom == self.zoom {
            return;
        }
        let ratio = zoom / self.zoom;
        let was_whole = !self.is_enlarged();
        self.zoom = zoom;
        self.corner = (
            (self.corner.0 + x) * ratio - x,
            (self.corner.1 + y) * ratio - y,
        );
        self.keep_in_sight();
        let is_middle = (x, y) == (self.screen.0 / 2.0, self.screen.1 / 2.0);
        if was_whole && is_middle {
            // With a controller, reading starts at the top of the first page.
            self.go_to_start();
        }
    }

    fn press_controls(&mut self, control: Control, button: Button, step: usize) {
        let buttons = self.buttons();
        let index = buttons.iter().position(|it| *it == control);
        match button {
            Button::Back | Button::Menu | Button::Context | Button::Action => self.controls = None,
            Button::Down if control == Control::Position => {
                // On what changes the pages, which any book has.
                self.controls = Some(Control::Display);
            }
            Button::Up if control != Control::Position => {
                self.controls = Some(Control::Position);
            }
            Button::Up | Button::Down => self.controls = None,
            Button::Left | Button::Right => {
                let is_right = button == Button::Right;
                match index {
                    None => self.seek(is_right != self.goes_left(), step),
                    Some(index) => {
                        let next = if is_right {
                            index.checked_add(1)
                        } else {
                            index.checked_sub(1)
                        };
                        if let Some(next) = next.and_then(|next| buttons.get(next)) {
                            self.controls = Some(*next);
                        }
                    }
                }
            }
            Button::Next => self.seek(true, LONG_STEP),
            Button::Previous => self.seek(false, LONG_STEP),
            Button::Confirm => self.act(control),
            Button::LeftTrigger | Button::RightTrigger => {}
        }
    }

    /// Whether the end of the book is on the left of the controls.
    pub fn goes_left(&self) -> bool {
        self.display() != Display::Strip && self.is_right_to_left()
    }

    fn seek(&mut self, forward: bool, step: usize) {
        let last = self.spreads.len().saturating_sub(1);
        let spread = if forward {
            (self.spread + step).min(last)
        } else {
            self.spread.saturating_sub(step)
        };
        self.seek_to(spread);
    }

    /// Does what a button of the controls is for.
    pub fn act(&mut self, control: Control) {
        if self.controls.is_none() || self.has_ended {
            return;
        }
        self.controls = Some(control);
        match control {
            Control::Position => self.controls = None,
            Control::Previous => self.wishes.push(Wish::Open(Beside::Previous)),
            Control::Next => self.wishes.push(Wish::Open(Beside::Next)),
            Control::Display => {
                self.habit.display = Some(match self.display() {
                    Display::One => Display::Two,
                    Display::Two => Display::Strip,
                    Display::Strip => Display::One,
                });
                self.zoom = LEAST_ZOOM;
                self.change_habit();
            }
            Control::RightToLeft => {
                self.habit.right_to_left = Some(!self.is_right_to_left());
                self.change_habit();
            }
            Control::Shift => {
                self.habit.shifted = !self.habit.shifted;
                self.change_habit();
            }
        }
    }

    fn change_habit(&mut self) {
        self.arrange();
        self.go_to_start();
        self.wishes.push(Wish::Place(self.page));
        self.wishes.push(Wish::Keep(self.habit));
    }
}

impl Paged for Reading {
    fn book(&self) -> &Book {
        &self.book
    }

    fn link(&mut self, has_previous: bool, has_next: bool) {
        (self.has_previous, self.has_next) = (has_previous, has_next);
    }

    fn choose(&mut self, _: usize, column: usize) {
        if self.has_ended {
            if column == 0 {
                self.go_on();
            } else {
                self.leave();
            }
        } else if let Some(control) = self.buttons().get(column) {
            self.act(*control);
        }
    }

    fn take_wishes(&mut self) -> Vec<Wish> {
        std::mem::take(&mut self.wishes)
    }

    fn press(&mut self, button: Button) {
        if self.has_ended {
            self.press_at_end(button);
        } else if let Some(control) = self.controls {
            self.press_controls(control, button, 1);
        } else {
            self.press_pages(button);
        }
    }

    fn repeat(&mut self, Repeat { button, long }: Repeat) {
        match self.controls {
            // Another book is only opened by a button that is pressed for it.
            _ if self.has_ended => {}
            Some(control) => {
                self.press_controls(control, button, if long { LONG_STEP } else { 1 });
            }
            _ => self.press(button),
        }
    }

    fn release(&mut self, button: Button) {
        if matches!(button, Button::Up | Button::Down) {
            self.heading = None;
        }
    }

    fn resize(&mut self, screen: (f64, f64), _: f64) {
        if self.screen == screen {
            return;
        }
        let middle = self.middle().filter(|_| self.is_enlarged());
        // The one that is seen, of two side by side.
        self.page = middle.map_or(self.page, |(page, _)| page);
        self.screen = screen;
        self.arrange();
        match middle {
            Some((page, point)) => self.look_at(page, point),
            None => self.go_to_start(),
        }
    }

    fn go_aside(&mut self, right: bool) {
        self.go(right != self.is_right_to_left());
    }

    fn turn(&mut self, forward: bool) {
        if forward {
            if self.spread + 1 < self.spreads.len() {
                self.show(self.spread + 1);
            } else {
                self.end();
            }
        } else if self.spread > 0 {
            self.show(self.spread - 1);
        } else {
            self.wishes.push(Wish::Nudge(self.towards(false)));
        }
    }

    fn toggle_controls(&mut self) {
        self.heading = None;
        self.controls = match self.controls {
            None if !self.has_ended => Some(Control::Position),
            _ => None,
        };
    }

    fn seek_to(&mut self, spread: usize) {
        self.show(spread.min(self.spreads.len().saturating_sub(1)));
        self.wishes.push(Wish::Place(self.page));
    }

    fn come_back(&mut self) {
        self.has_ended = false;
    }

    fn leave(&mut self) {
        if self.controls.is_some() || self.has_ended {
            self.wishes.push(Wish::Leave);
        }
    }

    fn go_on(&mut self) {
        self.wishes.push(if self.has_next {
            Wish::Open(Beside::Next)
        } else {
            Wish::Leave
        });
    }
}

/// Where to stop along a length to see all of it on the screen.
fn stops(length: f64, screen: f64) -> Vec<f64> {
    let way = length - screen;
    if way <= 0.0 {
        return vec![0.0];
    }
    let count = (way / (screen * (1.0 - OVERLAP))).ceil();
    (0..=count as u32)
        .map(|stop| f64::from(stop) * way / count)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::naming::Name;
    use crate::shelf::Key;

    const TELEVISION: (f64, f64) = (1920.0, 1080.0);
    const UPRIGHT: Size = Size {
        width: 1000,
        height: 1500,
    };

    fn read(count: usize, size: Size, flow: Option<Flow>, progress: Progress) -> Reading {
        let key = Key {
            shelf: 0,
            id: "book".to_owned(),
        };
        let book = Book {
            series: key.clone(),
            key,
            series_title: String::new(),
            name: Name::default(),
            is_novel: false,
            pages: count,
            progress,
            mark: None,
            left_here: None,
        };
        let pages = Pages {
            sizes: vec![Some(size); count],
            flow: None,
            version: None,
        };
        let mut reading = Reading::new(book, pages, flow, Habit::default(), true, TELEVISION);
        reading.take_wishes();
        reading
    }

    fn manga(count: usize) -> Reading {
        read(count, UPRIGHT, Some(Flow::RightToLeft), Progress::default())
    }

    fn last_mark(reading: &mut Reading) -> Option<(usize, bool)> {
        let wishes = reading.take_wishes().into_iter().rev();
        wishes
            .filter_map(|wish| match wish {
                Wish::Mark(progress) => Some((progress.page, progress.finished)),
                _ => None,
            })
            .next()
    }

    #[test]
    fn the_pages_of_a_manga_turn_to_the_left() {
        let mut manga = manga(6);
        assert_eq!(manga.display(), Display::Two);
        manga.press(Button::Left);
        assert_eq!(manga.seen(), [1, 2]);
        assert_eq!(last_mark(&mut manga), Some((1, false)));
        manga.press(Button::Confirm);
        assert_eq!(manga.seen(), [3, 4]);
        manga.press(Button::Right);
        assert_eq!(manga.seen(), [1, 2]);

        let mut comic = read(6, UPRIGHT, None, Progress::default());
        comic.press(Button::Right);
        assert_eq!(comic.seen(), [1, 2]);
    }

    #[test]
    fn a_book_is_finished_when_its_last_page_is_seen() {
        let mut manga = manga(5);
        manga.press(Button::Next);
        manga.press(Button::Next);
        assert_eq!(manga.seen(), [3, 4]);
        assert_eq!(last_mark(&mut manga), Some((4, true)));
        assert!(!manga.has_ended());
        manga.press(Button::Next);
        assert!(manga.has_ended());
        manga.press(Button::Right);
        assert!(!manga.has_ended());
        manga.press(Button::Left);
        manga.has_next = true;
        manga.press(Button::Confirm);
        assert_eq!(manga.take_wishes(), [Wish::Open(Beside::Next)]);
    }

    #[test]
    fn a_button_that_is_held_stops_at_the_end() {
        let mut manga = manga(4);
        manga.has_next = true;
        for _ in 0..50 {
            manga.repeat(Repeat {
                button: Button::Next,
                long: true,
            });
        }
        assert!(manga.has_ended());
        let wishes = manga.take_wishes();
        assert!(!wishes.contains(&Wish::Open(Beside::Next)) && !wishes.contains(&Wish::Leave));
    }

    #[test]
    fn a_book_opens_where_it_was_left() {
        let progress = |page, finished| Progress {
            page,
            finished,
            at: None,
            spot: None,
        };
        assert_eq!(read(6, UPRIGHT, None, progress(4, false)).seen(), [3, 4]);
        assert_eq!(read(6, UPRIGHT, None, progress(5, true)).seen(), [0]);
        // The book lost pages since.
        assert_eq!(read(6, UPRIGHT, None, progress(90, false)).seen(), [5]);
    }

    #[test]
    fn nothing_is_before_the_first_page() {
        let mut manga = manga(3);
        manga.press(Button::Right);
        assert_eq!(manga.take_wishes(), [Wish::Nudge(Direction::Right)]);
    }

    #[test]
    fn a_large_page_is_read_from_its_top_to_its_bottom() {
        let mut manga = manga(6);
        manga.press(Button::Left);
        manga.set_zoom(2.0);
        // The first page is the one on the right.
        let start = manga.corner();
        assert_eq!(start.1, 0.0);
        assert!(start.0 > 960.0);
        let mut corners = vec![start];
        while manga.spread() == 1 {
            manga.press(Button::Confirm);
            corners.push(manga.corner());
        }
        // Two stops for each page, then the next spread from its start.
        assert!(corners[1].0 == start.0 && corners[1].1 > 0.0, "{corners:?}");
        assert!(corners.len() > 4);
        assert_eq!(manga.corner(), start);
        assert_eq!(manga.zoom(), 2.0);
        // And back, to the end of the spread before.
        manga.press(Button::Previous);
        assert_eq!(manga.spread(), 1);
        assert_eq!(manga.corner(), corners[corners.len() - 2]);
    }

    #[test]
    fn directions_go_over_a_large_page_and_then_turn_it() {
        let mut comic = read(6, UPRIGHT, None, Progress::default());
        comic.press(Button::Right);
        comic.set_zoom(3.0);
        for _ in 0..40 {
            comic.press(Button::Right);
            if comic.spread() == 2 {
                break;
            }
        }
        assert_eq!(comic.spread(), 2);
        let corner = comic.corner();
        comic.press(Button::Up);
        assert_eq!(comic.corner(), corner);
        comic.press(Button::Down);
        assert!(comic.corner().1 > corner.1);
        comic.set_zoom(0.1);
        assert_eq!(comic.zoom(), 1.0);
        assert_eq!(comic.corner(), (0.0, 0.0));
    }

    #[test]
    fn a_pinch_keeps_what_is_under_the_fingers() {
        let mut comic = read(6, UPRIGHT, None, Progress::default());
        comic.press(Button::Right);
        let under = |comic: &Reading, x: f64, y: f64| {
            let (left, top) = comic.corner();
            ((left + x) / comic.zoom(), (top + y) / comic.zoom())
        };
        let before = under(&comic, 900.0, 500.0);
        comic.zoom_at(2.5, (900.0, 500.0));
        let after = under(&comic, 900.0, 500.0);
        assert!((before.0 - after.0).abs() < 1e-6 && (before.1 - after.1).abs() < 1e-6);
    }

    #[test]
    fn a_large_page_stays_where_it_is_when_the_screen_is_turned() {
        let mut comic = read(6, UPRIGHT, None, Progress::default());
        comic.press(Button::Right);
        comic.zoom_at(3.0, (1300.0, 800.0));
        let before = comic.middle();
        assert_eq!(before.map(|(page, _)| page), Some(2));
        comic.resize((1080.0, 1920.0), 1.0);
        assert_eq!(comic.seen(), [2]);
        comic.resize(TELEVISION, 1.0);
        assert_eq!(comic.seen(), [1, 2]);
        let point = |middle: Option<(usize, (f64, f64))>| middle.map(|(_, point)| point);
        let (Some(before), Some(after)) = (point(before), point(comic.middle())) else {
            panic!("no page is seen");
        };
        assert!((before.0 - after.0).abs() < 1e-6 && (before.1 - after.1).abs() < 1e-6);
    }

    #[test]
    fn a_large_page_tells_which_way_it_goes_on() {
        let mut comic = read(6, UPRIGHT, None, Progress::default());
        assert_eq!(comic.goes_on(), (false, false));
        comic.press(Button::Right);
        comic.set_zoom(3.0);
        assert_eq!(comic.goes_on(), (false, true));
        comic.drag(100.0, 0.0);
        assert_eq!(comic.goes_on(), (true, true));
        comic.drag(9000.0, 0.0);
        assert_eq!(comic.goes_on(), (true, false));
        // The one that comes next is seen from its start.
        let next = comic.start(2);
        comic.turn(true);
        assert_eq!(comic.corner(), next);
    }

    #[test]
    fn only_what_is_seen_is_read_enlarged() {
        let mut comic = read(6, UPRIGHT, Some(Flow::LeftToRight), Progress::default());
        comic.press(Button::Right);
        comic.set_zoom(3.0);
        let widths: Vec<_> = comic.ahead(1).iter().map(|(_, width)| *width).collect();
        assert_eq!(widths, [2160.0, 2160.0, 720.0, 720.0]);
    }

    #[test]
    fn a_strip_is_not_enlarged_past_the_sides_of_the_screen() {
        let tall = Size {
            width: 800,
            height: 9000,
        };
        let mut webtoon = read(4, tall, None, Progress::default());
        webtoon.set_zoom(4.0);
        assert_eq!(webtoon.strip_width(), 1920.0);
        webtoon.set_zoom(webtoon.zoom() / 1.2);
        assert_eq!(webtoon.strip_width(), 1600.0);
        // Upright, it has the whole width already.
        webtoon.resize((1080.0, 1920.0), 1.0);
        assert_eq!((webtoon.zoom(), webtoon.strip_width()), (1.0, 1080.0));
    }

    #[test]
    fn a_webtoon_is_a_strip() {
        let tall = Size {
            width: 800,
            height: 9000,
        };
        let mut webtoon = read(4, tall, Some(Flow::RightToLeft), Progress::default());
        assert_eq!(webtoon.display(), Display::Strip);
        webtoon.press(Button::Down);
        assert_eq!(webtoon.heading(), Some(true));
        webtoon.release(Button::Down);
        assert_eq!(webtoon.heading(), None);
        webtoon.press(Button::Confirm);
        assert_eq!(webtoon.take_wishes(), [Wish::Leap(true)]);
        webtoon.see(3);
        assert_eq!(last_mark(&mut webtoon), Some((3, true)));
        webtoon.see(3);
        assert!(webtoon.take_wishes().is_empty());
    }

    #[test]
    fn a_choice_keeps_the_page_and_is_kept() {
        let mut manga = manga(9);
        for _ in 0..2 {
            manga.press(Button::Next);
        }
        assert_eq!(manga.seen(), [3, 4]);
        manga.press(Button::Menu);
        manga.act(Control::Shift);
        assert_eq!(manga.seen(), [2, 3]);
        manga.take_wishes();
        manga.act(Control::Display);
        assert_eq!(manga.display(), Display::Strip);
        assert!(!manga.buttons().contains(&Control::Shift));
        let kept = Habit {
            display: Some(Display::Strip),
            right_to_left: None,
            shifted: true,
        };
        assert!(manga.take_wishes().contains(&Wish::Keep(kept)));
        manga.act(Control::Display);
        assert_eq!((manga.display(), manga.page()), (Display::One, 3));
    }

    #[test]
    fn the_slider_goes_the_way_of_the_pages() {
        let mut manga = manga(41);
        manga.press(Button::Menu);
        manga.press(Button::Left);
        assert_eq!(manga.spread(), 1);
        manga.repeat(Repeat {
            button: Button::Left,
            long: true,
        });
        assert_eq!(manga.spread(), 1 + LONG_STEP);
        manga.press(Button::Down);
        assert_eq!(manga.control(), Some(Control::Display));
        manga.press(Button::Right);
        assert_eq!(manga.control(), Some(Control::RightToLeft));
        manga.press(Button::Confirm);
        assert!(!manga.is_right_to_left());
        manga.press(Button::Back);
        assert_eq!(manga.control(), None);
        assert!(!manga.take_wishes().contains(&Wish::Leave));
    }

    #[test]
    fn a_page_learnt_late_moves_nothing_else() {
        let mut manga = manga(6);
        manga.pages.sizes = vec![None; 6];
        manga.arrange();
        manga.press(Button::Next);
        manga.press(Button::Next);
        assert_eq!(manga.seen(), [3, 4]);
        let wide = Size {
            width: 3000,
            height: 1500,
        };
        assert!(manga.learn(1, wide));
        assert!(manga.seen().contains(&3));
        assert!(!manga.learn(1, UPRIGHT));
    }

    #[test]
    fn a_held_tablet_shows_one_page_until_it_is_turned() {
        let mut comic = read(6, UPRIGHT, None, Progress::default());
        comic.press(Button::Right);
        comic.resize((800.0, 1280.0), 1.0);
        assert_eq!((comic.display(), comic.seen()), (Display::One, &[1][..]));
        comic.press(Button::Right);
        comic.resize(TELEVISION, 1.0);
        assert_eq!(comic.seen(), [1, 2]);
    }
}
