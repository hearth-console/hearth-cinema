//! The home screen: the libraries, the book that was read last, and the rows.

use hearth_ink::canvas::{BLACK, Rect};
use hearth_ink::text::Align;
use hearth_reader_core::shelf::{Book, CategoryKind, Cover};
use hearth_reader_core::state::{DRIVES, Row, Top};

use super::Scene;
use super::parts::{
    COLUMNS, Card, Trouble, card, card_place, cover_of, foot, label, pages, place_in, read, trouble,
};
use crate::action::Action;
use crate::paint::{BUTTON, FADED, Painter, Pill, SIDE, Size};
use crate::status;

/// The top of the buttons, and that of what is under them.
const NAVIGATION: i32 = 130;
const START: i32 = 266;
/// The height of the book that was read last, with what is under it.
const LAST: i32 = 489 + 44;
/// From the title of a row to its covers.
const HEADING: i32 = 78;

/// Some cards of a row, that fit side by side.
struct Part {
    title: String,
    row: usize,
    columns: Vec<usize>,
}

pub fn draw(paint: &mut Painter<'_, Action>, scene: &mut Scene<'_>) {
    status::button(paint, scene.now, scene.words);
    navigation(paint, scene);
    let state = scene.state;
    let rows = &state.home.rows;
    if let [row] = &**rows
        && let Some(trouble) = told(scene, row)
    {
        return tell(paint, paint.px(560), &trouble, Action::Choose(0, 0));
    }
    let last = match rows.first() {
        Some(Row::Started(books)) => books.first(),
        _ => None,
    };
    let strips = strips(scene, last.is_some());
    // The first part has one row under the book, and the others two.
    let beside_last = usize::from(last.is_some());
    scene.list.cut(strips.len() + beside_last, 2);
    let at = scene.list.at;
    let mut top = paint.px(START);
    let first = if at == 0 { 0 } else { 2 * at - beside_last };
    if at == 0
        && let Some(book) = last
    {
        read_last(paint, scene, book, top);
        top += paint.px(LAST);
    }
    let seen = if at == 0 { 2 - beside_last } else { 2 };
    let height = (foot(paint) - paint.px(START)) / 2;
    let mut above = None;
    for strip in strips.iter().skip(first).take(seen) {
        // A row that goes on is told once.
        let title = (above != Some(strip.row)).then_some(&*strip.title);
        draw_strip(paint, scene, strip, title.unwrap_or_default(), top);
        above = Some(strip.row);
        top += height;
    }
    pages(paint, *scene.list, scene.words);
}

fn navigation(paint: &mut Painter<'_, Action>, scene: &Scene<'_>) {
    let words = scene.words;
    let (side, gap, top) = (paint.px(SIDE), paint.px(12), paint.px(NAVIGATION));
    let mut right = paint.canvas.bounds().width - side;
    let tops = || scene.state.home.tops.iter().enumerate();
    for (column, one) in tops().rev() {
        let icon = match one {
            Top::Search => "magnifying-glass",
            Top::Settings => "gear-six",
            Top::Home | Top::Category(..) => continue,
        };
        let pill = Pill {
            icon: Some(icon),
            ..Pill::default()
        };
        right -= paint.px(BUTTON);
        paint.pill((right, top), pill, Action::Top(column));
        right -= gap;
    }
    let mut left = paint
        .pill((side, top), label(words.home, true), Action::Nothing)
        .right()
        + gap;
    for (column, one) in tops() {
        let name = match one {
            Top::Category(shelf, Some(category)) => scene.state.category_name(*shelf, category),
            Top::Category(_, None) => words.on_kindle.to_owned(),
            _ => continue,
        };
        let pill = label(&name, false);
        // Those that have no room have a row of their own.
        if left + paint.pill_width(pill) > right {
            continue;
        }
        let rect = paint.pill((left, top), pill, Action::Top(column));
        left = rect.right() + gap;
    }
}

/// The rows, cut to the width of the screen.
fn strips(scene: &Scene<'_>, has_last: bool) -> Vec<Part> {
    let words = scene.words;
    let mut strips = Vec::new();
    for (at, row) in scene.state.home.rows.iter().enumerate() {
        let title = match row {
            Row::Started(_) => words.resume.to_owned(),
            Row::Copies(_) => words.downloaded.to_owned(),
            Row::Latest(shelf, None, _) if *shelf == DRIVES => words.on_kindle.to_owned(),
            Row::Latest(_, None, _) => String::new(),
            Row::Latest(shelf, Some(category), _) => {
                let name = scene.state.category_name(*shelf, category);
                let account = scene.state.account(*shelf);
                let is_new = account.is_some_and(|it| it.kind.tells_what_is_new());
                match category.kind {
                    CategoryKind::Library if is_new => words.recent(&name),
                    CategoryKind::Library | CategoryKind::Genre => name,
                }
            }
            Row::Link | Row::Notice(..) => String::new(),
        };
        let mut push = |columns: &[usize]| {
            strips.push(Part {
                title: title.clone(),
                row: at,
                columns: columns.to_vec(),
            });
        };
        let first = usize::from(at == 0 && has_last);
        let columns: Vec<usize> = (first..row.len()).collect();
        match row {
            // The last card, which opens them all, stands for those that do not fit.
            Row::Latest(.., part) if part.more && columns.len() > COLUMNS => {
                let mut columns = columns[..COLUMNS - 1].to_vec();
                columns.push(row.len() - 1);
                push(&columns);
            }
            _ => columns.chunks(COLUMNS).for_each(push),
        }
    }
    strips
}

fn draw_strip(
    paint: &mut Painter<'_, Action>,
    scene: &mut Scene<'_>,
    strip: &Part,
    title: &str,
    top: i32,
) {
    let state = scene.state;
    let Some(row) = state.home.rows.get(strip.row) else {
        return;
    };
    if let Some(trouble) = told(scene, row) {
        return tell(paint, top, &trouble, Action::Choose(strip.row, 0));
    }
    let side = paint.px(SIDE);
    let width = paint.canvas.bounds().width - 2 * side;
    let line = paint.look(Size::Heading, BLACK).line;
    let place = Rect::new(side, top, width, line);
    paint.line(title, Size::Heading, BLACK, place, Align::Left);
    for (at, &column) in strip.columns.iter().enumerate() {
        let one = match row {
            Row::Started(books) => books.get(column).map(Card::Book),
            Row::Copies(series) => series.get(column).map(|it| Card::Series(it, String::new())),
            Row::Latest(.., part) => part
                .series
                .get(column)
                .map(|it| Card::Series(it, String::new())),
            Row::Link | Row::Notice(..) => None,
        };
        let place = card_place(paint, at, top + paint.px(HEADING));
        let action = Action::Choose(strip.row, column);
        card(paint, scene, place, &one.unwrap_or(Card::More), 3, action);
    }
}

/// The book that was read last, in large.
fn read_last(paint: &mut Painter<'_, Action>, scene: &mut Scene<'_>, book: &Book, top: i32) {
    let words = scene.words;
    let side = paint.px(SIDE);
    let action = Action::Choose(0, 0);
    let place = Rect::new(side, top, paint.px(330), paint.px(489));
    let seen = cover_of(scene, &book.key, Cover::Book(book.key.id.clone()), place);
    paint.cover(place, &seen);
    paint.answer(place, action);
    let left = place.right() + paint.px(44);
    let width = paint.canvas.bounds().width - side - left;
    let button = place.bottom() - paint.px(BUTTON);
    let about = scene.state.home.about(&book.series);

    let title = paint.look(Size::Title, BLACK).line;
    let line = paint.look(Size::Body, BLACK).line;
    let mut row = Rect::new(left, top, width, 2 * title);
    row.y += paint.text(&book.series_title, Size::Title, BLACK, row) + paint.px(8);
    row.height = line;
    let volume = words.volume(&book.name);
    let authors = about.map(|about| about.authors.join(", "));
    let under = if volume == book.series_title {
        authors.unwrap_or_default()
    } else {
        volume
    };
    if !under.is_empty() {
        paint.line(&under, Size::Body, FADED, row, Align::Left);
        row.y += line;
    }
    if let Some(share) = read(book) {
        row.y += paint.px(22);
        paint.bar((left, row.y), width, share);
        row.y += paint.px(10 + 16);
    }
    if let Some(at) = place_in(book, words) {
        paint.line(&at, Size::Body, FADED, row, Align::Left);
        row.y += line + paint.px(12);
    }
    row.height = (button - paint.px(16) - row.y) / line * line;
    if let Some(about) = about.filter(|_| row.height > 0) {
        paint.text(&about.summary, Size::Body, BLACK, row);
    }
    let pill = Pill {
        icon: Some("book-open"),
        label: Some(if book.progress.is_started() {
            words.resume
        } else {
            words.read
        }),
        is_on: true,
    };
    paint.pill((left, button), pill, action);
}

/// What a row asks the reader to do, if it has no cards.
fn told(scene: &Scene<'_>, row: &Row) -> Option<Trouble> {
    let (state, words) = (scene.state, scene.words);
    match row {
        Row::Link => Some(Trouble {
            title: words.nothing_to_read.to_owned(),
            detail: words.how_to_start,
            answer: words.link_server,
        }),
        Row::Notice(server, notice) => {
            let server = state.server_among(*server);
            Some(trouble(*notice, server.as_deref(), words))
        }
        _ => None,
    }
}

fn tell(paint: &mut Painter<'_, Action>, top: i32, trouble: &Trouble, action: Action) {
    let side = paint.px(SIDE);
    let width = paint.canvas.bounds().width - 2 * side;
    let line = paint.look(Size::Heading, BLACK).line;
    let place = Rect::new(side, top, width, line);
    paint.line(&trouble.title, Size::Heading, BLACK, place, Align::Left);
    let line = paint.look(Size::Body, FADED).line;
    let mut place = Rect::new(side, place.bottom() + paint.px(12), width, 4 * line);
    place.y += paint.text(trouble.detail, Size::Body, FADED, place);
    let button = (side, place.y + paint.px(28));
    paint.pill(button, label(trouble.answer, true), action);
}
