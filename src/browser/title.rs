//! What the view reads of the page of a title.

use std::ops::Range;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QList;

use super::{BrowserRust, Describe, Described, minutes, number};
use crate::bridge::browser::ffi::{
    Action as ViewAction, Aim as ViewAim, Browser, EpisodesRead, Part as ViewPart,
};
use crate::library::{EpisodeVideo, Kind, Title, seasons};
use crate::pictures;
use crate::title_page::{Action, Aim, Part, TitlePage, any_on_server};

/// As many as a line holds.
const MOST_ACTORS: usize = 4;

impl BrowserRust {
    fn opened(&self) -> Option<&Title> {
        let page = self.browse.title_page()?;
        self.browse.library().title(page.title())
    }

    pub(super) fn episodes(&self) -> &[EpisodeVideo] {
        self.browse
            .title_page()
            .map_or(&[], |page| self.browse.library().episodes(page.title()))
    }

    /// The season that has the focus, and the episode in it.
    fn focused_episode(&self) -> Option<(usize, usize)> {
        let place = self.browse.title_page()?.episode(self.browse.library());
        seasons(self.episodes())
            .iter()
            .enumerate()
            .find(|(_, places)| places.contains(&place))
            .map(|(season, places)| (season, place - places.start))
    }

    pub(super) fn season(&self, season: i32) -> Option<Range<usize>> {
        let season = usize::try_from(season).ok()?;
        seasons(self.episodes()).get(season).cloned()
    }

    pub(super) fn episode(&self, season: i32, episode: i32) -> Option<&EpisodeVideo> {
        let mut places = self.season(season)?;
        let place = places.nth(usize::try_from(episode).ok()?)?;
        self.episodes().get(place)
    }

    pub(super) fn describe_episode(&self, video: &EpisodeVideo) -> Described {
        let mut described = Described::default();
        let still = video.episode.still.as_ref();
        let address = still.map(|still| self.address(pictures::Kind::Still, &video.video, still));
        described.put_text_if("still", address.as_deref());
        described.put_text("name", &video.episode.name);
        described.put_text("synopsis", &video.synopsis);
        if let Some((season, _)) = video.episode.place() {
            described.put("season", &season);
        }
        if let Some(number) = video.episode.number {
            described.put("episode", &number);
        }
        if let Some(length) = video.length.filter(|length| *length > 0.0) {
            described.put("minutes", &minutes(length));
            if video.position > 0.0 {
                let progress = (video.position / length).clamp(0.0, 1.0);
                described.put("progress", &progress);
            }
        }
        described.put("watched", &video.watched);
        described.put("downloadable", &!video.on_drive);
        described
    }
}

impl Browser {
    pub fn depth(&self) -> i32 {
        number(self.rust().browse.depth())
    }

    pub fn part(&self) -> ViewPart {
        match self.rust().browse.title_page().map(|page| page.part()) {
            Some(Part::Actions) | None => ViewPart::Actions,
            Some(Part::Alike) => ViewPart::Alike,
            Some(Part::Seasons) => ViewPart::Seasons,
            Some(Part::Episodes) => ViewPart::Episodes,
        }
    }

    pub fn episodes_read(&self) -> EpisodesRead {
        self.rust().episodes
    }

    pub fn action(&self) -> i32 {
        let browse = &self.rust().browse;
        let page = browse.title_page();
        page.map_or(0, |page| number(page.action(browse.library())))
    }

    pub fn alike(&self) -> i32 {
        let page = self.rust().browse.title_page();
        page.map_or(0, |page| number(page.column()))
    }

    pub fn season(&self) -> i32 {
        let focused = self.rust().focused_episode();
        focused.map_or(0, |(season, _)| number(season))
    }

    pub fn episode(&self) -> i32 {
        let focused = self.rust().focused_episode();
        focused.map_or(0, |(_, episode)| number(episode))
    }

    pub fn feature(&self) -> Described {
        let state = self.rust();
        let library = state.browse.library();
        let Some(title) = state
            .browse
            .feature()
            .and_then(|title| library.title(title))
        else {
            return Described::default();
        };
        let mut described = state.describe(title);
        if let Some(next) = library.next(&title.id) {
            state.describe_started(&mut described, &next);
            described.put("playable", &true);
        }
        described
    }

    pub fn opened_title(&self) -> Described {
        let state = self.rust();
        let Some(title) = state.opened() else {
            return Described::default();
        };
        let mut described = state.describe(title);
        described.put("listed", &title.is_listed);
        if let Some(people) = state.browse.library().people.get(&title.id) {
            let actors = people.actors.iter().take(MOST_ACTORS);
            let actors = actors.map(String::as_str).collect::<Vec<_>>().join(", ");
            described.put_text("actors", &actors);
        }
        if title.kind == Kind::Series {
            let episodes = state.episodes();
            let numbered = seasons(episodes)
                .into_iter()
                .filter(|places| !episodes[places.start].episode.is_special());
            described.put("seasons", &number(numbered.count()));
        }
        if let Some(next) = state.browse.library().next(&title.id) {
            state.describe_started(&mut described, &next);
            let mut episodes = state.episodes().iter();
            let video = episodes.find(|episode| episode.video == next.video);
            described.put_text_if(
                "episodeSynopsis",
                video.map(|video| video.synopsis.as_str()),
            );
        }
        described
    }

    pub fn aim(&self) -> ViewAim {
        let state = self.rust();
        match state
            .browse
            .title_page()
            .map(|page| page.aim(state.browse.library()))
        {
            Some(Aim::Episode) | None => ViewAim::Episode,
            Some(Aim::Download) => ViewAim::EpisodeDownload,
            Some(Aim::Season) => ViewAim::SeasonDownload,
        }
    }

    pub fn action_count(&self) -> i32 {
        let browse = &self.rust().browse;
        let page = browse.title_page();
        page.map_or(0, |page| number(page.actions(browse.library()).len()))
    }

    pub fn action_at(&self, place: i32) -> ViewAction {
        let browse = &self.rust().browse;
        let action = browse.title_page().and_then(|page| {
            let actions = page.actions(browse.library());
            actions.get(usize::try_from(place).ok()?).copied()
        });
        view(action.unwrap_or(Action::Play))
    }

    pub fn further(&self) -> i32 {
        let page = self.rust().browse.title_page();
        page.and_then(TitlePage::further).map_or(-1, number)
    }

    pub fn further_actions(&self) -> QList<i32> {
        let browse = &self.rust().browse;
        let mut actions = QList::default();
        if let Some(page) = browse.title_page() {
            for action in page.further_actions() {
                actions.append(view(*action).repr);
            }
        }
        actions
    }

    pub fn alike_count(&self) -> i32 {
        let page = self.rust().browse.title_page();
        page.map_or(0, |page| number(page.alike().len()))
    }

    pub fn alike_at(&self, column: i32) -> Described {
        let state = self.rust();
        let title = state.browse.title_page().and_then(|page| {
            let id = page.alike().get(usize::try_from(column).ok()?)?;
            state.browse.library().title(id)
        });
        title.map_or_else(Described::default, |title| state.describe(title))
    }

    pub fn season_count(&self) -> i32 {
        number(seasons(self.rust().episodes()).len())
    }

    pub fn season_at(&self, season: i32) -> Described {
        let mut described = Described::default();
        let state = self.rust();
        let Some(places) = state.season(season) else {
            return described;
        };
        if let Some(number) = state.episodes()[places.start].episode.season {
            described.put("number", &number);
        }
        described.put("count", &number(places.len()));
        let is_downloadable = any_on_server(&state.episodes()[places]);
        described.put("downloadable", &is_downloadable);
        described
    }

    pub fn episode_at(&self, season: i32, episode: i32) -> Described {
        let state = self.rust();
        let video = state.episode(season, episode);
        video.map_or_else(Described::default, |video| state.describe_episode(video))
    }
}

fn view(action: Action) -> ViewAction {
    match action {
        Action::Play => ViewAction::Play,
        Action::Restart => ViewAction::Restart,
        Action::ListEpisodes => ViewAction::ListEpisodes,
        Action::Download => ViewAction::Download,
        Action::List => ViewAction::List,
        Action::SetAside => ViewAction::SetAside,
        Action::Watched => ViewAction::Watched,
        Action::More => ViewAction::More,
    }
}
