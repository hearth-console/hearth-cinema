//! What the player plays, and who remembers the place in it.

mod live;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use hearth_kit::notes::Notes;
use hearth_kit::worker::Worker;
use tracing::warn;

use crate::downloads::Local;
use crate::jellyfin::{self, Moment, Server, Session};
use crate::owed::{Mark, Owed, Turn};
use crate::places::{Place, PlaceOf};
use crate::playback::{Course, Dial};
use crate::preferences::Size;
use crate::thumbnails::Open;
use crate::tracks::{Choice, SubtitlesFile, Wishes};

pub use live::LiveChannel;

pub struct Source {
    /// `None` until it is found.
    pub reading: Option<Reading>,
    /// Finds it, which may take a while.
    pub find_reading: Option<FindReading>,
    /// For what a channel shows now, which has no start and no end.
    pub tuner: Option<Tuner>,
    /// The file, whose thumbnails can be made here.
    pub file: Option<PathBuf>,
    /// The thumbnails that the server has.
    pub sheets: Option<Open>,
    /// `None` to read it in the film.
    pub title: Option<String>,
    /// Where it starts, in seconds.
    pub start: f64,
    pub wishes: Wishes,
    pub subtitles_size: Size,
    /// Finds the course of the film while it plays.
    pub find_course: Option<FindCourse>,
    /// Told whether the film, as it is read from a server, needs all that the
    /// server can give.
    pub lacks_buffer: Option<LacksBuffer>,
    pub memory: Box<dyn Memory + Send>,
}

/// What libmpv reads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reading {
    /// A path or an address.
    pub location: String,
    /// Those that are in files of their own.
    pub subtitles: Vec<SubtitlesFile>,
}

/// Gives `None` when there is nothing to play.
pub type FindReading = Box<dyn FnOnce() -> Option<Reading> + Send>;
pub type LacksBuffer = Box<dyn Fn(bool) + Send>;
pub type FindCourse = Box<dyn FnOnce() -> Following + Send>;
/// Opens the video at a place of the [`Dial`], once this one is left.
pub type Tune = Box<dyn FnOnce(usize) + Send>;

/// The course of a video, and what can be watched after it or instead.
#[derive(Default)]
pub struct Following {
    pub course: Course,
    pub next: Option<NextVideo>,
    /// For the videos of [`Course::dial`].
    pub tune: Option<Tune>,
}

/// The other channels of the one that plays.
pub struct Tuner {
    pub dial: Dial,
    pub tune: Tune,
}

/// The video that follows another.
pub struct NextVideo {
    pub title: String,
    /// The address of its picture, for the view.
    pub still: Option<String>,
    /// Plays it, once the video before is left; told whether the viewer was
    /// there during that one.
    pub play: Box<dyn FnOnce(bool) + Send>,
}

/// Keeps the place of the viewer in one film, until it is dropped.
pub trait Memory {
    fn keep(&mut self, position: f64);
    /// The film does not play any more, and the viewer has not left it yet.
    fn fail(&mut self) {}
    /// The viewer chose voices or subtitles.
    fn choose(&mut self, choice: &Choice);
    /// The film is over: the next time starts from its beginning.
    fn finish(&mut self, length: f64);
}

/// What is remembered of the films on the disk; nothing without a directory
/// to keep it.
#[derive(Default)]
pub struct Notebook {
    pub places: Option<Notes<f64>>,
    pub choices: Option<Notes<Choice>>,
}

struct Kept {
    film: String,
    notebook: Notebook,
}

impl Memory for Kept {
    fn keep(&mut self, position: f64) {
        if let Some(places) = &mut self.notebook.places
            && let Err(error) = places.keep(&self.film, position)
        {
            warn!(%error, "the place in the film is not kept");
        }
    }

    fn choose(&mut self, choice: &Choice) {
        if let Some(choices) = &mut self.notebook.choices {
            keep_choice(choices, &self.film, choice);
        }
    }

    fn finish(&mut self, _length: f64) {
        if let Some(places) = &mut self.notebook.places
            && let Err(error) = places.forget(&self.film)
        {
            warn!(%error, "the film will not start from its beginning");
        }
    }
}

fn keep_choice(choices: &mut Notes<Choice>, title: &str, choice: &Choice) {
    if let Err(error) = choices.keep(title, choice.clone()) {
        warn!(%error, "the voices and the subtitles are not kept");
    }
}

/// What the viewer chose for the titles of the server.
pub type Choices = Arc<Mutex<Notes<Choice>>>;

/// What they chose for one of them.
#[derive(Clone)]
pub struct ChoiceOf {
    pub choices: Choices,
    pub title: String,
}

impl ChoiceOf {
    fn read(&self) -> Choice {
        let choices = self.choices.lock().unwrap_or_else(PoisonError::into_inner);
        choices.of(&self.title).unwrap_or_default()
    }

    fn keep(&self, choice: &Choice) {
        let mut choices = self.choices.lock().unwrap_or_else(PoisonError::into_inner);
        keep_choice(&mut choices, &self.title, choice);
    }
}

/// Where the viewer has left a video.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Left {
    /// It never played: their place is what it was.
    Unplayed,
    /// In seconds.
    At(f64),
    AtTheEnd,
}

/// A video of the library.
pub struct Video {
    pub title: String,
    pub start: f64,
    pub wishes: Wishes,
    pub choices: Option<ChoiceOf>,
    pub subtitles_size: Size,
    pub find_course: FindCourse,
}

/// Where a video of the server is, and who watches it.
#[derive(Clone)]
pub struct OnServer {
    pub server: Server,
    pub session: Session,
    pub id: String,
    /// In seconds, when it is known.
    pub length: Option<f64>,
    /// What the server has to be told later.
    pub owed: Option<Arc<Owed>>,
    /// That of the place in the library.
    pub mark: Option<Mark>,
    /// The viewer chose from where to start, whatever the other places are.
    pub is_chosen: bool,
}

/// The server is told where the viewer is.
struct Told {
    video: OnServer,
    choices: Option<ChoiceOf>,
    teller: Arc<Worker>,
    position: f64,
    /// The video gave a place at least once.
    has_played: bool,
    is_over: bool,
    /// Called once the viewer has left.
    left: Option<Box<dyn FnOnce(Left) + Send>>,
}

impl Told {
    fn tell(&self, moment: Moment) {
        let (video, position) = (self.video.clone(), self.position);
        let place = match moment {
            Moment::Progress | Moment::Stop if self.is_over => Some(Place::at_the_end()),
            Moment::Progress | Moment::Stop => Some(Place::left_at(position, video.length)),
            Moment::Start | Moment::Fail => None,
        };
        let place = video.owed.as_ref().zip(place);
        let place = place.map(|(owed, place)| (place, owed.turn()));
        // The application may close at once.
        if let Some(owed) = &video.owed {
            match (moment, &place) {
                (Moment::Start, _) if video.is_chosen => {
                    owed.choose(&video.session, &video.id, position, video.mark);
                }
                (Moment::Stop, Some((place, turn))) => {
                    let (place, turn) = (place.clone(), *turn);
                    owed.note(&video.session, &video.id, place, video.mark, turn);
                }
                _ => {}
            }
        }
        self.teller.run(move || {
            if let Err(error) = video.tell(moment, position, place) {
                warn!(%error, "the server does not know the place in the film");
            }
        });
    }
}

impl OnServer {
    /// Tells the server, or remembers the place for later.
    fn tell(
        &self,
        moment: Moment,
        position: f64,
        place: Option<(Place, Turn)>,
    ) -> jellyfin::Result<()> {
        let (server, session, id) = (&self.server, &self.session, &self.id);
        let Some(owed) = &self.owed else {
            return server.tell(session, id, moment, position);
        };
        let turn = place.as_ref().map(|(_, turn)| *turn);
        let may_tell = owed.may_tell(server, session, id, moment, self.mark);
        let is_told = matches!(may_tell, Ok(true));
        let told = may_tell.and_then(|may_tell| {
            if may_tell {
                server.tell(session, id, moment, position)?;
                owed.settle(server, session, id, turn)?;
            }
            Ok(may_tell)
        });
        if !matches!(told, Ok(true))
            && let Some((place, turn)) = place
        {
            owed.note(session, id, place, self.mark, turn);
            if is_told {
                owed.suspect(session, id, Mark::new(position, false));
            }
        }
        told.map(|_| ())
    }
}

impl Memory for Told {
    fn keep(&mut self, position: f64) {
        self.position = position;
        self.has_played = true;
        // A slow server only hears of the latest.
        if self.teller.is_idle() {
            self.tell(Moment::Progress);
        }
    }

    fn choose(&mut self, choice: &Choice) {
        if let Some(choices) = &self.choices {
            choices.keep(choice);
        }
    }

    fn finish(&mut self, length: f64) {
        self.position = length;
        self.has_played = true;
        self.is_over = true;
    }
}

impl Drop for Told {
    fn drop(&mut self) {
        let (moment, place) = if !self.has_played {
            (Moment::Fail, Left::Unplayed)
        } else if self.is_over {
            (Moment::Stop, Left::AtTheEnd)
        } else {
            (Moment::Stop, Left::At(self.position))
        };
        self.tell(moment);
        if let Some(left) = self.left.take() {
            left(place);
        }
    }
}

/// The place in a video of a drive is kept here.
struct Followed {
    place: Option<PlaceOf>,
    choices: Option<ChoiceOf>,
    left: Option<Box<dyn FnOnce() + Send>>,
}

impl Memory for Followed {
    fn keep(&mut self, position: f64) {
        if let Some(place) = &self.place {
            place.keep(position);
        }
    }

    fn choose(&mut self, choice: &Choice) {
        if let Some(choices) = &self.choices {
            choices.keep(choice);
        }
    }

    fn finish(&mut self, _length: f64) {
        if let Some(place) = &self.place {
            place.finish();
        }
    }
}

impl Drop for Followed {
    fn drop(&mut self) {
        if let Some(left) = self.left.take() {
            left();
        }
    }
}

impl Source {
    /// A film on the disk.
    pub fn file(film: PathBuf, notebook: Notebook, wishes: Wishes) -> Self {
        let name = film.to_string_lossy().into_owned();
        let place = notebook.places.as_ref().and_then(|it| it.of(&name));
        let choice = notebook.choices.as_ref().and_then(|it| it.of(&name));
        Self {
            reading: Some(Reading {
                location: name.clone(),
                subtitles: Vec::new(),
            }),
            find_reading: None,
            tuner: None,
            file: Some(film),
            sheets: None,
            title: None,
            start: place.unwrap_or_default(),
            wishes: Wishes {
                choice: choice.unwrap_or_default(),
                ..wishes
            },
            subtitles_size: Size::default(),
            find_course: None,
            lacks_buffer: None,
            memory: Box::new(Kept {
                film: name,
                notebook,
            }),
        }
    }

    /// A video of the server, told through `teller` where the viewer is. Calls
    /// `left` once they have left it, whatever the reason. It is read from
    /// `local` when it was copied.
    pub fn on_server(
        on_server: OnServer,
        video: Video,
        local: Option<Local>,
        teller: Arc<Worker>,
        left: impl FnOnce(Left) + Send + 'static,
    ) -> Self {
        let told = Told {
            video: on_server.clone(),
            choices: video.choices.clone(),
            teller,
            position: video.start,
            has_played: false,
            is_over: false,
            left: Some(Box::new(left)),
        };
        told.tell(Moment::Start);
        if let Some(local) = local {
            return Self {
                reading: Some(Reading {
                    location: local.file.to_string_lossy().into_owned(),
                    subtitles: local.subtitles,
                }),
                file: Some(local.file),
                ..Self::of(video, Box::new(told))
            };
        }
        Self {
            sheets: Some(on_server.server.sheets(&on_server.session, &on_server.id)),
            find_reading: Some(Box::new(move || {
                let OnServer {
                    server,
                    session,
                    id,
                    ..
                } = on_server;
                let subtitles = server.subtitles(&session, &id).unwrap_or_else(|error| {
                    warn!(%error, "the film may lack subtitles");
                    Vec::new()
                });
                Some(Reading {
                    location: server.video(&id),
                    subtitles,
                })
            })),
            ..Self::of(video, Box::new(told))
        }
    }

    /// A video of a drive. Calls `left` once the viewer has left it.
    pub fn on_drive(
        file: PathBuf,
        video: Video,
        place: Option<PlaceOf>,
        left: impl FnOnce() + Send + 'static,
    ) -> Self {
        let followed = Followed {
            place,
            choices: video.choices.clone(),
            left: Some(Box::new(left)),
        };
        Self {
            reading: Some(Reading {
                location: file.to_string_lossy().into_owned(),
                subtitles: Vec::new(),
            }),
            file: Some(file),
            ..Self::of(video, Box::new(followed))
        }
    }

    fn of(video: Video, memory: Box<dyn Memory + Send>) -> Self {
        Self {
            reading: None,
            find_reading: None,
            tuner: None,
            file: None,
            sheets: None,
            title: Some(video.title),
            start: video.start,
            wishes: chosen(&video.wishes, video.choices.as_ref()),
            subtitles_size: video.subtitles_size,
            find_course: Some(video.find_course),
            lacks_buffer: None,
            memory,
        }
    }
}

fn chosen(wishes: &Wishes, choices: Option<&ChoiceOf>) -> Wishes {
    Wishes {
        choice: choices.map(ChoiceOf::read).unwrap_or_default(),
        ..wishes.clone()
    }
}
