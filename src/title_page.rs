//! Where the viewer is on the page of a film or of a series: what can be done
//! with it from top to bottom, the titles like it below, and for a series its
//! seasons, with their episodes on the right.

use std::collections::HashSet;
use std::ops::Range;

use hearth_controller::buttons::Button;

use crate::home::{MOST_ALIKE, alike};
use crate::library::{EpisodeVideo, Kind, Library, Object, Started, Title, seasons};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// From where the viewer is.
    Play,
    Restart,
    ListEpisodes,
    /// Copies the film to the console, or removes the copy.
    Download,
    /// Puts the title in the list of the viewer, or takes it off.
    List,
    /// Says that the title was watched, or not.
    Watched,
    /// Takes the title off what is under way.
    SetAside,
    /// Opens the menu of the rarer ones.
    More,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Actions,
    Alike,
    Seasons,
    Episodes,
}

/// What has the focus among the episodes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Aim {
    #[default]
    Episode,
    /// Its download.
    Download,
    /// The download of the whole season, above them.
    Season,
}

/// What the confirm button does.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Play(Started),
    /// From this place, whatever the others are.
    PlayFrom(Started),
    /// The page of this title.
    Open(String),
    /// Put this title in the list, or take it off.
    List {
        title: String,
        is_listed: bool,
    },
    /// Do not remind the viewer to go on with this title.
    SetAside(String),
    /// Say that this was watched, or not.
    Mark {
        object: Object,
        is_watched: bool,
    },
    /// Copy these videos to the console, or remove the copies.
    Download(Vec<Started>),
}

/// What can be touched on the page. The episodes are by their place in their
/// season.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Action(usize),
    /// In the menu of the others: 0 closes it.
    Further(usize),
    Alike(usize),
    Season(usize),
    Episode {
        season: usize,
        place: usize,
        aim: Aim,
    },
}

#[derive(Debug)]
pub struct TitlePage {
    title: String,
    part: Part,
    action: Action,
    /// By [`crate::library::Title::id`].
    alike: Vec<String>,
    column: usize,
    /// The video that has the focus among the episodes, or gets it back.
    episode: String,
    aim: Aim,
    /// The episodes were read, or cannot be.
    settled: bool,
    /// The menu of the other actions, while it is open.
    further: Option<Further>,
    /// The main action is over the others, and the seasons over the episodes.
    upright: bool,
}

/// Whether it is in the menu of the rarer ones.
fn is_further(action: Action) -> bool {
    matches!(action, Action::Restart | Action::SetAside)
}

/// A menu of actions, as it was opened.
#[derive(Debug)]
struct Further {
    actions: Vec<Action>,
    /// 0 closes it.
    place: usize,
}

impl TitlePage {
    pub fn new(library: &Library, title: String) -> Self {
        let mut alike: Vec<_> = alike(library, &title)
            .into_iter()
            .map(|index| library.titles[index].id.clone())
            .collect();
        alike.truncate(MOST_ALIKE);
        Self {
            title,
            part: Part::Actions,
            action: Action::Play,
            alike,
            column: 0,
            episode: String::new(),
            aim: Aim::default(),
            settled: false,
            further: None,
            upright: false,
        }
    }

    pub fn turn(&mut self, upright: bool) {
        self.upright = upright;
    }

    /// The library was read again, and was this `before`: false when the title
    /// is gone. The focus stays where it is, or near it.
    pub fn renew(&mut self, before: &Library, library: &Library) -> bool {
        self.follow_episodes(before.episodes(&self.title), library);
        for title in &mut self.alike {
            *title = library.twin_of(title).to_owned();
        }
        let focused = self.alike.get(self.column).cloned();
        let mut kept = HashSet::new();
        self.alike
            .retain(|id| library.title(id).is_some() && kept.insert(id.clone()));
        self.column = self
            .alike
            .iter()
            .position(|id| Some(id) == focused.as_ref())
            .unwrap_or(self.column.min(self.alike.len().saturating_sub(1)));
        if self.alike.is_empty() && self.part == Part::Alike {
            self.part = Part::Actions;
        }
        self.keep_action(library);
        library.title(&self.title).is_some()
    }

    /// What the title offers does not wait for its episodes any more.
    pub fn settle(&mut self, library: &Library) {
        self.settled = true;
        self.leave_episodes(library);
        self.keep_action(library);
    }

    /// The episodes were these before. The focus stays near the one it was on.
    fn follow_episodes(&mut self, before: &[EpisodeVideo], library: &Library) {
        let twin = library.twin_of(&self.title);
        // Those of its twin may be yet to be read.
        let are_known = twin == self.title || library.episodes.contains_key(twin);
        self.title = twin.to_owned();
        if are_known {
            self.leave_episodes(library);
        }
        let episodes = library.episodes(&self.title);
        let place = place_of(before, &self.episode);
        self.episode = library.twin_of(&self.episode).to_owned();
        let mut nearest: Vec<_> = before[place..]
            .iter()
            .chain(before[..place].iter().rev())
            .filter(|old| {
                let twin = library.twin_of(&old.video);
                episodes.iter().any(|new| new.video == twin)
            })
            .collect();
        if let Some(focused) = before.get(place) {
            nearest.sort_by_key(|old| old.episode.season != focused.episode.season);
        }
        if let Some(nearest) = nearest.first() {
            self.episode = library.twin_of(&nearest.video).to_owned();
        }
    }

    /// Goes back to the actions when there is no episode.
    fn leave_episodes(&mut self, library: &Library) {
        let is_inside = self.is_listing();
        if is_inside && library.episodes(&self.title).is_empty() {
            self.part = Part::Actions;
        }
    }

    /// An action that is offered no more does not get the focus back later.
    fn keep_action(&mut self, library: &Library) {
        let actions = self.actions(library);
        if !actions.contains(&self.action) {
            let near = match self.action {
                Action::More => actions.last(),
                _ => actions.first(),
            };
            self.action = near.copied().unwrap_or(Action::Play);
        }
        // Its entries would not be those that the viewer sees.
        let offered = self.offered_further(library);
        self.further.take_if(|menu| menu.actions != offered);
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn part(&self) -> Part {
        self.part
    }

    /// Whether the seasons and the episodes cover the page.
    pub fn is_listing(&self) -> bool {
        matches!(self.part, Part::Seasons | Part::Episodes)
    }

    pub fn aim(&self, library: &Library) -> Aim {
        let episodes = library.episodes(&self.title);
        if has(episodes, self.episode(library), self.aim) {
            self.aim
        } else {
            Aim::Episode
        }
    }

    pub fn alike(&self) -> &[String] {
        &self.alike
    }

    /// The title like this one that has the focus, or gets it back.
    pub fn column(&self) -> usize {
        self.column
    }

    /// What has the focus in the menu of the other actions, while it is open.
    pub fn further(&self) -> Option<usize> {
        self.further.as_ref().map(|menu| menu.place)
    }

    /// What the page shows. A series has none until its episodes are known.
    pub fn actions(&self, library: &Library) -> Vec<Action> {
        let mut actions = self.offered(library);
        let count = actions.len();
        actions.retain(|action| !is_further(*action));
        if actions.len() < count {
            actions.push(Action::More);
        }
        actions
    }

    /// What the menu of the others holds, while it is open.
    pub fn further_actions(&self) -> &[Action] {
        self.further.as_ref().map_or(&[], |menu| &menu.actions)
    }

    fn offered_further(&self, library: &Library) -> Vec<Action> {
        let mut actions = self.offered(library);
        actions.retain(|action| is_further(*action));
        actions
    }

    fn offered(&self, library: &Library) -> Vec<Action> {
        let next = library.next(&self.title);
        let can_download = |title: &Title| title.kind == Kind::Film && !title.on_drive;
        [
            (Action::Play, next.is_some()),
            (
                Action::Restart,
                next.as_ref().is_some_and(|next| next.position > 0.0),
            ),
            (
                Action::ListEpisodes,
                !library.episodes(&self.title).is_empty(),
            ),
            (
                Action::Download,
                library.title(&self.title).is_some_and(can_download),
            ),
            // Not before the others, or it would take a press meant for them.
            (Action::List, next.is_some() || self.settled),
            (Action::Watched, next.is_some() || self.settled),
            (Action::SetAside, library.reminds_of(&self.title)),
        ]
        .into_iter()
        .filter_map(|(action, offered)| offered.then_some(action))
        .collect()
    }

    /// The place of the action that has the focus, or gets it back.
    pub fn action(&self, library: &Library) -> usize {
        let actions = self.actions(library);
        let place = actions.iter().position(|action| *action == self.action);
        place.unwrap_or_default()
    }

    /// The place, among all the episodes, of the one that has the focus.
    pub fn episode(&self, library: &Library) -> usize {
        let episodes = library.episodes(&self.title);
        place_of(episodes, &self.episode)
    }

    pub fn confirm(&mut self, library: &Library) -> Option<Outcome> {
        if let Some(menu) = self.further.take() {
            let action = *menu.actions.get(menu.place.checked_sub(1)?)?;
            return self.act(action, library);
        }
        match self.part {
            Part::Actions => {
                let action = *self.actions(library).get(self.action(library))?;
                self.act(action, library)
            }
            Part::Alike => self.alike.get(self.column).cloned().map(Outcome::Open),
            Part::Seasons => {
                self.part = Part::Episodes;
                self.aim = Aim::Episode;
                None
            }
            Part::Episodes => {
                let (episodes, place) = (library.episodes(&self.title), self.episode(library));
                let episode = episodes.get(place)?.start(&self.title);
                Some(match self.aim(library) {
                    Aim::Episode => Outcome::Play(episode),
                    Aim::Download => Outcome::Download(vec![episode]),
                    Aim::Season => {
                        let seasons = seasons(episodes);
                        let season = seasons.into_iter().find(|it| it.contains(&place))?;
                        let season = episodes[season].iter().filter(|it| !it.on_drive);
                        Outcome::Download(season.map(|it| it.start(&self.title)).collect())
                    }
                })
            }
        }
    }

    fn act(&mut self, action: Action, library: &Library) -> Option<Outcome> {
        match action {
            Action::Play => library.next(&self.title).map(Outcome::Play),
            Action::Restart => {
                // Once the video is left, the viewer goes on from there.
                self.action = Action::Play;
                library.next(&self.title).map(|next| {
                    Outcome::PlayFrom(Started {
                        position: 0.0,
                        ..next
                    })
                })
            }
            Action::ListEpisodes => {
                self.episode = library.next(&self.title)?.video;
                self.part = Part::Episodes;
                self.aim = Aim::Episode;
                None
            }
            Action::Download => {
                let film = library.next(&self.title)?;
                Some(Outcome::Download(vec![film]))
            }
            Action::List => Some(Outcome::List {
                title: self.title.clone(),
                is_listed: !library.title(&self.title)?.is_listed,
            }),
            Action::More => {
                self.open_further(library);
                None
            }
            Action::Watched => {
                let object = Object::Title(self.title.clone());
                let (is_watched, _) = library.can_mark(&object);
                Some(Outcome::Mark { object, is_watched })
            }
            Action::SetAside => Some(Outcome::SetAside(self.title.clone())),
        }
    }

    /// Opens the menu of the other actions, when there is one.
    pub fn open_further(&mut self, library: &Library) {
        let actions = self.offered_further(library);
        if !actions.is_empty() {
            self.further = Some(Further { actions, place: 0 });
        }
    }

    pub fn close_further(&mut self) -> bool {
        self.further.take().is_some()
    }

    /// What has the focus of which the options can be opened, below the
    /// actions.
    pub fn focused(&self, library: &Library) -> Option<Object> {
        let title = self.title.clone();
        let episodes = library.episodes(&title);
        let episode = episodes.get(self.episode(library));
        match self.part {
            Part::Actions => None,
            Part::Alike => self.alike.get(self.column).cloned().map(Object::Title),
            Part::Seasons => {
                let season = episode?.episode.season;
                Some(Object::Season { title, season })
            }
            Part::Episodes => {
                let video = episode?.video.clone();
                Some(Object::Episode { title, video })
            }
        }
    }

    /// False when it leaves the page.
    pub fn back(&mut self) -> bool {
        if self.close_further() {
            return true;
        }
        let is_inside = self.is_listing();
        if is_inside {
            self.part = Part::Actions;
        }
        is_inside
    }

    /// Gives the focus to this, if it is there.
    pub fn point(&mut self, target: Target, library: &Library) -> bool {
        let episodes = library.episodes(&self.title);
        let seasons = seasons(episodes);
        if let Some(menu) = &mut self.further {
            return match target {
                Target::Further(place) if place <= menu.actions.len() => {
                    menu.place = place;
                    true
                }
                _ => false,
            };
        }
        match target {
            Target::Further(_) => return false,
            Target::Action(place) => {
                let Some(action) = self.actions(library).get(place).copied() else {
                    return false;
                };
                self.action = action;
                self.part = Part::Actions;
            }
            Target::Alike(column) => {
                if column >= self.alike.len() {
                    return false;
                }
                self.column = column;
                self.part = Part::Alike;
            }
            Target::Season(season) => {
                let Some(season) = seasons.get(season) else {
                    return false;
                };
                let first = self.first_of(season, library);
                self.episode.clone_from(&episodes[first].video);
                self.part = Part::Seasons;
            }
            Target::Episode { season, place, aim } => {
                let Some(place) = seasons.get(season).and_then(|it| it.clone().nth(place)) else {
                    return false;
                };
                if !has(episodes, place, aim) {
                    return false;
                }
                self.episode.clone_from(&episodes[place].video);
                self.part = Part::Episodes;
                self.aim = aim;
            }
        }
        true
    }

    /// `held` when the direction repeats: it stays in the same part.
    pub fn move_focus(&mut self, button: Button, held: bool, library: &Library) {
        if let Some(menu) = &mut self.further {
            match button {
                Button::Up => menu.place = menu.place.saturating_sub(1),
                Button::Down => menu.place = (menu.place + 1).min(menu.actions.len()),
                _ => {}
            }
            return;
        }
        match self.part {
            Part::Actions => self.move_in_actions(button, held, library),
            Part::Alike => match button {
                Button::Up if !held => self.part = Part::Actions,
                Button::Left => self.column = self.column.saturating_sub(1),
                Button::Right if self.column + 1 < self.alike.len() => self.column += 1,
                _ => {}
            },
            Part::Seasons | Part::Episodes => self.move_in_episodes(button, held, library),
        }
    }

    fn move_in_actions(&mut self, button: Button, held: bool, library: &Library) {
        let actions = self.actions(library);
        let place = self.action(library);
        // The first of those that are on one line: the main one is over them in an
        // upright window.
        let beside = usize::from(self.upright);
        let moved = match button {
            Button::Up if place > 0 && self.upright => 0,
            Button::Down if place < beside => beside,
            Button::Down => actions.len(),
            Button::Left if place > beside => place - 1,
            Button::Right if place >= beside && place + 1 < actions.len() => place + 1,
            _ => return,
        };
        if let Some(action) = actions.get(moved) {
            self.action = *action;
        } else if !held && !self.alike.is_empty() {
            self.part = Part::Alike;
        }
    }

    fn move_in_episodes(&mut self, button: Button, held: bool, library: &Library) {
        let episodes = library.episodes(&self.title);
        let seasons = seasons(episodes);
        let place = self.episode(library);
        let Some(season) = seasons.iter().position(|season| season.contains(&place)) else {
            return;
        };
        let aim = self.aim(library);
        let button = if self.upright {
            let is_first = place == seasons[season].start
                && (aim == Aim::Season || !any_on_server(&episodes[seasons[season].clone()]));
            match (self.part, button) {
                (Part::Seasons, Button::Left) => Button::Up,
                (Part::Seasons, Button::Right) => Button::Down,
                (Part::Seasons, Button::Down) => Button::Right,
                (Part::Seasons, _) => return,
                (_, Button::Up) if is_first => Button::Left,
                (_, Button::Left) if aim != Aim::Download => return,
                _ => button,
            }
        } else {
            button
        };
        let moved = match (self.part, button) {
            (Part::Episodes, Button::Left) if !held && aim == Aim::Download => {
                self.aim = Aim::Episode;
                return;
            }
            (Part::Episodes, Button::Left) if !held && seasons.len() > 1 => {
                self.part = Part::Seasons;
                return;
            }
            (Part::Seasons, Button::Right) if !held => {
                self.part = Part::Episodes;
                self.aim = Aim::Episode;
                return;
            }
            (Part::Episodes, Button::Down) if aim == Aim::Season => {
                self.aim = Aim::Episode;
                return;
            }
            (Part::Episodes, Button::Right)
                if !held && !episodes[place].on_drive && aim == Aim::Episode =>
            {
                self.aim = Aim::Download;
                return;
            }
            (Part::Episodes, Button::Up)
                if !held
                    && place == seasons[season].start
                    && any_on_server(&episodes[seasons[season].clone()]) =>
            {
                self.aim = Aim::Season;
                return;
            }
            (Part::Episodes, Button::Up) if place > seasons[season].start => place - 1,
            (Part::Episodes, Button::Down) if place + 1 < seasons[season].end => place + 1,
            (Part::Seasons, Button::Up) if season > 0 => {
                self.first_of(&seasons[season - 1], library)
            }
            (Part::Seasons, Button::Down) if season + 1 < seasons.len() => {
                self.first_of(&seasons[season + 1], library)
            }
            _ => return,
        };
        self.episode.clone_from(&episodes[moved].video);
    }

    /// Where a season opens: on the episode to watch next, if it has it.
    fn first_of(&self, season: &Range<usize>, library: &Library) -> usize {
        library
            .next(&self.title)
            .map(|next| place_of(library.episodes(&self.title), &next.video))
            .filter(|next| season.contains(next))
            .unwrap_or(season.start)
    }

    /// Whether it is about a series, whose episodes are to be read.
    pub fn is_series(&self, library: &Library) -> bool {
        library
            .title(&self.title)
            .is_some_and(|title| title.kind == Kind::Series)
    }
}

/// Whether the server has some of these episodes.
pub fn any_on_server(episodes: &[EpisodeVideo]) -> bool {
    episodes.iter().any(|episode| !episode.on_drive)
}

fn place_of(episodes: &[EpisodeVideo], video: &str) -> usize {
    let place = episodes.iter().position(|episode| episode.video == video);
    place.unwrap_or_default()
}

/// Whether the episode at this place has this to choose: those of a drive are
/// not downloaded.
fn has(episodes: &[EpisodeVideo], place: usize, aim: Aim) -> bool {
    match aim {
        Aim::Episode => true,
        Aim::Download => episodes.get(place).is_some_and(|it| !it.on_drive),
        Aim::Season => {
            let mut seasons = seasons(episodes).into_iter();
            seasons
                .find(|it| it.contains(&place))
                .is_some_and(|it| any_on_server(&episodes[it]))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::library::{Episode, Title};

    /// A series of two seasons and a special, which the viewer has followed up
    /// to the first episode of the second, and a film like it.
    fn library() -> serde_json::Result<Library> {
        let title = |id, kind| {
            serde_json::json!({
                "id": id, "kind": kind, "name": id, "synopsis": "", "genres": ["Drama", "Comedy"],
                "watched": "Never", "pictures": {},
            })
        };
        let mut library: Library = serde_json::from_value(serde_json::json!({
            "titles": [title("series", "Series"), title("film", "Film")],
            "started": [],
            "episodes": {},
        }))?;
        let episodes = [(1, 1), (1, 2), (2, 1), (2, 2), (2, 3), (0, 1)]
            .into_iter()
            .map(|(season, number)| EpisodeVideo {
                video: format!("{season}-{number}"),
                episode: Episode {
                    name: String::new(),
                    season: Some(season),
                    number: Some(number),
                    still: None,
                },
                synopsis: String::new(),
                length: Some(1200.0),
                position: 0.0,
                watched: season == 1,
                date: None,
                on_drive: false,
            })
            .collect();
        library.episodes.insert("series".to_owned(), episodes);
        Ok(library)
    }

    /// Presses the directions, and tells the episode that has the focus.
    fn episode_after<'a>(
        page: &mut TitlePage,
        library: &'a Library,
        directions: &[Button],
    ) -> &'a str {
        for &direction in directions {
            page.move_focus(direction, false, library);
        }
        &library.episodes("series")[page.episode(library)].video
    }

    /// Watches what comes next up to there, or to its end.
    fn leave(library: &mut Library, position: Option<f64>) {
        if let Some(next) = library.next("series") {
            library.leave(next, position);
        }
    }

    fn played(outcome: Option<Outcome>) -> Option<(String, f64)> {
        match outcome? {
            Outcome::Play(started) | Outcome::PlayFrom(started) => {
                Some((started.video, started.position))
            }
            _ => None,
        }
    }

    fn downloaded(outcome: Option<Outcome>) -> Vec<String> {
        match outcome {
            Some(Outcome::Download(videos)) => videos.into_iter().map(|it| it.video).collect(),
            _ => Vec::new(),
        }
    }

    #[test]
    fn a_film_an_episode_or_a_season_is_downloaded() -> serde_json::Result<()> {
        let mut library = library()?;
        let mut film = TitlePage::new(&library, "film".to_owned());
        assert_eq!(
            film.actions(&library)[..2],
            [Action::Play, Action::Download]
        );
        film.move_focus(Button::Right, false, &library);
        assert_eq!(downloaded(film.confirm(&library)), ["film"]);

        let mut page = TitlePage::new(&library, "series".to_owned());
        page.follow_episodes(&[], &library);
        page.move_focus(Button::Right, false, &library);
        page.confirm(&library);
        page.move_focus(Button::Right, false, &library);
        page.move_focus(Button::Down, false, &library);
        assert_eq!(downloaded(page.confirm(&library)), ["2-2"]);
        // Only the episode gives way to the seasons.
        page.move_focus(Button::Left, false, &library);
        assert_eq!(
            (page.part(), page.aim(&library)),
            (Part::Episodes, Aim::Episode)
        );
        page.move_focus(Button::Up, false, &library);
        page.move_focus(Button::Up, true, &library);
        assert_eq!(page.aim(&library), Aim::Episode);
        page.move_focus(Button::Up, false, &library);
        assert_eq!(downloaded(page.confirm(&library)), ["2-1", "2-2", "2-3"]);
        page.move_focus(Button::Down, false, &library);
        assert_eq!(
            played(page.confirm(&library)),
            Some(("2-1".to_owned(), 0.0))
        );

        // The server has one of the episodes only.
        page.move_focus(Button::Up, false, &library);
        for episode in library.episodes.values_mut().flatten() {
            episode.on_drive = episode.video != "2-2";
        }
        assert_eq!(page.aim(&library), Aim::Season);
        assert_eq!(downloaded(page.confirm(&library)), ["2-2"]);
        page.move_focus(Button::Down, false, &library);
        for (button, aim) in [
            (Button::Right, Aim::Episode),
            (Button::Down, Aim::Episode),
            (Button::Right, Aim::Download),
            (Button::Down, Aim::Episode),
        ] {
            page.move_focus(button, false, &library);
            assert_eq!(page.aim(&library), aim, "{button:?}");
        }

        // What is on a drive is here already.
        for title in &mut library.titles {
            title.on_drive = true;
        }
        for episode in library.episodes.values_mut().flatten() {
            episode.on_drive = true;
        }
        page.move_focus(Button::Right, false, &library);
        assert_eq!(page.aim(&library), Aim::Episode);
        assert!(!film.actions(&library).contains(&Action::Download));
        Ok(())
    }

    #[test]
    fn a_series_goes_on_or_starts_its_episode_again() -> serde_json::Result<()> {
        let mut library = library()?;
        let mut page = TitlePage::new(&library, "series".to_owned());
        assert_eq!(
            page.actions(&library),
            [
                Action::Play,
                Action::ListEpisodes,
                Action::List,
                Action::Watched
            ]
        );
        assert_eq!(
            played(page.confirm(&library)),
            Some(("2-1".to_owned(), 0.0))
        );

        leave(&mut library, Some(300.0));
        assert_eq!(
            played(page.confirm(&library)),
            Some(("2-1".to_owned(), 300.0))
        );
        for _ in 0..4 {
            page.move_focus(Button::Right, false, &library);
        }
        assert_eq!(page.confirm(&library), None);
        assert_eq!(page.further_actions(), [Action::Restart, Action::SetAside]);
        page.move_focus(Button::Down, false, &library);
        assert_eq!(
            played(page.confirm(&library)),
            Some(("2-1".to_owned(), 0.0))
        );
        // Starting it again is not what the viewer wants the next time.
        assert_eq!(page.actions(&library)[page.action(&library)], Action::Play);
        assert_eq!(page.actions(&library).last(), Some(&Action::More));
        library.set_aside.insert("series".to_owned());
        assert_eq!(page.offered_further(&library), [Action::Restart]);
        leave(&mut library, None);
        assert_eq!(page.action(&library), 0);
        assert_eq!(
            played(page.confirm(&library)),
            Some(("2-2".to_owned(), 0.0))
        );
        Ok(())
    }

    #[test]
    fn the_rarer_actions_are_in_a_menu() -> serde_json::Result<()> {
        let mut library = library()?;
        leave(&mut library, Some(300.0));
        let mut page = TitlePage::new(&library, "series".to_owned());
        assert_eq!(page.actions(&library).last(), Some(&Action::More));
        let open = |page: &mut TitlePage| {
            let place = page.actions(&library).len() - 1;
            assert!(page.point(Target::Action(place), &library));
            assert_eq!(page.confirm(&library), None);
            assert_eq!(page.further(), Some(0));
        };

        open(&mut page);
        assert!(!page.point(Target::Action(0), &library));
        assert!(page.back());
        assert_eq!(page.further(), None);
        open(&mut page);
        assert_eq!(page.confirm(&library), None);
        assert_eq!(page.further(), None);

        open(&mut page);
        for _ in 0..5 {
            page.move_focus(Button::Down, false, &library);
        }
        let aside = Outcome::SetAside("series".to_owned());
        assert_eq!(page.confirm(&library), Some(aside));
        page.settle(&library);
        assert_eq!(page.actions(&library)[page.action(&library)], Action::More);
        open(&mut page);
        assert!(page.point(Target::Further(1), &library));
        let again = page.confirm(&library);
        assert_eq!(played(again), Some(("2-1".to_owned(), 0.0)));

        // The menu would not hold what the viewer sees.
        open(&mut page);
        page.settle(&library);
        assert_eq!(page.further(), Some(0));
        library.set_aside.insert("series".to_owned());
        page.settle(&library);
        assert_eq!(page.further(), None);

        leave(&mut library, None);
        page.settle(&library);
        assert_eq!(
            page.actions(&library)[page.action(&library)],
            Action::Watched
        );
        Ok(())
    }

    #[test]
    fn a_series_without_episodes_goes_in_the_list() -> serde_json::Result<()> {
        let mut library = library()?;
        let episodes = library.episodes("series").to_vec();
        library.episodes.clear();
        let mut page = TitlePage::new(&library, "series".to_owned());
        assert!(page.actions(&library).is_empty());
        page.settle(&library);
        assert_eq!(page.actions(&library), [Action::List, Action::Watched]);
        for is_listed in [true, false] {
            let title = "series".to_owned();
            let expected = Outcome::List { title, is_listed };
            assert_eq!(page.confirm(&library), Some(expected));
            library.list("series", is_listed);
        }

        // It keeps the focus when the episodes come after all.
        library.episodes.insert("series".to_owned(), episodes);
        page.follow_episodes(&[], &library);
        assert_eq!(page.actions(&library)[page.action(&library)], Action::List);
        Ok(())
    }

    #[test]
    fn the_episodes_open_on_the_next_one_in_its_season() -> serde_json::Result<()> {
        use Button::{Down, Left, Right, Up};
        let library = library()?;
        let mut page = TitlePage::new(&library, "series".to_owned());
        page.move_focus(Right, false, &library);
        assert_eq!(page.confirm(&library), None);
        assert_eq!(page.part(), Part::Episodes);
        assert_eq!(episode_after(&mut page, &library, &[]), "2-1");
        assert_eq!(episode_after(&mut page, &library, &[Up]), "2-1");
        assert_eq!(
            episode_after(&mut page, &library, &[Down, Down, Down]),
            "2-3"
        );

        assert_eq!(episode_after(&mut page, &library, &[Left, Down]), "0-1");
        assert_eq!(page.part(), Part::Seasons);
        assert_eq!(episode_after(&mut page, &library, &[Up]), "2-1");
        assert_eq!(episode_after(&mut page, &library, &[Up, Up]), "1-1");
        assert_eq!(page.confirm(&library), None);
        assert_eq!(page.part(), Part::Episodes);
        assert_eq!(episode_after(&mut page, &library, &[Down]), "1-2");
        assert_eq!(
            played(page.confirm(&library)),
            Some(("1-2".to_owned(), 0.0))
        );
        assert_eq!(episode_after(&mut page, &library, &[Left, Right]), "1-2");

        assert!(page.back());
        assert_eq!(
            page.actions(&library)[page.action(&library)],
            Action::ListEpisodes
        );
        assert!(!page.back());
        Ok(())
    }

    #[test]
    fn the_focus_stays_near_an_episode_that_is_gone() -> serde_json::Result<()> {
        let mut library = library()?;
        let mut page = TitlePage::new(&library, "series".to_owned());
        page.move_focus(Button::Right, false, &library);
        page.confirm(&library);
        page.move_focus(Button::Down, false, &library);
        for (gone, focused) in [("2-2", "2-3"), ("2-3", "2-1"), ("2-1", "0-1")] {
            let before = library.episodes("series").to_vec();
            if let Some(episodes) = library.episodes.get_mut("series") {
                episodes.retain(|episode| episode.video != gone);
            }
            page.follow_episodes(&before, &library);
            assert_eq!(episode_after(&mut page, &library, &[]), focused);
        }
        let before = library.episodes("series").to_vec();
        library.episodes.clear();
        page.follow_episodes(&before, &library);
        assert_eq!(page.part(), Part::Actions);
        Ok(())
    }

    #[test]
    fn the_focus_stays_near_what_the_library_has_no_more() -> serde_json::Result<()> {
        let mut library = library()?;
        for id in ["other", "last"] {
            let film = Title {
                id: id.to_owned(),
                ..library.titles[1].clone()
            };
            library.titles.push(film);
        }
        let mut page = TitlePage::new(&library, "series".to_owned());
        assert_eq!(page.alike(), ["film", "other", "last"]);
        page.column = 2;
        library.titles.retain(|title| title.id != "film");
        assert!(page.renew(&library, &library));
        assert_eq!(page.alike()[page.column()], "last");
        library.titles.retain(|title| title.id != "last");
        page.renew(&library, &library);
        assert_eq!(page.alike()[page.column()], "other");

        leave(&mut library, Some(300.0));
        page.action = Action::More;
        leave(&mut library, None);
        page.renew(&library, &library);
        leave(&mut library, Some(300.0));
        page.renew(&library, &library);
        let focused = page.actions(&library)[page.action(&library)];
        assert_eq!(focused, Action::Watched, "More had the focus before");
        assert!(!page.renew(&library, &Library::default()));
        let title = page.title().to_owned();
        let twin = Title {
            id: "twin".to_owned(),
            ..library.titles[0].clone()
        };
        assert!(page.renew(
            &library,
            &Library {
                titles: vec![twin],
                twins: BTreeMap::from([(title, "twin".to_owned())]),
                ..Library::default()
            }
        ));
        assert_eq!(page.title(), "twin");
        Ok(())
    }

    #[test]
    fn the_seasons_are_over_the_episodes_of_an_upright_window() -> serde_json::Result<()> {
        let library = library()?;
        let mut page = TitlePage::new(&library, "series".to_owned());
        page.turn(true);
        page.move_focus(Button::Down, false, &library);
        page.confirm(&library);
        assert_eq!(page.part(), Part::Episodes);
        page.move_focus(Button::Left, false, &library);
        assert_eq!(page.part(), Part::Episodes);
        for _ in 0..4 {
            page.move_focus(Button::Up, false, &library);
        }
        assert_eq!(page.part(), Part::Seasons);
        let first = page.episode(&library);
        page.move_focus(Button::Right, false, &library);
        assert!(page.episode(&library) > first);
        page.move_focus(Button::Left, false, &library);
        assert_eq!(page.episode(&library), first);
        page.move_focus(Button::Down, false, &library);
        assert_eq!(page.part(), Part::Episodes);
        Ok(())
    }

    #[test]
    fn the_actions_are_side_by_side() -> serde_json::Result<()> {
        let library = library()?;
        let mut page = TitlePage::new(&library, "film".to_owned());
        page.turn(true);
        let last = page.actions(&library).len() - 1;
        assert!(last > 1);
        let mut go = |button| {
            page.move_focus(button, false, &library);
            (page.part(), page.action(&library))
        };
        assert_eq!(go(Button::Right), (Part::Actions, 0));
        assert_eq!(go(Button::Down), (Part::Actions, 1));
        assert_eq!(go(Button::Left), (Part::Actions, 1));
        for _ in 0..last {
            go(Button::Right);
        }
        assert_eq!(go(Button::Right), (Part::Actions, last));
        assert_eq!(go(Button::Up), (Part::Actions, 0));
        go(Button::Down);
        assert_eq!(go(Button::Down).0, Part::Alike);

        // They are all on one line in another window.
        page.turn(false);
        page.move_focus(Button::Up, false, &library);
        page.move_focus(Button::Left, false, &library);
        assert_eq!(page.action(&library), 0);
        Ok(())
    }

    #[test]
    fn a_direction_held_stays_among_the_actions() -> serde_json::Result<()> {
        let library = library()?;
        let mut page = TitlePage::new(&library, "film".to_owned());
        page.move_focus(Button::Right, false, &library);
        page.move_focus(Button::Down, true, &library);
        assert_eq!(page.part(), Part::Actions);
        page.move_focus(Button::Down, false, &library);
        assert_eq!(
            page.confirm(&library),
            Some(Outcome::Open("series".to_owned()))
        );
        Ok(())
    }

    #[test]
    fn a_series_without_known_episodes_has_no_action() -> serde_json::Result<()> {
        let mut library = library()?;
        library.episodes.clear();
        let mut page = TitlePage::new(&library, "series".to_owned());
        page.move_focus(Button::Up, false, &library);
        assert_eq!(page.part(), Part::Actions);
        assert_eq!(page.confirm(&library), None);
        Ok(())
    }

    #[test]
    fn the_focus_follows_a_series_that_the_server_has_too() -> serde_json::Result<()> {
        let on_drive = library()?;
        let on_server = |episodes: &[&str]| {
            let mut library = on_drive.clone();
            library.titles[0].id = "server".to_owned();
            let mut known = library.episodes.remove("series").unwrap_or_default();
            known.retain(|it| episodes.contains(&&*it.video));
            for episode in &mut known {
                episode.video.insert(0, '=');
                let copy = episode.video[1..].to_owned();
                library.twins.insert(copy, episode.video.clone());
            }
            library.twins.insert("series".into(), "server".into());
            if !known.is_empty() {
                library.episodes.insert("server".into(), known);
            }
            library
        };
        let unread = on_server(&[]);
        for (episodes, focused) in [
            (&["1-1", "2-1", "2-2"][..], Some("=2-1")),
            (&["1-1", "2-2"], Some("=2-2")),
            (&[], None),
        ] {
            let mut page = TitlePage::new(&on_drive, "series".to_owned());
            page.part = Part::Episodes;
            page.episode = "2-1".to_owned();
            let read = on_server(episodes);
            page.follow_episodes(on_drive.episodes("series"), &read);
            assert_eq!((page.title(), page.part()), ("server", Part::Episodes));
            if let Some(focused) = focused {
                assert_eq!(page.episode, focused);
                continue;
            }
            // The server gives them later, or not.
            page.follow_episodes(&[], &on_server(&["1-1", "2-1"]));
            assert_eq!((page.part(), &*page.episode), (Part::Episodes, "=2-1"));
            page.settle(&unread);
            assert_eq!(page.part(), Part::Actions);
        }
        Ok(())
    }
}
