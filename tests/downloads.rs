//! Copies films from a server that gives them as Jellyfin does, and that goes
//! away in the middle.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::ops::Range;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use hearth_cinema::downloads::{Downloads, Progress};
use hearth_cinema::jellyfin::APPLICATION;
use hearth_cinema::library::{Episode, EpisodeVideo, Kind, Library, Pictures, Title, Watched};
use hearth_cinema::pictures;
use hearth_kit::jellyfin::{Account, Server};
use serde_json::json;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const PATIENCE: Duration = Duration::from_secs(20);

/// What the server does, which a test may change at any time.
#[derive(Default)]
struct Shelf {
    /// `None` when it has the film no more.
    film: Option<Vec<u8>>,
    /// Changes with the film. Some servers tell none.
    version: Option<String>,
    /// It hangs up after this many bytes of the film, once.
    cut_after: Option<usize>,
    /// It gives the film slowly enough to be stopped.
    is_slow: bool,
    /// It tells this size for the film, whatever it has.
    told_size: Option<u64>,
    /// Where the film was asked from.
    asked: Vec<usize>,
}

type SharedShelf = Arc<Mutex<Shelf>>;

fn lock(shelf: &SharedShelf) -> MutexGuard<'_, Shelf> {
    shelf.lock().unwrap_or_else(PoisonError::into_inner)
}

fn serve(shelf: &SharedShelf) -> std::io::Result<Server> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let address = format!("http://{}", listener.local_addr()?);
    let shelf = Arc::clone(shelf);
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            // A client that leaves early fails its own test.
            let _ = reply(stream, &shelf);
        }
    });
    Ok(Server::new(APPLICATION, &address, "device"))
}

fn reply(mut stream: TcpStream, shelf: &SharedShelf) -> std::io::Result<()> {
    let (mut path, mut range, mut version) = (String::new(), 0..0, None);
    for line in BufReader::new(stream.try_clone()?).lines() {
        let line = line?;
        let Some((name, value)) = line.split_once(": ") else {
            if line.is_empty() {
                break;
            }
            path = line.split([' ', '?']).nth(1).unwrap_or_default().to_owned();
            continue;
        };
        match name.to_ascii_lowercase().as_str() {
            "range" => {
                let mut ends = value.trim_start_matches("bytes=").split('-');
                let mut end = || ends.next()?.parse::<usize>().ok();
                range = end().unwrap_or_default()..end().unwrap_or_default() + 1;
            }
            "if-range" => version = Some(value.to_owned()),
            _ => {}
        }
    }
    if path == "/Videos/film/stream" || path == "/Videos/one/stream" {
        return give_film(&mut stream, shelf, range, version);
    }
    let content = match path.as_str() {
        "/Items/film" | "/Items/one" => json!({ "Id": "film", "Type": "Movie", "MediaStreams": [{
            "Type": "Subtitle", "Index": 3, "Codec": "subrip", "Language": "fre",
            "IsExternal": true, "IsTextSubtitleStream": true,
        }] })
        .to_string(),
        "/MediaSegments/film" => {
            json!({ "Items": [{ "Type": "Outro", "StartTicks": 100, "EndTicks": 200 }] })
                .to_string()
        }
        "/Videos/film/film/Subtitles/3/Stream.srt" => "subtitles".to_owned(),
        "/Items/film/Images/Primary" => "poster".to_owned(),
        _ => return write!(stream, "HTTP/1.1 500 \r\nContent-Length: 0\r\n\r\n"),
    };
    let length = content.len();
    write!(
        stream,
        "HTTP/1.1 200 \r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{content}"
    )
}

fn give_film(
    stream: &mut TcpStream,
    shelf: &SharedShelf,
    range: Range<usize>,
    asked: Option<String>,
) -> std::io::Result<()> {
    let (film, version, told_size, cut_after, is_slow) = {
        let mut shelf = lock(shelf);
        shelf.asked.push(range.start);
        let cut_after = shelf.cut_after.take();
        (
            shelf.film.clone(),
            shelf.version.clone(),
            shelf.told_size,
            cut_after,
            shelf.is_slow,
        )
    };
    let Some(film) = film else {
        return write!(stream, "HTTP/1.1 404 \r\nContent-Length: 0\r\n\r\n");
    };
    let is_same = asked.is_none() || asked == version;
    let part = if is_same {
        range.start..range.end.min(film.len())
    } else {
        0..film.len()
    };
    if is_same {
        let size = told_size.unwrap_or(film.len() as u64);
        let (start, end) = (part.start, part.end - 1);
        write!(
            stream,
            "HTTP/1.1 206 \r\nContent-Range: bytes {start}-{end}/{size}\r\n"
        )?;
    } else {
        write!(stream, "HTTP/1.1 200 \r\n")?;
    }
    let length = part.len();
    if let Some(version) = version {
        write!(stream, "Last-Modified: {version}\r\n")?;
    }
    write!(
        stream,
        "Content-Length: {length}\r\nConnection: close\r\n\r\n"
    )?;
    let until = cut_after.map_or(part.end, |cut| part.end.min(part.start + cut));
    for part in film[part.start..until].chunks(64 << 10) {
        stream.write_all(part)?;
        if is_slow {
            thread::sleep(Duration::from_millis(20));
        }
    }
    Ok(())
}

fn film(seed: usize) -> Vec<u8> {
    film_of(3_000_000, seed)
}

fn film_of(size: usize, seed: usize) -> Vec<u8> {
    (0..size).map(|at| ((at * seed) >> 7) as u8).collect()
}

fn shelf(film: Vec<u8>) -> SharedShelf {
    Arc::new(Mutex::new(Shelf {
        film: Some(film),
        version: Some("Monday".to_owned()),
        ..Shelf::default()
    }))
}

fn title(id: &str, kind: Kind) -> Title {
    Title {
        id: id.to_owned(),
        kind,
        name: "A title".to_owned(),
        year: None,
        synopsis: String::new(),
        genres: Vec::new(),
        length: None,
        added: None,
        watched: Watched::Never,
        pictures: Pictures {
            poster: Some("1f".to_owned()),
            ..Pictures::default()
        },
        original_language: None,
        is_listed: false,
        on_drive: false,
        is_downloaded: false,
    }
}

fn account(server: &Server) -> serde_json::Result<Account> {
    account_of("sam", server)
}

fn account_of(viewer: &str, server: &Server) -> serde_json::Result<Account> {
    let session = serde_json::from_value(json!({ "viewer": viewer, "token": "secret" }))?;
    Ok(Account::new(server, session))
}

fn open(directory: &Path, server: &Server) -> Result<Downloads, Box<dyn std::error::Error>> {
    let downloads = Downloads::new(directory.to_owned(), || {})?;
    downloads.be(Some(account(server)?));
    Ok(downloads)
}

fn wait(is_there: impl Fn() -> bool) {
    let start = Instant::now();
    while !is_there() {
        assert!(start.elapsed() < PATIENCE, "nothing comes");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_film_goes_on_where_it_was_cut_and_plays_without_the_server() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(film(7));
    lock(&shelf).cut_after = Some(1_000_000);
    let server = serve(&shelf)?;
    let downloads = open(directory.path(), &server)?;
    downloads.add(title("film", Kind::Film), "film".to_owned(), None);
    wait(|| downloads.progress("film") == Some(Progress::Done));
    assert_eq!(lock(&shelf).asked, [0, 1_000_000]);
    drop(downloads);

    // Another run of the application, without the server.
    let downloads = open(
        directory.path(),
        &Server::new(APPLICATION, "http://127.0.0.1:9", "device"),
    )?;
    wait(|| !downloads.is_empty());
    let local = downloads.local("film").ok_or("the film is not here")?;
    assert_eq!(fs::read(&local.file)?, film(7));
    assert_eq!(local.course.and_then(|it| it.credits), Some(1e-5));
    assert_eq!(local.subtitles.len(), 1);
    assert_eq!(fs::read(&local.subtitles[0].location)?, b"subtitles");
    let gallery = downloads.gallery();
    let poster = &gallery[&(pictures::Kind::Poster, "film".to_owned())];
    assert_eq!(poster.read(300)?, b"poster");
    let library = downloads.library(&Library::default());
    assert_eq!(library.titles.len(), 1);
    assert!(library.titles[0].is_downloaded);
    Ok(())
}

#[test]
fn a_film_replaced_on_the_server_is_copied_from_its_beginning() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(film(7));
    lock(&shelf).is_slow = true;
    let server = serve(&shelf)?;
    let downloads = open(directory.path(), &server)?;
    downloads.add(title("film", Kind::Film), "film".to_owned(), None);
    wait(|| matches!(downloads.progress("film"), Some(Progress::Copying(part)) if part > 0.2));
    downloads.hold(true);
    wait(|| downloads.progress("film") == Some(Progress::Waiting));
    {
        let mut shelf = lock(&shelf);
        shelf.film = Some(film(11));
        shelf.version = Some("Tuesday".to_owned());
        shelf.is_slow = false;
    }
    downloads.hold(false);
    wait(|| downloads.progress("film") == Some(Progress::Done));
    let local = downloads.local("film").ok_or("the film is not here")?;
    assert_eq!(fs::read(&local.file)?, film(11));
    Ok(())
}

#[test]
fn a_film_replaced_on_a_server_that_tells_no_version_is_whole() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(film(7));
    lock(&shelf).version = None;
    lock(&shelf).is_slow = true;
    let server = serve(&shelf)?;
    let downloads = open(directory.path(), &server)?;
    downloads.add(title("film", Kind::Film), "film".to_owned(), None);
    wait(|| matches!(downloads.progress("film"), Some(Progress::Copying(part)) if part > 0.2));
    downloads.hold(true);
    wait(|| downloads.progress("film") == Some(Progress::Waiting));
    lock(&shelf).film = Some(film_of(3_500_000, 11));
    downloads.hold(false);
    wait(|| downloads.progress("film") == Some(Progress::Done));
    let local = downloads.local("film").ok_or("the film is not here")?;
    assert!(fs::read(&local.file)? == film_of(3_500_000, 11));
    Ok(())
}

#[test]
fn a_film_removed_before_the_downloads_are_read_does_not_come_back() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(film(7));
    let server = serve(&shelf)?;
    let downloads = open(directory.path(), &server)?;
    downloads.add(title("film", Kind::Film), "film".to_owned(), None);
    wait(|| downloads.progress("film") == Some(Progress::Done));
    downloads.be(Some(account(&server)?));
    downloads.add(title("film", Kind::Film), "film".to_owned(), None);
    downloads.remove("film");
    wait(|| !directory.path().join("sam/film").exists());
    assert_eq!(downloads.progress("film"), None);
    Ok(())
}

#[test]
fn a_viewer_with_a_strange_name_leaves_the_other_files_alone() -> TestResult {
    let directory = tempfile::tempdir()?;
    let elsewhere = tempfile::tempdir()?;
    let kept = elsewhere.path().join("photos");
    fs::create_dir(&kept)?;
    let shelf = shelf(film(7));
    let server = serve(&shelf)?;
    let downloads = Downloads::new(directory.path().to_owned(), || {})?;
    let strange = elsewhere.path().to_string_lossy();
    downloads.be(Some(account_of(&strange, &server)?));
    downloads.be(Some(account(&server)?));
    downloads.add(title("film", Kind::Film), "film".to_owned(), None);
    wait(|| downloads.progress("film") == Some(Progress::Done));
    assert!(kept.exists());
    Ok(())
}

#[test]
fn a_long_film_is_asked_for_a_part_at_a_time() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(film_of(10 << 20, 7));
    let server = serve(&shelf)?;
    let downloads = open(directory.path(), &server)?;
    downloads.add(title("film", Kind::Film), "film".to_owned(), None);
    wait(|| downloads.progress("film") == Some(Progress::Done));
    assert_eq!(lock(&shelf).asked, [0, 4 << 20, 8 << 20]);
    let local = downloads.local("film").ok_or("the film is not here")?;
    assert!(fs::read(&local.file)? == film_of(10 << 20, 7));
    Ok(())
}

#[test]
fn a_film_asked_for_again_as_soon_as_it_is_cancelled_is_whole() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(film(7));
    lock(&shelf).is_slow = true;
    let server = serve(&shelf)?;
    let downloads = open(directory.path(), &server)?;
    for _ in 0..3 {
        downloads.add(title("film", Kind::Film), "film".to_owned(), None);
        wait(|| matches!(downloads.progress("film"), Some(Progress::Copying(_))));
        downloads.remove("film");
        downloads.add(title("film", Kind::Film), "film".to_owned(), None);
        downloads.remove("film");
    }
    downloads.add(title("film", Kind::Film), "film".to_owned(), None);
    wait(|| downloads.progress("film") == Some(Progress::Done));
    let local = downloads.local("film").ok_or("the film is not here")?;
    assert_eq!(fs::read(&local.file)?, film(7));
    assert_eq!(fs::read(&local.subtitles[0].location)?, b"subtitles");
    Ok(())
}

#[test]
fn a_viewer_who_links_their_account_again_keeps_what_is_copied() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(film(7));
    lock(&shelf).is_slow = true;
    let server = serve(&shelf)?;
    let downloads = open(directory.path(), &server)?;
    downloads.add(title("film", Kind::Film), "film".to_owned(), None);
    wait(|| matches!(downloads.progress("film"), Some(Progress::Copying(part)) if part > 0.2));
    downloads.be(None);
    downloads.be(Some(account(&server)?));
    wait(|| downloads.progress("film") == Some(Progress::Done));
    let asked = lock(&shelf).asked.clone();
    assert_eq!(asked.len(), 2);
    assert!(asked[1] > 600_000);
    Ok(())
}

#[test]
fn a_film_without_room_is_copied_once_another_is_removed() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(film(7));
    lock(&shelf).told_size = Some(1 << 60);
    let server = serve(&shelf)?;
    let downloads = open(directory.path(), &server)?;
    downloads.add(title("film", Kind::Film), "film".to_owned(), None);
    wait(|| downloads.progress("film") == Some(Progress::NoRoom));
    lock(&shelf).told_size = None;
    downloads.remove("other");
    wait(|| downloads.progress("film") == Some(Progress::Done));
    Ok(())
}

#[test]
fn what_was_asked_just_before_the_end_is_done() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(film(7));
    lock(&shelf).is_slow = true;
    let server = serve(&shelf)?;
    let downloads = open(directory.path(), &server)?;
    downloads.add(title("film", Kind::Film), "film".to_owned(), None);
    wait(|| matches!(downloads.progress("film"), Some(Progress::Copying(_))));
    downloads.remove("film");
    downloads.add(title("one", Kind::Film), "one".to_owned(), None);
    drop(downloads);
    assert!(!directory.path().join("sam/film").exists());
    assert!(directory.path().join("sam/one/about.json").exists());
    Ok(())
}

#[test]
fn nothing_is_left_of_a_film_removed_while_it_is_copied() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(film(7));
    lock(&shelf).is_slow = true;
    let server = serve(&shelf)?;
    let downloads = open(directory.path(), &server)?;
    downloads.add(title("film", Kind::Film), "film".to_owned(), None);
    wait(|| matches!(downloads.progress("film"), Some(Progress::Copying(_))));
    let kept = directory.path().join("sam/film");
    assert!(kept.exists());
    downloads.remove("film");
    assert_eq!(downloads.progress("film"), None);
    wait(|| !kept.exists());
    Ok(())
}

#[test]
fn a_film_that_the_server_has_no_more_does_not_hold_up_the_others() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(film(7));
    lock(&shelf).film = None;
    let server = serve(&shelf)?;
    let downloads = open(directory.path(), &server)?;
    downloads.add(title("film", Kind::Film), "film".to_owned(), None);
    wait(|| downloads.progress("film") == Some(Progress::Gone));
    lock(&shelf).film = Some(film(7));
    let episode = EpisodeVideo {
        video: "one".to_owned(),
        episode: Episode {
            name: String::new(),
            season: Some(1),
            number: Some(1),
            still: None,
        },
        synopsis: String::new(),
        length: None,
        position: 0.0,
        watched: false,
        date: None,
        on_drive: false,
    };
    let series = title("series", Kind::Series);
    downloads.add(series, "one".to_owned(), Some(episode.clone()));
    wait(|| downloads.progress("one") == Some(Progress::Done));
    let library = downloads.library(&Library::default());
    assert_eq!(library.titles.len(), 1);
    assert_eq!(library.episodes("series"), [episode]);
    Ok(())
}

#[test]
fn nothing_is_copied_over_mobile_data_until_the_viewer_allows_it() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(film(7));
    let server = serve(&shelf)?;
    let downloads = open(directory.path(), &server)?;
    downloads.meet_network(true);
    downloads.add(title("film", Kind::Film), "film".to_owned(), None);
    assert_eq!(downloads.progress("film"), Some(Progress::WaitingForWifi));
    let underway = downloads.underway().ok_or("nothing is under way")?;
    assert_eq!(
        (underway.progress, underway.left),
        (Progress::WaitingForWifi, 1)
    );
    thread::sleep(Duration::from_millis(300));
    assert!(lock(&shelf).asked.is_empty());
    downloads.allow_metered(true);
    wait(|| downloads.progress("film") == Some(Progress::Done));
    assert_eq!(downloads.underway(), None);
    Ok(())
}

#[test]
fn a_cancel_gives_up_what_is_not_whole_alone() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(film(7));
    let server = serve(&shelf)?;
    let downloads = open(directory.path(), &server)?;
    downloads.add(title("film", Kind::Film), "film".to_owned(), None);
    wait(|| downloads.progress("film") == Some(Progress::Done));
    downloads.hold(true);
    downloads.add(title("second", Kind::Film), "second".to_owned(), None);
    downloads.cancel();
    assert_eq!(downloads.progress("second"), None);
    assert_eq!(downloads.progress("film"), Some(Progress::Done));
    Ok(())
}

#[test]
fn a_cancel_before_the_list_is_read_still_gives_it_up() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(film(7));
    let server = serve(&shelf)?;
    let first = open(directory.path(), &server)?;
    first.hold(true);
    first.add(title("film", Kind::Film), "film".to_owned(), None);
    drop(first);
    let again = Downloads::new(directory.path().to_owned(), || {})?;
    again.hold(true);
    again.be(Some(account(&server)?));
    again.cancel();
    wait(|| again.underway().is_none());
    assert_eq!(again.progress("film"), None);
    Ok(())
}
