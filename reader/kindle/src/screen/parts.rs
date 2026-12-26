//! What several screens have.

use hearth_ink::canvas::{BLACK, Rect, WHITE};
use hearth_ink::text::Align;
use hearth_reader_core::gallery::Subject;
use hearth_reader_core::naming::Name;
use hearth_reader_core::reading::Beside;
use hearth_reader_core::shelf::{Book, Cover, Key, Series};
use hearth_reader_core::state::Notice;

use super::{List, Scene};
use crate::action::{Action, Side};
use crate::paint::{BUTTON, EDGE, FADED, Painter, Pill, SIDE, Size};
use crate::pictures::{Fit, Seen, Wanted};
use crate::status;
use crate::words::Words;

/// How far from the bottom of the screen the last buttons are.
const FOOT: i32 = 44;
/// How many cards are side by side.
pub const COLUMNS: usize = 4;
/// The size of their covers, and the space between them.
const COVER: (i32, i32) = (258, 366);
const GAP: i32 = 31;

/// A white sheet over a part of a page, with a line where it ends.
pub fn sheet(paint: &mut Painter<'_, Action>, rect: Rect) {
    paint.canvas.fill(rect, WHITE);
    let edge = paint.px(EDGE).max(1);
    let line = if rect.y == 0 {
        rect.bottom() - edge
    } else {
        rect.y
    };
    paint
        .canvas
        .fill(Rect::new(rect.x, line, rect.width, edge), BLACK);
    paint.answer(rect, Action::Nothing);
}

/// Where the parts of a list start, over [`pages`].
pub fn foot(paint: &Painter<'_, Action>) -> i32 {
    paint.canvas.bounds().bottom() - paint.px(FOOT + BUTTON)
}

/// What goes through a list that does not fit on the screen.
pub fn pages(paint: &mut Painter<'_, Action>, list: List, words: &Words) {
    if list.parts < 2 {
        return;
    }
    let (top, screen) = (foot(paint), paint.canvas.bounds());
    let icon = |name| Pill {
        icon: Some(name),
        ..Pill::default()
    };
    if list.at > 0 {
        let left = paint.px(SIDE);
        paint.pill((left, top), icon("caret-left"), Action::ListPrevious);
    }
    if list.at + 1 < list.parts {
        let left = screen.right() - paint.px(SIDE + BUTTON);
        paint.pill((left, top), icon("caret-right"), Action::ListNext);
    }
    let line = paint.look(Size::Caption, FADED).line;
    let top = top + (paint.px(BUTTON) - line) / 2;
    let place = Rect::new(0, top, screen.width, line);
    let text = words.place(list.at + 1, list.parts);
    paint.line(&text, Size::Caption, FADED, place, Align::Middle);
}

pub const fn label(label: &str, is_on: bool) -> Pill<'_> {
    Pill {
        icon: None,
        label: Some(label),
        is_on,
    }
}

/// The space between buttons that are side by side, or one over the other.
const BETWEEN: i32 = 18;

/// The buttons that fit side by side, and those that go under them.
fn rows_of_pills<'a, 'b>(
    paint: &mut Painter<'_, Action>,
    pills: &'b [(Pill<'a>, Action)],
) -> Vec<&'b [(Pill<'a>, Action)]> {
    let room = paint.canvas.bounds().width - 2 * paint.px(SIDE);
    let gap = paint.px(BETWEEN);
    let (mut rows, mut start, mut used) = (Vec::new(), 0, 0);
    for (at, (pill, _)) in pills.iter().enumerate() {
        let width = paint.pill_width(*pill);
        if at > start && used + gap + width > room {
            rows.push(&pills[start..at]);
            (start, used) = (at, width);
        } else {
            used += width + if at > start { gap } else { 0 };
        }
    }
    rows.push(&pills[start..]);
    rows
}

pub fn height_of_pills(paint: &mut Painter<'_, Action>, pills: &[(Pill<'_>, Action)]) -> i32 {
    let rows = rows_of_pills(paint, pills).len() as i32;
    rows * paint.px(BUTTON + BETWEEN) - paint.px(BETWEEN)
}

/// Buttons in the middle of the screen, over as many lines as they need.
pub fn row_of_pills(paint: &mut Painter<'_, Action>, mut top: i32, pills: &[(Pill<'_>, Action)]) {
    let gap = paint.px(BETWEEN);
    for row in rows_of_pills(paint, pills) {
        let widths: i32 = row.iter().map(|(pill, _)| paint.pill_width(*pill)).sum();
        let gaps = gap * (row.len() as i32 - 1);
        let mut left = (paint.canvas.bounds().width - widths - gaps) / 2;
        for (pill, action) in row {
            left = paint.pill((left, top), *pill, *action).right() + gap;
        }
        top += paint.px(BUTTON) + gap;
    }
}

/// The sides of a page turn it, and its middle shows the controls.
pub fn turns(paint: &mut Painter<'_, Action>) {
    let screen = paint.canvas.bounds();
    let side = screen.width * 3 / 10;
    paint.answer(screen, Action::Controls);
    let left = Rect::new(0, 0, side, screen.height);
    paint.answer(left, Action::Aside(Side::Left));
    let right = Rect::new(screen.width - side, 0, side, screen.height);
    paint.answer(right, Action::Aside(Side::Right));
}

/// What closes the book that is read, and the status.
pub fn reading_head(paint: &mut Painter<'_, Action>, scene: &Scene<'_>) {
    let width = paint.canvas.bounds().width;
    let rect = Rect::new(0, 0, width, paint.px(status::UNDER + 36));
    sheet(paint, rect);
    let close = Pill {
        icon: Some("x"),
        label: Some(scene.words.close),
        is_on: false,
    };
    let place = (paint.px(SIDE), paint.px(20));
    paint.pill(place, close, Action::Back);
    status::button(paint, scene.now, scene.words);
}

pub fn title_of(book: &Book, words: &Words) -> String {
    let name = words.volume(&book.name);
    if name.is_empty() || name == book.series_title {
        book.series_title.clone()
    } else {
        format!("{} · {name}", book.series_title)
    }
}

/// What comes after the last page.
pub fn end(paint: &mut Painter<'_, Action>, scene: &mut Scene<'_>, name: &Name) {
    let words = scene.words;
    let last_page = Pill {
        icon: Some("caret-left"),
        label: Some(words.back),
        is_on: false,
    };
    let screen = paint.canvas.bounds();
    let side = paint.px(SIDE);
    paint.pill((side, paint.px(20)), last_page, Action::LastPage);
    status::button(paint, scene.now, words);
    let width = screen.width - 2 * side;
    let mut top = paint.px(330);
    let title = paint.look(Size::Heading, BLACK).line;
    let place = Rect::new(side, top, width, title);
    let text = words.end_of(&words.volume(name));
    paint.line(&text, Size::Heading, BLACK, place, Align::Middle);
    top += title + paint.px(56);
    let mut buttons = Vec::new();
    if let Some(next) = scene.state.beside(Beside::Next) {
        let place = Rect::new(
            (screen.width - paint.px(330)) / 2,
            top,
            paint.px(330),
            paint.px(489),
        );
        let seen = cover_of(scene, &next.key, Cover::Book(next.key.id.clone()), place);
        paint.cover(place, &seen);
        paint.answer(place, Action::Choose(0, 0));
        top = place.bottom() + paint.px(24);
        let line = paint.look(Size::Body, FADED).line;
        let place = Rect::new(side, top, width, line);
        paint.line(
            &words.volume(&next.name),
            Size::Body,
            FADED,
            place,
            Align::Middle,
        );
        top += line + paint.px(56);
        let read_on = Pill {
            icon: Some("book-open"),
            label: Some(words.read_on),
            is_on: true,
        };
        buttons.push((read_on, Action::Choose(0, 0)));
    }
    let is_only = buttons.is_empty();
    buttons.push((label(words.close_book, is_only), Action::Choose(0, 1)));
    row_of_pills(paint, top, &buttons);
}

/// The way back and the status, over a page that is not the home screen. Tells
/// where the page starts.
pub fn head(paint: &mut Painter<'_, Action>, scene: &Scene<'_>, title: &str) -> i32 {
    status::button(paint, scene.now, scene.words);
    let back = Pill {
        icon: Some("caret-left"),
        label: Some(scene.words.back),
        is_on: false,
    };
    let top = paint.px(20);
    let left = paint.px(SIDE);
    let pill = paint.pill((left, top), back, Action::Back);
    if title.is_empty() {
        return pill.bottom() + paint.px(44);
    }
    let width = paint.canvas.bounds().width - 2 * left;
    let place = Rect::new(left, pill.bottom() + paint.px(36), width, paint.px(76));
    paint.line(title, Size::Title, BLACK, place, Align::Left);
    place.bottom() + paint.px(28)
}

/// A line in the middle of the screen, in place of what is not there.
pub fn alone(paint: &mut Painter<'_, Action>, text: &str) {
    let screen = paint.canvas.bounds();
    let line = paint.look(Size::Body, FADED).line;
    let place = Rect::new(0, (screen.height - line) / 2, screen.width, line);
    paint.line(text, Size::Body, FADED, place, Align::Middle);
}

pub fn cover_of(scene: &mut Scene<'_>, key: &Key, cover: Cover, place: Rect) -> Seen {
    let subject = Subject::Cover(key.shelf, cover);
    let fit = Fit::Within(place.width.max(1) as u32, place.height.max(1) as u32);
    scene.pictures.get(Wanted { subject, fit })
}

/// How much of a book is read, from 0 to 1, if it is started.
pub fn read(book: &Book) -> Option<f64> {
    let last = book.pages.checked_sub(1).filter(|last| *last > 0)?;
    let is_started = book.progress.is_started();
    is_started.then(|| (book.progress.page as f64 / last as f64).min(1.0))
}

/// Where the reader is in a book, if it is started.
pub fn place_in(book: &Book, words: &Words) -> Option<String> {
    let share = read(book)?;
    Some(if book.is_novel {
        words.percent((share * 100.0) as u8)
    } else {
        words.place(book.progress.page + 1, book.pages)
    })
}

/// A cover and what is under it.
pub enum Card<'a> {
    Book(&'a Book),
    /// With what is told of it.
    Series(&'a Series, String),
    /// Opens all the others.
    More,
}

/// The place of a card among those of its row, from the top of its cover.
pub fn card_place(paint: &Painter<'_, Action>, column: usize, top: i32) -> Rect {
    let step = paint.px(COVER.0) + paint.px(GAP);
    let left = paint.px(SIDE) + step * column as i32;
    Rect::new(left, top, paint.px(COVER.0), paint.px(COVER.1))
}

/// Its title goes over so many `lines` at most, with what is told of it.
pub fn card(
    paint: &mut Painter<'_, Action>,
    scene: &mut Scene<'_>,
    place: Rect,
    card: &Card<'_>,
    lines: i32,
    action: Action,
) {
    let words = scene.words;
    let line = paint.look(Size::Caption, BLACK).line;
    let mut top = place.bottom() + paint.px(12);
    let (title, detail) = match card {
        Card::More => {
            paint.cover(place, &Seen::Awaited);
            let label = Rect::new(
                place.x,
                place.y + (place.height - line) / 2,
                place.width,
                line,
            );
            paint.line(words.see_all, Size::Caption, BLACK, label, Align::Middle);
            paint.answer(place, action);
            return;
        }
        Card::Book(book) => {
            let seen = cover_of(scene, &book.key, Cover::Book(book.key.id.clone()), place);
            paint.cover(place, &seen);
            if let Some(share) = read(book) {
                paint.bar((place.x, place.bottom() + paint.px(14)), place.width, share);
                top += paint.px(24);
            }
            (&book.series_title, words.volume(&book.name))
        }
        Card::Series(series, detail) => {
            let cover = Cover::Series(series.key.id.clone());
            let seen = cover_of(scene, &series.key, cover, place);
            paint.cover(place, &seen);
            (&series.title, detail.clone())
        }
    };
    let has_detail = !detail.is_empty() && detail != *title;
    let room = Rect::new(place.x, top, place.width, line * lines);
    let title_room = if has_detail && lines > 1 {
        Rect::new(room.x, room.y, room.width, room.height - line)
    } else {
        room
    };
    let used = paint.text(title, Size::Caption, BLACK, title_room);
    if has_detail && lines > 1 {
        let place = Rect::new(room.x, top + used, room.width, line);
        paint.line(&detail, Size::Caption, FADED, place, Align::Left);
    }
    let whole = Rect::new(place.x, place.y, place.width, room.bottom() - place.y);
    paint.answer(whole, action);
}

/// What is wrong, and what the reader can do about it.
pub struct Trouble {
    pub title: String,
    pub detail: &'static str,
    pub answer: &'static str,
}

/// Of the `server` of this name, when there are several.
pub fn trouble(notice: Notice, server: Option<&str>, words: &Words) -> Trouble {
    match notice {
        Notice::Unreachable => Trouble {
            title: server.map_or(words.unreachable.to_owned(), |it| {
                words.unreachable_named(it)
            }),
            detail: words.check_server,
            answer: words.try_again,
        },
        Notice::SignInAgain => Trouble {
            title: server.map_or(words.sign_in_again.to_owned(), |it| {
                words.sign_in_again_to(it)
            }),
            detail: "",
            answer: words.sign_in,
        },
        Notice::Failed => Trouble {
            title: words.went_wrong.to_owned(),
            detail: "",
            answer: words.try_again,
        },
    }
}

/// Something that can be chosen between two rules, with what is told of it.
/// Returns where it ends.
pub fn entry(
    paint: &mut Painter<'_, Action>,
    top: i32,
    (title, detail): (&str, &str),
    (answer, action): (&str, Action),
) -> i32 {
    let side = paint.px(SIDE);
    let width = paint.canvas.bounds().width - 2 * side;
    paint.rule(Rect::new(side, top, width, 0));
    let pill = label(answer, false);
    let right = side + width - paint.pill_width(pill);
    let line = paint.look(Size::Body, BLACK).line;
    let text = right - paint.px(36) - side;
    let place = Rect::new(side, top + paint.px(32), text, line);
    paint.line(title, Size::Body, BLACK, place, Align::Left);
    let caption = paint.look(Size::Caption, FADED).line;
    let place = Rect::new(side, place.bottom() + paint.px(4), text, 3 * caption);
    let used = paint.text(detail, Size::Caption, FADED, place);
    let bottom = place.y + used + paint.px(32);
    let middle = (top + bottom - paint.px(BUTTON)) / 2;
    paint.pill((right, middle), pill, action);
    paint.rule(Rect::new(side, bottom, width, 0));
    bottom
}
