//! What the screens draw, described to QML from the state.

use cxx_qt_lib::QString;
use hearth_kit::servers::Account as _;
use hearth_kit_ui::described::{Describe, Described, number};
use hearth_reader_core::copies::Copy;
use hearth_reader_core::gallery::{self, Subject as Shown};
use hearth_reader_core::naming::{Kind as Named, Name};
use hearth_reader_core::novel::reading::{Control as TextControl, Novel, Over};
use hearth_reader_core::novel::text::{Setting, Step, Text, Theme};
use hearth_reader_core::reading::{Beside, Control, Display};
use hearth_reader_core::server::{self, Account};
use hearth_reader_core::shelf::{Book, CategoryKind, Cover, Progress, Series, ShelfId};
use hearth_reader_core::spread::{Placed, USUAL};
use hearth_reader_core::state::{
    self, Copies, Dialog, Featured, Grid, Notice, Page, Question, Row, State, Subject, Top, Trouble,
};

/// The page over that of the menu, by its kind and how many there are; empty for
/// none.
pub fn above(state: &State) -> QString {
    let kind = match state.page() {
        _ if state.above() == 0 => return QString::default(),
        Page::Series => "series",
        Page::Reading => "pages",
        Page::Asking => "asking",
        Page::Servers => "servers",
        Page::Home | Page::Grid | Page::Settings => "grid",
    };
    QString::from(&format!("{kind} {}", state.above()))
}

/// The entry of the menu that has the `focus`, or -1, that of the page that is open,
/// which is `current`, or -1, and how many there are.
pub fn menu(state: &State) -> Described {
    let entry = |top: Option<usize>| top.map_or(-1, number);
    let focus = state.is_in_menu().then_some(state.home.top);
    Described::default()
        .with("focus", &entry(focus))
        .with("current", &entry(state.section()))
        .number("count", state.home.tops.len())
}

/// The `row` that has the focus, or -1; the `place` of the one that has it or that it
/// comes back to, and its `column`; the `count` of the rows, and whether there may be
/// more.
pub fn home(state: &State) -> Described {
    let home = &state.home;
    let row = home.row.and_then(|row| i32::try_from(row).ok());
    Described::default()
        .with("row", &row.unwrap_or(-1))
        .number("place", home.place())
        .number(
            "column",
            home.columns.get(home.place()).copied().unwrap_or_default(),
        )
        .number("count", home.rows.len())
        .with("waiting", &state.is_home_awaited())
}

/// What is at the top is a `kind`; the `name` of a category, which the drives do
/// not have.
pub fn home_top(state: &State, top: usize) -> Described {
    let (kind, name) = match state.home.tops.get(top) {
        Some(Top::Search) => ("search", None),
        Some(Top::Home) => ("home", None),
        Some(Top::Category(_, None)) => ("drives", None),
        Some(Top::Category(shelf, Some(category))) => {
            ("category", Some(state.category_name(*shelf, category)))
        }
        Some(Top::Settings) => ("settings", None),
        None => return Described::default(),
    };
    Described::default()
        .text("kind", kind)
        .text_if("name", name.as_deref())
}

/// What the home screen tells about, a book or a series as [`home_card`] has it:
/// the `key` of the series, its `authors`, its `genres`, its `summary` and how many
/// `books` there are, once they are known.
pub fn featured(state: &State) -> Described {
    let Some(featured) = state.home.featured() else {
        return Described::default();
    };
    let described = match featured {
        Featured::Book(it) => book(it),
        Featured::Series(it) => series(it),
    };
    let key = featured.series();
    let described = described.text("key", &format!("{} {}", key.shelf, key.id));
    match state.home.about(key) {
        Some(about) => described
            .texts("authors", &about.authors)
            .texts("genres", &about.genres)
            .text("summary", &about.summary)
            .number("books", about.books),
        None => described,
    }
}

/// What the row is `about`, the `name` of its category, how many cards there are,
/// and the `column` that has the focus, or comes back to it.
pub fn home_row(state: &State, row: usize) -> Described {
    let Some(it) = state.home.rows.get(row) else {
        return Described::default();
    };
    let described = match it {
        Row::Started(_) => Described::default().text("about", "started"),
        Row::Copies(_) => Described::default().text("about", "copies"),
        Row::Latest(_, None, _) => Described::default().text("about", "drives"),
        Row::Latest(shelf, Some(category), _) => {
            let is_new = state
                .account(*shelf)
                .is_some_and(|it| it.kind.tells_what_is_new());
            let about = match category.kind {
                CategoryKind::Library if is_new => "new",
                CategoryKind::Library | CategoryKind::Genre => "category",
            };
            Described::default()
                .text("about", about)
                .text("name", &state.category_name(*shelf, category))
        }
        Row::Link => Described::default()
            .text("about", "notice")
            .text("notice", "link"),
        Row::Notice(server, it) => Described::default()
            .text("about", "notice")
            .text("notice", notice(*it))
            .text("server", &state.server_among(*server).unwrap_or_default()),
    };
    let column = state.home.columns.get(row).copied();
    described
        .number("count", it.len())
        .number("column", column.unwrap_or_default())
}

/// A book or a series; only `more` for the card that opens all the others.
pub fn home_card(state: &State, row: usize, column: usize) -> Described {
    match state.home.rows.get(row) {
        Some(Row::Started(books)) => books.get(column).map(book).unwrap_or_default(),
        Some(Row::Copies(them)) => them.get(column).map(series).unwrap_or_default(),
        Some(Row::Latest(.., part)) => match part.series.get(column) {
            Some(one) => series(one),
            None => Described::default().with("more", &true),
        },
        _ => Described::default(),
    }
}

/// The grid that is a page of the menu, as [`grid`] has it.
pub fn library(state: &State) -> Described {
    described_grid(state, state.library(), 0)
}

/// The `category`, but for the drives, and a `key` that is its own, or else the words
/// that were `search`ed; the `count` of the series, the `focus`, the `place` of the
/// grid among those that are open, how far down a finger `leftAt`, if one did, whether
/// there may be more, and the `trouble`.
pub fn grid(state: &State) -> Described {
    described_grid(state, state.grid(), state.grids().len().saturating_sub(1))
}

fn described_grid(state: &State, grid: Option<&Grid>, place: usize) -> Described {
    let Some(grid) = grid else {
        return Described::default().number("count", 0);
    };
    let server = grid.trouble.and_then(|(it, _)| state.server_among(it));
    let described = match &grid.subject {
        Subject::Category(shelf, category) => {
            let name = category.as_ref();
            let name = name.map(|category| state.category_name(*shelf, category));
            let id = category.as_ref().map_or("", |category| &*category.id);
            Described::default()
                .text("key", &format!("{shelf} {id}"))
                .text_if("category", name.as_deref())
        }
        Subject::Search(words) => Described::default().text("search", words),
    };
    let described = match grid.left_at {
        Some(at) => described.with("leftAt", &at),
        None => described,
    };
    described
        .number("count", grid.series.len())
        .number("focus", grid.focus)
        .number("place", place)
        .with("waiting", &grid.waiting)
        .text_if("trouble", grid.trouble.map(|(_, trouble)| notice(trouble)))
        .text_if("server", server.as_deref())
}

/// A series of the grid at a `place` among those that are open; the name of its
/// `server` among all that a search found.
pub fn grid_card(state: &State, place: usize, index: usize) -> Described {
    let grid = state.grids().get(place);
    let Some((grid, one)) = grid.and_then(|grid| Some((grid, grid.series.get(index)?))) else {
        return Described::default();
    };
    match grid.subject {
        Subject::Search(_) => series(one).text(
            "server",
            &state.server_among(one.key.shelf).unwrap_or_default(),
        ),
        Subject::Category(..) => series(one),
    }
}

/// The series that is open: what tells about it, the `count` of its books, the
/// one that has the `focus`, -1 for the `button`s, and the `next` one to read;
/// whether it can have copies on this device, how far these `copies` are if so, how
/// many are `whole`, and whether it `lacksRoom` for them.
pub fn series_page(state: &State) -> Described {
    let Some(page) = state.series() else {
        return Described::default()
            .number("count", 0)
            .with("focus", &-1)
            .number("button", 0);
    };
    let focus = page.focus.and_then(|focus| i32::try_from(focus).ok());
    let described = series(&page.series)
        .with("focus", &focus.unwrap_or(-1))
        .number("button", page.button)
        .text_if("copies", page.has_copies().then(|| copies(state.copies())))
        .number("whole", state.whole_copies())
        .with("lacksRoom", &state.lacks_room())
        .with(
            "waiting",
            &(page.details.is_none() && page.trouble.is_none()),
        )
        .text_if("trouble", page.trouble.map(notice))
        .text(
            "server",
            &state
                .server_among(page.series.key.shelf)
                .unwrap_or_default(),
        );
    let Some(details) = &page.details else {
        return described.number("count", 0);
    };
    let described = described
        .texts("authors", &details.authors)
        .texts("genres", &details.genres)
        .text("summary", &details.summary)
        .number("count", details.books.len());
    match details.next().and_then(|next| details.books.get(next)) {
        Some(next) => described.with("next", &book(next)),
        None => described,
    }
}

fn copies(copies: Copies) -> &'static str {
    match copies {
        Copies::Missing => "missing",
        Copies::Pending => "pending",
        Copies::Whole => "whole",
    }
}

/// A book of the series; how far its `copy` is, if there is one, and which share
/// of it is `copied`.
pub fn series_book(state: &State, index: usize) -> Described {
    let details = state.series().and_then(|page| page.details.as_ref());
    let one = details.and_then(|details| details.books.get(index));
    one.map(|one| {
        let described = book(one);
        match state.copy(&one.key) {
            None => described,
            Some(Copy::Waiting) => described.text("copy", "waiting"),
            Some(Copy::Part(there, pages)) => described
                .text("copy", "part")
                .with("copied", &(there as f64 / pages.max(1) as f64)),
            Some(Copy::Whole) => described.text("copy", "whole"),
            Some(Copy::Failed) => described.text("copy", "failed"),
        }
    })
    .unwrap_or_default()
}

/// The pages: where the reader is, how they are shown, the controls over them,
/// and what comes after the last. The `page` that the reader is on stays the same when
/// the pages are only put side by side otherwise.
pub fn reading(state: &State) -> Described {
    if let Some(novel) = state.novel() {
        return self::novel(state, novel);
    }
    let Some(reading) = state.reading() else {
        return Described::default();
    };
    let seen = reading.seen();
    let first = seen.first().copied().unwrap_or(reading.page());
    let last = seen.last().copied().unwrap_or(first);
    let (x, y) = reading.corner();
    let (goes_on_left, goes_on_right) = reading.goes_on();
    let buttons = reading.buttons();
    let names: Vec<String> = buttons.iter().map(|it| control(*it).to_owned()).collect();
    let focus = state.control_column().and_then(|it| i32::try_from(it).ok());
    let described = Described::default()
        .with("book", &book(&reading.book))
        .number("page", reading.page())
        .number("first", first)
        .number("last", last)
        .number("pages", reading.page_count())
        .number("spread", reading.spread())
        .number("spreads", reading.spread_count())
        .text("display", display(reading.display()))
        .with("rightToLeft", &reading.is_right_to_left())
        .with("goesLeft", &reading.goes_left())
        .with("shifted", &reading.is_shifted())
        .with("zoom", &reading.zoom())
        .with("stripWidth", &reading.strip_width())
        .with("edition", &reading.edition())
        .with("x", &x)
        .with("y", &y)
        .with("goesOnLeft", &goes_on_left)
        .with("goesOnRight", &goes_on_right)
        .with("controls", &reading.control().is_some())
        // -1 is for where the reader is in the book.
        .with("control", &focus.unwrap_or(-1))
        .texts("buttons", &names)
        .with("ended", &reading.has_ended())
        .with(
            "heading",
            &reading.heading().map_or(0, |down| if down { 1 } else { -1 }),
        );
    match state.beside(Beside::Next) {
        Some(next) => described.with("next", &book(next)),
        None => described,
    }
}

/// The `pages` of a spread: where each of them is on the screen before it is
/// enlarged, and the address of its picture, without its width. The corner of the
/// screen is at `x` and `y` when the spread comes to be read.
pub fn spread(state: &State, spread: usize) -> Described {
    if let Some(novel) = state.novel() {
        return text_spread(novel, spread);
    }
    let Some(reading) = state.reading() else {
        return Described::default().list("pages", []);
    };
    let pages = reading.placed(spread).into_iter();
    let pages = pages.map(|Placed { page, at }| {
        let picture = Shown::Page(reading.book.key.clone(), page);
        Described::default()
            .number("page", page)
            .text("picture", &gallery::address(&picture))
            .with("x", &at.x)
            .with("y", &at.y)
            .with("width", &at.width)
            .with("height", &at.height)
    });
    let (x, y) = reading.start(spread);
    Described::default()
        .list("pages", pages)
        .with("x", &x)
        .with("y", &y)
}

/// The pages of a novel: what they share with those of pictures, whose spreads are
/// counted from where the book was opened; what is `over` them; their numbers, from
/// 1, once the book is `counted`; the `chapter`, and how many pages of it are `left`.
fn novel(state: &State, novel: &Novel) -> Described {
    let over = novel.over();
    let buttons = novel.buttons();
    let names: Vec<String> = buttons
        .iter()
        .map(|it| text_control(*it).to_owned())
        .collect();
    let (over, focus) = match over {
        None | Some(Over::End) => ("", None),
        Some(Over::Controls(control)) => {
            let column = buttons.iter().position(|it| *it == control);
            ("controls", column)
        }
        Some(Over::Contents(entry)) => ("contents", Some(entry)),
        Some(Over::Text(setting)) => {
            let row = Setting::ALL.iter().position(|it| *it == setting);
            ("text", row)
        }
    };
    let focus = focus.and_then(|focus| i32::try_from(focus).ok());
    let text = novel.text();
    let described = Described::default()
        .with("book", &book(&novel.book))
        .text("display", "text")
        .number("spread", novel.turned())
        .number("spreads", usize::MAX)
        .with("edition", &novel.edition())
        .with("goesLeft", &false)
        .with("zoom", &1.0)
        .with("x", &0.0)
        .with("y", &0.0)
        .with("controls", &!over.is_empty())
        .text("over", over)
        // -1 is for where the reader is in the book.
        .with("control", &focus.unwrap_or(-1))
        .texts("buttons", &names)
        .with("ended", &(novel.over() == Some(Over::End)))
        .with("textBeside", &novel.is_text_beside())
        .with("waiting", &novel.seen(novel.turned()).is_empty())
        .number("entries", novel.contents().len())
        .with("isCounted", &text.is_counted)
        .text("theme", theme(text));
    let described = text_settings(described, text);
    let described = match novel.numbers() {
        Some((first, last, pages)) => described
            .number("first", first)
            .number("last", last)
            .number("pages", pages)
            .with("counted", &true),
        None => described,
    };
    let described = match novel.spreads() {
        Some((spread, spreads)) => described.number("place", spread).number("places", spreads),
        None => described,
    };
    let chapter = novel.chapter();
    let title = chapter.and_then(|chapter| novel.contents().get(chapter));
    let described = described.text_if("chapter", title.map(|entry| &*entry.title));
    let described = match novel.pages_left() {
        Some(left) => described.number("left", left),
        None => described,
    };
    match state.beside(Beside::Next) {
        Some(next) => described.with("next", &book(next)),
        None => described,
    }
}

/// How large the text is, from 0 to 1, and which step its `margins` and its
/// `spacing` are at, from 0 to 2.
fn text_settings(described: Described, text: &Text) -> Described {
    let step = |step| match step {
        Step::Less => 0,
        Step::Usual => 1,
        Step::More => 2,
    };
    described
        .with("size", &text.size())
        .number("margins", step(text.margins))
        .number("spacing", step(text.spacing))
}

fn theme(text: &Text) -> &'static str {
    match text.theme {
        Theme::Dark => "dark",
        Theme::Sepia => "sepia",
        Theme::Light => "light",
    }
}

fn text_control(control: TextControl) -> &'static str {
    match control {
        TextControl::Position => "position",
        TextControl::Previous => "previous",
        TextControl::Next => "next",
        TextControl::Contents => "contents",
        TextControl::Text => "text",
    }
}

fn text_spread(novel: &Novel, spread: usize) -> Described {
    let pages = novel.seen(spread).into_iter().map(|it| {
        let picture = Shown::Text(novel.book.key.clone(), it.sight);
        Described::default()
            .text("picture", &gallery::address(&picture))
            .with("x", &it.x)
            .with("y", &0.0)
            .with("width", &it.width)
            .with("height", &it.height)
    });
    Described::default().list("pages", pages)
}

/// An entry of the contents of a novel: its `title`, how `deep` it is, and the
/// number of its `page` once it is known.
pub fn entry(state: &State, index: usize) -> Described {
    let novel = state.novel();
    let Some((novel, entry)) = novel.and_then(|it| Some((it, it.contents().get(index)?))) else {
        return Described::default();
    };
    let described = Described::default()
        .text("title", &entry.title)
        .number("deep", entry.depth);
    match novel.page_of_entry(index) {
        Some(page) => described.number("page", page),
        None => described,
    }
}

/// The number of the first page of a place on the slider of a novel, from 1.
pub fn page_at(state: &State, place: usize) -> i32 {
    let page = state
        .novel()
        .and_then(|novel| novel.number_of_spread(place));
    page.and_then(|page| i32::try_from(page).ok()).unwrap_or(0)
}

/// A page of a strip: the address of its picture, without its width, its height
/// over its width, and how many pixels `wide` it is, 0 when it is not known.
pub fn strip_page(state: &State, page: usize) -> Described {
    let Some(reading) = state.reading() else {
        return Described::default().with("ratio", &USUAL.ratio());
    };
    let picture = Shown::Page(reading.book.key.clone(), page);
    let size = reading.sizes().get(page).copied().flatten();
    let wide = size.and_then(|size| i32::try_from(size.width).ok());
    Described::default()
        .text("picture", &gallery::address(&picture))
        .with("ratio", &size.unwrap_or(USUAL).ratio())
        .with("wide", &wide.unwrap_or(0))
}

/// The `focus`, the names of the `servers`, and what is chosen. The lines of the
/// `drives` and of the `updates` are -1 where there is none.
pub fn settings(state: &State) -> Described {
    let lines = state.settings();
    let line = |setting| {
        let place = lines.iter().position(|it| *it == setting);
        place.map_or(-1, number)
    };
    Described::default()
        .number("focus", state.setting)
        .texts("servers", &state.server_names())
        .with("pairs", &state.preferences().pairs)
        .with("mayReadDrives", &state.may_read_drives().unwrap_or(true))
        .with("drives", &line(state::Setting::Drives))
        .with("updates", &line(state::Setting::Updates))
}

/// The `servers` and which has the `focus`, or the button after the last; and the one
/// that a dialog is about, that was `chosen`.
pub fn servers(state: &State) -> Described {
    let names = state.server_names();
    let all = state.servers().iter().zip(&names);
    let all = all.map(|((shelf, linked), name)| server(state, *shelf, &linked.account, name));
    let chosen = match state.dialog() {
        Some((Dialog::Server(shelf) | Dialog::SignOut(shelf) | Dialog::Replace(shelf), _)) => {
            Some(shelf)
        }
        _ => None,
    };
    let chosen = chosen.and_then(|shelf| {
        let name = state.server_name(shelf)?;
        Some(server(state, shelf, state.account(shelf)?, &name))
    });
    Described::default()
        .number("focus", state.server)
        .list("servers", all)
        .with("chosen", &chosen.unwrap_or_default())
}

/// The `name` of a server, its `site`, the `person` who is signed in, and how it
/// answers. It may be one that `isToldPlaces`: it knows where the reader is.
fn server(state: &State, shelf: ShelfId, account: &Account, name: &str) -> Described {
    let standing = match state.trouble(shelf) {
        _ if state.is_awaited(shelf) => "awaited",
        Some(trouble) => notice(trouble),
        None => "there",
    };
    Described::default()
        .text("name", name)
        .text("site", account.host())
        .text("person", account.person())
        .text("standing", standing)
        .with("isToldPlaces", &account.kind.is_told_places())
}

/// What the reader types, whether the server is to answer, and the `trouble`
/// with what was typed before. `byMail` is for a server whose readers sign in
/// with their email address.
pub fn asking(state: &State) -> Described {
    let Some(asking) = state.asking() else {
        return Described::default();
    };
    let question = match asking.question {
        Question::Address => "address",
        Question::Name => "name",
        Question::Password => "password",
        Question::Search => "search",
        Question::ServerName => "server-name",
    };
    let trouble = asking.trouble.map(|trouble| match trouble {
        Trouble::Unreachable => "unreachable",
        Trouble::Untrusted => "untrusted",
        Trouble::NoServer => "no-server",
        Trouble::TooOld => "too-old",
        Trouble::Refused => "refused",
        Trouble::Failed => "failed",
    });
    Described::default()
        .text("question", question)
        .with("waiting", &asking.is_waiting())
        .text_if("trouble", trouble)
        .text_if("server", asking.server().map(server::Kind::name))
        .with(
            "byMail",
            &asking.server().is_some_and(server::Kind::is_by_mail),
        )
}

fn notice(notice: Notice) -> &'static str {
    match notice {
        Notice::Unreachable => "unreachable",
        Notice::SignInAgain => "refused",
        Notice::Failed => "failed",
    }
}

fn control(control: Control) -> &'static str {
    match control {
        Control::Position => "position",
        Control::Previous => "previous",
        Control::Next => "next",
        Control::Display => "display",
        Control::RightToLeft => "direction",
        Control::Shift => "shift",
    }
}

fn display(display: Display) -> &'static str {
    match display {
        Display::One => "one",
        Display::Two => "two",
        Display::Strip => "strip",
    }
}

/// A series: its `title`, the address of its cover without its width, and how
/// many books are `unread`, where it is known.
fn series(series: &Series) -> Described {
    let cover = Shown::Cover(series.key.shelf, Cover::Series(series.key.id.clone()));
    let described = Described::default()
        .text("title", &series.title)
        .text("cover", &gallery::address(&cover));
    match series.unread {
        Some(unread) => described.number("unread", unread),
        None => described,
    }
}

/// A book: its `series`, its `name`, its cover as that of a series, and how much
/// of it is read, from 0 to 1, which is not known without the count of its pages.
/// The `page` to come back to, from 1, of so many `pages`, when they are told.
fn book(book: &Book) -> Described {
    let cover = Shown::Cover(book.key.shelf, Cover::Book(book.key.id.clone()));
    let read = match book.pages.checked_sub(1) {
        Some(last) if last > 0 && book.progress.is_started() => {
            (book.progress.page as f64 / last as f64).min(1.0)
        }
        _ => 0.0,
    };
    let described = Described::default();
    let described = match book.page_reached() {
        Some(page) => described.number("page", page).number("pages", book.pages),
        None => described,
    };
    described
        .text("series", &book.series_title)
        .with("name", &name(&book.name))
        .text("cover", &gallery::address(&cover))
        .with("read", &read)
        .with("started", &book.progress.is_started())
        .with("finished", &book.progress.finished)
}

/// The two places of the book that the reader is asked about, `here` and
/// `elsewhere`: whether it is `finished`, the `page` from 1, or how much of a
/// `novel` is `read`.
pub fn places(state: &State) -> Described {
    let Some((book, here)) = state.divided() else {
        return Described::default();
    };
    let place = |progress: Progress| {
        let last = book.pages.saturating_sub(1).max(1);
        Described::default()
            .with("finished", &progress.finished)
            .number("page", progress.page + 1)
            .with("novel", &book.is_novel)
            .with("read", &(progress.page as f64 / last as f64).min(1.0))
    };
    Described::default()
        .with("here", &place(here))
        .with("elsewhere", &place(book.progress))
}

/// The `kind` of a book, its `number`, and its own `title`.
fn name(name: &Name) -> Described {
    let kind = match name.kind {
        Named::Other => "other",
        Named::Volume => "volume",
        Named::Chapter => "chapter",
    };
    Described::default()
        .text("kind", kind)
        .text("number", &name.number)
        .text("title", &name.title)
}
