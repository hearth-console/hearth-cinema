//! The films and the series that the viewer can watch, wherever they are kept.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::mem;
use std::ops::Range;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::language::Language;
use crate::owed::Mark;
use crate::tracks::Taste;
use crate::tv::Channel;
use crate::twins::Twins;

/// How long the shorter of two copies of an episode is, at least, as a part of
/// the other: their cuts may differ, unlike those of films.
const AS_LONG: f64 = 0.6;

/// What the home and the search are made of.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Library {
    pub titles: Vec<Title>,
    /// What to go on with, the last watched first.
    pub started: Vec<Started>,
    /// Those of them that the viewer does not want to be reminded of, by
    /// [`Title::id`].
    #[serde(skip)]
    pub set_aside: BTreeSet<String>,
    /// Those of each series whose page was opened, by [`Title::id`]: from the
    /// first season to the last, then the specials.
    #[serde(default)]
    pub episodes: BTreeMap<String, Vec<EpisodeVideo>>,
    /// Those of each title, by [`Title::id`], once they are read.
    #[serde(default)]
    pub people: BTreeMap<String, People>,
    /// In their order; `None` when the server could not tell them.
    #[serde(default)]
    pub channels: Option<Vec<Channel>>,
    #[serde(default)]
    pub viewer: Viewer,
    /// What the companion of the viewer shares, once it is read.
    #[serde(default)]
    pub companion: Option<Companion>,
    /// Those that the server gave with the place of each video, whatever the
    /// viewer did here since.
    #[serde(default)]
    pub marks: BTreeMap<String, Mark>,
    #[serde(skip)]
    pub twins: Twins,
}

/// Who watches, as the server knows them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Viewer {
    pub id: String,
    pub name: String,
    /// The version of their picture, when they have one.
    pub picture: Option<String>,
    pub taste: Taste,
}

/// A long series has one for each episode.
const MOST_MAKERS: usize = 50;
/// Those who follow have small parts.
const MOST_ACTORS: usize = 12;

/// Who is behind a title, and in it, when it is known.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct People {
    /// Who directed a film, or created a series.
    pub makers: Vec<String>,
    /// The main ones first.
    pub actors: Vec<String>,
}

/// What someone who watches with the viewer shares: films, told by their
/// [`Title::id`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Companion {
    /// At least started.
    pub watched: BTreeSet<String>,
    /// Those that they may watch.
    pub unwatched: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Title {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    pub year: Option<i16>,
    pub synopsis: String,
    pub genres: Vec<String>,
    /// How long a film lasts, or an episode of a series, in seconds.
    pub length: Option<f64>,
    pub added: Option<Timestamp>,
    pub watched: Watched,
    pub pictures: Pictures,
    /// The one in which it was made, when it is known.
    #[serde(default)]
    pub original_language: Option<Language>,
    /// The viewer keeps it in their list.
    #[serde(default)]
    pub is_listed: bool,
    /// It is on a drive plugged into the console.
    #[serde(default)]
    pub on_drive: bool,
    /// It, or some of its episodes, was copied from the server to the console.
    #[serde(default)]
    pub is_downloaded: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    Film,
    Series,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Watched {
    Never,
    /// A film, or an episode of a series, was at least started.
    Partly,
    /// To the end, at that time if it is known.
    Whole(Option<Timestamp>),
}

/// Each names a version of the picture, and changes with it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pictures {
    pub poster: Option<String>,
    pub backdrop: Option<String>,
    pub logo: Option<String>,
}

/// What the viewer may say they have watched, or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Object {
    /// A film, or a series with all its episodes, by [`Title::id`].
    Title(String),
    /// An episode, of the series `title`.
    Episode { title: String, video: String },
    /// Those of a season of the series `title`.
    Season { title: String, season: Option<u32> },
}

impl Object {
    /// The [`Title::id`] of the film or of the series.
    pub fn title(&self) -> &str {
        match self {
            Self::Title(title) | Self::Episode { title, .. } | Self::Season { title, .. } => title,
        }
    }
}

/// A film stopped before its end, or the episode of a series to watch next.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Started {
    /// The [`Title::id`] of the film or of the series, which the library has.
    pub title: String,
    /// The video to play: the episode, or the version of the film.
    pub video: String,
    pub episode: Option<Episode>,
    /// Where to start, in seconds.
    pub position: f64,
    pub length: Option<f64>,
    /// When the viewer last watched the title.
    #[serde(default)]
    pub date: Option<Timestamp>,
    /// The video is only on a drive plugged into the console.
    #[serde(default)]
    pub on_drive: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Episode {
    pub name: String,
    pub season: Option<u32>,
    pub number: Option<u32>,
    /// A picture of the episode.
    pub still: Option<String>,
}

/// An episode that can be played.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EpisodeVideo {
    pub video: String,
    pub episode: Episode,
    pub synopsis: String,
    pub length: Option<f64>,
    /// Where the viewer stopped, in seconds.
    pub position: f64,
    /// To its end.
    pub watched: bool,
    /// When the viewer last watched it.
    #[serde(default)]
    pub date: Option<Timestamp>,
    /// It is only on a drive plugged into the console.
    #[serde(default)]
    pub on_drive: bool,
}

impl People {
    /// Sorts out these names, each with what they did, without repetitions nor
    /// empty names.
    pub fn new<'a>(credits: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut people = Self::default();
        for (name, did) in credits {
            let (names, most) = match did {
                "Director" | "Creator" => (&mut people.makers, MOST_MAKERS),
                "Actor" => (&mut people.actors, MOST_ACTORS),
                _ => continue,
            };
            if names.len() < most && !name.is_empty() && !names.iter().any(|it| it == name) {
                names.push(name.to_owned());
            }
        }
        people
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.actors.iter().chain(&self.makers).map(String::as_str)
    }
}

impl Library {
    pub fn title(&self, id: &str) -> Option<&Title> {
        self.titles.iter().find(|title| title.id == id)
    }

    /// The title under which this one is shown.
    pub fn twin_of<'a>(&'a self, title: &'a str) -> &'a str {
        self.twins.get(title).map_or(title, String::as_str)
    }

    pub fn list(&mut self, title: &str, is_listed: bool) {
        if let Some(title) = self.titles.iter_mut().find(|it| it.id == title) {
            title.is_listed = is_listed;
        }
    }

    /// The viewer is reminded to go on with this title.
    pub fn reminds_of(&self, title: &str) -> bool {
        self.started.iter().any(|started| started.title == title) && !self.set_aside.contains(title)
    }

    pub fn episodes(&self, series: &str) -> &[EpisodeVideo] {
        self.episodes.get(series).map_or(&[], Vec::as_slice)
    }

    /// The server gave the episodes of a series.
    pub fn learn(&mut self, series: String, episodes: Vec<EpisodeVideo>) {
        for episode in &episodes {
            match Mark::new(episode.position, episode.watched) {
                Some(mark) => self.marks.insert(episode.video.clone(), mark),
                None => self.marks.remove(&episode.video),
            };
        }
        self.episodes.insert(series, episodes);
    }

    /// Takes from what was read before what comes on its own, and is not read
    /// again yet.
    pub fn fill_from(&mut self, before: Self) {
        for (series, episodes) in before.episodes {
            if self.title(&series).is_some() && !self.episodes.contains_key(&series) {
                for EpisodeVideo { video, .. } in &episodes {
                    if let Some(mark) = before.marks.get(video) {
                        self.marks.entry(video.clone()).or_insert(*mark);
                    }
                }
                self.episodes.insert(series, episodes);
            }
        }
        let titles: HashSet<_> = self.titles.iter().map(|title| title.id.as_str()).collect();
        for (title, people) in before.people {
            if titles.contains(title.as_str()) {
                self.people.entry(title).or_insert(people);
            }
        }
        if self.channels.is_none() {
            self.channels = before.channels;
        }
        if self.companion.is_none() {
            self.companion = before.companion;
        }
    }

    /// Puts the titles of the drives, or those that the server has no more,
    /// among the others, each in its order.
    pub fn join(&mut self, others: Self) {
        let mut titles = others.titles.into_iter().peekable();
        for title in mem::take(&mut self.titles) {
            let key = sort_key(&title.name);
            while let Some(first) = titles.next_if(|it| sort_key(&it.name) < key) {
                self.titles.push(first);
            }
            self.titles.push(title);
        }
        self.titles.extend(titles);
        self.started.extend(others.started);
        self.started
            .sort_by_key(|started| std::cmp::Reverse(started.date));
        self.episodes.extend(others.episodes);
        self.people.extend(others.people);
    }

    /// What to play of a title: what is under way, or else a film from its
    /// start, or the first episode not watched, the specials last. `None` for a
    /// series whose episodes are not known.
    pub fn next(&self, title: &str) -> Option<Started> {
        let started = self.started.iter().find(|started| started.title == title);
        if let Some(started) = started {
            return Some(started.clone());
        }
        let film = self.title(title)?;
        if film.kind == Kind::Film {
            return Some(Started {
                title: film.id.clone(),
                video: film.id.clone(),
                episode: None,
                position: 0.0,
                length: film.length,
                date: None,
                on_drive: film.on_drive,
            });
        }
        let episodes = self.episodes(title);
        let mut left = episodes.iter().filter(|episode| !episode.watched);
        let next = left.next().or(episodes.first())?;
        Some(next.start(title))
    }

    /// The videos that this is made of, as far as they are known.
    pub fn videos_of(&self, object: &Object) -> Vec<String> {
        match object {
            Object::Episode { video, .. } => vec![video.clone()],
            Object::Season { title, season } => self
                .episodes(title)
                .iter()
                .filter(|it| it.episode.season == *season)
                .map(|it| it.video.clone())
                .collect(),
            Object::Title(title) => {
                let is_series = self.title(title).is_some_and(|it| it.kind == Kind::Series);
                let mut videos: Vec<_> = if is_series {
                    let episodes = self.episodes(title).iter();
                    episodes.map(|it| it.video.clone()).collect()
                } else {
                    vec![title.clone()]
                };
                // What is under way may be an episode that is yet to be read,
                // or another version of a film.
                let started = self.started.iter().find(|it| it.title == *title);
                let under_way = started.map(|it| it.video.clone());
                videos.extend(under_way.filter(|it| !videos.contains(it)));
                videos
            }
        }
    }

    /// Whether the viewer can say that they have watched it, and that they have
    /// not: not what they have said already.
    pub fn can_mark(&self, object: &Object) -> (bool, bool) {
        let started = self.started.iter().find(|it| it.title == object.title());
        let has_place =
            |video: &str| started.is_some_and(|it| it.video == video && it.position > 0.0);
        let of_videos = |videos: Vec<String>| {
            let episodes = self.episodes(object.title()).iter();
            let episodes: Vec<_> = episodes.filter(|it| videos.contains(&it.video)).collect();
            let is_watched = |it: &EpisodeVideo| it.watched && !has_place(&it.video);
            let all = !videos.is_empty()
                && episodes.len() == videos.len()
                && episodes.iter().all(|it| is_watched(it));
            let any = videos.iter().any(|video| has_place(video))
                || episodes.iter().any(|it| it.watched || it.position > 0.0);
            (!all, any)
        };
        match object {
            Object::Title(title) => {
                let watched = self.title(title).map_or(Watched::Never, |it| it.watched);
                let is_under_way = started.is_some_and(|it| it.position > 0.0);
                let is_whole = matches!(watched, Watched::Whole(_)) && !is_under_way;
                (!is_whole, watched != Watched::Never || is_under_way)
            }
            Object::Episode { .. } | Object::Season { .. } => of_videos(self.videos_of(object)),
        }
    }

    /// The viewer says, at `date`, that they have watched this, or not.
    pub fn mark(&mut self, object: &Object, is_watched: bool, date: Timestamp) {
        let videos = self.videos_of(object);
        let title = object.title().to_owned();
        for video in &videos {
            if is_watched {
                self.marks.insert(video.clone(), Mark::Watched);
            } else {
                self.marks.remove(video);
            }
        }
        let date = is_watched.then_some(date);
        let episodes = self.episodes.get_mut(&title);
        for episode in episodes.into_iter().flatten() {
            if videos.contains(&episode.video) {
                episode.position = 0.0;
                episode.watched = is_watched;
                episode.date = date;
            }
        }
        let is_whole = matches!(object, Object::Title(_));
        let episodes = self.episodes.get(&title).map_or(&[][..], Vec::as_slice);
        let watched = if is_whole || episodes.is_empty() {
            None
        } else if episodes.iter().all(|it| it.watched) {
            Some(Watched::Whole(date))
        } else if episodes.iter().any(|it| it.watched || it.position > 0.0) {
            Some(Watched::Partly)
        } else {
            Some(Watched::Never)
        };
        if let Some(it) = self.titles.iter_mut().find(|it| it.id == title) {
            it.watched = match watched {
                Some(watched) => watched,
                None if is_whole && is_watched => Watched::Whole(date),
                None if is_whole => Watched::Never,
                // Its episodes are not known: the server will tell.
                None => Watched::Partly,
            };
        }
        // As the server does, what was just said tells where the viewer is.
        let next = go_on(&title, episodes).and_then(|(_, next)| next);
        let is_under_way = |it: &Started| it.title == title && videos.contains(&it.video);
        if episodes.is_empty() {
            self.started.retain(|it| !is_under_way(it));
        } else {
            self.started.retain(|it| it.title != title);
            if let Some(next) = next {
                self.started.insert(0, next);
            }
        }
    }

    /// The viewer has left this video at a position, or watched it to its end:
    /// it takes the place of what was under way of its title, or else the episode
    /// that follows does.
    pub fn leave(&mut self, played: Started, position: Option<f64>) {
        let mut episodes = self.episodes.values_mut().flatten();
        if let Some(episode) = episodes.find(|episode| episode.video == played.video) {
            episode.position = position.unwrap_or_default();
            episode.watched |= position.is_none();
            episode.date = played.date;
        }
        self.started.retain(|started| started.title != played.title);
        let title = self.titles.iter_mut().find(|it| it.id == played.title);
        if let Some(film) = title.filter(|it| it.kind == Kind::Film && position.is_none()) {
            film.watched = Watched::Whole(played.date);
        }
        let next = match position {
            Some(position) => Some(Started { position, ..played }),
            None => go_on(&played.title, self.episodes(&played.title)).and_then(|(_, next)| next),
        };
        if let Some(next) = next {
            self.started.insert(0, next);
        }
    }
}

/// What the titles are sorted by: their name, without the article that the
/// server leaves out too.
pub fn sort_key(name: &str) -> String {
    let name = name.to_lowercase();
    let articles = ["the ", "a ", "an "];
    let bare = articles.iter().find_map(|it| name.strip_prefix(it));
    bare.map(str::to_owned).unwrap_or(name)
}

/// The episode that follows this video, but for its copies. A special follows
/// only another.
pub fn episode_after<'a>(episodes: &'a [EpisodeVideo], video: &str) -> Option<&'a EpisodeVideo> {
    let place = episodes.iter().position(|it| it.video == video)?;
    let current = &episodes[place];
    let next = episodes[place + 1..].iter().find(|it| !it.is_same(current));
    next.filter(|next| next.episode.is_special() == current.episode.is_special())
}

/// What the viewer watches after they were in this episode, `last`.
fn follow<'a>(episodes: &'a [EpisodeVideo], last: &'a EpisodeVideo) -> Option<&'a EpisodeVideo> {
    if last.position > 0.0 {
        Some(last)
    } else {
        episode_after(episodes, &last.video)
    }
}

/// When the viewer was last in one of these episodes, and what they go on
/// with: the last one that they watched, or the one that follows it. Without
/// any after a special, the seasons go on.
pub fn go_on(series: &str, episodes: &[EpisodeVideo]) -> Option<(Timestamp, Option<Started>)> {
    // The others had only a look.
    let watched = episodes.iter().filter(|it| it.watched || it.position > 0.0);
    let dated = watched.filter(|it| it.date.is_some());
    let last = dated.clone().max_by_key(|it| it.date)?;
    let mut next = follow(episodes, last);
    if next.is_none() && last.episode.is_special() {
        let of_seasons = dated.filter(|it| !it.episode.is_special());
        next = of_seasons
            .max_by_key(|it| it.date)
            .and_then(|last| follow(episodes, last));
    }
    let date = episodes.iter().filter_map(|it| it.date).max()?;
    let started = next.map(|next| Started {
        date: Some(date),
        ..next.start(series)
    });
    Some((date, started))
}

/// Adds other copies of the episodes of a series: what the viewer watched in
/// either counts, and those that are not there yet take their place, without
/// moving the others.
pub fn join_episodes(episodes: &mut Vec<EpisodeVideo>, others: &[EpisodeVideo]) {
    for other in others {
        let mut known = episodes.iter_mut();
        if let Some(episode) = known.find(|it| it.is_same(other)) {
            episode.watched |= other.watched;
            if other.date > episode.date {
                (episode.position, episode.date) = (other.position, other.date);
            }
            continue;
        }
        let after = episodes.iter().position(|it| it.order() > other.order());
        episodes.insert(after.unwrap_or(episodes.len()), other.clone());
    }
}

/// Sorts them as [`Library::episodes`] are.
pub fn sort_episodes(episodes: &mut [EpisodeVideo]) {
    episodes.sort_by_key(EpisodeVideo::order);
}

/// The places of the episodes of each season.
pub fn seasons(episodes: &[EpisodeVideo]) -> Vec<Range<usize>> {
    let mut start = 0;
    episodes
        .chunk_by(|one, other| one.episode.season == other.episode.season)
        .map(|season| {
            let places = start..start + season.len();
            start = places.end;
            places
        })
        .collect()
}

impl EpisodeVideo {
    /// Whether both are the same episode of a series. A video that is much
    /// longer has the next episode too.
    pub fn is_same(&self, other: &Self) -> bool {
        let number = |it: &Self| it.episode.season.zip(it.episode.number);
        let is_as_long = |(one, other): (f64, f64)| one.min(other) >= one.max(other) * AS_LONG;
        self.video == other.video
            || number(self).is_some()
                && number(self) == number(other)
                && self.length.zip(other.length).is_none_or(is_as_long)
    }

    fn order(&self) -> (bool, Option<u32>, Option<u32>) {
        let Episode { season, number, .. } = self.episode;
        (self.episode.is_special(), season, number)
    }

    /// Goes on with it, as an episode of `series`.
    pub fn start(&self, series: &str) -> Started {
        Started {
            title: series.to_owned(),
            video: self.video.clone(),
            episode: Some(self.episode.clone()),
            position: self.position,
            length: self.length,
            date: None,
            on_drive: self.on_drive,
        }
    }
}

impl Episode {
    /// Whether it is outside of the seasons.
    pub fn is_special(&self) -> bool {
        self.season.is_none_or(|season| season == 0)
    }

    /// The season and the number, when both are known; a special has none.
    pub fn place(&self) -> Option<(u32, u32)> {
        self.season.filter(|_| !self.is_special()).zip(self.number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title(name: &str) -> Title {
        Title {
            id: name.to_owned(),
            kind: Kind::Film,
            name: name.to_owned(),
            year: None,
            synopsis: String::new(),
            genres: Vec::new(),
            length: None,
            added: None,
            watched: Watched::Never,
            pictures: Pictures::default(),
            original_language: None,
            is_listed: false,
            on_drive: false,
            is_downloaded: false,
        }
    }

    #[test]
    fn a_video_left_goes_on_from_there_and_one_watched_does_not() {
        let started = |video: &str, position| Started {
            title: video.to_owned(),
            video: video.to_owned(),
            episode: None,
            position,
            length: None,
            date: None,
            on_drive: false,
        };
        let mut library = Library {
            titles: vec![title("two")],
            started: vec![started("one", 10.0), started("two", 20.0)],
            ..Library::default()
        };
        library.leave(started("two", 20.0), Some(25.0));
        assert_eq!(
            library.started,
            [started("two", 25.0), started("one", 10.0)]
        );
        library.leave(started("two", 25.0), None);
        assert_eq!(library.started, [started("one", 10.0)]);
        assert_eq!(library.titles[0].watched, Watched::Whole(None));
        library.leave(started("never started", 0.0), Some(5.0));
        assert_eq!(
            library.next("never started"),
            Some(started("never started", 5.0))
        );
    }

    fn episode(season: u32, number: u32, watched: bool) -> EpisodeVideo {
        EpisodeVideo {
            video: format!("{season}-{number}"),
            episode: Episode {
                name: String::new(),
                season: Some(season),
                number: Some(number),
                still: None,
            },
            synopsis: String::new(),
            length: None,
            position: 0.0,
            watched,
            date: None,
            on_drive: false,
        }
    }

    #[test]
    fn a_special_follows_only_another() {
        let episodes = [(1, 1), (2, 1), (0, 1), (0, 2)].map(|(s, n)| episode(s, n, false));
        let after = |video| episode_after(&episodes, video).map(|next| &*next.video);
        assert_eq!(after("1-1"), Some("2-1"));
        assert_eq!(after("2-1"), None);
        assert_eq!(after("0-1"), Some("0-2"));
        assert_eq!(after("0-2"), None);
        assert_eq!(after("film"), None);
    }

    #[test]
    fn a_series_goes_on_from_the_last_episode_watched() {
        let seen = |season, number, watched, position, second| EpisodeVideo {
            position,
            date: Timestamp::from_second(second).ok(),
            ..episode(season, number, watched)
        };
        let ahead = episode(1, 2, false);
        for (last, next, date) in [
            (seen(1, 3, false, 60.0, 9), Some("1-3"), 9),
            // They had only a look.
            (seen(1, 3, false, 0.0, 9), Some("1-2"), 9),
            // An older place does not come back.
            (seen(1, 3, true, 0.0, 9), None, 9),
            (seen(0, 1, true, 0.0, 9), Some("1-2"), 9),
            (seen(1, 3, false, 60.0, 1), Some("1-2"), 5),
        ] {
            let episodes = [seen(1, 1, true, 0.0, 5), ahead.clone(), last.clone()];
            let (at, started) = go_on("series", &episodes).unzip();
            assert_eq!(at, Timestamp::from_second(date).ok(), "{last:?}");
            let started = started.flatten();
            assert_eq!(started.as_ref().map(|it| &*it.video), next, "{last:?}");
        }
        assert_eq!(go_on("series", &[seen(1, 1, false, 0.0, 5)]), None);
    }

    #[test]
    fn episodes_that_join_others_do_not_move_them() {
        let mut nameless = episode(1, 0, false);
        nameless.video = "nameless".to_owned();
        nameless.episode.number = None;
        let mut episodes = vec![episode(1, 1, false), episode(1, 4, false), nameless];
        episodes.push(episode(0, 1, false));
        let joined = [(1, 3), (2, 1), (1, 4)].map(|(s, n)| episode(s, n, true));
        join_episodes(&mut episodes, &joined);
        let videos: Vec<_> = episodes.iter().map(|it| &*it.video).collect();
        assert_eq!(videos, ["1-1", "1-3", "1-4", "nameless", "2-1", "0-1"]);
        assert!(episodes[2].watched);
    }

    #[test]
    fn a_video_of_two_episodes_is_not_a_copy_of_the_first() {
        let lasts = |minutes: f64, video: &str| EpisodeVideo {
            video: video.to_owned(),
            length: Some(minutes * 60.0),
            ..episode(1, 1, false)
        };
        let one = lasts(45.0, "one");
        assert!(one.is_same(&lasts(60.0, "longer")));
        assert!(!one.is_same(&lasts(90.0, "two")));
    }

    #[test]
    fn the_titles_of_a_drive_come_among_the_others_and_leave_alone() {
        let started = |name: &str, second| Started {
            title: name.to_owned(),
            video: name.to_owned(),
            episode: None,
            position: 60.0,
            length: None,
            date: Timestamp::from_second(second).ok(),
            on_drive: false,
        };
        let mut library = Library {
            titles: vec![title("The Birds"), title("Dune")],
            started: vec![started("Dune", 30), started("The Birds", 10)],
            ..Library::default()
        };
        let people = People::new([("Ann Lee", "Director")]);
        library.join(Library {
            titles: vec![title("Alien"), title("A Cure")],
            started: vec![started("Alien", 20)],
            people: BTreeMap::from([("Alien".to_owned(), people.clone())]),
            ..Library::default()
        });
        let names: Vec<_> = library.titles.iter().map(|title| &*title.name).collect();
        assert_eq!(names, ["Alien", "The Birds", "A Cure", "Dune"]);
        let videos: Vec<_> = library.started.iter().map(|it| &*it.video).collect();
        assert_eq!(videos, ["Dune", "Alien", "The Birds"]);
        assert_eq!(library.people["Alien"], people);
    }

    #[test]
    fn what_comes_on_its_own_stays_until_it_is_read_again() -> serde_json::Result<()> {
        let read = r#"{"titles":[],"started":[],"channels":null}"#;
        let mut library: Library = serde_json::from_str(read)?;
        let known = Library {
            episodes: [("gone".to_owned(), vec![episode(1, 1, false)])].into(),
            channels: Some(Vec::new()),
            ..Library::default()
        };
        library.fill_from(known);
        assert_eq!(library.channels, Some(Vec::new()));
        assert!(library.episodes.is_empty());
        Ok(())
    }

    #[test]
    fn a_library_kept_before_the_episodes_were_is_still_read() -> serde_json::Result<()> {
        let library: Library = serde_json::from_str(r#"{"titles":[],"started":[]}"#)?;
        assert_eq!(library, Library::default());
        Ok(())
    }

    #[test]
    fn an_episode_chosen_takes_the_place_of_the_one_under_way() {
        let [first, other] = [episode(1, 1, false), episode(1, 3, false)];
        let mut library = Library {
            started: vec![first.start("series")],
            ..Library::default()
        };
        library.leave(other.start("series"), Some(60.0));
        let expected = Started {
            position: 60.0,
            ..other.start("series")
        };
        assert_eq!(library.started, [expected]);
    }

    #[test]
    fn an_episode_watched_to_its_end_leaves_its_place_to_the_next() {
        let mut library = Library::default();
        let episodes = vec![episode(1, 1, false), episode(1, 2, false)];
        library.episodes.insert("series".to_owned(), episodes);
        for expected in [Some("1-2"), None] {
            let next = library.started.first().cloned();
            let played = next.unwrap_or_else(|| library.episodes("series")[0].start("series"));
            let played = Started {
                date: Some(Timestamp::UNIX_EPOCH),
                ..played
            };
            library.leave(played, None);
            let started = library.started.first().map(|it| it.video.as_str());
            assert_eq!(started, expected);
        }
    }

    #[test]
    fn what_is_said_to_be_watched_leaves_its_place_to_what_follows() {
        let film = |id: &str| Object::Title(id.to_owned());
        let mut library = Library {
            titles: vec![
                title("film"),
                Title {
                    kind: Kind::Series,
                    ..title("series")
                },
            ],
            ..Library::default()
        };
        let episodes = [(1, 1), (1, 2), (2, 1)].map(|(s, n)| episode(s, n, false));
        library
            .episodes
            .insert("series".to_owned(), episodes.into());
        library.leave(
            Started {
                title: "film".to_owned(),
                video: "other version".to_owned(),
                episode: None,
                position: 60.0,
                length: None,
                date: None,
                on_drive: false,
            },
            Some(60.0),
        );
        assert_eq!(library.videos_of(&film("film")), ["film", "other version"]);
        assert_eq!(library.can_mark(&film("film")), (true, true));
        library.mark(&film("film"), true, Timestamp::UNIX_EPOCH);
        assert_eq!(library.started, []);
        assert_eq!(library.can_mark(&film("film")), (false, true));
        library.mark(&film("film"), false, Timestamp::UNIX_EPOCH);
        assert_eq!(library.can_mark(&film("film")), (true, false));

        let first = Object::Episode {
            title: "series".to_owned(),
            video: "1-1".to_owned(),
        };
        let next = |library: &Library| library.started.first().map(|it| it.video.clone());
        library.mark(&first, true, Timestamp::UNIX_EPOCH);
        assert_eq!(next(&library).as_deref(), Some("1-2"));
        assert_eq!(library.titles[1].watched, Watched::Partly);

        let second_season = Object::Season {
            title: "series".to_owned(),
            season: Some(2),
        };
        let later = Timestamp::from_second(1).unwrap_or_default();
        library.mark(&second_season, true, later);
        // Nothing follows what they said last.
        assert_eq!(next(&library), None);
        let last = Timestamp::from_second(2).unwrap_or_default();
        library.mark(&first, false, last);
        library.mark(&first, true, last);
        assert_eq!(next(&library).as_deref(), Some("1-2"));
        let second = Object::Episode {
            title: "series".to_owned(),
            video: "1-2".to_owned(),
        };
        library.leave(library.episodes("series")[1].start("series"), Some(60.0));
        library.mark(&second, false, last);
        assert_eq!(next(&library).as_deref(), Some("1-2"));

        library.mark(&film("series"), true, Timestamp::UNIX_EPOCH);
        assert_eq!(library.started, []);
        assert_eq!(library.can_mark(&film("series")), (false, true));
        assert_eq!(library.can_mark(&second_season), (false, true));
        library.mark(&second_season, false, Timestamp::UNIX_EPOCH);
        assert_eq!(library.titles[1].watched, Watched::Partly);
        library.mark(&film("series"), false, Timestamp::UNIX_EPOCH);
        assert_eq!(library.titles[1].watched, Watched::Never);
        assert_eq!(library.can_mark(&first), (true, false));
    }

    #[test]
    fn a_series_starts_with_the_first_episode_not_watched() {
        let mut library = Library {
            titles: vec![Title {
                id: "series".to_owned(),
                kind: Kind::Series,
                name: String::new(),
                year: None,
                synopsis: String::new(),
                genres: Vec::new(),
                length: None,
                added: None,
                watched: Watched::Never,
                pictures: Pictures::default(),
                original_language: None,
                is_listed: false,
                on_drive: false,
                is_downloaded: false,
            }],
            ..Library::default()
        };
        assert_eq!(library.next("series"), None, "its episodes are not known");
        let episodes = vec![
            episode(1, 1, true),
            episode(1, 2, false),
            episode(2, 1, false),
            episode(0, 1, false),
        ];
        assert_eq!(seasons(&episodes), [0..2, 2..3, 3..4]);
        library.episodes.insert("series".to_owned(), episodes);
        let next = |library: &Library| library.next("series").map(|next| next.video);
        for expected in ["1-2", "2-1", "0-1", "1-1"] {
            assert_eq!(next(&library).as_deref(), Some(expected));
            if let Some(played) = library.next("series") {
                library.leave(played, None);
            }
        }
    }
}
