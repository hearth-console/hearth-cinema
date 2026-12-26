//! What each screen shows.

mod comic;
mod dialog;
mod grid;
mod home;
pub mod keyboard;
mod novel;
mod parts;
mod series;
mod servers;
mod settings;

use hearth_ink::canvas::{BLACK, Canvas, Rect};
use hearth_ink::text::Align;
use hearth_reader_core::state::{Page, State};

use crate::action::Action;
use crate::paint::{BUTTON, Painter, Size};
use crate::pictures::Pictures;
use crate::status::{self, Now};
use crate::words::Words;

pub use comic::Strip;

/// All that a screen shows.
pub struct Scene<'a> {
    pub state: &'a State,
    pub pictures: &'a mut Pictures,
    pub now: &'a Now,
    pub words: &'static Words,
    /// Which part is seen of the list on this page.
    pub list: &'a mut List,
    pub strip: &'a mut Strip,
    /// The last page that was whole, without what is over it.
    pub page: &'a mut Canvas,
    /// Whether the reader is told that the next one is awaited.
    pub is_told_to_wait: bool,
}

impl Scene<'_> {
    /// The page is drawn, and what is over it comes next. The last one stays until
    /// this one is whole.
    fn settle(&mut self, paint: &mut Painter<'_, Action>, is_whole: bool) {
        if is_whole {
            self.page.clone_from(&paint.canvas);
            return;
        }
        paint.canvas.clone_from(self.page);
        if self.is_told_to_wait {
            loading(paint, self.words);
        }
    }
}

/// The part that is seen, from 0, of a list that does not fit on the screen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct List {
    pub at: usize,
    /// How many there are, once it was drawn.
    pub parts: usize,
}

impl List {
    /// It was not seen yet, and starts at this part.
    fn open_at(&mut self, part: usize) {
        if self.parts == 0 {
            self.at = part;
        }
    }

    /// Tells how many are to be seen, of which so many fit, and stays within them.
    fn cut(&mut self, count: usize, seen: usize) {
        self.parts = count.div_ceil(seen.max(1)).max(1);
        self.at = self.at.min(self.parts - 1);
    }

    pub fn go(&mut self, forward: bool) {
        self.at = if forward {
            (self.at + 1).min(self.parts.saturating_sub(1))
        } else {
            self.at.saturating_sub(1)
        };
    }
}

/// Draws the page that is open and all that is over it. False while the page of a
/// book is awaited.
pub fn draw(paint: &mut Painter<'_, Action>, scene: &mut Scene<'_>) -> bool {
    let is_whole = match scene.state.page() {
        Page::Reading if scene.state.novel().is_some() => novel::draw(paint, scene),
        Page::Reading => comic::draw(paint, scene),
        page => {
            match page {
                Page::Home | Page::Reading => home::draw(paint, scene),
                Page::Grid => grid::draw(paint, scene),
                Page::Series => series::draw(paint, scene),
                Page::Asking => keyboard::draw(paint, scene),
                Page::Settings => settings::draw(paint, scene),
                Page::Servers => servers::draw(paint, scene),
            }
            scene.settle(paint, true);
            true
        }
    };
    if scene.state.is_opening() {
        opening(paint, scene.words);
    }
    if scene.now.is_open {
        status::card(paint, scene.now, scene.words);
    }
    dialog::draw(paint, scene);
    is_whole
}

/// Said over a page while the next one is awaited.
fn loading(paint: &mut Painter<'_, Action>, words: &Words) {
    let width = paint.width(words.loading, Size::Body) + 2 * paint.px(40);
    let screen = paint.canvas.bounds();
    let rect = Rect::new(
        (screen.width - width) / 2,
        (screen.height - paint.px(BUTTON)) / 2,
        width,
        paint.px(BUTTON),
    );
    paint.frame(rect, false);
    let line = Rect::new(rect.x + paint.px(40), rect.y, width, rect.height);
    paint.middle_line(words.loading, Size::Body, BLACK, line);
}

/// A book is about to be read, unless the reader gives it up.
fn opening(paint: &mut Painter<'_, Action>, words: &Words) {
    let screen = paint.canvas.bounds();
    paint.answer(screen, Action::Nothing);
    let (width, height) = (paint.px(640), paint.px(300));
    let card = Rect::new(
        (screen.width - width) / 2,
        (screen.height - height) / 2,
        width,
        height,
    );
    paint.card(card);
    let line = paint.look(Size::Body, BLACK).line;
    let row = Rect::new(card.x, card.y + paint.px(56), width, line);
    paint.line(words.loading, Size::Body, BLACK, row, Align::Middle);
    let cancel = parts::label(words.cancel, false);
    let left = (screen.width - paint.pill_width(cancel)) / 2;
    let top = card.bottom() - paint.px(48 + BUTTON);
    paint.pill((left, top), cancel, Action::Back);
}
