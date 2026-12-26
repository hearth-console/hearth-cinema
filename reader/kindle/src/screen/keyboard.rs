//! What the reader types, and the keyboard under it.

use hearth_design::text_entry::{COLUMNS, Key, Placed, ROWS, Shift, TextEntry};
use hearth_ink::canvas::{BLACK, Rect, WHITE};
use hearth_ink::text::Align;
use hearth_reader_core::server::Kind;
use hearth_reader_core::state::{Asking, Question, Trouble};

use super::Scene;
use crate::action::Action;
use crate::paint::{FADED, Painter, Pill, SIDE, Size};
use crate::status;
use crate::words::Words;

/// The space at its sides, under it, and the height of a row of keys.
const AROUND: i32 = 20;
const KEY: i32 = 132;

/// Where the keyboard is on a screen of this size.
pub fn place((width, height): (u16, u16)) -> Rect {
    let (width, height) = (i32::from(width), i32::from(height));
    let around = AROUND * width / crate::paint::DRAWN_FOR;
    let keys = KEY * width / crate::paint::DRAWN_FOR * i32::from(ROWS);
    Rect::new(around, height - around - keys, width - 2 * around, keys)
}

fn title(question: Question, words: &Words) -> &'static str {
    match question {
        Question::Address => words.ask_address,
        Question::Name => words.ask_name,
        Question::Password => words.ask_password,
        Question::Search => words.search,
        Question::ServerName => words.ask_server_name,
    }
}

fn detail(asking: &Asking, words: &Words) -> String {
    if asking.is_waiting() {
        return words.connecting.to_owned();
    }
    let trouble = asking.trouble.map(|trouble| match trouble {
        Trouble::Unreachable => words.no_answer,
        Trouble::Untrusted => words.untrusted,
        Trouble::NoServer => words.no_server,
        Trouble::TooOld => words.too_old,
        Trouble::Refused => words.wrong_password,
        Trouble::Failed => words.server_failed,
    });
    if let Some(trouble) = trouble {
        return trouble.to_owned();
    }
    match asking.question {
        Question::Address => words.address_detail.to_owned(),
        Question::Name => {
            let server = asking.server().map_or("", Kind::name);
            words.name_on(server, asking.server().is_some_and(Kind::is_by_mail))
        }
        Question::Password | Question::Search | Question::ServerName => String::new(),
    }
}

pub fn draw(paint: &mut Painter<'_, Action>, scene: &mut Scene<'_>) {
    let words = scene.words;
    let Some(asking) = scene.state.asking() else {
        return;
    };
    status::button(paint, scene.now, words);
    let side = paint.px(SIDE);
    let width = paint.canvas.bounds().width - 2 * side;
    let cancel = Pill {
        icon: Some("x"),
        label: Some(words.cancel),
        is_on: false,
    };
    paint.pill((side, paint.px(20)), cancel, Action::CancelTyping);
    let line = paint.look(Size::Title, BLACK).line;
    let mut row = Rect::new(side, paint.px(180), width, 2 * line);
    row.y += paint.text(title(asking.question, words), Size::Title, BLACK, row) + paint.px(20);
    row.height = 3 * paint.look(Size::Body, FADED).line;
    let is_wrong = asking.trouble.is_some() && !asking.is_waiting();
    let shade = if is_wrong { BLACK } else { FADED };
    paint.text(&detail(asking, words), Size::Body, shade, row);
    row.y += row.height + paint.px(20);
    row.height = paint.px(110);
    field(paint, &asking.entry, row);
    let size = (
        paint.canvas.bounds().width as u16,
        paint.canvas.bounds().height as u16,
    );
    let keys = place(size);
    for placed in asking.entry.keys() {
        key(paint, &asking.entry, *placed, keys, words);
    }
    variants(paint, &asking.entry, keys);
    paint.answer(keys, Action::Keyboard);
}

/// What is typed, with the caret.
fn field(paint: &mut Painter<'_, Action>, entry: &TextEntry, place: Rect) {
    paint.card(place);
    let inside = place.inset(paint.px(24));
    let text: Vec<char> = entry.text().chars().collect();
    let (before, after) = text.split_at(entry.caret().min(text.len()));
    // The end of a long text is seen, up to the caret.
    let mut before = before;
    while paint.width(&before.iter().collect::<String>(), Size::Body) > inside.width {
        before = &before[1..];
    }
    let shown: String = before.iter().collect();
    let caret = inside.x + paint.width(&shown, Size::Body);
    let text: String = before.iter().chain(after).collect();
    paint.middle_line(&text, Size::Body, BLACK, inside);
    let bar = Rect::new(caret, inside.y, paint.px(4).max(2), inside.height);
    paint.canvas.fill(bar, BLACK);
}

fn cell(keys: Rect, row: u8, column: u8, columns: u8) -> Rect {
    let across = |column: u8| keys.width * i32::from(column) / i32::from(COLUMNS);
    let height = keys.height / i32::from(ROWS);
    let left = across(column);
    let right = across(column + columns);
    Rect::new(
        keys.x + left,
        keys.y + height * i32::from(row),
        right - left,
        height,
    )
}

fn key(
    paint: &mut Painter<'_, Action>,
    entry: &TextEntry,
    placed: Placed,
    keys: Rect,
    words: &Words,
) {
    let cell = cell(keys, placed.row, placed.column, placed.columns);
    let place = cell.inset(paint.px(6));
    let is_on = match placed.key {
        Key::Shift => entry.shift() != Shift::Off,
        Key::Done => entry.ready(),
        Key::Reveal => entry.revealed(),
        _ => false,
    };
    let edge = paint.px(2).max(1);
    let inside = if is_on { BLACK } else { WHITE };
    let shade = if is_on { WHITE } else { BLACK };
    paint.canvas.framed(place, paint.px(18), edge, inside);
    let icon = match placed.key {
        Key::Backspace => "backspace",
        Key::Shift if entry.shift() == Shift::Lock => "arrow-fat-line-up",
        Key::Shift => "arrow-fat-up",
        Key::Left => "caret-left",
        Key::Right => "caret-right",
        Key::Reveal if entry.revealed() => "eye-slash",
        Key::Reveal => "eye",
        _ => "",
    };
    if !icon.is_empty() {
        return paint.icon(icon, paint.px(48), shade, place);
    }
    let text = match placed.key {
        Key::Char(c) => entry.face().label(c).to_string(),
        Key::Space => words.space.to_owned(),
        Key::Colon => ":".to_owned(),
        Key::Done => words.done.to_owned(),
        Key::Arrangement => entry.arrangement().name().to_owned(),
        Key::Page if entry.face() == hearth_design::text_entry::Face::Symbols => {
            words.letters.to_owned()
        }
        Key::Page => "?123".to_owned(),
        _ => return,
    };
    let is_letter = matches!(placed.key, Key::Char(_));
    let size = if is_letter { Size::Body } else { Size::Caption };
    let faded = match placed.key {
        Key::Char(c) if !entry.allows(c) => crate::paint::LINE,
        _ => shade,
    };
    middle(paint, &text, size, faded, place);
}

fn middle(paint: &mut Painter<'_, Action>, text: &str, size: Size, shade: u8, place: Rect) {
    let line = paint.look(size, shade).line;
    let top = place.y + (place.height - line) / 2;
    let row = Rect::new(place.x, top, place.width, line);
    paint.line(text, size, shade, row, Align::Middle);
}

/// The other forms of a letter, over it.
fn variants(paint: &mut Painter<'_, Action>, entry: &TextEntry, keys: Rect) {
    let Some(variants) = entry.variants() else {
        return;
    };
    for (at, form) in (0u8..).zip(&variants.forms) {
        let place = cell(keys, variants.row, variants.column + at, 1).inset(paint.px(2));
        let is_on = usize::from(at) == variants.chosen;
        let (inside, shade) = if is_on {
            (BLACK, WHITE)
        } else {
            (WHITE, BLACK)
        };
        let edge = paint.px(3).max(1);
        paint.canvas.framed(place, paint.px(18), edge, inside);
        middle(paint, &form.to_string(), Size::Body, shade, place);
    }
}
