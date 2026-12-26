//! A series, and its books.

use hearth_ink::canvas::{BLACK, Rect};
use hearth_ink::text::Align;
use hearth_reader_core::copies::Copy;
use hearth_reader_core::shelf::{Book, Cover};
use hearth_reader_core::state::Copies;

use super::Scene;
use super::parts::{alone, cover_of, foot, head, label, pages, place_in, trouble};
use crate::action::Action;
use crate::paint::{BUTTON, FADED, Painter, Pill, SIDE, Size};

/// The height of the line of a book.
const ROW: i32 = 214;
/// The most that are under the series.
const FEW: usize = 4;

pub fn draw(paint: &mut Painter<'_, Action>, scene: &mut Scene<'_>) {
    let words = scene.words;
    let Some(page) = scene.state.series() else {
        return;
    };
    let start = head(paint, scene, "");
    let Some(details) = &page.details else {
        let server = scene.state.server_among(page.series.key.shelf);
        let text = page.trouble.map_or(words.loading.to_owned(), |it| {
            trouble(it, server.as_deref(), words).title
        });
        return alone(paint, &text);
    };
    let under = start + paint.px(426 + 46);
    let row = paint.px(ROW);
    let few = (((foot(paint) - under) / row).max(1) as usize).min(FEW);
    let many = ((foot(paint) - start) / row).max(1) as usize;
    let count = details.books.len();
    // All of them fit where the buttons of the list would be, or the list is cut: the
    // first part has the series over it.
    let room = paint.canvas.bounds().bottom() - paint.px(24) - under;
    let fits = count as i32 * row <= room;
    let parts = if fits {
        1
    } else {
        1 + count.saturating_sub(few).div_ceil(many)
    };
    scene.list.cut(parts, 1);
    let at = scene.list.at;
    let (first, seen, mut top) = match at {
        0 if fits => (0, count, under),
        0 => (0, few, under),
        _ => (few + (at - 1) * many, many, start),
    };
    if at == 0 {
        about(paint, scene, start);
    }
    let books = details.books.iter().enumerate();
    for (index, book) in books.skip(first).take(seen) {
        line(paint, scene, (index, book), top);
        top += row;
    }
    pages(paint, *scene.list, words);
}

fn about(paint: &mut Painter<'_, Action>, scene: &mut Scene<'_>, top: i32) {
    let (state, words) = (scene.state, scene.words);
    let Some(page) = state.series() else {
        return;
    };
    let Some(details) = &page.details else {
        return;
    };
    let side = paint.px(SIDE);
    let place = Rect::new(side, top, paint.px(300), paint.px(426));
    let cover = Cover::Series(page.series.key.id.clone());
    let seen = cover_of(scene, &page.series.key, cover, place);
    paint.cover(place, &seen);
    let left = place.right() + paint.px(44);
    let width = paint.canvas.bounds().width - side - left;
    let title = paint.look(Size::Title, BLACK).line;
    let line = paint.look(Size::Body, BLACK).line;
    let mut row = Rect::new(left, top, width, 2 * title);
    row.y += paint.text(&page.series.title, Size::Title, BLACK, row) + paint.px(8);
    let mut told = vec![words.books(details.books.len())];
    let told_by = if details.authors.is_empty() {
        &details.genres
    } else {
        &details.authors
    };
    told.extend((!told_by.is_empty()).then(|| told_by.join(", ")));
    row.height = line;
    paint.line(&told.join(" · "), Size::Body, FADED, row, Align::Left);
    row.y += line + paint.px(12);

    let mut button = place.bottom() - paint.px(BUTTON);
    if page.has_copies() {
        let pill = Pill {
            icon: Some("download-simple"),
            label: Some(match state.copies() {
                Copies::Missing => words.download_series,
                Copies::Pending => words.cancel_downloads,
                Copies::Whole => words.remove_downloads,
            }),
            is_on: false,
        };
        paint.pill((left, button), pill, Action::Choose(0, 1));
        button -= paint.px(BUTTON + 16);
    }
    if let Some(next) = details.next().and_then(|next| details.books.get(next)) {
        let name = words.volume(&next.name);
        // The only book of a series is called as it is.
        let text = if name == page.series.title {
            words.read.to_owned()
        } else {
            words.read_book(&name, &next.progress)
        };
        let pill = Pill {
            icon: Some("book-open"),
            label: Some(&text),
            is_on: true,
        };
        let pill = if paint.pill_width(pill) > width {
            Pill {
                label: Some(words.read),
                ..pill
            }
        } else {
            pill
        };
        paint.pill((left, button), pill, Action::Choose(0, 0));
    }
    row.height = (button - paint.px(12) - row.y) / line * line;
    if row.height > 0 {
        paint.text(&details.summary, Size::Body, BLACK, row);
    }
}

fn line(
    paint: &mut Painter<'_, Action>,
    scene: &mut Scene<'_>,
    (index, book): (usize, &Book),
    top: i32,
) {
    let words = scene.words;
    let screen = paint.canvas.bounds();
    let side = paint.px(SIDE);
    let row = Rect::new(side, top, screen.width - 2 * side, paint.px(ROW));
    paint.rule(row);
    let place = Rect::new(side, top + paint.px(22), paint.px(120), paint.px(170));
    let seen = cover_of(scene, &book.key, Cover::Book(book.key.id.clone()), place);
    paint.cover(place, &seen);
    let copy = scene.state.copy(&book.key);
    let mut told = Vec::new();
    if book.progress.finished {
        told.push(words.finished.to_owned());
    } else if let Some(at) = place_in(book, words) {
        told.push(at);
    } else if !book.is_novel && book.pages > 0 {
        told.push(words.pages(book.pages));
    }
    match copy {
        Some(Copy::Whole) => told.push(words.copied.to_owned()),
        Some(Copy::Waiting) if scene.state.lacks_room() => told.push(words.no_room.to_owned()),
        Some(Copy::Waiting) => told.push(words.waiting.to_owned()),
        Some(Copy::Part(there, pages)) => {
            told.push(words.percent((100 * there / pages.max(1)).min(100) as u8));
        }
        Some(Copy::Failed) => told.push(words.copy_failed.to_owned()),
        None => {}
    }
    let options = label("···", false);
    let right = row.right() - paint.pill_width(options);
    let middle = top + (row.height - paint.px(BUTTON)) / 2;
    let left = place.right() + paint.px(36);
    let (body, caption) = (
        paint.look(Size::Body, BLACK).line,
        paint.look(Size::Caption, FADED).line,
    );
    let under = if told.is_empty() { 0 } else { caption };
    let text = top + (row.height - body - under) / 2;
    let name = Rect::new(left, text, right - paint.px(24) - left, body);
    paint.line(
        &words.volume(&book.name),
        Size::Body,
        BLACK,
        name,
        Align::Left,
    );
    let under = Rect::new(left, name.bottom(), name.width, caption);
    paint.line(&told.join(" · "), Size::Caption, FADED, under, Align::Left);
    paint.answer(row, Action::Choose(1, index));
    paint.pill((right, middle), options, Action::Options(index));
}
