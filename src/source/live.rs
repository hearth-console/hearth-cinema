//! What a channel shows now, which the server keeps open while the viewer is
//! there.

use std::mem;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use hearth_kit::worker::Worker;
use tracing::warn;

use super::{ChoiceOf, Memory, Reading, Source, Tuner, chosen};
use crate::jellyfin::{Moment, OpenChannel, Server, Session};
use crate::preferences::Size;
use crate::tracks::{Choice, Wishes};

/// The server closes a channel that it hears nothing of for five minutes, even
/// one that is paused.
const TOLD_EVERY: Duration = Duration::from_secs(60);

pub struct LiveChannel {
    pub server: Server,
    pub session: Session,
    pub id: String,
    pub title: String,
    pub wishes: Wishes,
    pub subtitles_size: Size,
}

enum Visit {
    /// The channel is not open yet.
    Coming,
    There(OpenChannel),
    Gone,
}

/// Where a viewer stands with the server. The teller holds it while it works,
/// so it must not hold the teller.
struct Presence {
    server: Server,
    session: Session,
    visit: Mutex<Visit>,
}

/// Tells the server that the viewer is there, from any thread.
struct Attendance {
    presence: Arc<Presence>,
    teller: Arc<Worker>,
}

impl Presence {
    /// Opens the channel; `None` when it cannot be, or when the viewer has not
    /// waited for it.
    fn open(&self, channel: &str) -> Option<OpenChannel> {
        if matches!(*self.visit(), Visit::Gone) {
            return None;
        }
        let open = self
            .server
            .open_channel(&self.session, channel)
            .inspect_err(|error| warn!(%error, "the channel cannot be opened"))
            .ok()?;
        let mut visit = self.visit();
        if matches!(*visit, Visit::Gone) {
            self.tell(&open, Moment::Stop);
            return None;
        }
        *visit = Visit::There(open.clone());
        Some(open)
    }

    fn visit(&self) -> MutexGuard<'_, Visit> {
        self.visit.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn tell(&self, open: &OpenChannel, moment: Moment) {
        if let Err(error) = self.server.tell_channel(&self.session, open, moment) {
            warn!(%error, "the server does not know that a channel is watched");
        }
    }
}

impl Attendance {
    /// Gives the address of the channel, once it is open.
    ///
    /// Many homes can only receive one channel at a time. The teller opens it,
    /// so that the one before is closed first.
    fn come(&self, channel: String) -> Option<String> {
        let (opened, location) = mpsc::channel();
        let presence = Arc::clone(&self.presence);
        self.teller.run(move || {
            if let Some(open) = presence.open(&channel) {
                // The viewer may be gone.
                let _ = opened.send(open.location.clone());
                presence.tell(&open, Moment::Start);
            }
        });
        location.recv().ok()
    }

    fn stay(&self) {
        if let Visit::There(open) = &*self.presence.visit() {
            self.tell(open.clone(), Moment::Progress);
        }
    }

    fn leave(&self) {
        if let Visit::There(open) = mem::replace(&mut *self.presence.visit(), Visit::Gone) {
            self.tell(open, Moment::Stop);
        }
    }

    fn tell(&self, open: OpenChannel, moment: Moment) {
        let presence = Arc::clone(&self.presence);
        self.teller.run(move || presence.tell(&open, moment));
    }
}

struct Viewer {
    attendance: Arc<Attendance>,
    choices: Option<ChoiceOf>,
    /// Closes when the viewer leaves.
    _here: Sender<()>,
}

/// A channel has no place to come back to.
impl Memory for Viewer {
    fn keep(&mut self, _position: f64) {}

    /// Nobody watches it: the server can close it.
    fn fail(&mut self) {
        self.attendance.leave();
    }

    fn choose(&mut self, choice: &Choice) {
        if let Some(choices) = &self.choices {
            choices.keep(choice);
        }
    }

    fn finish(&mut self, _length: f64) {}
}

impl Drop for Viewer {
    fn drop(&mut self) {
        self.attendance.leave();
    }
}

impl Source {
    /// Tells the server through `teller`, and keeps the choice of the viewer in
    /// `choices`.
    pub fn channel(
        channel: LiveChannel,
        teller: Arc<Worker>,
        choices: Option<ChoiceOf>,
        tuner: Tuner,
    ) -> Self {
        let wishes = chosen(&channel.wishes, choices.as_ref());
        let attendance = Arc::new(Attendance {
            presence: Arc::new(Presence {
                server: channel.server,
                session: channel.session,
                visit: Mutex::new(Visit::Coming),
            }),
            teller,
        });
        let (here, is_here) = mpsc::channel();
        let (coming, id) = (Arc::clone(&attendance), channel.id);
        Self {
            reading: None,
            find_reading: Some(Box::new(move || {
                let location = coming.come(id)?;
                // The teller must not outlast the application here.
                let staying = Arc::downgrade(&coming);
                thread::spawn(move || {
                    while is_here.recv_timeout(TOLD_EVERY) == Err(RecvTimeoutError::Timeout) {
                        if let Some(attendance) = staying.upgrade() {
                            attendance.stay();
                        }
                    }
                });
                Some(Reading {
                    location,
                    subtitles: Vec::new(),
                })
            })),
            tuner: Some(tuner),
            file: None,
            sheets: None,
            title: Some(channel.title),
            start: 0.0,
            wishes,
            subtitles_size: channel.subtitles_size,
            find_course: None,
            lacks_buffer: None,
            memory: Box::new(Viewer {
                attendance,
                choices,
                _here: here,
            }),
        }
    }
}
