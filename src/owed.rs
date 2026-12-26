//! What a server has not been told yet of where its viewers are: they left a
//! video while it was away.

use std::io;
use std::sync::{Mutex, MutexGuard, PoisonError};

use hearth_kit::notes::Notes;
use hearth_kit::owed;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::jellyfin::{Error, Heard, Moment, Server, Session};
use crate::places::Place;

pub type Debt = owed::Debt<Place, Mark>;
pub type Known = owed::Known<Place, Mark>;
pub use owed::Turn;

/// Tells the place of a video that a server has from any other. Not its date:
/// servers do not all change it with the place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mark {
    /// In milliseconds.
    At(u64),
    Watched,
}

impl Mark {
    /// `None` for a video that starts from its beginning.
    pub fn new(seconds: f64, is_watched: bool) -> Option<Self> {
        if seconds > 0.0 {
            Some(Self::At((seconds * 1000.0).round() as u64))
        } else {
            is_watched.then_some(Self::Watched)
        }
    }
}

/// Two places as near as this, in seconds, are the same for the viewer.
const NEAR: f64 = 5.0;

/// Where the viewer left a video on this device, in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LeftHere {
    /// They were nowhere else since.
    Last(f64),
    /// They went on elsewhere too.
    Apart(f64),
}

/// Whether the viewer would miss this place, if the server kept its own.
pub fn is_missed(place: &Place, known: Option<Mark>) -> bool {
    let other = match known {
        Some(Mark::At(milliseconds)) => milliseconds as f64 / 1000.0,
        Some(Mark::Watched) | None => 0.0,
    };
    place.position > 0.0 && (place.position - other).abs() > NEAR
}

/// What the viewer said of a title or a video: watched, or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
    pub is_watched: bool,
    pub date: Timestamp,
    /// The mark of the place that the server had, as far as this device knew.
    pub seen: Option<Mark>,
    /// Of all a series, whose own place tells nothing of those of its episodes.
    pub is_series: bool,
}

pub struct Owed {
    places: Mutex<owed::Owed<Place, Mark>>,
    /// By the same names as the places.
    said: Mutex<Notes<Said>>,
}

impl Owed {
    pub fn new(known: Notes<Known>, said: Notes<Said>) -> Self {
        Self {
            places: Mutex::new(owed::Owed::new(known)),
            said: Mutex::new(said),
        }
    }

    /// Remembers what the server is to be told of these titles or videos, and
    /// forgets the places owed of the `videos`, which it replaces.
    pub fn mark(&self, session: &Session, told: &[(String, Said)], videos: &[String]) {
        for (id, said) in told {
            keep(self.said().keep(&name(session, id), *said));
        }
        for video in videos {
            let name = name(session, video);
            let mut owed = self.owed();
            if owed.of(&name).is_some() {
                let mark = told.iter().find(|(id, _)| id == video);
                let is_watched = mark.is_some_and(|(_, said)| said.is_watched);
                keep(owed.choose(&name, None, is_watched.then_some(Mark::Watched)));
            }
        }
    }

    /// For the place where the viewer is now.
    pub fn turn(&self) -> Turn {
        self.owed().turn()
    }

    /// Remembers it on the disk, in case the server or the application goes away
    /// before it is told. `seen` is the mark in the library.
    pub fn note(
        &self,
        session: &Session,
        video: &str,
        place: Place,
        seen: Option<Mark>,
        turn: Turn,
    ) {
        keep(self.owed().note(&name(session, video), place, seen, turn));
    }

    /// The server may have taken it, without an answer.
    pub fn suspect(&self, session: &Session, video: &str, mark: Option<Mark>) {
        if let Some(mark) = mark {
            keep(self.owed().suspect(&name(session, video), mark));
        }
    }

    /// The server was told where the viewer is, at this turn if they were
    /// somewhere, and may make another place of it.
    pub fn settle(
        &self,
        server: &Server,
        session: &Session,
        video: &str,
        turn: Option<Turn>,
    ) -> Result<(), Error> {
        let mark = server.mark(session, video)?;
        let name = name(session, video);
        let mut owed = self.owed();
        keep(match turn {
            Some(turn) => owed.settle(&name, turn, mark),
            None => owed.hear(&name, mark),
        });
        Ok(())
    }

    /// What the server does not know of a video, if it has this mark.
    pub fn left(&self, session: &Session, video: &str, known: Option<Mark>) -> Option<LeftHere> {
        let debt = self.owed().of(&name(session, video))?;
        Some(if debt.is_last(known.as_ref()) {
            LeftHere::Last(debt.place.position)
        } else if is_missed(&debt.place, known) {
            LeftHere::Apart(debt.place.position)
        } else {
            return None;
        })
    }

    /// The viewer knows of the place in the library, which has this mark, and
    /// starts the video from this position: the one that they left here, or any
    /// other.
    pub fn choose(&self, session: &Session, video: &str, position: f64, seen: Option<Mark>) {
        let name = name(session, video);
        let mut owed = self.owed();
        let here = owed.of(&name).map(|debt| debt.place);
        let here = here.filter(|here| here.position > 0.0 && here.position == position);
        keep(owed.choose(&name, here, seen));
    }

    /// This viewer comes: only what the server does not know of the others stays.
    pub fn welcome(&self, session: &Session) {
        let theirs = name(session, "");
        keep(self.owed().forget_paid(|name| !name.starts_with(&theirs)));
    }

    /// Whether the server may be told where the viewer is: not when they went on
    /// elsewhere since. The start of a video does not hide the place before,
    /// which the server is told first. `seen` is the mark in the library.
    pub fn may_tell(
        &self,
        server: &Server,
        session: &Session,
        video: &str,
        moment: Moment,
        seen: Option<Mark>,
    ) -> Result<bool, Error> {
        // Or what was said before would later undo what is watched now.
        self.tell_said(server, session)?;
        if moment == Moment::Start && !self.tell_of(server, session, video)? {
            return Ok(false);
        }
        let mark = server.mark(session, video)?;
        let name = name(session, video);
        Ok(self.owed().is_last(&name, seen.as_ref(), mark.as_ref()))
    }

    /// Tells what is owed of a video; false when the viewer went on elsewhere.
    fn tell_of(&self, server: &Server, session: &Session, video: &str) -> Result<bool, Error> {
        let name = name(session, video);
        let Some(debt) = self.owed().of(&name) else {
            return Ok(true);
        };
        let Place {
            position, watched, ..
        } = debt.place;
        self.suspect(session, video, Mark::new(position, watched));
        let mark = match server.put_place(session, video, &debt) {
            // It has this video no more.
            Err(Error::Missing) => None,
            Err(error) => return Err(error),
            Ok(Heard::Elsewhere) => return Ok(false),
            Ok(Heard::Told(mark)) => mark,
        };
        keep(self.owed().pay(&name, &debt.place, mark));
        Ok(true)
    }

    /// Tells the server all that it does not know of this viewer.
    pub fn tell(&self, server: &Server, session: &Session) {
        // Before the places, which all come after.
        if let Err(error) = self.tell_said(server, session) {
            warn!(%error, "the server does not know what was watched");
            return;
        }
        let videos: Vec<_> = self
            .owed()
            .names()
            .filter_map(|name| name.split_once('/'))
            .filter(|(viewer, _)| *viewer == session.viewer)
            .map(|(_, video)| video.to_owned())
            .collect();
        for video in videos {
            if let Err(error) = self.tell_of(server, session, &video) {
                warn!(%error, "the server does not know the place in a film");
                if error.is_absence() {
                    return;
                }
            }
        }
    }

    /// Tells what the viewer said, in the order in which they did. An error
    /// stands for a server that is away. What the server refuses is given up,
    /// and so is what someone has gone past elsewhere.
    fn tell_said(&self, server: &Server, session: &Session) -> Result<(), Error> {
        let theirs = name(session, "");
        let mut said: Vec<_> = self
            .said()
            .iter()
            .filter(|(name, _)| name.starts_with(&theirs))
            .map(|(name, said)| (name.to_owned(), *said))
            .collect();
        said.sort_by_key(|(_, said)| said.date);
        for (name, said) in said {
            match self.say(server, session, &name[theirs.len()..], said) {
                Err(error) if error.is_absence() => return Err(error),
                // It has this one no more.
                Ok(()) | Err(Error::Missing) => {}
                Err(error) => warn!(%error, "the server does not take what was watched"),
            }
            let mut kept = self.said();
            // Unless they have said something else meanwhile.
            if kept.of(&name) == Some(said) {
                keep(kept.forget(&name));
            }
        }
        Ok(())
    }

    fn say(&self, server: &Server, session: &Session, id: &str, said: Said) -> Result<(), Error> {
        if !said.is_series {
            let mark = server.mark(session, id)?;
            let name = name(session, id);
            if !self
                .owed()
                .is_last(&name, said.seen.as_ref(), mark.as_ref())
            {
                return Ok(());
            }
        }
        server.mark_watched(session, id, said.is_watched, said.date)
    }

    fn owed(&self) -> MutexGuard<'_, owed::Owed<Place, Mark>> {
        self.places.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn said(&self) -> MutexGuard<'_, Notes<Said>> {
        self.said.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn keep(kept: io::Result<()>) {
    if let Err(error) = kept {
        warn!(%error, "the place in the film is not kept");
    }
}

fn name(session: &Session, video: &str) -> String {
    format!("{}/{video}", session.viewer)
}
