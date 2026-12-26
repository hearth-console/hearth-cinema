//! What the viewer says they have watched, or not: here at once, and on the
//! server once it can be told.

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QList, QString};
use jiff::Timestamp;

use super::{BrowserRust, Describe, Described, name_of_episode, number};
use crate::bridge::browser::ffi::{Browser, EpisodesRead};
use crate::library::{Kind, Object};
use crate::owed::Said;

impl BrowserRust {
    /// Keeps it for the videos of the drives, and for the server.
    fn keep_mark(&self, object: &Object, is_watched: bool, date: Timestamp) {
        let shown = self.browse.library();
        // While the server is away, only part of its videos are shown.
        let mut videos = self.on_server.videos_of(object);
        for video in shown.videos_of(object) {
            if !videos.contains(&video) {
                videos.push(video);
            }
        }
        if let Some(places) = &self.places {
            for video in &videos {
                let copies = [video.as_str()].into_iter().chain(self.copies_of(video));
                for copy in copies.filter(|copy| self.file(copy).is_some()) {
                    places.mark(&self.note_of(copy), is_watched);
                }
            }
        }
        let (Some(account), Some(owed)) = (&self.account, &self.owed) else {
            return;
        };
        if self.is_on_drive(object.title()) {
            return;
        }
        let said = |id: &String, is_series| {
            let seen = self.on_server.marks.get(id).copied();
            let said = Said {
                is_watched,
                date,
                seen,
                is_series,
            };
            (id.clone(), said)
        };
        // The server marks all of a series at once, even what is not read yet.
        let told: Vec<_> = match object {
            Object::Title(title)
                if shown.title(title).is_some_and(|it| it.kind == Kind::Series) =>
            {
                vec![said(title, true)]
            }
            _ => {
                let on_server = videos.iter().filter(|video| self.file(video).is_none());
                on_server.map(|video| said(video, false)).collect()
            }
        };
        owed.mark(&account.session, &told, &videos);
    }
}

impl Browser {
    /// The viewer says that they have watched this, or not.
    pub(super) fn mark(mut self: Pin<&mut Self>, object: &Object, is_watched: bool) {
        let date = Timestamp::now();
        let mut state = self.as_mut().rust_mut();
        state.keep_mark(object, is_watched, date);
        state.on_server.mark(object, is_watched, date);
        // What was asked for before is out of date.
        state.episodes_asked += 1;
        if state.episodes == EpisodesRead::Pending {
            state.episodes = EpisodesRead::Done;
        }
        self.as_mut().show();
        self.keep();
        self.ask();
    }

    /// The place that has the focus in the options, or -1 while they are closed.
    pub fn options(&self) -> i32 {
        let options = self.rust().browse.options();
        options.map_or(-1, |options| number(options.place()))
    }

    pub fn has_options(&self) -> bool {
        self.rust().browse.has_options()
    }

    /// What the options say of the object, below the entry that closes them:
    /// 1 for watched, 0 for not.
    pub fn option_choices(&self) -> QList<i32> {
        let mut choices = QList::default();
        if let Some(options) = self.rust().browse.options() {
            for &is_watched in options.choices() {
                choices.append(i32::from(is_watched));
            }
        }
        choices
    }

    /// The `name` of what the options are of, or the `season` of one.
    pub fn option_about(&self) -> Described {
        let mut described = Described::default();
        let state = self.rust();
        let Some(object) = state.browse.options().map(|options| options.object()) else {
            return described;
        };
        let library = state.browse.library();
        let title = library.title(object.title()).map(|it| &it.name);
        match object {
            Object::Title(_) => {
                described.put_text_if("name", title.map(String::as_str));
            }
            Object::Season { season, .. } => {
                if let Some(season) = season {
                    described.put("season", season);
                }
            }
            Object::Episode { video, .. } => {
                let mut episodes = library.episodes(object.title()).iter();
                let episode = episodes.find(|it| it.video == *video);
                let episode = episode.map(|it| &it.episode).or_else(|| {
                    let started = library.started.iter().find(|it| it.video == *video);
                    started.and_then(|it| it.episode.as_ref())
                });
                let name = episode.map(name_of_episode);
                let name = name.as_ref().or(title).map(String::as_str);
                described.put_text_if("name", name);
            }
        }
        described
    }

    /// 0 while nothing is asked, 1 about a series, 2 about a season.
    pub fn marking(&self) -> i32 {
        match self.rust().browse.marking().map(|marking| &marking.object) {
            None => 0,
            Some(Object::Season { .. }) => 2,
            Some(_) => 1,
        }
    }

    pub fn marking_watched(&self) -> bool {
        let marking = self.rust().browse.marking();
        marking.is_some_and(|marking| marking.is_watched)
    }

    pub fn marking_agreed(&self) -> bool {
        let marking = self.rust().browse.marking();
        marking.is_some_and(|marking| marking.question.is_agreed)
    }

    /// Whether the title whose page is shown was watched.
    pub fn is_watched(&self, title: &QString) -> bool {
        let object = Object::Title(title.to_string());
        !self.rust().browse.library().can_mark(&object).0
    }
}
