//! The films and the episodes copied from the server to the console, to watch
//! them without it.
//!
//! Each has a directory of its own, with all that it needs. It is copied a part
//! at a time, so that a copy goes on where it was after the server, the network
//! or the application has gone away.

mod copier;

use std::collections::{HashSet, VecDeque};
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use hearth_kit::copying::Original;
use hearth_kit::jellyfin::Account;
use hearth_kit::network;
use hearth_kit::worker::Worker;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::artwork::{Art, Gallery};
use crate::directories::Directories;
use crate::library::{self, EpisodeVideo, Library, Title, sort_key};
use crate::pictures;
use crate::playback::Course;
use crate::tracks::SubtitlesFile;
use copier::Copier;

const ABOUT: &str = "about.json";
const FILM: &str = "film";
/// The film, until it is whole.
const PART: &str = "film.part";

/// What is known of a video that is copied, kept beside its file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct About {
    video: String,
    title: Title,
    /// `None` for a film.
    episode: Option<EpisodeVideo>,
    asked: Timestamp,
    #[serde(flatten)]
    original: Original,
    /// All but the film is here: the fields below are known.
    is_ready: bool,
    /// The files of those that the server gave.
    pictures: Vec<String>,
    /// In the same directory.
    subtitles: Vec<SubtitlesFile>,
    intro: Option<Range<f64>>,
    credits: Option<f64>,
}

impl About {
    /// The pictures of what it is, on the server: of what they are, their version, and the
    /// name of their file.
    fn pictures(&self) -> impl Iterator<Item = (pictures::Kind, &str, &str, &'static str)> {
        let (title, art) = (self.title.id.as_str(), &self.title.pictures);
        let still = self
            .episode
            .as_ref()
            .and_then(|it| it.episode.still.as_ref());
        [
            (pictures::Kind::Poster, title, &art.poster, "poster"),
            (pictures::Kind::Backdrop, title, &art.backdrop, "backdrop"),
            (pictures::Kind::Logo, title, &art.logo, "logo"),
        ]
        .into_iter()
        .filter_map(|(kind, of, version, file)| Some((kind, of, version.as_deref()?, file)))
        .chain(still.map(|still| (pictures::Kind::Still, &*self.video, &**still, "still")))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Progress {
    /// For its turn, or for the server.
    Waiting,
    /// For a network that the viewer lets it use.
    WaitingForWifi,
    /// The part that is here, from 0 to 1.
    Copying(f64),
    Done,
    /// The console has no room for it.
    NoRoom,
    /// The server has it no more.
    Gone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Pending,
    Done,
    NoRoom,
    Gone,
}

#[derive(Debug, Clone)]
struct Download {
    about: About,
    stage: Stage,
    /// In bytes.
    received: u64,
    /// Since the copy last started.
    has_progressed: bool,
}

/// A video to play without the server.
#[derive(Debug, Clone, PartialEq)]
pub struct Local {
    pub file: PathBuf,
    pub subtitles: Vec<SubtitlesFile>,
    /// `None` when only the server can tell.
    pub course: Option<Course>,
}

/// Something to do on the disk, before anything else is copied.
enum Chore {
    /// Finds the downloads of this viewer.
    Read(String),
    /// Remembers this one, of this viewer.
    Note(String, Box<About>),
    /// Removes the files of a video of this viewer.
    Remove(String, String),
}

/// The next video to be whole, for who shows it outside the application.
#[derive(Debug, Clone, PartialEq)]
pub struct Underway {
    /// The name of the film or of the series.
    pub name: String,
    pub progress: Progress,
    /// Those that are not whole, this one included.
    pub left: usize,
}

#[derive(Default)]
struct State {
    /// Whose downloads these are.
    account: Option<Account>,
    /// The next to copy first.
    downloads: Vec<Download>,
    /// In their order.
    chores: VecDeque<Chore>,
    /// What was asked before is not known yet.
    is_reading: bool,
    /// What it turns out to be is to be given up.
    is_cancelled: bool,
    /// The video that is being copied.
    current: Option<String>,
    /// The server is left to the video that plays.
    is_held: bool,
    /// The network is billed by what goes through it.
    is_metered: bool,
    allows_metered: bool,
    /// The last attempt failed: the next one is not before.
    rest_until: Option<Instant>,
    is_closed: bool,
}

struct Shared {
    state: Mutex<State>,
    /// There may be something to do.
    changed: Condvar,
    report: Mutex<Box<dyn Fn() + Send + Sync>>,
}

impl Shared {
    fn report(&self) {
        (self.report.lock().unwrap_or_else(PoisonError::into_inner))();
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes the state, and wakes the copier.
    fn change(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.state());
        self.changed.notify_all();
    }
}

pub struct Downloads {
    /// Has a directory for each viewer.
    directory: PathBuf,
    shared: Arc<Shared>,
    /// Alone to change what is on the disk. Dropped, it waits for the chores.
    _copier: Worker,
}

/// Those of the application, which may use mobile data as its owner chose, and
/// follow what the system says of the network.
pub fn open(kept_in: &Directories) -> io::Result<Arc<Downloads>> {
    let downloads = Arc::new(Downloads::new(kept_in.downloads(), || {})?);
    downloads.allow_metered(kept_in.allows_mobile_data());
    let followed = Arc::downgrade(&downloads);
    network::follow(move |is_metered| {
        if let Some(downloads) = followed.upgrade() {
            downloads.meet_network(is_metered);
        }
    });
    Ok(downloads)
}

/// The same for the whole process, which on Android also copies without a
/// window.
#[cfg(target_os = "android")]
pub fn of_process(kept_in: &Directories) -> io::Result<Arc<Downloads>> {
    static OPENED: Mutex<Option<Arc<Downloads>>> = Mutex::new(None);
    let mut opened = OPENED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(downloads) = &*opened {
        return Ok(Arc::clone(downloads));
    }
    let downloads = open(kept_in)?;
    downloads.be(kept_in.read_account());
    *opened = Some(Arc::clone(&downloads));
    Ok(downloads)
}

impl Downloads {
    /// Calls `report`, from another thread, when what is told here has changed.
    pub fn new(directory: PathBuf, report: impl Fn() + Send + Sync + 'static) -> io::Result<Self> {
        let shared = Arc::new(Shared {
            state: Mutex::default(),
            changed: Condvar::new(),
            report: Mutex::new(Box::new(report)),
        });
        let copier = Copier {
            directory: directory.clone(),
            shared: Arc::clone(&shared),
        };
        let worker = Worker::new("copier")?;
        worker.run(move || copier.work());
        Ok(Self {
            directory,
            shared,
            _copier: worker,
        })
    }

    /// Calls `report` instead from now on.
    pub fn watch(&self, report: impl Fn() + Send + Sync + 'static) {
        *self
            .shared
            .report
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Box::new(report);
        self.shared.report();
    }

    /// Tells of the downloads of this viewer, once they are read, and goes on
    /// with those that are not whole.
    pub fn be(&self, account: Option<Account>) {
        self.shared.change(|state| {
            // Those of the same viewer are known, and one may be under way.
            if state.account.is_some() && state.account == account {
                return;
            }
            state.downloads.clear();
            state.rest_until = None;
            let viewer = account.as_ref().map(|it| it.session.viewer.clone());
            state.is_reading = viewer.is_some();
            state.is_cancelled = false;
            state.chores.extend(viewer.map(Chore::Read));
            state.account = account;
        });
    }

    /// Copies a film, or an episode of a series.
    pub fn add(&self, title: Title, video: String, episode: Option<EpisodeVideo>) {
        let about = About {
            video,
            title,
            episode,
            asked: Timestamp::now(),
            original: Original::default(),
            is_ready: false,
            pictures: Vec::new(),
            subtitles: Vec::new(),
            intro: None,
            credits: None,
        };
        self.shared.change(|state| {
            let Some(viewer) = state.viewer().map(ToOwned::to_owned) else {
                return;
            };
            if state.find(&about.video).is_some() {
                return;
            }
            state
                .chores
                .push_back(Chore::Note(viewer, Box::new(about.clone())));
            state.downloads.push(Download {
                about,
                stage: Stage::Pending,
                received: 0,
                has_progressed: false,
            });
        });
    }

    pub fn remove(&self, video: &str) {
        self.shared.change(|state| {
            state.downloads.retain(|it| it.about.video != video);
            let viewer = state.viewer().map(ToOwned::to_owned);
            let chore = viewer.map(|viewer| Chore::Remove(viewer, video.to_owned()));
            state.chores.extend(chore);
        });
    }

    /// Nothing is copied while the server gives a video to watch.
    pub fn hold(&self, is_held: bool) {
        self.shared.change(|state| state.is_held = is_held);
    }

    /// What is billed by the byte is left alone, unless the viewer allows it.
    pub fn meet_network(&self, is_metered: bool) {
        self.shared.change(|state| {
            state.is_metered = is_metered;
            state.rest_until = None;
        });
        self.shared.report();
    }

    pub fn allow_metered(&self, is_allowed: bool) {
        self.shared
            .change(|state| state.allows_metered = is_allowed);
        self.shared.report();
    }

    /// `None` when there is nothing left to copy. Without a name while what was
    /// asked before is read.
    pub fn underway(&self) -> Option<Underway> {
        let state = self.shared.state();
        let pending = |it: &&Download| it.stage == Stage::Pending;
        let Some(first) = state.downloads.iter().find(pending) else {
            return state.is_reading.then(|| Underway {
                name: String::new(),
                progress: Progress::Waiting,
                left: 0,
            });
        };
        Some(Underway {
            name: first.about.title.name.clone(),
            progress: state.progress(first),
            left: state.downloads.iter().filter(pending).count(),
        })
    }

    /// Gives up all those that wait to be whole.
    pub fn cancel(&self) {
        let pending: Vec<_> = {
            let mut state = self.shared.state();
            state.is_cancelled = state.is_reading;
            let pending = state
                .downloads
                .iter()
                .filter(|it| it.stage == Stage::Pending);
            pending.map(|it| it.about.video.clone()).collect()
        };
        for video in pending {
            self.remove(&video);
        }
    }

    /// The server is back.
    pub fn resume(&self) {
        self.shared.change(|state| state.rest_until = None);
    }

    pub fn progress(&self, video: &str) -> Option<Progress> {
        let state = self.shared.state();
        Some(state.progress(state.find(video)?))
    }

    /// In bytes, once it is known.
    pub fn size(&self, video: &str) -> Option<u64> {
        self.shared.state().find(video)?.about.original.size
    }

    /// The video of a film that was asked for: it may not be the one that the
    /// server would play now, when it has several.
    pub fn of_film(&self, title: &str) -> Option<String> {
        let state = self.shared.state();
        let mut films = state
            .downloads
            .iter()
            .filter(|it| it.about.episode.is_none());
        let film = films.find(|it| it.about.title.id == title)?;
        Some(film.about.video.clone())
    }

    /// `None` until it is whole.
    pub fn local(&self, video: &str) -> Option<Local> {
        let state = self.shared.state();
        let about = &state.done().find(|it| it.about.video == video)?.about;
        let directory = directory_of(&self.directory, state.viewer()?, video)?;
        let subtitles = about.subtitles.iter().map(|file| SubtitlesFile {
            location: directory
                .join(&file.location)
                .to_string_lossy()
                .into_owned(),
            ..file.clone()
        });
        Some(Local {
            subtitles: subtitles.collect(),
            course: Some(Course {
                intro: about.intro.clone(),
                credits: about.credits,
                ..Course::default()
            }),
            file: directory.join(FILM),
        })
    }

    /// Whether nothing can be watched without the server.
    pub fn is_empty(&self) -> bool {
        self.shared.state().done().next().is_none()
    }

    /// The videos that are whole.
    pub fn done(&self) -> Vec<String> {
        let state = self.shared.state();
        state.done().map(|it| it.about.video.clone()).collect()
    }

    /// Their pictures.
    pub fn gallery(&self) -> Gallery {
        let state = self.shared.state();
        let Some(viewer) = state.viewer() else {
            return Gallery::new();
        };
        state
            .done()
            .filter_map(|it| {
                let directory = directory_of(&self.directory, viewer, &it.about.video)?;
                Some((&it.about, directory))
            })
            .flat_map(|(about, directory)| {
                let is_here = |file: &str| about.pictures.iter().any(|it| it == file);
                let pictures = about.pictures().filter(move |(.., file)| is_here(file));
                pictures.map(move |(kind, of, version, file)| {
                    let art = Art::of_server(directory.join(file), version.to_owned());
                    ((kind, of.to_owned()), art)
                })
            })
            .collect()
    }

    /// What can be watched without the server, which gave `known` before.
    pub fn library(&self, known: &Library) -> Library {
        let state = self.shared.state();
        let mut library = Library {
            channels: Some(Vec::new()),
            viewer: known.viewer.clone(),
            companion: known.companion.clone(),
            people: known.people.clone(),
            ..Library::default()
        };
        let mut titles = HashSet::new();
        for Download { about, .. } in state.done() {
            let id = about.title.id.as_str();
            if titles.insert(id) {
                let title = known.title(id).unwrap_or(&about.title);
                library.titles.push(title.clone());
            }
            if let Some(episode) = &about.episode {
                let mut read = known.episodes(id).iter();
                let read = read.find(|it| it.video == episode.video);
                let episodes = library.episodes.entry(id.to_owned()).or_default();
                episodes.push(read.unwrap_or(episode).clone());
            }
        }
        library.titles.sort_by_cached_key(|it| sort_key(&it.name));
        for episodes in library.episodes.values_mut() {
            library::sort_episodes(episodes);
        }
        let is_here = |started: &&library::Started| {
            state
                .done()
                .any(|Download { about, .. }| match &about.episode {
                    Some(episode) => episode.video == started.video,
                    None => about.title.id == started.title,
                })
        };
        library.started = known.started.iter().filter(is_here).cloned().collect();
        mark(&mut library, &state);
        library
    }

    /// Tells which titles are here, and adds what the server has no more.
    pub fn complete(&self, library: &mut Library) {
        let state = self.shared.state();
        let mut alone = Library::default();
        for Download { about, .. } in state.done() {
            let id = about.title.id.as_str();
            let is_known = library.title(id).is_some();
            if !is_known && alone.title(id).is_none() {
                alone.titles.push(about.title.clone());
            }
            let Some(episode) = &about.episode else {
                continue;
            };
            let episodes = if is_known {
                // Those that were never read will come from the server.
                library.episodes.get_mut(id)
            } else {
                Some(alone.episodes.entry(id.to_owned()).or_default())
            };
            if let Some(episodes) = episodes
                && episodes.iter().all(|it| it.video != episode.video)
            {
                episodes.push(episode.clone());
                library::sort_episodes(episodes);
            }
        }
        alone.titles.sort_by_cached_key(|it| sort_key(&it.name));
        library.join(alone);
        mark(library, &state);
    }
}

impl Drop for Downloads {
    fn drop(&mut self) {
        self.shared.change(|state| state.is_closed = true);
    }
}

impl State {
    fn viewer(&self) -> Option<&str> {
        Some(&self.account.as_ref()?.session.viewer)
    }

    fn is_of(&self, viewer: &str) -> bool {
        self.viewer() == Some(viewer)
    }

    fn is_to_remove(&self, viewer: &str, video: &str) -> bool {
        let is_it =
            |it: &Chore| matches!(it, Chore::Remove(of, what) if of == viewer && what == video);
        self.chores.iter().any(is_it)
    }

    fn progress(&self, download: &Download) -> Progress {
        match download.stage {
            Stage::Done => Progress::Done,
            Stage::NoRoom => Progress::NoRoom,
            Stage::Gone => Progress::Gone,
            Stage::Pending if self.is_waiting_for_wifi() => Progress::WaitingForWifi,
            Stage::Pending => match download.about.original.size {
                Some(size) if self.current.as_deref() == Some(&*download.about.video) => {
                    Progress::Copying(download.received as f64 / size.max(1) as f64)
                }
                _ => Progress::Waiting,
            },
        }
    }

    fn is_waiting_for_wifi(&self) -> bool {
        self.is_metered && !self.allows_metered
    }

    /// Whether the server is not to be asked for anything to copy.
    fn is_stopped(&self) -> bool {
        self.is_held || self.is_waiting_for_wifi()
    }

    fn find(&self, video: &str) -> Option<&Download> {
        self.downloads.iter().find(|it| it.about.video == video)
    }

    /// The one that a copy is for: it may have been asked for again since.
    fn same(&mut self, about: &About) -> Option<&mut Download> {
        let is_same = |it: &About| it.video == about.video && it.asked == about.asked;
        self.downloads.iter_mut().find(|it| is_same(&it.about))
    }

    fn put_last(&mut self, video: &str) {
        self.downloads.sort_by_key(|it| it.about.video == video);
    }

    fn done(&self) -> impl Iterator<Item = &Download> {
        self.downloads.iter().filter(|it| it.stage == Stage::Done)
    }
}

fn mark(library: &mut Library, state: &State) {
    let here: HashSet<_> = state.done().map(|it| it.about.title.id.as_str()).collect();
    for title in &mut library.titles {
        title.is_downloaded = here.contains(title.id.as_str());
    }
}

fn directory_of(directory: &Path, viewer: &str, video: &str) -> Option<PathBuf> {
    within(&within(directory, viewer)?, video)
}

/// The name comes from the server, and must not lead out of the directory.
fn within(directory: &Path, name: &str) -> Option<PathBuf> {
    let is_proper = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    is_proper.then(|| directory.join(name))
}
