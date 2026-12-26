//! Reads a server that gives the answers of Jellyfin 12.4, cut down to the
//! fields that are read.

use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread;
use std::time::Duration;

use hearth_cinema::companions::Companions;
use hearth_cinema::jellyfin::{APPLICATION, Server, Session};
use hearth_cinema::language::Language;
use hearth_cinema::library::{Kind, People, Watched};
use hearth_cinema::owed::{LeftHere, Mark, Owed, Said};
use hearth_cinema::pictures::{self, Origin, Picture};
use hearth_cinema::places::Place;
use hearth_cinema::playback::Dial;
use hearth_cinema::preferences::{Change, Size};
use hearth_cinema::source::{ChoiceOf, Left, LiveChannel, OnServer, Source, Tuner, Video};
use hearth_cinema::tracks::{Choice, List, Purpose, Row, TastedSubtitles, Tracks, Wishes};
use hearth_kit::jellyfin::Account;
use hearth_kit::notes::Notes;
use hearth_kit::worker::Worker;
use jiff::Timestamp;
use serde_json::{Value, json};

#[path = "../kit/tests/server/mod.rs"]
mod server;

use server::{Answer, Request, give, serve};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn session() -> serde_json::Result<Session> {
    serde_json::from_value(json!({ "viewer": "sam", "token": "secret" }))
}

fn account(address: &str) -> serde_json::Result<Account> {
    let server = hearth_kit::jellyfin::Server::new(APPLICATION, address, "theirs");
    Ok(Account::new(&server, session()?))
}

fn series(id: &str, name: &str) -> Value {
    json!({ "Id": id, "Name": name, "Type": "Series", "UserData": { "Played": false } })
}

fn episode(series: &str, season: u32, number: u32, user_data: Value) -> Value {
    json!({
        "Id": format!("{series}-{season}-{number}"),
        "Name": "An episode",
        "Type": "Episode",
        "SeriesId": series,
        "ParentIndexNumber": season,
        "IndexNumber": number,
        "RunTimeTicks": 12_000_000_000_i64,
        "ImageTags": { "Primary": "still" },
        "UserData": user_data,
    })
}

fn home(request: &Request) -> Answer {
    if !request.authorization.contains(r#"Token="secret""#) {
        return (401, Value::Null);
    }
    if request.path == "/Users/Me" {
        let liked = json!({
            "AudioLanguagePreference": "OriginalLanguage",
            "SubtitleLanguagePreference": "eng",
            "SubtitleMode": "Smart",
        });
        let viewer = json!({ "Name": "Sam", "PrimaryImageTag": "face", "Configuration": liked });
        return (200, viewer);
    }
    if !request.query.contains("userId=sam") {
        return (401, Value::Null);
    }
    let items = match request.path.as_str() {
        "/UserItems/Resume" => json!([
            {
                "Id": "film",
                "Name": "A film",
                "Type": "Movie",
                "RunTimeTicks": 60_000_000_000_i64,
                "UserData": {
                    "PlaybackPositionTicks": 900_000_000,
                    "LastPlayedDate": "2026-12-20T20:00:00.1234567Z",
                },
            },
            episode("stopped", 2, 3, json!({
                "PlaybackPositionTicks": 50_000_000,
                "LastPlayedDate": "2026-12-22T20:00:00Z",
            })),
        ]),
        "/Shows/NextUp" => json!([
            episode(
                "stopped",
                2,
                3,
                json!({ "PlaybackPositionTicks": 50_000_000 })
            ),
            episode("followed", 1, 2, json!({})),
        ]),
        "/Items" if request.query.contains("includeItemTypes=Episode") => json!([episode(
            "followed",
            1,
            1,
            json!({
                "Played": true,
                "LastPlayedDate": "2026-12-21T20:00:00Z",
            })
        ),]),
        "/Items" => json!([
            {
                "Id": "film",
                "Name": "A film",
                "Type": "Movie",
                "ProductionYear": 2010,
                "OriginalLanguage": "ja,en",
                "Overview": "What happens in it.",
                "Genres": ["Aventure"],
                "RunTimeTicks": 60_000_000_000_i64,
                "DateCreated": "2026-12-01T10:00:00Z",
                "UserData": { "PlaybackPositionTicks": 900_000_000, "Played": false },
                "ImageTags": { "Primary": "poster", "Logo": "logo" },
                "BackdropImageTags": ["backdrop"],
            },
            {
                "Id": "seen",
                "Name": "A film seen",
                "Type": "Movie",
                "UserData": { "Played": true, "LastPlayedDate": "2025-01-01T00:00:00Z" },
            },
            series("followed", "A series followed"),
            series("stopped", "A series stopped"),
            series("new", "A new series"),
            {
                "Id": "old",
                "Name": "A series begun long ago",
                "Type": "Series",
                "UserData": { "PlayedPercentage": 12.5 },
            },
        ]),
        "/LiveTv/Channels" => json!([
            { "Id": "one", "Name": "One", "Type": "TvChannel", "ChannelNumber": "1",
              "ImageTags": { "Primary": "logo" } },
        ]),
        _ => return (404, Value::Null),
    };
    (200, json!({ "Items": items }))
}

#[test]
fn a_library_is_read() -> TestResult {
    let library = Server::new(&serve(home)?, "device").library(&session()?)?;

    let channel = &library.channels.as_ref().ok_or("no channels")?[0];
    assert_eq!(
        (&*channel.id, channel.number.as_deref()),
        ("one", Some("1"))
    );

    let titles: Vec<_> = library
        .titles
        .iter()
        .map(|title| (title.id.as_str(), title.kind, title.watched))
        .collect();
    assert_eq!(
        titles,
        [
            ("film", Kind::Film, Watched::Partly),
            (
                "seen",
                Kind::Film,
                Watched::Whole(Some("2025-01-01T00:00:00Z".parse()?))
            ),
            ("followed", Kind::Series, Watched::Partly),
            ("stopped", Kind::Series, Watched::Partly),
            ("new", Kind::Series, Watched::Never),
            ("old", Kind::Series, Watched::Partly),
        ]
    );
    let film = &library.titles[0];
    assert_eq!(film.length, Some(6000.0));
    assert_eq!(film.year, Some(2010));
    assert_eq!(film.pictures.poster.as_deref(), Some("poster"));
    assert_eq!(film.pictures.backdrop.as_deref(), Some("backdrop"));
    assert_eq!(film.pictures.logo.as_deref(), Some("logo"));
    assert_eq!(film.original_language, Language::read("ja"));
    let english = Language::read("en").ok_or("no language")?;
    assert_eq!(library.viewer.name, "Sam");
    assert_eq!(library.viewer.picture.as_deref(), Some("face"));
    assert_eq!(library.viewer.taste.voices, None);
    assert_eq!(library.viewer.taste.subtitles, TastedSubtitles::In(english));

    let started: Vec<_> = library
        .started
        .iter()
        .map(|started| {
            let episode = started.episode.as_ref();
            (
                started.title.as_str(),
                episode.and_then(|episode| episode.season.zip(episode.number)),
                started.position,
            )
        })
        .collect();
    assert_eq!(
        started,
        [
            ("stopped", Some((2, 3)), 5.0),
            ("followed", Some((1, 2)), 0.0),
            ("film", None, 90.0),
        ]
    );
    Ok(())
}

#[test]
fn what_the_viewer_likes_is_told_in_the_words_of_the_server() -> TestResult {
    let configuration = Mutex::new(json!({
        "AudioLanguagePreference": "ger",
        "SubtitleLanguagePreference": "fra",
        "SubtitleMode": "Default",
        "HidePlayedInLatest": true,
    }));
    let (told, is_told) = mpsc::channel();
    let address = serve(move |request| {
        let mut configuration = configuration.lock().unwrap_or_else(PoisonError::into_inner);
        match request.path.as_str() {
            "/Users/Me" => (200, json!({ "Configuration": &*configuration })),
            "/Localization/Cultures" => (
                200,
                json!([
                    { "TwoLetterISOLanguageName": "", "ThreeLetterISOLanguageName": "ang" },
                    { "TwoLetterISOLanguageName": "fr-ca", "ThreeLetterISOLanguageName": "frc" },
                    { "TwoLetterISOLanguageName": "fr", "ThreeLetterISOLanguageName": "fra" },
                    { "TwoLetterISOLanguageName": "nb", "ThreeLetterISOLanguageName": "nob" },
                    { "TwoLetterISOLanguageName": "no", "ThreeLetterISOLanguageName": "nor" },
                    { "TwoLetterISOLanguageName": "en", "ThreeLetterISOLanguageName": "eng" },
                ]),
            ),
            "/Users/Configuration" => {
                configuration.clone_from(&request.body);
                let _ = told.send(request.body.clone());
                (204, Value::Null)
            }
            _ => (404, Value::Null),
        }
    })?;
    let server = Server::new(&address, "device");
    let language = |code: &str| Language::try_from(code.to_owned());
    let console = language("fr-FR")?;
    let names = [
        "AudioLanguagePreference",
        "SubtitleLanguagePreference",
        "SubtitleMode",
    ];
    for (change, expected) in [
        // A change leaves the rest as the viewer set it elsewhere.
        (
            Change::Voices(None),
            json!(["OriginalLanguage", "fra", "Default"]),
        ),
        (
            Change::Voices(Some(language("fr-CA")?)),
            json!(["fra", "fra", "Default"]),
        ),
        (
            Change::Subtitles(TastedSubtitles::In(language("en")?)),
            json!(["fra", "eng", "Always"]),
        ),
        (
            Change::Subtitles(TastedSubtitles::Console),
            json!(["fra", "fra", "Smart"]),
        ),
        (
            Change::Subtitles(TastedSubtitles::None),
            json!(["fra", "fra", "OnlyForced"]),
        ),
        (
            Change::Voices(Some(language("nor")?)),
            json!(["nor", "fra", "OnlyForced"]),
        ),
    ] {
        let taste = server.prefer(&session()?, &[change], Some(&console))?;
        let told = is_told.try_recv()?;
        assert_eq!(json!(names.map(|name| &told[name])), expected);
        assert_eq!(told["PlayDefaultAudioTrack"], false);
        assert_eq!(told["HidePlayedInLatest"], true);
        let voices = told[names[0]].as_str().and_then(Language::read);
        assert_eq!(taste.voices, voices);
    }

    for stops in [true, false] {
        let taste = server.prefer(&session()?, &[Change::Stops(stops)], Some(&console))?;
        let told = is_told.try_recv()?;
        assert_eq!(told["EnableNextEpisodeAutoPlay"], !stops);
        assert_eq!(told[names[0]], "nor");
        assert_eq!(taste.stops, stops);
    }
    Ok(())
}

#[test]
fn a_companion_shares_what_they_have_watched() -> TestResult {
    let server = Server::new(&serve(home)?, "device");
    let shared = server.companion(&session()?)?;
    assert_eq!(shared.watched, ["film", "seen"].map(str::to_owned).into());

    let film = json!({ "Id": "new", "Type": "Movie", "UserData": { "Played": false } });
    let server = Server::new(&library_with_films(vec![film])?, "device");
    let shared = server.companion(&session()?)?;
    assert!(shared.watched.is_empty());
    assert_eq!(shared.unwatched, ["new".to_owned()].into());
    Ok(())
}

/// A server with these films alone.
fn library_with_films(films: Vec<Value>) -> std::io::Result<String> {
    serve(move |request| {
        let is_first = request.query.contains("startIndex=0");
        let films = if is_first { &*films } else { &[] };
        (200, json!({ "Items": films }))
    })
}

#[test]
fn the_session_of_a_companion_ends_once_the_server_answers() -> TestResult {
    let (tell, told) = mpsc::channel();
    let is_on = Arc::new(AtomicBool::new(false));
    let address = serve({
        let is_on = Arc::clone(&is_on);
        move |request| {
            if !is_on.load(Ordering::Relaxed) {
                return (503, Value::Null);
            }
            // The test may be over.
            let _ = tell.send((request.path.clone(), request.authorization.clone()));
            (204, Value::Null)
        }
    })?;
    let directory = tempfile::tempdir()?;
    let file = directory.path().join("companions.json");
    let open = || Notes::open(file.clone()).map(Companions::new);
    let companion = account(&address)?;

    let companions = open()?;
    companions.keep("kim", Some(companion));
    companions.end_sessions();
    assert!(open()?.of("kim").is_some());
    companions.keep("kim", None);
    companions.end_sessions();
    assert!(told.try_recv().is_err(), "the server is away");

    is_on.store(true, Ordering::Relaxed);
    let companions = open()?;
    assert!(companions.of("kim").is_none());
    companions.end_sessions();
    let (path, authorization) = told.recv_timeout(Duration::from_secs(5))?;
    assert_eq!(path, "/Sessions/Logout");
    assert!(authorization.contains(r#"Token="secret""#));
    open()?.end_sessions();
    assert!(told.try_recv().is_err(), "it has ended");

    let guest = account(&address)?;
    open()?.dismiss(guest);
    open()?.end_sessions();
    assert!(told.recv_timeout(Duration::from_secs(5)).is_ok());
    Ok(())
}

#[test]
fn a_large_library_is_read_whole() -> TestResult {
    let address = serve(|request| {
        if request.path == "/Users/Me" {
            return (200, json!({}));
        }
        let start = request
            .query
            .split('&')
            .find_map(|pair| pair.strip_prefix("startIndex=")?.parse().ok());
        let items: Vec<_> = start.map_or_else(Vec::new, |start: usize| {
            (start..2300.min(start + 1000))
                .map(|index| series(&index.to_string(), "A series"))
                .collect()
        });
        (200, json!({ "Items": items }))
    })?;
    let library = Server::new(&address, "device").library(&session()?)?;
    assert_eq!(library.titles.len(), 2300);
    assert_eq!(library.titles[2299].id, "2299");
    Ok(())
}

#[test]
fn only_a_picture_is_shown_and_even_if_it_cannot_be_kept() -> TestResult {
    let picture = Picture {
        kind: pictures::Kind::Poster,
        of: "film".to_owned(),
        version: "1f".to_owned(),
        width: 300,
    };
    let directory = tempfile::tempdir()?;
    let page = Origin::Server(Server::new(&serve(|_| (200, json!("A page")))?, "device"));
    assert!(matches!(
        pictures::read(&picture, &page, Some(directory.path())),
        Err(pictures::Error::NotPicture)
    ));
    assert_eq!(directory.path().read_dir()?.count(), 0);

    let gif = b"GIF89a";
    let answer = [b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\n", &gif[..]].concat();
    let full = directory.path().join("full");
    std::fs::write(&full, "not a directory")?;
    let server = Origin::Server(Server::new(&give(answer)?, "device"));
    assert_eq!(pictures::read(&picture, &server, Some(&full))?, gif);
    Ok(())
}

/// The last part of the path, the position in seconds, and whether it failed.
type Report = (String, f64, bool);

fn video(start: f64, choices: Option<ChoiceOf>) -> Video {
    Video {
        title: "A film".to_owned(),
        start,
        wishes: Wishes::default(),
        choices,
        subtitles_size: Size::default(),
        find_course: Box::new(Default::default),
    }
}

/// Plays a video as `watch` does, and returns where it was left, and what the
/// server was told.
fn told_of(
    choices: Option<ChoiceOf>,
    watch: impl FnOnce(&mut Source, &Worker),
) -> Result<(Left, Vec<Report>), Box<dyn std::error::Error>> {
    let (sender, told) = mpsc::channel();
    let address = serve(move |request| {
        assert!(request.authorization.contains(r#"Token="secret""#));
        assert_eq!(request.body["ItemId"], "film");
        let _ = sender.send((
            request
                .path
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .to_owned(),
            request.body["PositionTicks"].as_f64().unwrap_or(-1.0) / 1e7,
            request.body["Failed"] == true,
        ));
        (204, Value::Null)
    })?;
    let teller = Arc::new(Worker::new("teller")?);
    let (leave, left) = mpsc::channel();
    let on_server = OnServer {
        server: Server::new(&address, "device"),
        session: session()?,
        id: "film".to_owned(),
        length: Some(180.0),
        owed: None,
        mark: None,
        is_chosen: false,
    };
    let video = video(90.0, choices);
    let mut source = Source::on_server(on_server, video, None, Arc::clone(&teller), move |left| {
        let _ = leave.send(left);
    });
    watch(&mut source, &teller);
    drop(source);
    // The application may close as soon as the film is left.
    drop(teller);
    Ok((left.recv()?, told.try_iter().collect()))
}

#[test]
fn the_server_is_told_where_the_viewer_is_and_then_where_they_stopped() -> TestResult {
    let (left, told) = told_of(None, |source, teller| {
        while !teller.is_idle() {
            thread::sleep(Duration::from_millis(1));
        }
        source.memory.keep(95.0);
        source.memory.keep(96.5);
    })?;
    assert_eq!(left, Left::At(96.5));
    let expected = [("Playing", 90.0), ("Progress", 95.0), ("Stopped", 96.5)]
        .map(|(path, position)| (path.to_owned(), position, false));
    assert_eq!(told, expected);
    Ok(())
}

fn owed(file: &Path) -> std::io::Result<Arc<Owed>> {
    let said = Notes::open(file.with_file_name("said.json"))?;
    Ok(Arc::new(Owed::new(Notes::open(file.to_owned())?, said)))
}

#[test]
fn what_was_watched_is_told_before_the_places_that_came_after() -> TestResult {
    let directory = tempfile::tempdir()?;
    let file = directory.path().join("owed.json");
    let owed = owed(&file)?;
    let session = session()?;
    let said = |id: &str, is_watched, second, seen| {
        let said = Said {
            is_watched,
            date: Timestamp::from_second(second).unwrap_or_default(),
            seen,
            is_series: id == "series",
        };
        [(id.to_owned(), said)]
    };
    note(&owed, 300.0, 90.0)?;
    let videos = ["film".to_owned()];
    owed.mark(&session, &said("series", true, 1, None), &videos);
    owed.mark(&session, &said("other", false, 2, None), &[]);
    // Someone has gone on with this one since.
    owed.mark(
        &session,
        &said("passed", false, 3, Some(Mark::Watched)),
        &[],
    );
    assert_eq!(left_owed(&file)?, [], "the place before counts no more");

    // Nothing answers there.
    let gone = TcpListener::bind("127.0.0.1:0")?.local_addr()?;
    owed.tell(&Server::new(&format!("http://{gone}"), "device"), &session);
    let (sender, told) = mpsc::channel();
    let address = serve(move |request| {
        // Only what is watched has a date.
        let is_watched = request.query.contains("datePlayed=");
        if request.path == "/UserItems/passed/UserData" {
            return (200, json!({ "PlaybackPositionTicks": 100 }));
        }
        if request.path.starts_with("/UserPlayedItems/") {
            let _ = sender.send((request.path.clone(), is_watched));
        }
        (200, json!({}))
    })?;
    let server = Server::new(&address, "device");
    owed.tell(&server, &session);
    owed.tell(&server, &session);
    let expected = [
        ("/UserPlayedItems/series", true),
        ("/UserPlayedItems/other", false),
    ]
    .map(|(path, is_watched)| (path.to_owned(), is_watched));
    assert_eq!(told.try_iter().collect::<Vec<_>>(), expected);
    Ok(())
}

/// Watches a film that lasts 1000 seconds, and leaves it.
fn leave(
    server: Server,
    owed: &Arc<Owed>,
    teller: &Arc<Worker>,
    watch: impl FnOnce(&mut Source),
) -> TestResult {
    let video = video(0.0, None);
    let on_server = on_server(server, owed)?;
    let mut source = Source::on_server(on_server, video, None, Arc::clone(teller), |_| {});
    watch(&mut source);
    Ok(())
}

fn on_server(server: Server, owed: &Arc<Owed>) -> Result<OnServer, Box<dyn std::error::Error>> {
    Ok(OnServer {
        server,
        session: session()?,
        id: "film".to_owned(),
        length: Some(1000.0),
        owed: Some(Arc::clone(owed)),
        mark: None,
        is_chosen: false,
    })
}

/// The viewer left the film there while the server was away, which had them at
/// `seen` before.
fn note(owed: &Owed, position: f64, seen: f64) -> TestResult {
    let seen = Mark::new(seen, false);
    owed.note(&session()?, "film", place(position), seen, owed.turn());
    Ok(())
}

fn place(position: f64) -> Place {
    Place::left_at(position, Some(1000.0))
}

/// What is still owed, from the disk.
fn left_owed(file: &Path) -> std::io::Result<Vec<(String, f64, bool)>> {
    let notes = Notes::<Value>::open(file.to_owned())?;
    let owed = notes.iter().filter_map(|(name, known)| {
        let position = known["position"].as_f64()?;
        Some((name.to_owned(), position, known["watched"] == true))
    });
    Ok(owed.collect())
}

/// A server that has the viewer at `position` in the film, in seconds, unless it
/// is told another place, which it hands over; and the date that it is told.
fn serve_place(position: f64) -> std::io::Result<(Server, mpsc::Receiver<Value>)> {
    let (sender, told) = mpsc::channel();
    let known = Mutex::new(json!({
        "PlaybackPositionTicks": (position * 1e7) as i64,
        "LastPlayedDate": "2999-01-01T00:00:00Z",
    }));
    let address = serve(move |request| {
        let mut known = known.lock().unwrap_or_else(PoisonError::into_inner);
        if request.path.starts_with("/Sessions/Playing") {
            known["PlaybackPositionTicks"] = request.body["PositionTicks"].clone();
        } else if request.path != "/UserItems/film/UserData" {
            return (404, Value::Null);
        } else if request.body == Value::Null {
            return (200, known.clone());
        } else {
            *known = request.body.clone();
        }
        let _ = sender.send(request.body.clone());
        (200, json!({}))
    })?;
    Ok((Server::new(&address, "device"), told))
}

/// The places that a server was told, in seconds.
fn places(told: &mpsc::Receiver<Value>) -> Vec<f64> {
    let ticks = told.try_iter().filter_map(|told| {
        let ticks = told.get("PlaybackPositionTicks");
        ticks.or(told.get("PositionTicks"))?.as_f64()
    });
    ticks.map(|ticks| ticks / 1e7).collect()
}

fn wait_for(teller: &Worker) {
    while !teller.is_idle() {
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn the_place_is_kept_while_a_server_is_slow_to_answer() -> TestResult {
    let directory = tempfile::tempdir()?;
    let file = directory.path().join("owed.json");
    // It takes the connection, and says nothing.
    let mute = TcpListener::bind("127.0.0.1:0")?;
    let server = Server::new(&format!("http://{}", mute.local_addr()?), "device");
    let teller = Arc::new(Worker::new("teller")?);
    leave(server, &owed(&file)?, &teller, |source| {
        source.memory.keep(300.0);
        source.memory.keep(310.0);
        // The application may be killed now.
        let known = left_owed(&file);
        assert_eq!(
            known.ok(),
            Some(vec![("sam/film".to_owned(), 310.0, false)])
        );
    })
}

#[test]
fn the_place_is_kept_before_a_server_that_does_not_answer_is_told() -> TestResult {
    let directory = tempfile::tempdir()?;
    let file = directory.path().join("owed.json");
    // It takes the connection, and says nothing.
    let mute = TcpListener::bind("127.0.0.1:0")?;
    let server = Server::new(&format!("http://{}", mute.local_addr()?), "device");
    let teller = Arc::new(Worker::new("teller")?);
    let owed = owed(&file)?;
    leave(server.clone(), &owed, &teller, |source| {
        source.memory.keep(300.0)
    })?;
    assert_eq!(left_owed(&file)?, [("sam/film".to_owned(), 300.0, false)]);
    leave(server, &owed, &teller, |source| {
        source.memory.finish(1000.0)
    })?;
    assert_eq!(left_owed(&file)?, [("sam/film".to_owned(), 0.0, true)]);
    Ok(())
}

#[test]
fn a_place_told_just_before_the_end_of_the_application_is_not_that_of_someone_else() -> TestResult {
    let directory = tempfile::tempdir()?;
    let file = directory.path().join("owed.json");
    let (sender, at_the_end) = mpsc::channel();
    let kept = file.clone();
    let address = serve(move |request| {
        if request.path == "/Sessions/Playing/Progress" {
            // The application ends here, once the server has the place.
            let _ = sender.send(std::fs::read(&kept).unwrap_or_default());
        }
        (200, json!({ "PlaybackPositionTicks": 0 }))
    })?;
    let teller = Arc::new(Worker::new("teller")?);
    leave(
        Server::new(&address, "device"),
        &owed(&file)?,
        &teller,
        |source| {
            wait_for(&teller);
            source.memory.keep(300.0);
        },
    )?;
    let next = directory.path().join("next.json");
    std::fs::write(&next, at_the_end.recv_timeout(Duration::from_secs(10))?)?;
    let next = owed(&next)?;
    note(&next, 400.0, 0.0)?;
    let left = next.left(&session()?, "film", Mark::new(300.0, false));
    assert_eq!(left, Some(LeftHere::Last(400.0)));
    Ok(())
}

#[test]
fn a_server_that_was_away_is_told_later_where_the_viewer_stopped() -> TestResult {
    let directory = tempfile::tempdir()?;
    let file = directory.path().join("owed.json");
    let someone_else = serde_json::from_value(json!({ "viewer": "lea", "token": "" }))?;
    let before = owed(&file)?;
    note(&before, 300.0, 100.0)?;
    let turn = before.turn();
    before.note(&session()?, "removed", place(300.0), None, turn);
    before.note(&someone_else, "film", place(500.0), None, turn);
    before.tell(&Server::new("http://127.0.0.1:9", "device"), &session()?);
    assert_eq!(left_owed(&file)?.len(), 3);

    // Another run of the application.
    let (server, told) = serve_place(100.0)?;
    owed(&file)?.tell(&server, &session()?);
    let told: Vec<_> = told.try_iter().collect();
    assert_eq!(told.len(), 1);
    assert_eq!(told[0]["PlaybackPositionTicks"], 3_000_000_000_i64);
    // The clock of this device is behind.
    assert_eq!(told[0]["LastPlayedDate"], "2999-01-01T00:00:01Z");
    assert_eq!(left_owed(&file)?, [("lea/film".to_owned(), 500.0, false)]);
    Ok(())
}

#[test]
fn a_film_that_starts_again_does_not_hide_the_place_that_was_owed() -> TestResult {
    let directory = tempfile::tempdir()?;
    let owed = owed(&directory.path().join("owed.json"))?;
    note(&owed, 300.0, 100.0)?;
    let (server, told) = serve_place(100.0)?;
    let teller = Arc::new(Worker::new("teller")?);
    leave(server, &owed, &teller, |_| {})?;
    drop(teller);
    assert_eq!(places(&told).first(), Some(&300.0));
    Ok(())
}

#[test]
fn what_the_viewer_watched_since_on_another_device_stays() -> TestResult {
    let directory = tempfile::tempdir()?;
    let file = directory.path().join("owed.json");
    let owed = owed(&file)?;
    note(&owed, 300.0, 100.0)?;
    let (server, told) = serve_place(600.0)?;
    let left = |known| -> Result<_, Box<dyn std::error::Error>> {
        Ok(owed.left(&session()?, "film", Mark::new(known, false)))
    };
    assert_eq!(left(100.0)?, Some(LeftHere::Last(300.0)));
    owed.tell(&server, &session()?);
    assert_eq!(left(600.0)?, Some(LeftHere::Apart(300.0)));
    // Not worth a question.
    assert_eq!(left(302.0)?, None);

    // Nor does it change when the film goes on here before the viewer is asked.
    let teller = Arc::new(Worker::new("teller")?);
    leave(server.clone(), &owed, &teller, |source| {
        wait_for(&teller);
        source.memory.keep(400.0);
        wait_for(&teller);
        source.memory.keep(500.0);
    })?;
    drop(teller);
    assert!(places(&told).is_empty());
    assert_eq!(left(600.0)?, Some(LeftHere::Apart(500.0)));

    // One that was watched to its end is, wherever it was left elsewhere.
    let turn = owed.turn();
    owed.note(&session()?, "film", Place::at_the_end(), None, turn);
    owed.tell(&server, &session()?);
    let told = told.try_recv()?;
    assert_eq!(told["Played"], true);
    assert_eq!(told["PlaybackPositionTicks"], 6_000_000_000_i64);
    assert_eq!(left_owed(&file)?, []);
    Ok(())
}

#[test]
fn a_library_that_is_out_of_date_does_not_hide_another_device() -> TestResult {
    let directory = tempfile::tempdir()?;
    let file = directory.path().join("owed.json");
    let owed = owed(&file)?;
    let (server, told) = serve_place(600.0)?;
    let teller = Arc::new(Worker::new("teller")?);
    let on_server = OnServer {
        mark: Mark::new(100.0, false),
        ..on_server(server, &owed)?
    };
    let video = video(100.0, None);
    let mut source = Source::on_server(on_server, video, None, Arc::clone(&teller), |_| {});
    wait_for(&teller);
    source.memory.keep(110.0);
    drop(source);
    drop(teller);
    assert!(places(&told).is_empty());
    assert_eq!(left_owed(&file)?, [("sam/film".to_owned(), 110.0, false)]);
    Ok(())
}

#[test]
fn a_viewer_who_chose_a_place_goes_on_from_it() -> TestResult {
    let directory = tempfile::tempdir()?;
    let file = directory.path().join("owed.json");
    let owed = owed(&file)?;
    note(&owed, 300.0, 100.0)?;
    let (server, told) = serve_place(600.0)?;
    let teller = Arc::new(Worker::new("teller")?);
    let on_server = OnServer {
        mark: Mark::new(600.0, false),
        is_chosen: true,
        ..on_server(server, &owed)?
    };
    let video = video(300.0, None);
    let mut source = Source::on_server(on_server, video, None, Arc::clone(&teller), |_| {});
    source.memory.keep(310.0);
    drop(source);
    drop(teller);
    assert_eq!(places(&told).last(), Some(&310.0));
    assert_eq!(left_owed(&file)?, []);
    Ok(())
}

/// The place that they chose is not lost with a film that does not start.
#[test]
fn a_place_that_was_chosen_is_kept_before_the_film_plays() -> TestResult {
    let directory = tempfile::tempdir()?;
    let file = directory.path().join("owed.json");
    let owed = owed(&file)?;
    note(&owed, 300.0, 100.0)?;
    let mute = Server::new("http://127.0.0.1:9", "device");
    let teller = Arc::new(Worker::new("teller")?);
    let on_server = OnServer {
        mark: Mark::new(600.0, false),
        is_chosen: true,
        ..on_server(mute, &owed)?
    };
    let video = video(300.0, None);
    drop(Source::on_server(
        on_server,
        video,
        None,
        Arc::clone(&teller),
        |_| {},
    ));
    drop(teller);
    assert_eq!(left_owed(&file)?, [("sam/film".to_owned(), 300.0, false)]);
    let (server, told) = serve_place(600.0)?;
    owed.tell(&server, &session()?);
    assert_eq!(places(&told), [300.0]);
    Ok(())
}

#[test]
fn a_late_place_whose_answer_was_lost_is_not_that_of_another_device() -> TestResult {
    let directory = tempfile::tempdir()?;
    let file = directory.path().join("owed.json");
    let owed = owed(&file)?;
    note(&owed, 300.0, 100.0)?;
    let (server, told) = serve_place(300.0)?;
    let teller = Arc::new(Worker::new("teller")?);
    leave(server, &owed, &teller, |source| {
        wait_for(&teller);
        source.memory.keep(500.0);
    })?;
    drop(teller);
    assert_eq!(places(&told).last(), Some(&500.0));
    assert_eq!(left_owed(&file)?, []);
    Ok(())
}

#[test]
fn a_server_that_goes_away_during_a_film_is_told_later_where_it_was_left() -> TestResult {
    let directory = tempfile::tempdir()?;
    let file = directory.path().join("owed.json");
    let is_away = Arc::new(AtomicBool::new(false));
    let is_mute = Arc::new(AtomicBool::new(false));
    let (away, mute) = (Arc::clone(&is_away), Arc::clone(&is_mute));
    let known = Mutex::new(0);
    let address = serve(move |request| {
        if away.load(Ordering::Relaxed) {
            return (503, Value::Null);
        }
        let mut known = known.lock().unwrap_or_else(PoisonError::into_inner);
        let told = &request.body;
        let place = told
            .get("PositionTicks")
            .or(told.get("PlaybackPositionTicks"));
        if let Some(place) = place.and_then(Value::as_i64) {
            *known = place;
            if mute.load(Ordering::Relaxed) {
                away.store(true, Ordering::Relaxed);
                return (503, Value::Null);
            }
        }
        (200, json!({ "PlaybackPositionTicks": *known }))
    })?;
    let server = Server::new(&address, "device");
    let teller = Arc::new(Worker::new("teller")?);
    let owed = owed(&file)?;
    leave(server.clone(), &owed, &teller, |source| {
        wait_for(&teller);
        source.memory.keep(300.0);
        wait_for(&teller);
        // It hears of this one, but its answer is lost.
        is_mute.store(true, Ordering::Relaxed);
        source.memory.keep(350.0);
        wait_for(&teller);
        source.memory.keep(400.0);
    })?;
    drop(teller);
    assert_eq!(left_owed(&file)?, [("sam/film".to_owned(), 400.0, false)]);

    is_mute.store(false, Ordering::Relaxed);
    is_away.store(false, Ordering::Relaxed);
    let owed = self::owed(&file)?;
    owed.tell(&server, &session()?);
    assert_eq!(left_owed(&file)?, []);
    assert_eq!(server.mark(&session()?, "film")?, Mark::new(400.0, false));

    // The next time, although the library is older.
    note(&owed, 450.0, 100.0)?;
    owed.tell(&server, &session()?);
    assert_eq!(left_owed(&file)?, []);
    assert_eq!(server.mark(&session()?, "film")?, Mark::new(450.0, false));
    Ok(())
}

#[test]
fn a_place_of_a_version_that_kept_no_mark_is_not_lost() -> TestResult {
    let directory = tempfile::tempdir()?;
    let file = directory.path().join("owed.json");
    let kept = r#"{"sam/film":{"position":300.0,"watched":false,"date":"2026-12-24T20:00:00Z"}}"#;
    std::fs::write(&file, kept)?;
    let owed = owed(&file)?;
    let (server, told) = serve_place(600.0)?;
    owed.tell(&server, &session()?);
    assert_eq!(told.try_iter().count(), 0);
    let known = Mark::new(600.0, false);
    let left = owed.left(&session()?, "film", known);
    assert_eq!(left, Some(LeftHere::Apart(300.0)));
    Ok(())
}

#[test]
fn a_video_that_never_played_is_not_watched() -> TestResult {
    let (left, told) = told_of(None, |_, _| {})?;
    assert_eq!(left, Left::Unplayed);
    assert_eq!(told.last(), Some(&("Stopped".to_owned(), 90.0, true)));

    let (left, told) = told_of(None, |source, _| source.memory.finish(180.0))?;
    assert_eq!(left, Left::AtTheEnd);
    assert_eq!(told.last(), Some(&("Stopped".to_owned(), 180.0, false)));
    Ok(())
}

#[test]
fn what_is_chosen_for_a_title_is_there_the_next_time() -> TestResult {
    let directory = tempfile::tempdir()?;
    let choices = Notes::open(directory.path().join("choices.json"))?;
    let choices = Arc::new(Mutex::new(choices));
    let of = |title: &str| {
        Some(ChoiceOf {
            choices: Arc::clone(&choices),
            title: title.to_owned(),
        })
    };
    let mut tracks = Tracks::default();
    tracks.choose(List::Subtitles, Row::NoSubtitles);
    told_of(of("sam/film"), |source, _| {
        assert_eq!(source.wishes.choice, Choice::default());
        source.memory.choose(tracks.choice());
    })?;
    told_of(of("sam/film"), |source, _| {
        assert_eq!(&source.wishes.choice, tracks.choice());
    })?;
    told_of(of("sam/other"), |source, _| {
        assert_eq!(source.wishes.choice, Choice::default());
    })?;
    Ok(())
}

#[test]
fn a_video_plays_even_when_its_subtitles_are_not_found() -> TestResult {
    let address = serve(|_| (500, Value::Null))?;
    let on_server = OnServer {
        server: Server::new(&address, "device"),
        session: session()?,
        id: "film".to_owned(),
        length: Some(180.0),
        owed: None,
        mark: None,
        is_chosen: false,
    };
    let video = video(0.0, None);
    let teller = Arc::new(Worker::new("teller")?);
    let mut source = Source::on_server(on_server, video, None, teller, |_| {});
    let find = source.find_reading.take().ok_or("nothing to find")?;
    let reading = find().ok_or("nothing to play")?;
    let expected = format!("{address}/Videos/film/stream?static=true&mediaSourceId=film");
    assert_eq!(reading.location, expected);
    assert!(reading.subtitles.is_empty());
    Ok(())
}

/// Watches a channel that the server reads over `protocol`; returns its address
/// without that of the server, and what the server was told. A viewer who does
/// not wait leaves while the server opens it.
fn channel_told(
    protocol: &'static str,
    waits: bool,
) -> Result<(Option<String>, Vec<String>), Box<dyn std::error::Error>> {
    let (sender, told) = mpsc::channel();
    let left = Arc::new(Mutex::new(None::<Source>));
    let leaving = Arc::clone(&left);
    let address = serve(move |request| {
        if request.path != "/Items/one/PlaybackInfo" {
            assert_eq!(request.body["ItemId"], "one");
            assert_eq!(request.body["LiveStreamId"], "stream");
            let _ = sender.send(request.path.clone());
            return (204, Value::Null);
        }
        let mut source = json!({ "Id": "source", "Protocol": protocol });
        if request.body["AutoOpenLiveStream"] == true {
            drop(leaving.lock().map(|mut source| source.take()));
            source["LiveStreamId"] = json!("stream");
            if request.body["EnableDirectPlay"] == false {
                source["TranscodingUrl"] = json!("/videos/one/stream.ts?LiveStreamId=stream");
            }
        }
        let answer = json!({ "MediaSources": [source], "PlaySessionId": "visit" });
        (200, answer)
    })?;
    let teller = Arc::new(Worker::new("teller")?);
    let channel = LiveChannel {
        server: Server::new(&address, "device"),
        session: session()?,
        id: "one".to_owned(),
        title: "One".to_owned(),
        wishes: Wishes::default(),
        subtitles_size: Size::default(),
    };
    let tuner = Tuner {
        dial: Dial::default(),
        tune: Box::new(|_| {}),
    };
    let mut source = Source::channel(channel, Arc::clone(&teller), None, tuner);
    let find = source.find_reading.take().ok_or("nothing to find")?;
    let reading = if waits {
        let reading = find();
        // One that fails is told once, however long the viewer stays.
        source.memory.fail();
        drop(source);
        reading
    } else {
        *left.lock().map_err(|_| "poisoned")? = Some(source);
        find()
    };
    drop(teller);
    let location = reading.map(|reading| reading.location.replace(&address, ""));
    Ok((location, told.try_iter().collect()))
}

#[test]
fn a_channel_is_open_for_as_long_as_it_is_watched() -> TestResult {
    let both = ["/Sessions/Playing", "/Sessions/Playing/Stopped"];
    let (location, told) = channel_told("Http", true)?;
    let direct =
        "/Videos/one/stream?static=true&mediaSourceId=source&liveStreamId=stream".to_owned();
    assert_eq!(location, Some(direct));
    assert_eq!(told, both);

    let (location, told) = channel_told("Rtsp", true)?;
    let converted = "/videos/one/stream.ts?LiveStreamId=stream".to_owned();
    assert_eq!(location, Some(converted));
    assert_eq!(told, both);

    let (location, told) = channel_told("Http", false)?;
    assert_eq!((location, &*told), (None, &[both[1].to_owned()][..]));
    Ok(())
}

#[test]
fn the_subtitles_in_files_of_their_own_are_found() -> TestResult {
    let address = serve(|request| {
        if request.path != "/Items/film" || !request.query.contains("fields=MediaStreams") {
            return (404, Value::Null);
        }
        let subtitles = |index: u32, codec: &str, text: bool| {
            json!({
                "Type": "Subtitle",
                "Index": index,
                "Codec": codec,
                "Language": "fra",
                "IsExternal": true,
                "IsTextSubtitleStream": text,
            })
        };
        let mut forced = subtitles(3, "ass", true);
        forced["IsForced"] = json!(true);
        let mut deaf = subtitles(1, "subrip", true);
        deaf["IsHearingImpaired"] = json!(true);
        let mut inside = subtitles(5, "subrip", true);
        inside["IsExternal"] = json!(false);
        let streams = json!([
            { "Type": "Video", "Index": 0, "Codec": "h264" },
            deaf,
            subtitles(2, "PGSSUB", false),
            forced,
            subtitles(4, "DVDSUB", false),
            inside,
        ]);
        let film = json!({ "Id": "film", "Type": "Movie", "MediaStreams": streams });
        (200, film)
    })?;
    let found = Server::new(&address, "device").subtitles(&session()?, "film")?;
    let read: Vec<_> = found
        .iter()
        .map(|file| (file.location.as_str(), file.purpose, file.is_forced))
        .collect();
    let at = |file| format!("{address}/Videos/film/film/Subtitles/{file}");
    assert_eq!(
        read,
        [
            (&*at("1/Stream.srt"), Purpose::Impaired, false),
            (&*at("2/Stream.pgssub"), Purpose::Everyone, false),
            (&*at("3/Stream.ass"), Purpose::Everyone, true),
        ]
    );
    assert_eq!(found[0].language, Language::read("fr"));
    Ok(())
}

/// Two series and a film, with these answers for what is under way.
fn library_with(resumed: Value, next: Value, watched: Value) -> std::io::Result<String> {
    serve(move |request| {
        if request.path == "/Users/Me" {
            return (200, json!({}));
        }
        let items = match request.path.as_str() {
            "/UserItems/Resume" => resumed.clone(),
            "/Shows/NextUp" => next.clone(),
            "/Items" if request.query.contains("includeItemTypes=Episode") => watched.clone(),
            "/Items" => {
                assert!(request.query.contains("collapseBoxSetItems=false"));
                json!([
                    series("first", "A series"),
                    { "Id": "film", "Name": "A film", "Type": "Movie" },
                ])
            }
            // This viewer may not watch television.
            "/LiveTv/Channels" => return (403, Value::Null),
            _ => return (404, Value::Null),
        };
        (200, json!({ "Items": items }))
    })
}

#[test]
fn a_series_goes_on_from_the_last_episode_watched() -> TestResult {
    let stopped = |date: &str| {
        json!([episode(
            "first",
            1,
            3,
            json!({
                "PlaybackPositionTicks": 50_000_000,
                "LastPlayedDate": date,
            })
        )])
    };
    for (date, number) in [("2026-12-01T20:00:00Z", 11), ("2026-12-03T20:00:00Z", 3)] {
        let address = library_with(
            stopped(date),
            json!([episode("first", 1, 11, json!({}))]),
            json!([episode(
                "first",
                1,
                10,
                json!({ "LastPlayedDate": "2026-12-02T20:00:00Z" })
            )]),
        )?;
        let library = Server::new(&address, "device").library(&session()?)?;
        let [started] = &library.started[..] else {
            panic!("{:?}", library.started);
        };
        let episode = started.episode.as_ref().ok_or("no episode")?;
        assert_eq!(episode.number, Some(number));
    }
    Ok(())
}

#[test]
fn what_goes_on_is_in_the_library() -> TestResult {
    let mut elsewhere = episode("second-directory", 1, 2, json!({}));
    elsewhere["SeriesName"] = json!("A series");
    let address = library_with(
        json!([
            {
                "Id": "film-in-4k",
                "Type": "Movie",
                "MediaSources": [{ "Id": "film-in-4k" }, { "Id": "film" }],
                "UserData": { "PlaybackPositionTicks": 50_000_000 },
            },
            { "Id": "unknown", "Type": "Movie" },
        ]),
        json!([elsewhere]),
        json!([]),
    )?;
    let library = Server::new(&address, "device").library(&session()?)?;
    let started: Vec<_> = library
        .started
        .iter()
        .map(|started| (started.title.as_str(), started.video.as_str()))
        .collect();
    assert_eq!(
        started,
        [("film", "film-in-4k"), ("first", "second-directory-1-2")]
    );
    Ok(())
}

#[test]
fn the_episodes_of_a_series_are_read_with_the_specials_last() -> TestResult {
    let address = serve(|request| {
        if request.path != "/Shows/series/Episodes" || !request.query.contains("isMissing=false") {
            return (404, Value::Null);
        }
        let mut second = episode(
            "series",
            1,
            2,
            json!({ "PlaybackPositionTicks": 50_000_000, "Played": false }),
        );
        second["Overview"] = json!("What happens.");
        let items = json!([
            episode("series", 0, 1, json!({})),
            episode("series", 2, 1, json!({})),
            episode("series", 1, 1, json!({ "Played": true })),
            second,
        ]);
        (200, json!({ "Items": items }))
    })?;
    let episodes = Server::new(&address, "device").episodes(&session()?, "series")?;
    let read: Vec<_> = episodes
        .iter()
        .map(|video| (video.video.as_str(), video.watched, video.position))
        .collect();
    assert_eq!(
        read,
        [
            ("series-1-1", true, 0.0),
            ("series-1-2", false, 5.0),
            ("series-2-1", false, 0.0),
            ("series-0-1", false, 0.0),
        ]
    );
    assert_eq!(episodes[1].synopsis, "What happens.");
    assert_eq!(episodes[1].length, Some(1200.0));
    Ok(())
}

#[test]
fn one_odd_title_does_not_hide_the_others() -> TestResult {
    let address = serve(|request| {
        let items = if request.path == "/Items" && !request.query.contains("Episode") {
            json!([
                { "Id": "odd", "Type": "Movie", "ProductionYear": "soon" },
                { "Id": "film", "Type": "Movie", "DateCreated": "2026-12-01T10:00:00.123" },
            ])
        } else {
            json!([])
        };
        (200, json!({ "Items": items }))
    })?;
    let library = Server::new(&address, "device").library(&session()?)?;
    let [film] = &library.titles[..] else {
        panic!("{:?}", library.titles);
    };
    assert_eq!(film.id, "film");
    assert_eq!(film.added, Some("2026-12-01T10:00:00.123Z".parse()?));
    Ok(())
}

#[test]
fn the_thumbnails_are_on_the_sheets_of_the_server() -> TestResult {
    let layout = |width: u32| {
        json!({
            "Width": width, "Height": 180, "TileWidth": 2, "TileHeight": 2,
            "ThumbnailCount": 6, "Interval": 10_000, "Bandwidth": 1,
        })
    };
    let has_failed = AtomicBool::new(false);
    let (sender, asked) = mpsc::channel();
    let address = serve(move |request| {
        assert!(request.authorization.contains(r#"Token="secret""#));
        let _ = sender.send(request.path.clone());
        match request.path.as_str() {
            // The server is not ready at first.
            "/Items/film" if !has_failed.swap(true, Ordering::Relaxed) => (503, Value::Null),
            "/Items/film" => {
                assert!(request.query.contains("fields=Trickplay"));
                let widths = json!({ "160": layout(160), "320": layout(320), "640": layout(640) });
                let film =
                    json!({ "Id": "film", "Type": "Movie", "Trickplay": { "film": widths } });
                (200, film)
            }
            "/Items/bare" => (200, json!({ "Id": "bare", "Type": "Movie" })),
            "/Videos/film/Trickplay/320/0.jpg" => (200, json!("a sheet")),
            _ => (404, Value::Null),
        }
    })?;
    let server = Server::new(&address, "device");
    assert!(server.sheets(&session()?, "bare")().is_err());

    let mut pictures = server.sheets(&session()?, "film")()?;
    for (position, x, y) in [(0.0, 0, 0), (10.0, 320, 0), (30.0, 320, 180)] {
        let thumbnail = pictures.at(position)?;
        assert_eq!(*thumbnail.jpeg, *br#""a sheet""#);
        let area = thumbnail.area.ok_or("a whole sheet")?;
        assert_eq!((area.x, area.y, area.width, area.height), (x, y, 320, 180));
    }
    for _ in 0..2 {
        assert!(pictures.at(50.0).is_err());
    }
    let sheets = asked.try_iter().filter(|path| path.contains("Trickplay"));
    assert_eq!(sheets.count(), 2, "each sheet is asked for once");
    Ok(())
}

#[test]
fn the_people_of_the_titles_are_those_that_viewers_look_for()
-> Result<(), Box<dyn std::error::Error>> {
    let address = serve(|request| {
        assert_eq!(request.path, "/Items");
        assert!(request.query.contains("fields=People"));
        let person = |name: &str, kind: &str| json!({ "Name": name, "Id": name, "Type": kind });
        let people = [
            person("Ann Lee", "Actor"),
            person("Ann Lee", "Actor"),
            person("Sam Roy", "Director"),
            person("Ann Lee", "Director"),
            person("Max Ray", "Composer"),
        ];
        let film = json!({ "Id": "film", "Type": "Movie", "People": people });
        (200, json!({ "Items": [film] }))
    })?;
    let server = Server::new(&address, "device");
    let titles = ["film", "unknown"].map(str::to_owned);
    let people = server.people(&session()?, &titles)?;
    assert_eq!(people["film"].actors, ["Ann Lee"]);
    assert_eq!(people["film"].makers, ["Sam Roy", "Ann Lee"]);
    // It is not asked for again.
    assert_eq!(people["unknown"], People::default());
    Ok(())
}
