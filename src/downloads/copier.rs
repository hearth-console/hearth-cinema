//! Copies the videos on a thread of its own, one at a time.

use std::fs;
use std::io;
use std::mem;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

use hearth_kit::copying::{self, Copying, Halt, Original, Part, Rests};
use hearth_kit::files;
use hearth_kit::jellyfin::Account;
use tracing::warn;

use super::{ABOUT, About, Chore, Download, FILM, PART, Shared, Stage, directory_of, within};
use crate::jellyfin::{Error, Server};
use crate::pictures::{Kind, Picture};
use crate::tracks::SubtitlesFile;

const TOLD_EVERY: Duration = Duration::from_secs(1);

pub(super) struct Copier {
    pub directory: PathBuf,
    pub shared: Arc<Shared>,
}

enum Job {
    Chore(Chore),
    Copy(Account, Box<About>),
}

impl Copier {
    /// Ends with the application.
    pub fn work(&self) {
        let mut rests = Rests::default();
        while let Some(job) = self.next() {
            match job {
                Job::Chore(chore) => self.do_chore(chore),
                Job::Copy(account, about) => {
                    let halt = self.copy(&account, (*about).clone()).err();
                    self.settle(&about, halt, &mut rests);
                }
            }
            self.shared.report();
        }
    }

    /// Waits for something to do. `None` once the application closes.
    fn next(&self) -> Option<Job> {
        let mut state = self.shared.state();
        loop {
            if let Some(chore) = state.chores.pop_front() {
                return Some(Job::Chore(chore));
            }
            if state.is_closed {
                return None;
            }
            let now = Instant::now();
            let rest = state
                .rest_until
                .and_then(|it| it.checked_duration_since(now));
            let mut downloads = state.downloads.iter();
            let pending = downloads.find(|it| it.stage == Stage::Pending);
            let next = pending.zip(state.account.clone());
            if let (Some((download, account)), None, false) = (next, rest, state.is_stopped()) {
                let about = Box::new(download.about.clone());
                state.current = Some(about.video.clone());
                return Some(Job::Copy(account, about));
            }
            let changed = &self.shared.changed;
            state = match rest {
                Some(rest) => {
                    let waited = changed.wait_timeout(state, rest);
                    waited.unwrap_or_else(PoisonError::into_inner).0
                }
                None => changed.wait(state).unwrap_or_else(PoisonError::into_inner),
            };
        }
    }

    fn do_chore(&self, chore: Chore) {
        match chore {
            Chore::Read(viewer) => {
                let Some(directory) = within(&self.directory, &viewer) else {
                    warn!("the viewer has no proper name");
                    return;
                };
                let mut kept = read(&directory);
                let mut state = self.shared.state();
                if !state.is_of(&viewer) {
                    return;
                }
                kept.retain(|it| !state.is_to_remove(&viewer, &it.about.video));
                state.is_reading = false;
                if mem::take(&mut state.is_cancelled) {
                    let given_up = kept.extract_if(.., |it| it.stage == Stage::Pending);
                    let chores = given_up.map(|it| Chore::Remove(viewer.clone(), it.about.video));
                    state.chores.extend(chores);
                }
                let asked_meanwhile = mem::replace(&mut state.downloads, kept);
                for download in asked_meanwhile {
                    if state.find(&download.about.video).is_none() {
                        state.downloads.push(download);
                    }
                }
            }
            Chore::Note(viewer, about) => {
                let Some(directory) = directory_of(&self.directory, &viewer, &about.video) else {
                    warn!("a video has no proper name");
                    return;
                };
                let file = directory.join(ABOUT);
                // It may have been here before the viewer's list was read.
                if let Ok(false) = file.try_exists()
                    && let Err(error) = files::keep(&file, &about)
                {
                    warn!(%error, "a download will be forgotten");
                }
            }
            Chore::Remove(viewer, video) => {
                if let Some(directory) = directory_of(&self.directory, &viewer, &video) {
                    remove(&directory);
                }
                // There may be enough now.
                for download in &mut self.shared.state().downloads {
                    if download.stage == Stage::NoRoom {
                        download.stage = Stage::Pending;
                    }
                }
            }
        }
    }

    /// Follows the end of a copy, whole or not.
    fn settle(&self, about: &About, halt: Option<Halt>, rests: &mut Rests) {
        let mut state = self.shared.state();
        state.current = None;
        let Some(download) = state.same(about) else {
            return;
        };
        if mem::take(&mut download.has_progressed) {
            *rests = Rests::default();
        } else if halt.as_ref().is_some_and(Halt::is_trouble) {
            state.rest_until = Some(Instant::now() + rests.take());
            // The trouble may be with this one alone.
            state.put_last(&about.video);
        }
        let Some(download) = state.same(about) else {
            return;
        };
        match halt {
            None => download.stage = Stage::Done,
            Some(Halt::NoRoom) => download.stage = Stage::NoRoom,
            Some(Halt::Gone) => download.stage = Stage::Gone,
            Some(Halt::Stopped) => {}
            Some(error) => warn!(%error, "a download is to go on later"),
        }
    }

    fn copy(&self, account: &Account, about: About) -> Result<(), Halt> {
        let viewer = &account.session.viewer;
        let directory = directory_of(&self.directory, viewer, &about.video).ok_or(Halt::Gone)?;
        let mut copy = Copy {
            shared: &self.shared,
            server: Server::of(account),
            account,
            directory,
            about,
            told: Instant::now(),
        };
        fs::create_dir_all(&copy.directory)?;
        if !copy.about.is_ready {
            copy.gather()?;
        }
        let (part, film) = (copy.directory.join(PART), copy.directory.join(FILM));
        copying::copy(&mut copy, &part, &film)
    }
}

/// A video that is being copied.
struct Copy<'a> {
    shared: &'a Shared,
    server: Server,
    account: &'a Account,
    directory: PathBuf,
    about: About,
    told: Instant,
}

impl Copy<'_> {
    /// Reads all that goes with the film. What the server cannot give is left
    /// out.
    fn gather(&mut self) -> Result<(), Halt> {
        let (server, session) = (&self.server, &self.account.session);
        let about = &mut self.about;
        about.subtitles.clear();
        let mut pictures = Vec::new();
        let subtitles = given(server.subtitles(session, &about.video))?;
        for (place, file) in subtitles.into_iter().flatten().enumerate() {
            go_on(self.shared, about)?;
            let extension = file.location.rsplit('.').next().unwrap_or_default();
            let name = format!("subtitles-{place}.{extension}");
            if let Some(content) = given(server.subtitles_file(&file.location))? {
                files::replace(&self.directory.join(&name), &content)?;
                about.subtitles.push(SubtitlesFile {
                    location: name,
                    ..file
                });
            }
        }
        go_on(self.shared, about)?;
        if let Some(course) = given(server.course(session, &about.video))? {
            (about.intro, about.credits) = (course.intro, course.credits);
        }
        for (kind, of, version, file) in about.pictures() {
            go_on(self.shared, about)?;
            let picture = Picture {
                kind,
                of: of.to_owned(),
                version: version.to_owned(),
                width: width(kind),
            };
            if let Some(content) = given(server.picture(&picture))? {
                files::replace(&self.directory.join(file), &content)?;
                pictures.push(file.to_owned());
            }
        }
        about.pictures = pictures;
        about.is_ready = true;
        self.note()
    }

    /// Changes what is told of it, unless the copy is to stop.
    fn change(&self, change: impl FnOnce(&mut Download)) -> Result<(), Halt> {
        let mut state = self.shared.state();
        if state.is_closed || state.is_stopped() || !state.chores.is_empty() {
            return Err(Halt::Stopped);
        }
        change(state.same(&self.about).ok_or(Halt::Stopped)?);
        Ok(())
    }
}

/// Fails once the server is to be left alone, before it is asked for more.
fn go_on(shared: &Shared, about: &About) -> Result<(), Halt> {
    let mut state = shared.state();
    let is_wanted = !state.is_closed && !state.is_stopped() && state.same(about).is_some();
    is_wanted.then_some(()).ok_or(Halt::Stopped)
}

impl Copying for Copy<'_> {
    fn original(&mut self) -> &mut Original {
        &mut self.about.original
    }

    fn part(&self, start: u64, length: u64, version: Option<&str>) -> Result<Part, Halt> {
        let part = self.server.part(&self.about.video, start, length, version);
        Ok(part?)
    }

    fn note(&mut self) -> Result<(), Halt> {
        self.change(|download| download.about.clone_from(&self.about))?;
        files::keep(&self.directory.join(ABOUT), &self.about)?;
        Ok(())
    }

    /// Unless the copy is to stop.
    fn tell(&mut self, received: u64, has_progressed: bool) -> Result<(), Halt> {
        self.change(|download| {
            download.has_progressed |= has_progressed;
            download.received = received;
        })?;
        if self.told.elapsed() >= TOLD_EVERY {
            self.told = Instant::now();
            self.shared.report();
        }
        Ok(())
    }
}

/// What goes with a film: `None` when the server fails to give it, but an error
/// when it may give it later.
fn given<T>(read: Result<T, Error>) -> Result<Option<T>, Halt> {
    match read {
        Ok(content) => Ok(Some(content)),
        Err(error) if error.is_absence() || matches!(error, Error::Refused) => Err(error.into()),
        Err(error) => {
            warn!(%error, "something that goes with the film is missing");
            Ok(None)
        }
    }
}

/// In pixels, as wide as a television shows it.
fn width(kind: Kind) -> u32 {
    match kind {
        Kind::Backdrop => 1920,
        Kind::Still => 1000,
        _ => 800,
    }
}

/// The downloads of a viewer, as they were left, the first asked for first.
fn read(directory: &Path) -> Vec<Download> {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                warn!(%error, "the downloads are not read");
            }
            return Vec::new();
        }
    };
    let mut downloads = Vec::new();
    for directory in entries.flatten().map(|entry| entry.path()) {
        match read_one(&directory) {
            Ok(Some(download)) => downloads.push(download),
            // It was being removed.
            Ok(None) => remove(&directory),
            Err(error) => warn!(%error, "a download is not read"),
        }
    }
    downloads.sort_by_key(|it| it.about.asked);
    downloads
}

fn read_one(directory: &Path) -> io::Result<Option<Download>> {
    let Some(about) = files::read::<About>(&directory.join(ABOUT))? else {
        return Ok(None);
    };
    let is_done = directory.join(FILM).try_exists()?;
    let received = match fs::metadata(directory.join(PART)) {
        Ok(part) => part.len(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => 0,
        Err(error) => return Err(error),
    };
    Ok(Some(Download {
        about,
        stage: if is_done { Stage::Done } else { Stage::Pending },
        received,
        has_progressed: false,
    }))
}

fn remove(directory: &Path) {
    // What would be left without it is removed another time.
    let removed = or_gone(fs::remove_file(directory.join(ABOUT)));
    let removed = removed.and_then(|()| or_gone(fs::remove_dir_all(directory)));
    if let Err(error) = removed {
        warn!(%error, "a download is not removed");
    }
}

fn or_gone(removed: io::Result<()>) -> io::Result<()> {
    match removed {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        removed => removed,
    }
}
