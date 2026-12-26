//! Reads from real servers, which `start.py` starts:
//!
//! ```sh
//! reader/core/tests/servers/start.py DIRECTORY
//! HEARTH_READER_SERVERS="localhost:25600 localhost:5000 localhost:8096" \
//!     cargo test -p hearth-reader-core --test servers a_reader_reads_from_each_server -- --ignored
//! ```
//!
//! `a_reader_reads_from_each_catalogue` does the same with
//! `HEARTH_READER_CATALOGUES`.

use std::env;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use hearth_kit::notes::Notes;
use hearth_reader_core::copier::{Copier, Step};
use hearth_reader_core::copies::Store;
use hearth_reader_core::drive::Drives;
use hearth_reader_core::naming::Kind;
use hearth_reader_core::novel;
use hearth_reader_core::picture;
use hearth_reader_core::room::Room;
use hearth_reader_core::server::{self, Account, Error, Places};
use hearth_reader_core::shelf::{
    Category, CategoryKind, Cover, Details, Flow, Inside, Progress, Shelf, Spot,
};
use hearth_reader_core::shelves::Shelves;
use hearth_reader_core::state::DRIVES;
use jiff::{SignedDuration, Timestamp};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const PASSWORD: &str = "potion12";
/// How many each book has.
const PAGES: usize = 10;

/// Reads everything that a reader does, from the first screen to the last page.
fn read(shelf: &dyn Shelf, kind: server::Kind) -> TestResult {
    // Such a server knows nothing of the pages, which come from the file.
    let is_file = kind == server::Kind::Jellyfin;
    let libraries = shelf.libraries()?;
    let manga = libraries.iter().find(|library| library.name == "Mangas");
    let manga = Some(manga.ok_or("no library of manga")?);
    assert_eq!(shelf.latest(None)?.series.len(), 4);
    assert_eq!(shelf.all(None, 0)?.series.len(), 4);

    let all = shelf.all(manga, 0)?;
    assert!(!all.more);
    let titles: Vec<&str> = all.series.iter().map(|it| it.title.as_str()).collect();
    assert_eq!(titles, ["Harbour"]);
    assert_eq!(shelf.latest(manga)?.series.len(), 1);
    let genres = shelf.genres()?;
    let mut names: Vec<String> = genres.iter().map(|it| it.name.to_lowercase()).collect();
    names.sort();
    assert_eq!(names, ["mystery", "night"]);
    let mystery = genres.iter().find(|it| it.name == "Mystery");
    assert_eq!(shelf.latest(mystery)?.series, all.series);
    assert_eq!(shelf.all(mystery, 0)?.series, all.series);
    assert_eq!(shelf.search("harb")?.len(), 1);
    let series = &all.series[0].key.id;
    assert!(!shelf.cover(&Cover::Series(series.clone()))?.is_empty());

    let details = shelf.details(series)?;
    for book in &details.books {
        shelf.mark(&book.key.id, Progress::default())?;
    }
    assert_eq!(details.authors, ["Ada Writer"]);
    assert_eq!(details.genres, ["Mystery"]);
    assert!(details.summary.contains("lighthouse"));
    let numbers = details
        .books
        .iter()
        .map(|it| (it.name.kind, it.name.number.as_str()));
    let numbers: Vec<_> = numbers.collect();
    let volume = Kind::Volume;
    assert_eq!(
        numbers,
        [(volume, "1"), (volume, "2"), (volume, "3"), (volume, "4")]
    );

    let book = &details.books[0];
    let id = &book.key.id;
    let room = Room::new(0, 1, 1 << 30);
    shelf.hold(id);
    let pages = shelf.pages(id)?;
    let count = pages.sizes.len();
    assert_eq!(count, PAGES);
    assert_eq!(shelf.details(series)?.books[0].pages, count);
    assert_eq!(pages.sizes.iter().all(Option::is_some), !is_file);
    assert_eq!(pages.flow.or(details.flow), Some(Flow::RightToLeft));
    picture::decode(&shelf.page(id, 0)?, &room)?;
    picture::decode(&shelf.page(id, count - 1)?, &room)?;
    shelf.close(id);
    assert!(!shelf.cover(&Cover::Book(id.clone()))?.is_empty());

    let at = |shelf: &dyn Shelf| {
        let details = shelf.details(series)?;
        Ok::<_, Box<dyn std::error::Error>>(details.books[0].progress)
    };
    let progress = |page, finished| Progress {
        page,
        finished,
        at: None,
        spot: None,
    };
    shelf.mark(id, progress(7, false))?;
    assert_eq!(at(shelf)?.page, 7);
    let seen = shelf.told(id)?;
    assert_eq!(seen, at(shelf)?);
    assert!(at(shelf)?.is_started() && at(shelf)?.at.is_some());
    assert_eq!(shelf.started()?[0].key, book.key);
    shelf.mark(id, progress(count - 1, true))?;
    assert!(at(shelf)?.finished);
    // What tells that somebody went on elsewhere.
    assert_ne!(shelf.told(id)?.mark(), seen.mark());
    assert_eq!(shelf.started()?[0].key, details.books[1].key);
    shelf.mark(id, Progress::default())?;
    assert_eq!(at(shelf)?.page, 0);
    assert!(!at(shelf)?.finished);
    Ok(())
}

/// The series that has the novel.
fn novel_series(shelf: &dyn Shelf) -> Result<Details, Box<dyn std::error::Error>> {
    let libraries = shelf.libraries()?;
    let novels = libraries.iter().find(|library| library.name == "Novels");
    let novels = Some(novels.ok_or("no library of novels")?);
    let all = shelf.all(novels, 0)?;
    let [series] = &all.series[..] else {
        return Err(format!("{all:?}").into());
    };
    Ok(shelf.details(&series.key.id)?)
}

/// Reads a novel, and leaves it in the middle of a part.
fn read_novel(shelf: &dyn Shelf, kind: server::Kind) -> TestResult {
    let details = novel_series(shelf)?;
    assert_eq!(details.series.title, "Lantern");
    assert_eq!(details.authors, ["Eve Writer"]);
    let book = &details.books[0];
    let id = &book.key.id;
    assert!(book.is_novel);
    assert!(!shelf.cover(&Cover::Book(id.clone()))?.is_empty());
    shelf.hold(id);
    let mut text = novel::open(shelf.novel(id)?)?;
    // It is read in two places at the same time.
    let mut same = novel::open(shelf.novel(id)?)?;
    // The first file that it lists is its cover, which is not to be read there.
    assert_eq!(text.numbers, [1, 2, 3]);
    assert_eq!(text.chapter(2)?.length, same.chapter(2)?.length);
    shelf.close(id);

    let told = || {
        let details = shelf.details(&details.series.key.id)?;
        Ok::<_, Box<dyn std::error::Error>>(details.books[0].progress)
    };
    for (part, share, page) in [(1, 0.25, 40), (2, 0.99, 520), (3, 0.5, 750)] {
        let spot = Spot::at(part, share);
        let left = Progress {
            page,
            finished: false,
            at: Some(Timestamp::now()),
            spot: Some(spot),
        };
        shelf.mark(id, left)?;
        let told = told()?;
        assert_eq!(shelf.told(id)?, told);
        assert!(shelf.keeps(left, told), "{told:?}");
        assert!(told.is_started() && told.page < novel::PAGES, "{told:?}");
        let known = told
            .spot
            .map_or_else(|| shelf.spot(id), |it| Ok(Some(it)))?;
        assert!(known.is_none_or(|known| known.part == part), "{known:?}");
        assert_eq!(shelf.started()?[0].key, book.key);
    }
    let left = told()?;
    // Komga says that it is finished a little before its end.
    let almost = Progress {
        page: 999,
        finished: false,
        at: Some(Timestamp::now()),
        spot: Some(Spot::at(3, 0.995)),
    };
    shelf.mark(id, almost)?;
    let known = told()?;
    assert!(known.finished || kind != server::Kind::Komga);
    assert!(shelf.keeps(almost, known), "{known:?}");
    let finished = Progress {
        page: novel::PAGES - 1,
        finished: true,
        // Places are told apart by the second.
        at: Some(Timestamp::now() + SignedDuration::from_secs(2)),
        spot: Some(Spot::at(3, 0.9)),
    };
    shelf.mark(id, finished)?;
    assert!(told()?.finished);
    assert!(!shelf.keeps(left, told()?));
    // Read again.
    let again = Progress {
        page: 40,
        finished: false,
        at: None,
        spot: Some(Spot::at(1, 0.25)),
    };
    for spot in [finished.spot, None] {
        for place in [Progress { spot, ..finished }, again] {
            // A server may refuse what comes before the place that it knows.
            let known = shelf.told(id)?.at.ok_or("no time")?;
            let at = Some(known + SignedDuration::from_secs(1));
            shelf.mark(id, Progress { at, ..place })?;
        }
        let known = told()?;
        assert!(known.is_started() && !known.finished, "{known:?}");
    }
    shelf.mark(id, Progress::default())?;
    assert!(!told()?.is_started() && !told()?.finished);
    Ok(())
}

/// Keeps a book on this device, and compares it with that of the server.
fn copy(account: &Account) -> TestResult {
    let state = tempfile::tempdir()?;
    let within = |name: &str| state.path().join(name);
    let drives = Drives::new(DRIVES, Notes::open(within("places.json"))?);
    let store = Store::new(within("books"));
    let shelves = Arc::new(Shelves::new(
        Arc::new(drives),
        store,
        Places::open(within("read.json"))?,
    ));
    let id = shelves.link(account)?;
    let (server, copies) = shelves.copied(id).ok_or("no server")?;
    let details = first_series(&*server)?;
    let book = details.books[0].key.clone();
    let novel = novel_series(&*server).ok();
    if let Some(details) = &novel {
        copies.want(details, std::slice::from_ref(&details.books[0].key))?;
    }
    copies.want(&details, std::slice::from_ref(&book))?;
    let (tells, told) = mpsc::channel();
    let _copier = Copier::start(
        Arc::clone(&server),
        Arc::clone(&copies),
        Box::new(move |_, step| step == Step::UnderWay || tells.send(()).is_ok()),
    )?;
    for _ in 0..1 + usize::from(novel.is_some()) {
        told.recv_timeout(Duration::from_secs(60))?;
    }
    if let Some(details) = &novel {
        let book = &details.books[0].key.id;
        // It is not held by the server: it comes from the copy.
        assert!(server.novel(book).is_err());
        let text = novel::open(shelves.of(id)?.novel(book)?)?;
        assert_eq!(text.about.title, "Lantern");
    }
    let copied = copies.copied().series;
    assert!(copied.iter().any(|it| it.key == details.series.key));
    let pages = shelves.of(id)?.pages(&book.id)?;
    assert_eq!(pages.sizes.len(), PAGES);
    server.hold(&book.id);
    for index in 0..pages.sizes.len() {
        let copy = copies.page(&book.id, index).ok_or("no page")?;
        assert_eq!(copy, server.page(&book.id, index)?);
    }
    Ok(())
}

/// The first series with books, below as many others as there are.
fn first_series(shelf: &dyn Shelf) -> Result<Details, Box<dyn std::error::Error>> {
    for library in shelf.libraries()? {
        let mut within = library;
        while let Some(series) = shelf.all(Some(&within), 0)?.series.into_iter().next() {
            match shelf.open(&series.key.id)? {
                Inside::Books(details) if details.books.is_empty() => break,
                Inside::Books(details) => return Ok(details),
                Inside::Series(_) => {
                    within = Category {
                        kind: CategoryKind::Library,
                        id: series.key.id,
                        name: series.title,
                    };
                }
            }
        }
    }
    Err("no series".into())
}

/// Each address is that of a catalogue, with the name and the password if any.
#[test]
#[ignore = "needs servers"]
fn a_reader_reads_from_each_catalogue() -> TestResult {
    for address in env::var("HEARTH_READER_CATALOGUES")?.split_whitespace() {
        let found = server::find(address)?;
        assert_eq!(found.kind, server::Kind::Opds);
        let name = if found.is_open {
            ""
        } else {
            "reader@example.org"
        };
        let account = server::sign_in(&found, name, PASSWORD)?;
        let state = tempfile::tempdir()?;
        let shelf = server::open(&account, 0, &Places::open(state.path().join("read.json"))?)?;
        let details = first_series(&*shelf)?;
        let book = &details.books[0];
        println!(
            "{}, {} pages: {}",
            details.series.title, book.pages, book.name.number
        );
        let room = Room::new(0, 1, 1 << 30);
        let pages = shelf.pages(&book.key.id)?;
        picture::decode(&shelf.page(&book.key.id, 0)?, &room)?;
        picture::decode(&shelf.page(&book.key.id, pages.sizes.len() - 1)?, &room)?;
        for cover in [
            Cover::Series(details.series.key.id.clone()),
            Cover::Book(book.key.id.clone()),
        ] {
            assert!(!shelf.cover(&cover)?.is_empty());
        }
        let place = Progress {
            page: 1,
            finished: false,
            at: None,
            spot: None,
        };
        shelf.mark(&book.key.id, place)?;
        assert_eq!(shelf.started()?[0].progress, place);
        let word = details.series.title.split(' ').next();
        assert!(!shelf.search(word.unwrap_or_default())?.is_empty());
        copy(&account)?;

        // Only one of our servers lists its novels this way.
        let Some(novels) = shelf.search("Lantern")?.into_iter().next() else {
            continue;
        };
        let novel = &shelf.details(&novels.key.id)?.books[0];
        assert!(novel.is_novel);
        shelf.hold(&novel.key.id);
        assert_eq!(novel::open(shelf.novel(&novel.key.id)?)?.numbers, [1, 2, 3]);
        let place = Progress {
            page: 750,
            finished: false,
            at: Some(Timestamp::now()),
            spot: Some(Spot::at(3, 0.5)),
        };
        shelf.mark(&novel.key.id, place)?;
        assert_eq!(shelf.started()?[0].progress, place);
    }
    Ok(())
}

#[test]
#[ignore = "needs servers"]
fn a_reader_reads_from_each_server() -> TestResult {
    for address in env::var("HEARTH_READER_SERVERS")?.split_whitespace() {
        let found = server::find(address)?;
        println!("{found:?}");
        let reader = match found.kind {
            server::Kind::Komga => "reader@example.org",
            server::Kind::Kavita | server::Kind::Jellyfin => "reader",
            server::Kind::Opds => continue,
        };
        let refused = server::sign_in(&found, reader, "wrong");
        assert!(
            matches!(refused, Err(Error::Refused)),
            "{:?}",
            refused.err()
        );
        let account = server::sign_in(&found, reader, PASSWORD)?;
        let state = tempfile::tempdir()?;
        let shelf = server::open(&account, 0, &Places::open(state.path().join("read.json"))?)?;
        read(&*shelf, found.kind)?;
        read_novel(&*shelf, found.kind)?;
        copy(&account)?;
    }
    Ok(())
}

#[test]
fn an_address_without_a_server_says_so() {
    // Nothing listens to this port.
    let found = server::find("http://127.0.0.1:9");
    assert!(matches!(found, Err(Error::Unreachable(_))), "{found:?}");
}
