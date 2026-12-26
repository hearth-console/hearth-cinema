use hearth_design::text_entry::{Button as Key, Input};
use serde_json::json;

use super::*;
use crate::naming::{Kind, Name};
use crate::shelf::Key as Id;

type TestResult = std::result::Result<(), Box<dyn std::error::Error>>;

const SERVER: ShelfId = 1;
const PREFERENCES: Preferences = Preferences {
    pairs: true,
    arrangement: Arrangement::Qwerty,
    text: Text::USUAL,
};

fn id(shelf: ShelfId, id: &str) -> Id {
    Id {
        shelf,
        id: id.to_owned(),
    }
}

fn series(shelf: ShelfId, name: &str) -> Series {
    Series {
        key: id(shelf, name),
        title: name.to_owned(),
        unread: None,
    }
}

fn book(number: usize) -> Book {
    Book {
        key: id(DRIVES, &format!("Blake {number}")),
        series: id(DRIVES, "Blake"),
        series_title: "Blake".to_owned(),
        name: Name {
            kind: Kind::Volume,
            number: number.to_string(),
            title: String::new(),
        },
        is_novel: false,
        pages: 4,
        progress: Progress::default(),
        mark: None,
        left_here: None,
    }
}

fn library(name: &str) -> Category {
    Category {
        kind: CategoryKind::Library,
        id: name.to_owned(),
        name: name.to_owned(),
    }
}

fn row(library: Option<Category>, series: Vec<Series>, more: bool) -> (Option<Category>, Part) {
    (library, Part { series, more })
}

fn account() -> std::result::Result<Account, serde_json::Error> {
    serde_json::from_value(json!({
        "kind": "komga",
        "address": "http://example.org",
        "name": "reader",
        "key": "key",
    }))
}

fn linked() -> std::result::Result<Linked<Account>, serde_json::Error> {
    Ok(Linked {
        name: None,
        account: account()?,
    })
}

/// The answer to the last question about a shelf, which may be asked first.
fn bring(state: &mut State, shelf: ShelfId, rows: shelf::Result<HomeRows>) {
    if !state.home.awaited.contains_key(&shelf) {
        state.load_row(shelf);
    }
    let request = state.home.awaited[&shelf];
    state.learn(News::Home(request, shelf, rows));
}

/// What the server was just asked.
fn home(state: &State) -> Order {
    Order::Home(state.request, SERVER)
}

/// The answer about the series that is open.
fn describe(state: &mut State, details: shelf::Result<Details>) {
    let request = state.series.as_ref().map_or(0, |page| page.request);
    state.learn(News::Details(request, details.map(Inside::Books)));
}

/// A drive with two series, on the home screen.
fn state() -> State {
    let mut state = State::new(Vec::new(), PREFERENCES);
    let all = vec![series(DRIVES, "Alone"), series(DRIVES, "Blake")];
    bring(
        &mut state,
        DRIVES,
        Ok(HomeRows {
            started: Vec::new(),
            latest: vec![row(None, all, false)],
        }),
    );
    state.take_orders();
    state
}

/// The first of the three books of a series is read.
fn reading() -> State {
    let mut state = state();
    state.choose(0, 1);
    describe(
        &mut state,
        Ok(Details {
            series: series(DRIVES, "Blake"),
            authors: Vec::new(),
            genres: Vec::new(),
            summary: String::new(),
            flow: None,
            books: (1..=3).map(book).collect(),
        }),
    );
    state.choose(0, 0);
    open(&mut state, 1);
    state
}

fn open(state: &mut State, number: usize) {
    let size = Size {
        width: 1000,
        height: 1500,
    };
    let pages = Pages {
        sizes: vec![Some(size); 4],
        flow: None,
        version: None,
    };
    learn_pages(state, number, Ok((pages, Habit::default())));
}

/// The answer to the last book that was asked for.
fn learn_pages(state: &mut State, number: usize, pages: shelf::Result<(Pages, Habit)>) {
    let request = state.opening.as_ref().map_or(0, |(request, _)| *request);
    let opened = pages.map(|(pages, habit)| Opened::Pictures(pages, habit));
    state.learn(News::Pages(request, book(number).key, opened));
}

/// By the finger.
fn close(state: &mut State) {
    state.with_pictures(Reading::toggle_controls);
    state.choose_back();
}

fn press(state: &mut State, buttons: &[Button]) {
    for button in buttons {
        state.press(*button);
    }
}

#[test]
fn leaving_the_application_is_asked_twice() {
    let mut state = state();
    press(&mut state, &[Button::Back]);
    assert_eq!((state.home.row, state.dialog()), (None, None));
    assert_eq!(state.home.tops[state.home.top], Top::Home);
    press(&mut state, &[Button::Back]);
    assert_eq!(state.dialog(), Some((Dialog::Quit, 0)));
    press(&mut state, &[Button::Confirm]);
    assert_eq!((state.dialog(), state.has_left()), (None, false));

    press(&mut state, &[Button::Back, Button::Right, Button::Confirm]);
    assert!(state.has_left());
}

#[test]
fn the_menu_goes_back_to_the_row_that_was_left() {
    let mut state = state();
    press(&mut state, &[Button::Right, Button::Back]);
    assert_eq!(state.home.row, None);
    press(&mut state, &[Button::Confirm]);
    assert_eq!((state.home.row, state.home.columns[0]), (Some(0), 1));

    // From elsewhere in the menu too.
    press(&mut state, &[Button::Up, Button::Left, Button::Down]);
    assert_eq!((state.home.row, state.home.columns[0]), (Some(0), 1));
}

#[test]
fn the_whole_menu_is_reached_before_the_rows_come() {
    let mut state = State::new(Vec::new(), PREFERENCES);
    state.resize((400.0, 900.0), 1.0);
    assert_eq!(state.home.tops[state.home.top], Top::Home);
    press(&mut state, &[Button::Up]);
    assert_eq!(state.home.tops[state.home.top], Top::Search);
    press(&mut state, &[Button::Down]);
    assert_eq!(state.home.tops[state.home.top], Top::Home);
}

#[test]
fn the_home_of_the_menu_waits_for_the_rows() {
    let mut state = State::new(Vec::new(), PREFERENCES);
    press(&mut state, &[Button::Left, Button::Right, Button::Confirm]);
    let rows = HomeRows {
        started: vec![book(1)],
        latest: Vec::new(),
    };
    bring(&mut state, DRIVES, Ok(rows));
    assert_eq!(state.home.row, Some(0));
}

#[test]
fn a_finger_on_the_home_goes_to_the_first_row() {
    let mut state = state();
    let rows = HomeRows {
        started: vec![book(1)],
        latest: vec![row(None, vec![series(DRIVES, "Blake")], false)],
    };
    bring(&mut state, DRIVES, Ok(rows));
    press(&mut state, &[Button::Down]);
    assert_eq!(state.home.row, Some(1));
    state.choose_top(2);
    assert_eq!(state.home.row, Some(0));
}

#[test]
fn a_finger_leaves_by_the_buttons_only() {
    let mut state = state();
    state.choose_back();
    assert_eq!((state.dialog(), state.has_left()), (None, false));

    state.choose_top(0);
    state.choose_quit();
    assert_eq!(state.dialog(), Some((Dialog::Quit, 0)));
    // What is under the dialog does not hear the finger.
    state.choose(1, 5);
    assert_eq!(state.dialog(), Some((Dialog::Quit, 0)));
    state.choose(0, 1);
    assert!(state.has_left());
}

#[test]
fn the_categories_are_under_the_rows_in_an_upright_window() {
    let mut state = state();
    let category = Top::Category(DRIVES, None);
    press(&mut state, &[Button::Up, Button::Right]);
    assert_eq!(state.home.tops[state.home.top], category);

    state.resize((400.0, 900.0), 1.0);
    press(&mut state, &[Button::Up]);
    assert_eq!(state.home.row, Some(0));
    press(&mut state, &[Button::Up]);
    assert_eq!(state.home.tops[state.home.top], Top::Search);
    press(&mut state, &[Button::Right]);
    assert_eq!(state.home.tops[state.home.top], Top::Search);
    press(&mut state, &[Button::Down, Button::Down]);
    assert_eq!(state.home.row, None);
    assert_eq!(state.home.tops[state.home.top], Top::Home);
    press(&mut state, &[Button::Left]);
    assert_eq!(state.home.tops[state.home.top], Top::Home);
    press(&mut state, &[Button::Right]);
    assert_eq!(state.home.tops[state.home.top], category);
    press(&mut state, &[Button::Confirm]);
    assert_eq!(state.page(), Page::Grid);
}

#[test]
fn the_focus_comes_back_from_the_categories_to_the_last_row() -> TestResult {
    let mut state = State::new(vec![(SERVER, linked()?)], PREFERENCES);
    let comics = |name: &str, title: &str| {
        let latest = vec![series(SERVER, title)];
        row(Some(library(name)), latest, true)
    };
    let latest = vec![comics("Comics", "Asterix"), comics("Manga", "Aster")];
    let rows = HomeRows {
        started: Vec::new(),
        latest,
    };
    bring(&mut state, SERVER, Ok(rows.clone()));
    state.resize((400.0, 900.0), 1.0);
    press(&mut state, &[Button::Down]);
    let last = state.home.row;
    assert_eq!(last, Some(state.home.rows.len() - 1));
    let featured = |state: &State| state.home.featured().map(|it| it.series().clone());
    let shown = featured(&state);

    press(&mut state, &[Button::Down]);
    assert_eq!((state.home.row, featured(&state)), (None, shown.clone()));
    bring(&mut state, SERVER, Ok(rows));
    assert_eq!((state.home.row, featured(&state)), (None, shown));
    press(&mut state, &[Button::Up]);
    assert_eq!(state.home.row, last);

    // Once the window lies down, the categories are over the rows.
    press(&mut state, &[Button::Down]);
    state.resize((900.0, 400.0), 1.0);
    press(&mut state, &[Button::Down]);
    assert_eq!(state.home.row, last);
    Ok(())
}

#[test]
fn a_category_that_goes_away_leaves_the_focus_in_the_menu() {
    let mut state = state();
    state.resize((400.0, 900.0), 1.0);
    press(&mut state, &[Button::Down, Button::Right]);
    bring(&mut state, DRIVES, Ok(HomeRows::default()));
    assert_eq!(state.home.row, None);
    assert_eq!(state.home.tops[state.home.top], Top::Home);
    press(&mut state, &[Button::Up]);
    assert_eq!(state.home.row, Some(0));
}

#[test]
fn the_button_that_quits_is_only_among_the_settings() {
    let mut state = state();
    state.choose_quit();
    assert_eq!(state.dialog, None);
    state.choose_top(0);
    state.choose_quit();
    assert_eq!(state.dialog, Some((Dialog::Quit, 0)));
    let mut state = reading();
    state.choose_quit();
    assert_eq!(state.dialog, None);
}

#[test]
fn the_gesture_of_the_system_goes_back_to_the_home_screen_and_leaves_it() {
    let mut state = reading();
    for page in [Page::Series, Page::Home] {
        state.go_back_or_leave();
        assert_eq!((state.page(), state.has_left()), (page, false));
    }
    press(&mut state, &[Button::Back, Button::Back]);
    assert_eq!(state.dialog, Some((Dialog::Quit, 0)));
    state.go_back_or_leave();
    assert_eq!((state.dialog, state.has_left()), (None, false));
    state.go_back_or_leave();
    assert!(state.has_left());
}

#[test]
fn the_updates_come_last_among_the_settings() {
    let mut state = state();
    state.offer_updates(|| {});
    assert_eq!(state.settings().last(), Some(&Setting::Updates));
    let access = Access {
        is_given: false,
        ask: Some(|| {}),
    };
    state.limit_drives(access);
    let settings = state.settings();
    assert_eq!(&settings[2..], [Setting::Drives, Setting::Updates]);
}

#[test]
fn the_drives_are_only_asked_for_where_they_are_closed() {
    let mut state = state();
    state.learn(News::Drives { is_plugged: true });
    assert_eq!((state.dialog, state.settings().len()), (None, 2));

    let closed = Access {
        is_given: false,
        ask: Some(|| {}),
    };
    state.limit_drives(closed);
    assert_eq!(state.settings().last(), Some(&Setting::Drives));
    state.learn(News::Drives { is_plugged: false });
    assert_eq!(state.dialog, None);
    state.learn(News::Drives { is_plugged: true });
    assert_eq!(state.dialog, Some((Dialog::Drives, 0)));

    state.learn(News::Drives { is_plugged: false });
    assert_eq!(state.dialog, None);

    // Not while a book is read.
    let mut state = reading();
    state.limit_drives(closed);
    state.learn(News::Drives { is_plugged: true });
    assert_eq!(state.dialog, None);
    press(&mut state, &[Button::Back, Button::Back]);
    assert_eq!(state.dialog, Some((Dialog::Drives, 0)));

    let mut state = super::tests::state();
    state.limit_drives(Access {
        is_given: true,
        ..closed
    });
    state.learn(News::Drives { is_plugged: true });
    assert_eq!(state.dialog, None);
}

#[test]
fn a_book_that_is_closed_leads_back_to_its_series() {
    let mut state = reading();
    assert_eq!(state.page(), Page::Reading);
    assert!(state.beside(Beside::Previous).is_none());
    assert_eq!(state.beside(Beside::Next), Some(&book(2)));

    // Over the pages alone, no finger leaves the book.
    state.choose_back();
    assert_eq!(state.page(), Page::Reading);

    state.take_orders();
    close(&mut state);
    assert_eq!(state.page(), Page::Series);
    let close = Order::Close(id(DRIVES, "Blake 1"));
    assert_eq!(state.take_orders(), [close, Order::Settle(DRIVES)]);

    // Once the marks are made, what is shown is asked for again.
    state.learn(News::Settled(DRIVES));
    let last = state.request;
    let again = [
        Order::Home(last - 1, DRIVES),
        Order::Details(last, id(DRIVES, "Blake")),
    ];
    assert_eq!(state.take_orders(), again);
    press(&mut state, &[Button::Back]);
    assert_eq!(state.page(), Page::Home);
}

#[test]
fn a_book_that_opens_can_be_given_up() {
    let mut state = state();
    state.choose(0, 1);
    describe(
        &mut state,
        Ok(Details {
            series: series(DRIVES, "Blake"),
            authors: Vec::new(),
            genres: Vec::new(),
            summary: String::new(),
            flow: None,
            books: vec![book(1)],
        }),
    );
    press(&mut state, &[Button::Confirm]);
    assert!(state.is_opening());
    press(&mut state, &[Button::Back]);
    open(&mut state, 1);
    assert_eq!((state.page(), state.is_opening()), (Page::Series, false));

    // What was given up says nothing of what is opened again.
    press(&mut state, &[Button::Confirm]);
    let before = state.request - 1;
    state.take_orders();
    let given_up = Err(shelf::Error::Unwanted);
    state.learn(News::Pages(before, book(1).key, given_up));
    assert!(state.is_opening() && state.take_orders().is_empty());
    open(&mut state, 1);
    assert_eq!(state.page(), Page::Reading);
}

#[test]
fn a_screen_that_is_turned_while_a_book_opens_is_known_to_the_one_before() {
    let mut state = reading();
    state.resize((900.0, 400.0), 1.0);
    state.with_pages(|reading| reading.seek_to(9));
    state.with_pages(|reading| reading.turn(true));
    state.with_pages(|reading| reading.go_on());
    assert!(state.is_opening());
    state.resize((400.0, 900.0), 1.0);
    learn_pages(&mut state, 2, Err(shelf::Error::Gone));
    press(&mut state, &[Button::Confirm]);
    let widths = state
        .reading()
        .map(|it| it.placed(0).iter().map(|page| page.at.width).collect());
    assert_eq!(widths, Some(vec![400.0]));
}

#[test]
fn a_book_that_cannot_be_read_says_so() {
    let mut state = reading();
    close(&mut state);
    state.choose(1, 1);
    let damaged = Pages {
        sizes: Vec::new(),
        flow: None,
        version: None,
    };
    learn_pages(&mut state, 2, Ok((damaged, Habit::default())));
    let dialog = Dialog::Unreadable(Unreadable::Damaged);
    assert_eq!(state.dialog(), Some((dialog, 0)));
    press(&mut state, &[Button::Confirm]);
    assert_eq!((state.dialog(), state.page()), (None, Page::Series));

    state.choose(1, 1);
    let refused = shelf::Error::Server(server::Error::Refused);
    learn_pages(&mut state, 2, Err(refused));
    let dialog = Dialog::Unreadable(Unreadable::Refused);
    assert_eq!(state.dialog(), Some((dialog, 0)));
}

#[test]
fn a_mark_shows_before_the_server_answers() {
    let mut state = reading();
    close(&mut state);
    state.take_orders();
    // Held by a finger, and then the second button of what is asked.
    let mark = |state: &mut State| {
        state.choose_long(1);
        state.choose(0, 1);
    };
    mark(&mut state);
    let books = |state: &State| {
        let details = state.series().and_then(|page| page.details.clone());
        details.map(|it| it.books).unwrap_or_default()
    };
    assert!(books(&state)[1].progress.finished);
    assert!(matches!(
        &state.take_orders()[..],
        [Order::Choose { book: key, choice: Choice::Here(Progress { page: 3, finished: true, .. }), .. }, Order::Settle(DRIVES)] if *key == book(2).key
    ));
    mark(&mut state);
    assert_eq!(books(&state)[1].progress, Progress::default());
}

#[test]
fn an_answer_that_was_asked_again_since_is_not_shown() {
    let rows = |title: &str| HomeRows {
        started: Vec::new(),
        latest: vec![row(None, vec![series(DRIVES, title)], false)],
    };
    let mut state = State::new(Vec::new(), PREFERENCES);
    let first = state.request;
    state.learn(News::Drives { is_plugged: true });
    state.learn(News::Home(first + 1, DRIVES, Ok(rows("New"))));
    state.learn(News::Home(first, DRIVES, Ok(rows("Old"))));
    let shown = [Row::Latest(
        DRIVES,
        None,
        Part {
            series: vec![series(DRIVES, "New")],
            more: false,
        },
    )];
    assert_eq!(state.home.rows, shown);
}

#[test]
fn the_focus_stays_on_its_series_when_others_come() {
    let mut state = state();
    press(&mut state, &[Button::Right]);
    let all = ["Alone", "Asterix", "Blake"].map(|title| series(DRIVES, title));
    let rows = HomeRows {
        started: Vec::new(),
        latest: vec![row(None, all.to_vec(), false)],
    };
    bring(&mut state, DRIVES, Ok(rows));
    assert_eq!(state.home.columns, [2]);
}

#[test]
fn a_series_of_a_server_is_copied_to_this_device() -> TestResult {
    let mut state = State::new(vec![(SERVER, linked()?)], PREFERENCES);
    let latest = row(
        Some(library("Comics")),
        vec![series(SERVER, "Asterix")],
        false,
    );
    let rows = HomeRows {
        started: Vec::new(),
        latest: vec![latest],
    };
    bring(&mut state, SERVER, Ok(rows));
    press(&mut state, &[Button::Confirm]);
    let volume = |number: usize, finished| Book {
        key: id(SERVER, &format!("Asterix {number}")),
        series: id(SERVER, "Asterix"),
        progress: Progress {
            finished,
            ..Progress::default()
        },
        ..book(number)
    };
    let details = Details {
        series: series(SERVER, "Asterix"),
        authors: Vec::new(),
        genres: Vec::new(),
        summary: String::new(),
        flow: None,
        books: vec![volume(1, true), volume(2, false), volume(3, false)],
    };
    describe(&mut state, Ok(details.clone()));
    state.take_orders();

    // Those that are left to read.
    let keys = |numbers: &[usize]| -> Vec<Id> {
        let keys = numbers.iter();
        keys.map(|number| id(SERVER, &format!("Asterix {number}")))
            .collect()
    };
    press(&mut state, &[Button::Right, Button::Confirm]);
    let copy = Order::Copy(details.clone(), keys(&[2, 3]));
    assert_eq!(state.take_orders(), [copy]);
    assert_eq!(state.copy(&keys(&[2])[0]), Some(Copy::Waiting));
    assert_eq!(state.copies(), Copies::Pending);

    // The button is under the first in an upright window.
    let button = |state: &State| state.series.as_ref().map(|page| (page.button, page.focus));
    press(&mut state, &[Button::Left]);
    state.resize((400.0, 900.0), 1.0);
    press(&mut state, &[Button::Right]);
    assert_eq!(button(&state), Some((0, None)));
    press(&mut state, &[Button::Down]);
    assert_eq!(button(&state), Some((1, None)));
    press(&mut state, &[Button::Down, Button::Up, Button::Up]);
    assert_eq!(button(&state), Some((0, None)));

    // One of them is not, after all.
    state.choose_long(1);
    state.choose(0, 2);
    let uncopy = Order::Uncopy(id(SERVER, "Asterix"), keys(&[2]));
    assert_eq!(state.take_orders(), [uncopy]);
    assert_eq!(state.copies(), Copies::Missing);

    // Another could not be copied: it is tried again, or removed.
    let mut copied = Copied::default();
    copied.states.insert(keys(&[2])[0].clone(), Copy::Whole);
    copied.states.insert(keys(&[3])[0].clone(), Copy::Failed);
    state.learn(News::Copies(SERVER, copied));
    assert_eq!(state.copies(), Copies::Missing);
    state.choose_long(2);
    state.choose(0, 3);
    let copy = Order::Copy(details.clone(), keys(&[3]));
    assert_eq!(state.take_orders(), [copy]);
    state.choose_long(2);
    state.choose(0, 3);
    assert!(state.take_orders().is_empty());
    press(&mut state, &[Button::Back]);

    // The focus stays on its book, and so does what is asked about it.
    state.choose_long(1);
    let mut shorter = details.clone();
    shorter.books.remove(0);
    describe(&mut state, Ok(shorter));
    let focus = |state: &State| state.series.as_ref().and_then(|page| page.focus);
    assert_eq!(focus(&state), Some(0));
    assert!(state.dialog().is_some());
    let mut without = details;
    without.books.remove(1);
    describe(&mut state, Ok(without));
    assert_eq!(state.dialog(), None);
    Ok(())
}

#[test]
fn a_copy_that_is_whole_is_removed_once_it_is_agreed() -> TestResult {
    let mut state = State::new(vec![(SERVER, linked()?)], PREFERENCES);
    let latest = row(
        Some(library("Comics")),
        vec![series(SERVER, "Asterix")],
        false,
    );
    let rows = HomeRows {
        started: Vec::new(),
        latest: vec![latest],
    };
    bring(&mut state, SERVER, Ok(rows));
    press(&mut state, &[Button::Confirm]);
    let key = |number: usize| id(SERVER, &format!("Asterix {number}"));
    let volume = |number| Book {
        key: key(number),
        series: id(SERVER, "Asterix"),
        ..book(number)
    };
    let details = Details {
        series: series(SERVER, "Asterix"),
        authors: Vec::new(),
        genres: Vec::new(),
        summary: String::new(),
        flow: None,
        books: vec![volume(1), volume(2)],
    };
    describe(&mut state, Ok(details));
    let learn = |state: &mut State, second| {
        let mut copied = Copied::default();
        copied.states.insert(key(1), Copy::Whole);
        copied.states.insert(key(2), second);
        state.learn(News::Copies(SERVER, copied));
        state.take_orders();
    };

    // What is there stays when the rest is given up.
    learn(&mut state, Copy::Part(1, 4));
    press(&mut state, &[Button::Right, Button::Confirm]);
    let uncopy = |number| Order::Uncopy(id(SERVER, "Asterix"), vec![key(number)]);
    assert_eq!(state.take_orders(), [uncopy(2)]);

    learn(&mut state, Copy::Whole);
    assert_eq!((state.copies(), state.whole_copies()), (Copies::Whole, 2));
    press(&mut state, &[Button::Confirm, Button::Confirm]);
    assert!(state.take_orders().is_empty());
    press(
        &mut state,
        &[Button::Confirm, Button::Right, Button::Confirm],
    );
    let all = Order::UncopySeries(id(SERVER, "Asterix"));
    assert_eq!(state.take_orders(), [all]);

    learn(&mut state, Copy::Whole);
    state.choose_long(0);
    state.choose(0, 2);
    assert!(state.take_orders().is_empty());
    state.choose(0, 1);
    assert_eq!(state.take_orders(), [uncopy(1)]);
    Ok(())
}

#[test]
fn what_is_on_this_device_is_there_when_the_server_is_not() -> TestResult {
    let mut state = State::new(vec![(SERVER, linked()?)], PREFERENCES);
    let copied = Copied {
        series: vec![series(SERVER, "Blake")],
        started: vec![book(1)],
        ..Copied::default()
    };
    state.learn(News::Copies(SERVER, copied.clone()));
    let mut rows = vec![Row::Started(copied.started), Row::Copies(copied.series)];
    assert_eq!(state.home.rows, rows);
    let gone = server::Error::Unreachable(ureq::Error::ConnectionFailed);
    bring(&mut state, SERVER, Err(shelf::Error::Server(gone)));
    rows.push(Row::Notice(SERVER, Notice::Unreachable));
    assert_eq!(state.home.rows, rows);
    Ok(())
}

#[test]
fn a_category_is_open_from_the_top() -> TestResult {
    let mut state = State::new(vec![(SERVER, linked()?)], PREFERENCES);
    let rows = |names: &[&str]| {
        let latest = names.iter();
        let latest = latest.map(|name| {
            let one = vec![series(SERVER, "Asterix")];
            row(Some(library(name)), one, false)
        });
        Ok(HomeRows {
            started: Vec::new(),
            latest: latest.collect(),
        })
    };
    bring(&mut state, SERVER, rows(&["Comics", "Mangas"]));
    press(&mut state, &[Button::Up, Button::Right, Button::Right]);
    // What has the focus keeps it when another comes before.
    bring(&mut state, SERVER, rows(&["Albums", "Comics", "Mangas"]));
    state.take_orders();
    press(&mut state, &[Button::Confirm]);
    let subject = Subject::Category(SERVER, Some(library("Mangas")));
    assert_eq!(state.grid().map(|grid| &grid.subject), Some(&subject));

    // All that the drives have.
    press(&mut state, &[Button::Back]);
    let all = vec![series(DRIVES, "Blake")];
    let latest = vec![row(None, all, false)];
    let started = Vec::new();
    bring(&mut state, DRIVES, Ok(HomeRows { started, latest }));
    state.take_orders();
    state.choose_top(3);
    let part = Order::Part {
        request: state.request,
        shelf: DRIVES,
        category: None,
        part: 0,
    };
    assert_eq!(state.take_orders(), [part]);
    Ok(())
}

/// Two libraries, on the home screen.
fn libraries() -> std::result::Result<State, serde_json::Error> {
    let mut state = State::new(vec![(SERVER, linked()?)], PREFERENCES);
    let latest = |name| row(Some(library(name)), vec![series(SERVER, "Asterix")], true);
    let rows = HomeRows {
        started: Vec::new(),
        latest: vec![latest("Comics"), latest("Mangas")],
    };
    bring(&mut state, SERVER, Ok(rows));
    Ok(state)
}

fn fill_grid(state: &mut State, count: usize) {
    let series = (0..count).map(|it| series(SERVER, &it.to_string()));
    let part = Part {
        series: series.collect(),
        more: false,
    };
    state.learn(News::Part(state.request, 0, Ok(part)));
}

#[test]
fn a_library_is_a_page_of_the_menu() -> TestResult {
    let mut state = libraries()?;
    let seen = |state: &State| (state.above(), state.section(), state.home.top);
    press(&mut state, &[Button::Up, Button::Right, Button::Confirm]);
    assert_eq!(seen(&state), (0, Some(3), 3));
    // The focus waits in the menu for the series.
    assert!(state.is_in_menu());
    fill_grid(&mut state, 3);
    assert!(!state.is_in_menu());

    press(&mut state, &[Button::Down]);
    press(&mut state, &[Button::Confirm]);
    assert_eq!((state.page(), state.above()), (Page::Series, 1));
    press(&mut state, &[Button::Back]);
    let focus = |state: &State| state.library().map(|grid| grid.focus);
    assert_eq!((state.page(), focus(&state)), (Page::Grid, Some(1)));

    // Another one takes its place, and the home then takes that of both.
    press(&mut state, &[Button::Back, Button::Right, Button::Confirm]);
    assert_eq!(seen(&state), (0, Some(4), 4));
    press(&mut state, &[Button::Back]);
    assert_eq!((state.page(), seen(&state)), (Page::Home, (0, Some(2), 2)));
    assert_eq!(state.dialog(), None);
    press(&mut state, &[Button::Back]);
    assert_eq!(state.dialog(), Some((Dialog::Quit, 0)));
    Ok(())
}

#[test]
fn a_finger_goes_from_a_library_to_any_page_of_the_menu() -> TestResult {
    let mut state = libraries()?;
    state.choose_top(4);
    fill_grid(&mut state, 3);
    press(&mut state, &[Button::Right]);
    state.take_signs();
    state.choose_top(4);
    assert_eq!(state.library().map(|grid| grid.focus), Some(0));
    assert_eq!(state.take_signs(), [Sign::Start]);
    state.choose_top(0);
    assert_eq!((state.page(), state.above()), (Page::Settings, 0));
    assert!(state.library().is_none());
    state.choose_top(1);
    assert_eq!((state.page(), state.above()), (Page::Asking, 1));
    // What is over the menu hides it.
    state.choose_top(2);
    assert_eq!(state.page(), Page::Asking);
    state.type_in(0, Input::Cancel);
    state.choose_back();
    assert_eq!((state.page(), state.above()), (Page::Home, 0));
    Ok(())
}

#[test]
fn the_focus_stays_in_the_menu_when_it_moves_there_before_the_series_come() -> TestResult {
    let mut state = libraries()?;
    press(&mut state, &[Button::Up, Button::Right, Button::Confirm]);
    press(&mut state, &[Button::Right]);
    fill_grid(&mut state, 3);
    assert_eq!((state.is_in_menu(), state.home.top), (true, 4));
    Ok(())
}

#[test]
fn the_menu_is_at_both_ends_of_a_library_in_an_upright_window() -> TestResult {
    let mut state = libraries()?;
    state.resize((400.0, 900.0), 1.0);
    state.choose_top(3);
    fill_grid(&mut state, 1);
    press(&mut state, &[Button::Down]);
    assert_eq!((state.is_in_menu(), state.home.top), (true, 3));
    press(&mut state, &[Button::Up]);
    assert!(!state.is_in_menu());
    press(&mut state, &[Button::Up]);
    assert_eq!((state.is_in_menu(), state.home.top), (true, 1));
    press(&mut state, &[Button::Down]);
    assert!(!state.is_in_menu());
    Ok(())
}

#[test]
fn a_library_whose_drive_goes_away_leaves_the_menu_to_the_others() {
    let mut state = state();
    state.choose_top(3);
    assert_eq!(state.section(), Some(3));
    bring(&mut state, DRIVES, Ok(HomeRows::default()));
    assert_eq!((state.page(), state.section()), (Page::Grid, None));
    press(&mut state, &[Button::Back]);
    assert_eq!(state.page(), Page::Home);
}

#[test]
fn the_home_screen_tells_about_what_has_the_focus() -> TestResult {
    let mut state = State::new(vec![(SERVER, linked()?)], PREFERENCES);
    let latest = vec![row(None, vec![series(DRIVES, "Alone")], false)];
    let started = vec![book(1)];
    bring(&mut state, DRIVES, Ok(HomeRows { started, latest }));
    state.take_orders();
    let blake = id(DRIVES, "Blake");
    state.rest();
    assert_eq!(state.take_orders(), [Order::About(blake.clone())]);
    let about = About {
        authors: vec!["Jacobs".to_owned()],
        genres: Vec::new(),
        summary: String::new(),
        books: 3,
    };
    state.learn(News::About(blake.clone(), about.clone()));
    state.rest();
    assert!(state.take_orders().is_empty());
    assert_eq!(state.home.about(&blake), Some(&about));

    press(&mut state, &[Button::Down]);
    let alone = series(DRIVES, "Alone");
    assert_eq!(state.home.featured(), Some(Featured::Series(&alone)));
    Ok(())
}

#[test]
fn the_focus_stays_on_its_row_when_others_come() -> TestResult {
    let mut state = State::new(vec![(SERVER, linked()?)], PREFERENCES);
    let comics = || {
        row(
            Some(library("Comics")),
            vec![series(SERVER, "Asterix")],
            true,
        )
    };
    bring(
        &mut state,
        SERVER,
        Ok(HomeRows {
            started: Vec::new(),
            latest: vec![comics()],
        }),
    );
    assert_eq!(state.home.row, Some(0));
    press(&mut state, &[Button::Right]);

    // A drive was plugged in: its row comes first.
    bring(
        &mut state,
        DRIVES,
        Ok(HomeRows {
            started: vec![book(1)],
            latest: vec![row(None, vec![series(DRIVES, "Blake")], false)],
        }),
    );
    assert_eq!(state.home.rows.len(), 3);
    assert_eq!((state.home.row, state.home.columns[2]), (Some(2), 1));

    // The last card opens the whole library.
    state.take_orders();
    press(&mut state, &[Button::Confirm]);
    assert_eq!(state.page(), Page::Grid);
    let part = |request, part| Order::Part {
        request,
        shelf: SERVER,
        category: Some(library("Comics")),
        part,
    };
    let first = state.request;
    assert_eq!(state.take_orders(), [part(first, 0)]);
    state.learn(News::Part(first, 0, Ok(comics().1)));
    assert_eq!(state.take_orders(), [part(first, 1)]);

    // Opened again before the answers to the first time.
    press(&mut state, &[Button::Back, Button::Back]);
    press(&mut state, &[Button::Confirm, Button::Confirm]);
    let second = state.request;
    state.take_orders();
    for (request, number) in [(first, 1), (second, 0), (second, 1)] {
        state.learn(News::Part(request, number, Ok(comics().1)));
    }
    assert_eq!(state.take_orders(), [part(second, 1), part(second, 2)]);
    assert_eq!(state.grid().map(|grid| grid.series.len()), Some(2));
    Ok(())
}

#[test]
fn a_server_that_does_not_answer_leaves_what_it_brought() -> TestResult {
    let mut state = State::new(vec![(SERVER, linked()?)], PREFERENCES);
    let latest = row(
        Some(library("Comics")),
        vec![series(SERVER, "Asterix")],
        false,
    );
    bring(
        &mut state,
        SERVER,
        Ok(HomeRows {
            started: Vec::new(),
            latest: vec![latest.clone()],
        }),
    );
    let gone = server::Error::Failed(ureq::Error::BadUri("cut".to_owned()));
    bring(&mut state, SERVER, Err(shelf::Error::Server(gone)));
    let rows = [
        Row::Latest(SERVER, Some(library("Comics")), latest.1),
        Row::Notice(SERVER, Notice::Failed),
    ];
    assert_eq!(state.home.rows, rows);

    // It is tried again.
    state.take_orders();
    state.choose(1, 0);
    assert_eq!(state.take_orders(), [home(&state)]);
    Ok(())
}

#[test]
fn the_focus_comes_back_to_the_rows_that_were_gone() -> TestResult {
    let mut state = State::new(vec![(SERVER, linked()?)], PREFERENCES);
    bring(&mut state, DRIVES, Ok(HomeRows::default()));
    let gone = || server::Error::Failed(ureq::Error::BadUri("cut".to_owned()));
    bring(&mut state, SERVER, Err(shelf::Error::Server(gone())));
    assert_eq!(state.home.rows, [Row::Notice(SERVER, Notice::Failed)]);

    // The notice goes when it is chosen, until the answer.
    press(&mut state, &[Button::Up, Button::Down, Button::Confirm]);
    let comics = || HomeRows {
        started: Vec::new(),
        latest: vec![row(
            Some(library("Comics")),
            vec![series(SERVER, "Asterix")],
            false,
        )],
    };
    bring(&mut state, SERVER, Ok(comics()));
    assert_eq!(state.home.row, Some(0));

    // A reader who went to the top stays there.
    press(&mut state, &[Button::Up]);
    bring(&mut state, SERVER, Ok(comics()));
    assert_eq!(state.home.row, None);
    Ok(())
}

#[test]
fn a_series_that_is_not_told_about_is_asked_once() -> TestResult {
    let mut state = State::new(vec![(SERVER, linked()?)], PREFERENCES);
    let comics = || HomeRows {
        started: Vec::new(),
        latest: vec![row(
            Some(library("Comics")),
            vec![series(SERVER, "Asterix")],
            false,
        )],
    };
    bring(&mut state, SERVER, Ok(comics()));
    state.take_orders();
    let about = [Order::About(series(SERVER, "Asterix").key)];
    state.rest();
    assert_eq!(state.take_orders(), about);
    state.rest();
    assert!(state.take_orders().is_empty());

    // The server may tell the next time.
    bring(&mut state, SERVER, Ok(comics()));
    state.take_orders();
    state.rest();
    assert_eq!(state.take_orders(), about);
    Ok(())
}

#[test]
fn a_press_before_the_rows_come_leaves_the_focus_to_them() {
    let mut state = State::new(Vec::new(), PREFERENCES);
    press(&mut state, &[Button::Down, Button::Up, Button::Next]);
    let rows = HomeRows {
        started: vec![book(1)],
        latest: Vec::new(),
    };
    bring(&mut state, DRIVES, Ok(rows));
    assert_eq!(state.home.row, Some(0));
}

#[test]
fn the_focus_stays_on_its_series_when_a_drive_comes() {
    let mut state = State::new(Vec::new(), PREFERENCES);
    let part = |titles: &[&str]| Part {
        series: titles.iter().map(|title| series(DRIVES, title)).collect(),
        more: false,
    };
    let latest = vec![(None, part(&["Blake"]))];
    let started = Vec::new();
    bring(&mut state, DRIVES, Ok(HomeRows { started, latest }));
    state.choose_top(3);
    state.learn(News::Part(state.request, 0, Ok(part(&["Blake"]))));
    let focus = |state: &State| {
        let grid = state.grid().map(|grid| (grid.series.len(), grid.focus));
        grid.unwrap_or_default()
    };
    assert_eq!(focus(&state), (1, 0));

    // Two drives come one after the other, and the answers in another order.
    state.learn(News::Drives { is_plugged: true });
    let older = state.request;
    state.learn(News::Drives { is_plugged: true });
    let newer = state.request;
    let all = ["Alone", "Asterix", "Blake"];
    state.learn(News::Part(newer, 0, Ok(part(&all))));
    state.learn(News::Part(older, 0, Ok(part(&all[1..]))));
    assert_eq!(focus(&state), (3, 2));
}

#[test]
fn the_focus_comes_back_to_what_was_chosen_at_the_top() {
    let rows = || {
        Ok(HomeRows {
            started: vec![book(1)],
            latest: Vec::new(),
        })
    };
    // Before the rows come.
    let mut state = State::new(Vec::new(), PREFERENCES);
    press(&mut state, &[Button::Left, Button::Confirm]);
    assert_eq!(state.page(), Page::Asking);
    bring(&mut state, DRIVES, rows());
    assert_eq!(state.home.row, None);

    // By a finger, after the rows were used.
    let mut state = State::new(Vec::new(), PREFERENCES);
    bring(&mut state, DRIVES, rows());
    press(&mut state, &[Button::Right]);
    state.choose_top(0);
    assert_eq!(state.page(), Page::Settings);
    bring(&mut state, DRIVES, rows());
    assert_eq!(state.home.row, None);
}

fn find(request: Request, address: &str) -> Order {
    Order::Find {
        request,
        address: address.to_owned(),
    }
}

fn question(state: &State) -> Option<Question> {
    state.asking().map(|asking| asking.question)
}

fn type_text(state: &mut State, text: &str) {
    for letter in text.chars() {
        state.type_in(0, Input::Typed(letter));
    }
    state.type_in(0, Input::Done);
}

#[test]
fn a_server_is_linked_step_by_step() -> TestResult {
    let mut state = state();
    state.choose_top(0);
    state.choose(0, 0);
    assert_eq!(question(&state), Some(Question::Address));
    type_text(&mut state, "example.org");
    assert_eq!(state.take_orders(), [find(2, "example.org")]);

    let found = Found {
        kind: server::Kind::Komga,
        address: "http://example.org".to_owned(),
        is_open: false,
    };
    state.learn(News::Found(2, Ok(found.clone())));
    assert_eq!(question(&state), Some(Question::Name));
    type_text(&mut state, "reader");
    type_text(&mut state, "wrong");
    state.learn(News::SignedIn(4, Err(server::Error::Refused)));
    let trouble = state.asking().and_then(|asking| asking.trouble);
    assert_eq!(trouble, Some(Trouble::Refused));

    state.take_orders();
    state.type_in(0, Input::Done);
    assert!(matches!(&state.take_orders()[..], [Order::SignIn { .. }]));
    state.learn(News::SignedIn(5, Ok(account()?)));
    assert_eq!(state.page(), Page::Home);
    assert_eq!(
        state.take_orders(),
        [Order::Link {
            account: account()?,
            before: None,
        }]
    );
    state.learn(News::Linked {
        shelf: SERVER,
        replaced: Vec::new(),
        account: account()?,
    });
    assert!(state.account(SERVER).is_some());
    assert_eq!(state.take_orders(), [home(&state)]);
    Ok(())
}

#[test]
fn a_late_answer_is_not_taken_for_another() -> TestResult {
    let mut state = state();
    state.choose_top(0);
    state.choose(0, 0);
    type_text(&mut state, "wrong.org");
    state.type_in(0, Input::Cancel);
    type_text(&mut state, "/right");
    let orders = [find(2, "wrong.org"), find(3, "wrong.org/right")];
    assert_eq!(state.take_orders(), orders);
    let found = |address: &str| {
        Ok(Found {
            kind: server::Kind::Komga,
            address: address.to_owned(),
            is_open: false,
        })
    };
    state.learn(News::Found(2, found("http://wrong.org")));
    assert_eq!(question(&state), Some(Question::Address));
    state.learn(News::Found(3, found("http://right.org")));
    assert_eq!(question(&state), Some(Question::Name));

    // Giving up leaves things as they were.
    type_text(&mut state, "reader");
    type_text(&mut state, "password");
    state.take_orders();
    state.type_in(0, Input::Pressed(Key::Back));
    state.learn(News::SignedIn(5, Ok(account()?)));
    assert_eq!(state.take_orders(), []);
    assert_eq!(question(&state), Some(Question::Password));
    Ok(())
}

#[test]
fn a_catalogue_that_is_open_asks_for_no_name() -> TestResult {
    let mut state = state();
    state.choose_top(0);
    state.choose(0, 0);
    type_text(&mut state, "example.org");
    state.take_orders();
    let found = Found {
        kind: server::Kind::Opds,
        address: "http://example.org/opds".to_owned(),
        is_open: true,
    };
    state.learn(News::Found(2, Ok(found.clone())));
    let sign_in = Order::SignIn {
        request: 2,
        found,
        name: String::new(),
        password: Password(String::new()),
    };
    assert_eq!(state.take_orders(), [sign_in]);
    state.learn(News::SignedIn(2, Ok(account()?)));
    assert_eq!(state.page(), Page::Home);
    Ok(())
}

#[test]
fn a_series_that_holds_others_opens_as_a_library() -> TestResult {
    let mut state = State::new(vec![(SERVER, linked()?)], PREFERENCES);
    let latest = row(Some(library("All")), vec![series(SERVER, "Comics")], false);
    let rows = HomeRows {
        started: Vec::new(),
        latest: vec![latest],
    };
    bring(&mut state, SERVER, Ok(rows));
    let subject = |state: &State| state.grid().map(|grid| grid.subject.clone());
    for (inside, outside) in [("Comics", None), ("Belgium", Some("Comics"))] {
        press(&mut state, &[Button::Confirm]);
        assert_eq!(state.page(), Page::Series);
        let request = state.series.as_ref().map_or(0, |page| page.request);
        let name = Inside::Series(inside.to_owned());
        state.learn(News::Details(request, Ok(name)));
        assert_eq!(state.page(), Page::Grid);
        let open = Subject::Category(SERVER, Some(library(inside)));
        assert_eq!(subject(&state), Some(open));
        assert_eq!(state.grids.len(), 1 + usize::from(outside.is_some()));
        let part = Part {
            series: vec![series(SERVER, "Belgium")],
            more: false,
        };
        state.learn(News::Part(state.request, 0, Ok(part)));
        if outside.is_none() {
            state.leave_at(40.0);
        }
    }
    let place = |state: &State| state.grid().map(|grid| (state.grids().len(), grid.left_at));
    assert_eq!(place(&state), Some((2, None)));
    press(&mut state, &[Button::Back]);
    assert_eq!(place(&state), Some((1, Some(40.0))));
    assert_eq!(
        subject(&state),
        Some(Subject::Category(SERVER, Some(library("Comics"))))
    );
    press(&mut state, &[Button::Back]);
    assert_eq!((state.page(), subject(&state)), (Page::Home, None));
    Ok(())
}

#[test]
fn a_grid_goes_on_after_a_part_with_nothing_to_show() {
    let mut state = state();
    state.open_grid(Subject::Category(DRIVES, None));
    state.take_orders();
    let empty = Part {
        series: Vec::new(),
        more: true,
    };
    state.learn(News::Part(state.request, 0, Ok(empty)));
    assert!(matches!(
        state.take_orders()[..],
        [Order::Part { part: 1, .. }]
    ));
}

#[test]
fn a_novel_is_laid_out_before_it_is_read() -> TestResult {
    let mut state = State::new(Vec::new(), PREFERENCES);
    bring(
        &mut state,
        DRIVES,
        Ok(HomeRows {
            started: vec![book(1)],
            latest: Vec::new(),
        }),
    );
    state.press(Button::Confirm);
    let request = state.opening.as_ref().ok_or("nothing is opened")?.0;
    let outline = novel::Outline {
        parts: vec![0, 1],
        contents: Vec::new(),
    };
    state.take_orders();
    let opened = Ok(Opened::Novel(outline, None));
    state.learn(News::Pages(request, book(1).key, opened));
    assert_eq!(state.page(), Page::Reading);
    let orders = state.take_orders();
    let [Order::Lay { request, parts, .. }] = &orders[..] else {
        return Err(format!("{orders:?}").into());
    };
    assert_eq!(*parts, [0, 1]);
    for part in 0..2 {
        let laid = novel::Part {
            starts: vec![0],
            length: 10,
            entries: Vec::new(),
        };
        state.learn(News::Laid(*request, novel::Told::Part(part, laid)));
    }
    state.press(Button::Next);
    assert!(matches!(
        state.take_orders()[..],
        [Order::Mark {
            progress: Progress { finished: true, .. },
            ..
        }]
    ));
    // The settings are for all the novels.
    state.press(Button::RightTrigger);
    let orders = state.take_orders();
    let [Order::Keep(kept), Order::Lay { parts, .. }] = &orders[..] else {
        return Err(format!("{orders:?}").into());
    };
    assert_eq!(*parts, [1, 0]);
    assert_ne!(kept.text, Text::USUAL);
    state.with_novel(|novel| novel.set_text(Text::USUAL));
    let orders = state.take_orders();
    assert!(matches!(orders[..], [Order::Keep(_), Order::Lay { .. }]));
    state.with_novel(|novel| novel.set_text(Text::USUAL));
    assert_eq!(state.take_orders(), []);
    state.press(Button::Back);
    assert_ne!(state.page(), Page::Reading);
    let orders = state.take_orders();
    assert!(orders.contains(&Order::Close(book(1).key)));
    Ok(())
}

#[test]
fn the_home_of_a_server_is_asked_for_again_once_there_is_a_network() -> TestResult {
    let mut state = State::new(vec![(SERVER, linked()?)], PREFERENCES);
    state.take_orders();
    // It is about to say that it cannot be reached.
    state.reconnect();
    assert_eq!(state.take_orders(), [home(&state)]);
    let gone = server::Error::Unreachable(ureq::Error::ConnectionFailed);
    bring(&mut state, SERVER, Err(shelf::Error::Server(gone)));
    bring(&mut state, DRIVES, Ok(HomeRows::default()));
    state.reconnect();
    assert_eq!(state.take_orders(), [home(&state)]);
    let failed = server::Error::Failed(ureq::Error::BadUri("cut".to_owned()));
    bring(&mut state, SERVER, Err(shelf::Error::Server(failed)));
    state.reconnect();
    assert_eq!(state.take_orders(), []);
    Ok(())
}

#[test]
fn the_reader_chooses_between_two_places() {
    let at = |page| Progress {
        page,
        ..Progress::default()
    };
    let divided = || {
        let mut state = State::new(Vec::new(), PREFERENCES);
        state.open(Book {
            progress: at(3),
            left_here: Some(at(1)),
            ..book(1)
        });
        state.take_orders();
        state
    };
    // The furthest place has the focus.
    let mut state = divided();
    assert_eq!(state.dialog(), Some((Dialog::Places, 2)));
    state.press(Button::Confirm);
    assert!(matches!(
        &state.take_orders()[..],
        [Order::Choose { choice: Choice::Elsewhere(it), .. }, Order::Pages { book, .. }]
            if *it == at(3) && book.progress == at(3) && book.left_here.is_none()
    ));

    let mut state = divided();
    state.press(Button::Up);
    state.press(Button::Confirm);
    assert!(matches!(
        &state.take_orders()[..],
        [Order::Choose { choice: Choice::Here(it), .. }, Order::Pages { book, .. }]
            if *it == at(1) && book.progress == at(1)
    ));

    let give_up: [fn(&mut State); 2] = [|it| it.press(Button::Back), |it| it.choose(0, 0)];
    for give_up in give_up {
        let mut state = divided();
        give_up(&mut state);
        assert!(state.dialog().is_none() && state.divided().is_none());
        assert!(state.take_orders().is_empty());
    }
}

const OTHER: ShelfId = 2;

/// Signed in to two servers, of which the first has comics and the second novels.
fn two_servers() -> std::result::Result<State, Box<dyn std::error::Error>> {
    let other = serde_json::from_value(json!({
        "name": null,
        "account": {
            "kind": "kavita",
            "address": "http://novels.example.org",
            "name": "reader",
            "key": "key",
        },
    }))?;
    let servers = vec![(SERVER, linked()?), (OTHER, other)];
    let mut state = State::new(servers, PREFERENCES);
    bring(&mut state, DRIVES, Ok(HomeRows::default()));
    bring(&mut state, SERVER, Ok(brought(SERVER, "Comics", 1)));
    bring(&mut state, OTHER, Ok(brought(OTHER, "Novels", 2)));
    state.take_orders();
    Ok(state)
}

/// A library, and a book that was read at some second.
fn brought(shelf: ShelfId, name: &str, at: i64) -> HomeRows {
    let mut read = book(1);
    read.key = id(shelf, "read");
    read.progress = Progress {
        page: 1,
        at: Timestamp::from_second(at).ok(),
        ..Progress::default()
    };
    HomeRows {
        started: vec![read],
        latest: vec![row(
            Some(library(name)),
            vec![series(shelf, "Asterix")],
            false,
        )],
    }
}

fn unreachable() -> shelf::Error {
    shelf::Error::Server(server::Error::Unreachable(ureq::Error::ConnectionFailed))
}

#[test]
fn servers_are_read_as_one() -> TestResult {
    let mut state = two_servers()?;
    let started = |state: &State| match &state.home.rows[0] {
        Row::Started(books) => books.iter().map(|book| book.key.shelf).collect(),
        _ => Vec::new(),
    };
    assert_eq!(started(&state), [OTHER, SERVER]);
    assert_eq!(state.home.rows.len(), 3);

    // One that goes away leaves the others as they are.
    state.home.trouble.clear();
    bring(&mut state, SERVER, Err(unreachable()));
    assert_eq!(started(&state), [OTHER]);
    // It is told after what it brought before.
    let told = Row::Notice(SERVER, Notice::Unreachable);
    assert_eq!(state.home.rows.get(2), Some(&told));
    assert_eq!(state.trouble(OTHER), None);

    // It is the only one that is asked again.
    state.take_orders();
    state.choose(2, 0);
    assert_eq!(state.take_orders(), [home(&state)]);
    Ok(())
}

#[test]
fn libraries_of_the_same_name_tell_where_they_are() -> TestResult {
    let mut state = two_servers()?;
    let comics = library("Comics");
    assert_eq!(state.category_name(SERVER, &comics), "Comics");
    bring(&mut state, OTHER, Ok(brought(OTHER, "comics", 2)));
    assert_eq!(state.category_name(SERVER, &comics), "Comics · Komga");
    assert_eq!(state.category_name(OTHER, &comics), "Comics · Kavita");
    Ok(())
}

#[test]
fn a_search_shows_what_each_shelf_finds_as_it_comes() -> TestResult {
    let mut state = two_servers()?;
    state.choose_top(1);
    type_text(&mut state, "aster");
    let request = state.request;
    let order = |shelf| Order::Search {
        request,
        shelf,
        words: "aster".to_owned(),
    };
    assert_eq!(state.take_orders(), [SERVER, OTHER, DRIVES].map(order));
    assert_eq!((state.page(), state.above()), (Page::Grid, 1));

    let titles = |state: &State| -> Vec<ShelfId> {
        let found = state.grid().map_or(&[][..], |grid| &grid.series);
        found.iter().map(|series| series.key.shelf).collect()
    };
    let found = |shelf| vec![series(shelf, "Asterix")];
    state.learn(News::Search(request, OTHER, found(OTHER), None));
    assert_eq!(titles(&state), [OTHER]);
    assert!(state.grid().is_some_and(|grid| grid.waiting));
    // The focus stays on its series when others come before.
    let edition = state.edition();
    state.learn(News::Search(request, SERVER, found(SERVER), None));
    assert_eq!(titles(&state), [SERVER, OTHER]);
    assert_ne!(state.edition(), edition);
    assert_eq!(state.grid().map(|grid| grid.focus), Some(1));
    let failure = Some(unreachable());
    state.learn(News::Search(request, DRIVES, Vec::new(), failure));
    let grid = state.grid().ok_or("no grid")?;
    assert!(!grid.waiting);
    assert_eq!(grid.trouble, Some((DRIVES, Notice::Unreachable)));
    Ok(())
}

#[test]
fn each_server_is_named_and_left_by_itself() -> TestResult {
    let mut state = two_servers()?;
    state.choose_top(0);
    state.choose(0, 0);
    assert_eq!(state.page(), Page::Servers);
    press(&mut state, &[Button::Down, Button::Confirm]);
    assert_eq!(state.dialog(), Some((Dialog::Server(OTHER), 0)));
    state.choose(0, 1);
    assert_eq!(question(&state), Some(Question::ServerName));
    type_text(&mut state, " 2");
    let named = Some("Kavita 2".to_owned());
    assert_eq!(state.take_orders(), [Order::Rename(OTHER, named)]);
    assert_eq!(state.server_names(), ["Komga", "Kavita 2"]);

    // Another account takes its place, and keeps its name.
    state.choose(1, 0);
    state.choose(0, 2);
    assert_eq!(question(&state), Some(Question::Address));
    let found = Found {
        kind: server::Kind::Komga,
        address: "http://example.org".to_owned(),
        is_open: true,
    };
    let sign_in = |state: &mut State| -> TestResult {
        type_text(state, "");
        state.learn(News::Found(state.request, Ok(found.clone())));
        state.learn(News::SignedIn(state.request, Ok(account()?)));
        Ok(())
    };
    sign_in(&mut state)?;
    // What is kept of the other goes away: not without a word.
    assert_eq!(state.dialog(), Some((Dialog::Replace(OTHER), 0)));
    state.press(Button::Back);
    assert_eq!(question(&state), Some(Question::Address));
    sign_in(&mut state)?;
    state.take_orders();
    state.choose(0, 1);
    let link = Order::Link {
        account: account()?,
        before: Some(OTHER),
    };
    assert_eq!(state.take_orders(), [link]);
    state.learn(News::Linked {
        shelf: 3,
        replaced: vec![OTHER],
        account: account()?,
    });
    assert_eq!(state.server_names(), ["Komga", "Kavita 2"]);
    assert!(state.account(OTHER).is_none());

    state.choose_top(0);
    state.choose(0, 0);
    state.take_orders();
    state.choose(0, 0);
    state.choose(0, 3);
    state.choose(0, 1);
    assert_eq!(state.take_orders(), [Order::SignOut(SERVER)]);
    assert_eq!(state.server_names(), ["Kavita 2"]);
    let is_left = |row: &Row| matches!(row, Row::Latest(SERVER, ..));
    assert!(!state.home.rows.iter().any(is_left));
    Ok(())
}
