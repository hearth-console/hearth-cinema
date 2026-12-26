//! Where the listener is among all that they have: the pages of the menu, and the
//! artist and the album that stand over them. It decides what each button does.

use hearth_controller::buttons::Button;
use hearth_design::navigation::Direction;
use hearth_kit::grid::{self, Step};

use crate::downloads::{Copies, Progress};
use crate::library::Album;
use crate::options::{self, Choice, Deed, Options, Subject};
use crate::playing::{beside, direction_of};
use crate::queue::Queue;
use crate::records::Records;
use crate::search::{self, Hit, Kind, Search, Step as Found};
use crate::track::Track;

/// The most albums that are remembered as played.
const REMEMBERED: usize = 100;

/// A page of the menu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Home,
    Albums,
    Artists,
    Playlists,
    Search,
}

/// What the settings have, from the top to the bottom.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Setting {
    #[default]
    Server,
    /// Whether the application may read them.
    Drives,
    /// The newer versions of the application.
    Updates,
}

/// What the menu has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Settings,
    Page(Section),
}

/// What browsing asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    /// There is nothing in this direction; `None` for a button that does nothing.
    Nudge(Option<Direction>),
    /// The listener leaves the application.
    Leave,
    /// They chose the server in the settings.
    Server,
    /// They chose the drives there.
    Drives,
    /// They chose the updates there.
    Updates,
    /// They want some music, as there is none.
    Fill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum About {
    Played,
    Downloaded,
    Added,
}

/// Albums side by side on the home, by their places in the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub about: About,
    /// One at least.
    pub albums: Vec<usize>,
    /// Where the focus is, or comes back to.
    pub column: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Listen,
    Shuffle,
    /// It copies the whole from the server, or undoes that.
    Download,
    /// It opens the options of the whole.
    More,
}

/// What has the focus on the page of an album or of a playlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    Action(Action),
    /// By its place there.
    Song(usize),
}

/// What stands over a page of the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leaf {
    Settings,
    /// The focus is on one of the albums of the artist.
    Artist {
        artist: usize,
        focus: usize,
    },
    Songs {
        of: Of,
        spot: Spot,
    },
}

/// Songs that are shown one under the other, by their place in the records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Of {
    Album(usize),
    Playlist(usize),
}

/// What a finger can touch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// An entry of the menu.
    Entry(Entry),
    /// An album of the home.
    Card {
        row: usize,
        column: usize,
    },
    /// A card of the grid that is seen.
    Cell(usize),
    /// On the page of an album or of a playlist.
    Spot(Spot),
    /// A letter of the search.
    Key(usize),
    Found {
        row: usize,
        column: usize,
    },
    /// One of the options.
    Choice(usize),
    /// The only button of the page.
    Button,
    Setting(Setting),
}

/// Some music that has the focus, by its place in the records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum On {
    Artist(usize),
    Album(usize),
    Playlist(usize),
    Song(Of, usize),
}

/// Where songs go among those that play.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rank {
    Next,
    Last,
}

pub struct Browsing {
    records: Records,
    /// A song of each album that was played, the last first.
    played: Vec<String>,
    copies: Copies,
    /// The songs that were copied from the server, the last asked for first.
    downloaded: Vec<String>,
    section: Section,
    /// The entry of the menu that has the focus.
    entry: Option<Entry>,
    rows: Vec<Row>,
    row: usize,
    /// Where the focus is in the grids of the pages.
    album: usize,
    artist: usize,
    playlist: usize,
    search: Search,
    leaves: Vec<Leaf>,
    /// They stand over all the rest.
    options: Option<Options>,
    /// How many cards a line of a grid has.
    columns: usize,
    /// The window is higher than it is wide: the pages of the menu are under what
    /// they show, and the buttons of an album under its main one.
    is_upright: bool,
    setting: Setting,
    /// The settings have the drives too.
    offers_drives: bool,
    offers_updates: bool,
    /// What the listener chose to play.
    chosen: Option<Queue<Track>>,
    /// What they chose to play after the song that plays.
    added: Option<(Rank, Vec<Track>)>,
    /// What they put in their list, or took out.
    listed: Option<(Track, bool)>,
    /// What they want of the downloads of these songs.
    asked: Option<(Deed, Vec<Track>)>,
    signs: Vec<Sign>,
}

impl Default for Browsing {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl Browsing {
    /// With a song of each album that was played, the last first.
    pub fn new(played: Vec<String>) -> Self {
        Self {
            records: Records::default(),
            played,
            copies: Copies::default(),
            downloaded: Vec::new(),
            section: Section::Home,
            entry: None,
            rows: Vec::new(),
            row: 0,
            album: 0,
            artist: 0,
            playlist: 0,
            search: Search::default(),
            leaves: Vec::new(),
            options: None,
            columns: 1,
            is_upright: false,
            setting: Setting::default(),
            offers_drives: false,
            offers_updates: false,
            chosen: None,
            added: None,
            listed: None,
            asked: None,
            signs: Vec::new(),
        }
    }

    pub fn records(&self) -> &Records {
        &self.records
    }

    pub fn section(&self) -> Section {
        self.section
    }

    pub fn entry(&self) -> Option<Entry> {
        self.entry
    }

    /// Those of the menu; none without any music.
    pub fn pages(&self) -> Vec<Section> {
        let records = &self.records;
        if records.albums().is_empty() {
            return Vec::new();
        }
        let mut pages = vec![Section::Search, Section::Home, Section::Albums];
        if !records.artists().is_empty() {
            pages.push(Section::Artists);
        }
        if !records.playlists().is_empty() {
            pages.push(Section::Playlists);
        }
        pages
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The row of the home that has the focus, or gets it back.
    pub fn row(&self) -> usize {
        self.row
    }

    pub fn search(&self) -> &Search {
        &self.search
    }

    /// Whether what has the focus acts again while A is held.
    pub fn repeats(&self) -> bool {
        self.section == Section::Search
            && self.leaves.is_empty()
            && self.entry.is_none()
            && self.search.repeats()
    }

    /// The one that is seen; `None` for the page of the menu.
    pub fn leaf(&self) -> Option<Leaf> {
        self.leaves.last().copied()
    }

    /// How many pages stand over that of the menu.
    pub fn depth(&self) -> usize {
        self.leaves.len()
    }

    /// Where the focus is in the grid of the page of the menu, or gets back.
    pub fn grid_focus(&self) -> usize {
        match self.section {
            Section::Artists => self.artist,
            Section::Playlists => self.playlist,
            _ => self.album,
        }
    }

    /// The album that the home tells about.
    pub fn featured(&self) -> Option<&Album> {
        let row = self.rows.get(self.row)?;
        self.records.albums().get(*row.albums.get(row.column)?)
    }

    /// A song of each album that was played, the last first.
    pub fn played(&self) -> &[String] {
        &self.played
    }

    pub fn take_chosen(&mut self) -> Option<Queue<Track>> {
        self.chosen.take()
    }

    pub fn take_added(&mut self) -> Option<(Rank, Vec<Track>)> {
        self.added.take()
    }

    pub fn take_listed(&mut self) -> Option<(Track, bool)> {
        self.listed.take()
    }

    pub fn take_asked(&mut self) -> Option<(Deed, Vec<Track>)> {
        self.asked.take()
    }

    pub fn options(&self) -> Option<&Options> {
        self.options.as_ref()
    }

    /// Whether what has the focus has options.
    pub fn has_options(&self) -> bool {
        self.options.is_none() && self.subject().is_some()
    }

    pub fn take_signs(&mut self) -> Vec<Sign> {
        std::mem::take(&mut self.signs)
    }

    pub fn set_columns(&mut self, columns: usize) {
        self.columns = columns.max(1);
    }

    /// The window is higher than it is wide.
    pub fn set_upright(&mut self, is_upright: bool) {
        self.is_upright = is_upright;
        self.search.is_upright = is_upright;
    }

    /// The keyboard of the system typed the whole of what is looked for.
    pub fn look_for(&mut self, text: &str) {
        if self.section == Section::Search && self.leaves.is_empty() && self.options.is_none() {
            self.entry = None;
            self.search.retype(text, &self.records);
        }
    }

    /// Shows these records in place of the others, and leaves the focus where it
    /// is, as far as they have the same.
    pub fn renew(&mut self, records: Records) {
        let before = std::mem::replace(&mut self.records, records);
        let after = &self.records;
        let album = |place| after.album_as_in(&before, place);
        let artist = |place| after.artist_as_in(&before, place);
        let playlist = |place| after.playlist_as_in(&before, place);
        self.album = album(self.album).unwrap_or_default();
        self.artist = artist(self.artist).unwrap_or_default();
        self.playlist = playlist(self.playlist).unwrap_or_default();
        for row in &mut self.rows {
            let (passed, others) = row.albums.split_at(row.column);
            let kept = |albums: &[usize]| -> Vec<_> {
                albums.iter().filter_map(|&it| album(it)).collect()
            };
            let (mut passed, others) = (kept(passed), kept(others));
            row.column = passed.len();
            passed.extend(others);
            row.albums = passed;
        }
        let leaves = std::mem::take(&mut self.leaves).into_iter();
        self.leaves = leaves
            .map_while(|leaf| match leaf {
                Leaf::Settings => Some(leaf),
                Leaf::Artist { artist: it, focus } => {
                    let held = before.artists().get(it)?.albums.get(focus);
                    let held = held.and_then(|&held| album(held));
                    let artist = artist(it)?;
                    let mut albums = after.artists().get(artist)?.albums.iter();
                    let focus = albums.position(|&it| Some(it) == held);
                    Some(Leaf::Artist {
                        artist,
                        focus: focus.unwrap_or_default(),
                    })
                }
                Leaf::Songs { of: it, spot } => {
                    let of = match it {
                        Of::Album(it) => Of::Album(album(it)?),
                        Of::Playlist(it) => Of::Playlist(playlist(it)?),
                    };
                    let spot = match spot {
                        Spot::Song(song) => {
                            let old = songs_of(&before, it);
                            let old = old.get(song)?;
                            let held = after.song_as_in(&before, &old.song().id);
                            let songs = songs_of(after, of);
                            let is_held = |place: &usize| {
                                let song = songs.get(*place).map(|it| &*it.song().id);
                                song.is_some() && song == held
                            };
                            // A playlist can have it twice.
                            let mut places = std::iter::once(song).chain(0..songs.len());
                            let nearest = song.min(songs.len().saturating_sub(1));
                            Spot::Song(places.find(is_held).unwrap_or(nearest))
                        }
                        Spot::Action(Action::Download) if !self.has_download(of) => {
                            Spot::Action(Action::Listen)
                        }
                        Spot::Action(_) => spot,
                    };
                    Some(Leaf::Songs { of, spot })
                }
            })
            .collect();
        let pages = self.pages();
        if !pages.contains(&self.section) {
            self.section = Section::Home;
        }
        self.entry = self.entry.filter(|entry| match entry {
            Entry::Settings => true,
            Entry::Page(page) => pages.contains(page),
        });
        self.arrange();
        self.search.renew(self.offered(), &before, &self.records);
        self.options = self
            .options
            .take()
            .and_then(|old| self.renewed(&old, &before));
    }

    /// Tells how far the songs are, from these copies.
    pub fn follow(&mut self, copies: Copies) {
        self.copies = copies;
    }

    /// These songs were copied, the last asked for first, and no other.
    pub fn show_downloaded(&mut self, songs: Vec<String>) {
        self.downloaded = songs;
        self.arrange();
        self.search.offer(self.offered(), &self.records);
    }

    pub fn downloaded(&self) -> &[String] {
        &self.downloaded
    }

    /// The song was copied.
    pub fn is_downloaded(&self, song: &str) -> bool {
        self.copies.progress([song]) == Some(Progress::Done)
    }

    /// The same, about all those that the server has among these, one at least.
    pub fn are_downloaded(&self, tracks: &[Track]) -> bool {
        self.progress(tracks) == Some(Progress::Done)
    }

    /// How far those that the server has among these are, together; `None` unless all
    /// were asked for.
    fn progress(&self, tracks: &[Track]) -> Option<Progress> {
        self.copies.progress(of_server(tracks))
    }

    /// What can be done first to their downloads, if the server has some.
    fn deed_on(&self, tracks: &[Track]) -> Option<Deed> {
        of_server(tracks).next()?;
        Some(Deed::after(self.progress(tracks)))
    }

    /// All that can be done to them: what is here can go while the rest is not.
    fn deeds_on(&self, tracks: &[Track]) -> Vec<Deed> {
        let first = self.deed_on(tracks);
        let is_partly_here = of_server(tracks).any(|song| self.is_downloaded(song));
        let removal = is_partly_here.then_some(Deed::Remove);
        let removal = removal.filter(|_| first != removal);
        first.into_iter().chain(removal).collect()
    }

    /// The buttons of the page of these songs.
    fn actions(&self, of: Of) -> Vec<Action> {
        let mut actions = vec![Action::Listen, Action::Shuffle, Action::More];
        if self.has_download(of) {
            actions.insert(2, Action::Download);
        }
        actions
    }

    /// Whether some of these songs can be copied.
    pub fn has_download(&self, of: Of) -> bool {
        of_server(&songs_of(&self.records, of)).next().is_some()
    }

    /// How far these songs are, as [`Self::progress`].
    pub fn progress_of(&self, of: Of) -> Option<Progress> {
        self.progress(&songs_of(&self.records, of))
    }

    /// The downloads went on: what can be done to them may have changed.
    pub fn renew_options(&mut self) {
        let old = self.options.take();
        self.options = old.and_then(|old| self.renewed(&old, &self.records));
    }

    /// The options of what still has the focus, with the same one chosen.
    fn renewed(&self, old: &Options, before: &Records) -> Option<Options> {
        let mut new = self.options_of(self.subject()?)?;
        let held = &old.tracks.first()?.song().id;
        let held = self.records.song_as_in(before, held)?;
        let mut tracks = new.tracks.iter();
        let is_same = new.about == old.about && tracks.any(|it| it.song().id == held);
        new.focus_on(old.choice());
        is_same.then_some(new)
    }

    /// The rows of the home, which the search shows before anything is typed.
    fn offered(&self) -> Vec<search::Row> {
        let rows = self.rows.iter().map(|row| {
            let kind = match row.about {
                About::Played => Kind::Played,
                About::Downloaded => Kind::Downloaded,
                About::Added => Kind::Added,
            };
            search::Row::cards(kind, row.albums.clone())
        });
        rows.collect()
    }

    /// This song plays: the home shows its album first among those played.
    pub fn remember(&mut self, song: &Track) {
        let id = &song.song().id;
        let album = self.records.album_of(id);
        let is_other = |it: &String| {
            let other = self.records.album_of(it);
            // One that is not here now has no album.
            it != id && (other.is_none() || other != album)
        };
        let others = self.played.iter().filter(|it| is_other(it)).cloned();
        let played = std::iter::once(id.clone()).chain(others);
        self.played = played.take(REMEMBERED).collect();
        self.arrange();
        self.search.offer(self.offered(), &self.records);
    }

    /// Makes the rows of the home, and leaves the focus on the same album, or on its
    /// neighbour once it is gone.
    fn arrange(&mut self) {
        let rows = [
            (About::Played, self.records.played(&self.played)),
            (About::Downloaded, self.records.albums_of(&self.downloaded)),
            (About::Added, self.records.added().to_vec()),
        ];
        let abouts = |rows: &[Row]| rows.iter().map(|row| row.about).collect::<Vec<_>>();
        let before = std::mem::take(&mut self.rows);
        self.rows = rows
            .into_iter()
            .filter(|(_, albums)| !albums.is_empty())
            .map(|(about, albums)| {
                let old = before.iter().find(|row| row.about == about);
                let column = old.and_then(|row| nearest(&row.albums, row.column, &albums));
                Row {
                    about,
                    column: column.unwrap_or_default(),
                    albums,
                }
            })
            .collect();
        let row = nearest(&abouts(&before), self.row, &abouts(&self.rows));
        self.row = row.unwrap_or_default();
    }

    /// Puts the focus on what a finger touches. False when it is not there any more.
    pub fn point(&mut self, target: Target) -> bool {
        if let Some(options) = &mut self.options {
            return matches!(target, Target::Choice(place) if options.point(place));
        }
        match (target, self.leaf()) {
            (Target::Entry(entry), None) => {
                let is_there = match entry {
                    Entry::Settings => true,
                    Entry::Page(page) => self.pages().contains(&page),
                };
                if is_there {
                    self.entry = Some(entry);
                }
                return is_there;
            }
            (Target::Card { row, column }, None) if self.section == Section::Home => {
                let Some(it) = self.rows.get_mut(row) else {
                    return false;
                };
                if column >= it.albums.len() {
                    return false;
                }
                it.column = column;
                self.row = row;
            }
            (Target::Cell(focus), Some(Leaf::Artist { artist, .. })) => {
                let albums = self.records.artists().get(artist);
                if albums.is_none_or(|it| focus >= it.albums.len()) {
                    return false;
                }
                self.turn(Leaf::Artist { artist, focus });
            }
            (Target::Cell(place), None) => {
                let (focus, count) = match self.section {
                    Section::Albums => (&mut self.album, self.records.albums().len()),
                    Section::Artists => (&mut self.artist, self.records.artists().len()),
                    Section::Playlists => (&mut self.playlist, self.records.playlists().len()),
                    Section::Home | Section::Search => return false,
                };
                if place >= count {
                    return false;
                }
                *focus = place;
            }
            (Target::Spot(spot), Some(Leaf::Songs { of, .. })) => {
                let is_there = match spot {
                    Spot::Song(song) => song < count_of(&self.records, of),
                    Spot::Action(action) => self.actions(of).contains(&action),
                };
                if !is_there {
                    return false;
                }
                self.turn(Leaf::Songs { of, spot });
            }
            (Target::Key(key), None) if self.section == Section::Search => {
                if !self.search.point_at_key(key) {
                    return false;
                }
            }
            (Target::Found { row, column }, None) if self.section == Section::Search => {
                if !self.search.point_at_found(row, column) {
                    return false;
                }
            }
            (Target::Button, None) => {}
            (Target::Setting(setting), Some(Leaf::Settings)) => self.setting = setting,
            _ => return false,
        }
        self.entry = None;
        true
    }

    pub fn press(&mut self, button: Button) {
        if let Some(options) = &mut self.options {
            match options.press(button) {
                options::Step::Done => {}
                options::Step::Nowhere => self.nudge(button),
                options::Step::Choose(choice) => self.choose(choice),
                options::Step::Leave => self.options = None,
            }
            return;
        }
        if button == Button::Menu {
            self.open_options(button);
            return;
        }
        match (self.leaf(), self.entry) {
            (Some(Leaf::Settings), _) => self.press_on_settings(button),
            (Some(Leaf::Artist { artist, focus }), _) => {
                self.press_on_artist(artist, focus, button);
            }
            (Some(Leaf::Songs { of, spot }), _) => self.press_on_songs(of, spot, button),
            (None, Some(entry)) => self.press_in_menu(entry, button),
            (None, None) => self.press_on_page(button),
        }
    }

    /// Whether nothing is over the home.
    pub fn is_home_seen(&self) -> bool {
        self.section == Section::Home && self.leaves.is_empty() && self.options.is_none()
    }

    /// The listener can be asked for the drives, among the settings.
    pub fn offer_drives(&mut self, offers_drives: bool) {
        self.offers_drives = offers_drives;
    }

    /// Whether the settings have the updates of the application.
    pub fn offer_updates(&mut self, offers_updates: bool) {
        self.offers_updates = offers_updates;
    }

    /// What the settings have here, from the top to the bottom.
    fn settings(&self) -> impl Iterator<Item = Setting> {
        let drives = self.offers_drives.then_some(Setting::Drives);
        let updates = self.offers_updates.then_some(Setting::Updates);
        [Some(Setting::Server), drives, updates]
            .into_iter()
            .flatten()
    }

    /// The one that has the focus.
    pub fn setting(&self) -> Setting {
        self.setting
    }

    /// Shows the home, with nothing over it.
    pub fn go_home(&mut self) {
        self.leaves.clear();
        self.options = None;
        self.section = Section::Home;
        self.entry = None;
        self.row = 0;
    }

    fn open_options(&mut self, button: Button) {
        self.options = self.subject().and_then(|it| self.options_of(it));
        if self.options.is_none() {
            self.nudge(button);
        }
    }

    /// What has the focus, if it is some music.
    fn subject(&self) -> Option<On> {
        match (self.leaf(), self.entry, self.section) {
            (Some(Leaf::Settings), ..) => None,
            (Some(Leaf::Artist { artist, focus }), ..) => {
                let albums = &self.records.artists().get(artist)?.albums;
                albums.get(focus).copied().map(On::Album)
            }
            (Some(Leaf::Songs { of, spot }), ..) => Some(match (spot, of) {
                (Spot::Song(song), _) => On::Song(of, song),
                (Spot::Action(_), Of::Album(album)) => On::Album(album),
                (Spot::Action(_), Of::Playlist(playlist)) => On::Playlist(playlist),
            }),
            (None, Some(_), _) => None,
            (.., Section::Home) => {
                let row = self.rows.get(self.row)?;
                row.albums.get(row.column).copied().map(On::Album)
            }
            (.., Section::Albums) => Some(On::Album(self.album)),
            (.., Section::Artists) => Some(On::Artist(self.artist)),
            (.., Section::Playlists) => Some(On::Playlist(self.playlist)),
            (.., Section::Search) => Some(match self.search.found()? {
                Hit::Artist(artist) => On::Artist(artist),
                Hit::Album(album) => On::Album(album),
                Hit::Song(album, song) => On::Song(Of::Album(album), song),
            }),
        }
    }

    fn options_of(&self, on: On) -> Option<Options> {
        let records = &self.records;
        let (about, title, tracks) = match on {
            On::Artist(place) => {
                let artist = records.artists().get(place)?;
                let albums = artist.albums.iter();
                let albums = albums.filter_map(|&album| records.albums().get(album));
                let tracks = albums.flat_map(|album| records.tracks_of(album));
                (Subject::Artist, Some(artist.name.clone()), tracks.collect())
            }
            On::Album(place) => {
                let title = records.albums().get(place)?.title.clone();
                (Subject::Album, title, songs_of(records, Of::Album(place)))
            }
            On::Playlist(place) => {
                let title = records.playlists().get(place)?.title.clone();
                let tracks = songs_of(records, Of::Playlist(place));
                (Subject::Playlist, title, tracks)
            }
            On::Song(of, place) => {
                let mut songs = songs_of(records, of);
                let song = (place < songs.len()).then(|| songs.swap_remove(place))?;
                (Subject::Song, Some(song.song().title.clone()), vec![song])
            }
        };
        let album = tracks
            .first()
            .and_then(|it| records.album_of(&it.song().id));
        let artist = album.and_then(|album| records.artist_of(album));
        let is_open = |album| {
            let mut leaves = self.leaves.iter();
            leaves.any(|leaf| matches!(leaf, Leaf::Songs { of, .. } if *of == Of::Album(album)))
        };
        let leads_to_album = about == Subject::Song && album.is_some_and(|it| !is_open(it));
        let leads_to_artist = matches!(about, Subject::Song | Subject::Album)
            && artist.is_some_and(|artist| !self.is_on_artist(artist));
        let is_in_list = tracks.first().is_some_and(|it| records.is_in_list(it));
        let list = (about == Subject::Song).then_some(Choice::List(!is_in_list));
        let deeds = self.deeds_on(&tracks).into_iter().map(Choice::Download);
        let ways = [
            leads_to_album.then_some(Choice::Album),
            leads_to_artist.then_some(Choice::Artist),
        ];
        let others = list.into_iter().chain(deeds);
        let others = others.chain(ways.into_iter().flatten());
        let options = Options::new(about, title, tracks, others);
        Some(options).filter(|options| !options.tracks.is_empty())
    }

    fn is_on_artist(&self, artist: usize) -> bool {
        let mut leaves = self.leaves.iter();
        leaves.any(|leaf| matches!(leaf, Leaf::Artist { artist: it, .. } if *it == artist))
    }

    fn choose(&mut self, choice: Choice) {
        let Some(options) = self.options.take() else {
            return;
        };
        // The records may have changed since they were opened.
        let album = || {
            let song = options.tracks.first()?;
            self.records.album_of(&song.song().id)
        };
        match choice {
            Choice::Next => self.added = Some((Rank::Next, options.tracks)),
            Choice::Queue => self.added = Some((Rank::Last, options.tracks)),
            Choice::List(is_in) => {
                self.listed = options.tracks.into_iter().next().map(|song| (song, is_in));
            }
            Choice::Download(deed) => self.asked = Some((deed, options.tracks)),
            Choice::Album => match album() {
                Some(album) => self.open(Of::Album(album)),
                None => self.nudge(Button::Confirm),
            },
            Choice::Artist => match album().and_then(|album| self.records.artist_of(album)) {
                Some(artist) => self.leaves.push(Leaf::Artist { artist, focus: 0 }),
                None => self.nudge(Button::Confirm),
            },
        }
    }

    fn press_on_settings(&mut self, button: Button) {
        match button {
            Button::Back => {
                self.leaves.pop();
            }
            Button::Confirm => self.signs.push(match self.setting {
                Setting::Server => Sign::Server,
                Setting::Drives => Sign::Drives,
                Setting::Updates => Sign::Updates,
            }),
            Button::Up | Button::Down => {
                let settings: Vec<_> = self.settings().collect();
                match beside(&settings, &self.setting, button == Button::Down) {
                    Some(setting) => self.setting = setting,
                    None => self.nudge(button),
                }
            }
            _ => self.nudge(button),
        }
    }

    fn press_in_menu(&mut self, entry: Entry, button: Button) {
        match button {
            Button::Left | Button::Right => {
                match beside(&self.line_of(entry), &entry, button == Button::Right) {
                    Some(entry) => self.entry = Some(entry),
                    None => self.nudge(button),
                }
            }
            Button::Down if !self.is_at_foot(entry) => self.entry = None,
            Button::Up if self.is_at_foot(entry) => self.entry = None,
            Button::Confirm => match entry {
                Entry::Settings => {
                    self.setting = Setting::default();
                    self.leaves.push(Leaf::Settings);
                }
                Entry::Page(page) => {
                    self.section = page;
                    self.entry = None;
                }
            },
            Button::Back if self.section == Section::Home => self.signs.push(Sign::Leave),
            Button::Back => {
                self.section = Section::Home;
                self.entry = Some(Entry::Page(Section::Home));
            }
            _ => self.nudge(button),
        }
    }

    /// The pages, but the search, are at the bottom of an upright window.
    fn is_at_foot(&self, entry: Entry) -> bool {
        self.is_upright && !matches!(entry, Entry::Settings | Entry::Page(Section::Search))
    }

    /// The entries of the menu that go left and right with this one.
    fn line_of(&self, entry: Entry) -> Vec<Entry> {
        let is_at_foot = self.is_at_foot(entry);
        let pages = self.pages().into_iter().map(Entry::Page);
        let entries = std::iter::once(Entry::Settings).chain(pages);
        entries
            .filter(|&it| self.is_at_foot(it) == is_at_foot)
            .collect()
    }

    /// Leaves the page by its top or its bottom, for the part of the menu that is
    /// there.
    fn leave_page(&mut self, button: Button) {
        let page = Entry::Page(self.section);
        let entry = match button {
            Button::Up if self.is_at_foot(page) => Some(Entry::Page(Section::Search)),
            Button::Up => Some(page),
            Button::Down if self.is_at_foot(page) => Some(page),
            Button::Down if self.is_upright => Some(Entry::Page(Section::Home)),
            _ => None,
        };
        match entry {
            Some(_) => self.entry = entry,
            None => self.nudge(button),
        }
    }

    fn press_on_page(&mut self, button: Button) {
        match (button, self.section) {
            _ if self.pages().is_empty() => match button {
                Button::Back => self.signs.push(Sign::Leave),
                Button::Confirm => self.signs.push(Sign::Fill),
                Button::Up => self.entry = Some(Entry::Settings),
                _ => self.nudge(button),
            },
            (Button::Back, section) => {
                self.entry = Some(Entry::Page(section));
                if section == Section::Home {
                    self.row = 0;
                }
            }
            (_, Section::Home) => self.press_on_home(button),
            (_, Section::Search) => self.press_on_search(button),
            (_, Section::Albums) => {
                let albums = self.records.albums().len();
                match button {
                    Button::Confirm => self.open(Of::Album(self.album)),
                    _ => match walk(self.album, albums, self.columns, button) {
                        Some(album) => self.album = album,
                        None => self.leave_page(button),
                    },
                }
            }
            (_, Section::Artists) => {
                let artists = self.records.artists().len();
                let artist = self.artist;
                match button {
                    Button::Confirm => self.leaves.push(Leaf::Artist { artist, focus: 0 }),
                    _ => match walk(artist, artists, self.columns, button) {
                        Some(artist) => self.artist = artist,
                        None => self.leave_page(button),
                    },
                }
            }
            (_, Section::Playlists) => {
                let playlists = self.records.playlists().len();
                let playlist = self.playlist;
                match button {
                    Button::Confirm => self.open(Of::Playlist(playlist)),
                    _ => match walk(playlist, playlists, self.columns, button) {
                        Some(playlist) => self.playlist = playlist,
                        None => self.leave_page(button),
                    },
                }
            }
        }
    }

    fn press_on_search(&mut self, button: Button) {
        match self.search.press(button, &self.records) {
            Found::Done => {}
            Found::Open(Hit::Artist(artist)) => {
                self.leaves.push(Leaf::Artist { artist, focus: 0 });
            }
            Found::Open(Hit::Album(album)) => self.open(Of::Album(album)),
            // The rest of its album comes after it.
            Found::Open(Hit::Song(album, song)) => {
                self.play(Of::Album(album), |tracks| Queue::new(tracks, song));
            }
            Found::Nowhere => self.leave_page(button),
        }
    }

    fn press_on_home(&mut self, button: Button) {
        let last = self.rows.len().saturating_sub(1);
        let Some(row) = self.rows.get_mut(self.row) else {
            self.leave_page(button);
            return;
        };
        match button {
            Button::Left if row.column > 0 => row.column -= 1,
            Button::Right if row.column + 1 < row.albums.len() => row.column += 1,
            Button::Up if self.row > 0 => self.row -= 1,
            Button::Down if self.row < last => self.row += 1,
            Button::Confirm => {
                let album = row.albums.get(row.column).copied();
                self.open(Of::Album(album.unwrap_or_default()));
            }
            _ => self.leave_page(button),
        }
    }

    fn press_on_artist(&mut self, artist: usize, focus: usize, button: Button) {
        let albums = self.records.artists().get(artist);
        let albums = albums.map_or(&[][..], |it| &it.albums);
        match button {
            Button::Back => {
                self.leaves.pop();
            }
            Button::Confirm => {
                if let Some(&album) = albums.get(focus) {
                    self.open(Of::Album(album));
                }
            }
            _ => match walk(focus, albums.len(), self.columns, button) {
                Some(focus) => self.turn(Leaf::Artist { artist, focus }),
                None => self.nudge(button),
            },
        }
    }

    fn press_on_songs(&mut self, of: Of, spot: Spot, button: Button) {
        let songs = count_of(&self.records, of);
        let next = match (button, spot) {
            (Button::Back, _) => {
                self.leaves.pop();
                return;
            }
            (Button::Confirm, Spot::Action(Action::Listen)) => {
                self.play(of, |tracks| Queue::new(tracks, 0));
                return;
            }
            (Button::Confirm, Spot::Action(Action::Shuffle)) => {
                self.play(of, |tracks| Queue::mixed(tracks, &mut rand::rng()));
                return;
            }
            (Button::Confirm, Spot::Action(Action::Download)) => {
                let tracks = songs_of(&self.records, of);
                self.asked = self.deed_on(&tracks).map(|deed| (deed, tracks));
                return;
            }
            (Button::Confirm, Spot::Action(Action::More)) => {
                self.open_options(button);
                return;
            }
            (Button::Confirm, Spot::Song(song)) => {
                self.play(of, |tracks| Queue::new(tracks, song));
                return;
            }
            (Button::Left | Button::Right, Spot::Action(action)) => {
                // Alone on its line there.
                let main = usize::from(self.is_upright);
                let actions = self.actions(of);
                let (alone, others) = actions.split_at(main);
                let line = if alone.contains(&action) {
                    alone
                } else {
                    others
                };
                beside(line, &action, button == Button::Right).map(Spot::Action)
            }
            (Button::Down, Spot::Action(Action::Listen)) if self.is_upright => {
                Some(Spot::Action(Action::Shuffle))
            }
            (Button::Up, Spot::Action(action)) if self.is_upright && action != Action::Listen => {
                Some(Spot::Action(Action::Listen))
            }
            (Button::Up, Spot::Song(0)) if self.is_upright => Some(Spot::Action(Action::Shuffle)),
            (Button::Down, Spot::Action(_)) => Some(Spot::Song(0)),
            (Button::Up, Spot::Song(0)) => Some(Spot::Action(Action::Listen)),
            (Button::Up, Spot::Song(song)) => Some(Spot::Song(song - 1)),
            (Button::Down, Spot::Song(song)) if song + 1 < songs => Some(Spot::Song(song + 1)),
            _ => None,
        };
        match next {
            Some(spot) => self.turn(Leaf::Songs { of, spot }),
            None => self.nudge(button),
        }
    }

    fn play(&mut self, of: Of, queue: impl FnOnce(Vec<Track>) -> Queue<Track>) {
        let tracks = songs_of(&self.records, of);
        if !tracks.is_empty() {
            self.chosen = Some(queue(tracks));
        }
    }

    fn open(&mut self, of: Of) {
        let spot = Spot::Action(Action::Listen);
        self.leaves.push(Leaf::Songs { of, spot });
    }

    fn turn(&mut self, leaf: Leaf) {
        if let Some(last) = self.leaves.last_mut() {
            *last = leaf;
        }
    }

    fn nudge(&mut self, button: Button) {
        self.signs.push(Sign::Nudge(direction_of(button)));
    }
}

fn count_of(records: &Records, of: Of) -> usize {
    let count = match of {
        Of::Album(place) => records.albums().get(place).map(|it| it.songs.len()),
        Of::Playlist(place) => records.playlists().get(place).map(|it| it.tracks.len()),
    };
    count.unwrap_or_default()
}

fn of_server(tracks: &[Track]) -> impl Iterator<Item = &str> {
    let theirs = tracks.iter().filter(|track| track.server().is_some());
    theirs.map(|track| &*track.song().id)
}

/// None once what had them is gone.
fn songs_of(records: &Records, of: Of) -> Vec<Track> {
    match of {
        Of::Album(place) => {
            let album = records.albums().get(place);
            album.map_or_else(Vec::new, |album| records.tracks_of(album))
        }
        Of::Playlist(place) => {
            let playlist = records.playlists().get(place);
            playlist.map_or_else(Vec::new, |it| it.tracks.clone())
        }
    }
}

/// Where what was at this place is now, or else the nearest of what was after it, then
/// before it.
fn nearest<T: PartialEq>(before: &[T], place: usize, after: &[T]) -> Option<usize> {
    let (passed, others) = before.split_at(place.min(before.len()));
    let mut candidates = others.iter().chain(passed.iter().rev());
    candidates.find_map(|it| after.iter().position(|other| other == it))
}

/// Where a button leads in a grid of `count` cards.
fn walk(focus: usize, count: usize, columns: usize, button: Button) -> Option<usize> {
    let step = match button {
        Button::Up => Step::Up,
        Button::Down => Step::Down,
        Button::Left => Step::Left,
        Button::Right => Step::Right,
        Button::Previous => Step::Previous,
        Button::Next => Step::Next,
        _ => return None,
    };
    grid::walk(focus, count, columns, step)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::library::{Clue, Song};
    use crate::records::{Listing, Shelf};
    use crate::server::test::{Noting, song};
    use crate::track::Source;
    use crate::track::test::track;

    /// Three artists: Ada has two albums, and the others one. Each has two songs.
    fn records(albums: &[(&str, &str)]) -> Records {
        let songs = albums
            .iter()
            .zip(2000..)
            .flat_map(|((artist, album), year)| {
                [1, 2].map(|number| {
                    track(Song {
                        year: Some(year),
                        id: format!("{album} {number}"),
                        title: format!("{album} {number}"),
                        artist: Some((*artist).into()),
                        album: Some((*album).into()),
                        track: Some(number),
                        ..Song::default()
                    })
                })
            });
        let clues = albums
            .iter()
            .map(|(_, album)| Clue::Song(format!("{album} 1")));
        Records::new(songs.collect(), &clues.collect::<Vec<_>>())
    }

    const ALL: [(&str, &str); 4] = [
        ("Ada", "Dawn"),
        ("Bo", "Moon"),
        ("Ada", "Night"),
        ("Cy", "Sea"),
    ];

    fn browsing() -> Browsing {
        let mut browsing = Browsing::default();
        browsing.set_columns(3);
        browsing.renew(records(&ALL));
        browsing
    }

    fn press(browsing: &mut Browsing, buttons: &[Button]) {
        for button in buttons {
            browsing.press(*button);
        }
    }

    /// The titles of the current song, and of those after it.
    fn chosen(browsing: &mut Browsing) -> Vec<String> {
        let queue = browsing.take_chosen().unwrap_or_default();
        let songs = queue.current().into_iter().chain(queue.upcoming());
        songs.map(|track| track.song().title.clone()).collect()
    }

    #[test]
    fn the_settings_have_the_drives_where_the_listener_can_be_asked() {
        let mut browsing = Browsing::default();
        let to_drives = [Button::Up, Button::Confirm, Button::Down, Button::Confirm];
        press(&mut browsing, &to_drives);
        let nowhere = Sign::Nudge(Some(Direction::Down));
        assert_eq!(browsing.take_signs(), [nowhere, Sign::Server]);

        let mut browsing = Browsing::default();
        browsing.offer_drives(true);
        press(&mut browsing, &to_drives);
        assert_eq!(browsing.take_signs(), [Sign::Drives]);
        press(&mut browsing, &[Button::Up, Button::Confirm]);
        assert_eq!(browsing.take_signs(), [Sign::Server]);
    }

    #[test]
    fn the_updates_come_last_in_the_settings() {
        let to_updates = [Button::Up, Button::Confirm, Button::Down, Button::Confirm];
        let mut browsing = Browsing::default();
        browsing.offer_updates(true);
        press(&mut browsing, &to_updates);
        assert_eq!(browsing.take_signs(), [Sign::Updates]);

        let mut browsing = Browsing::default();
        browsing.offer_updates(true);
        browsing.offer_drives(true);
        press(&mut browsing, &to_updates);
        press(&mut browsing, &[Button::Down, Button::Confirm]);
        assert_eq!(browsing.take_signs(), [Sign::Drives, Sign::Updates]);
    }

    #[test]
    fn an_album_plays_from_its_start_or_from_a_song() {
        let mut browsing = browsing();
        press(&mut browsing, &[Button::Right, Button::Confirm]);
        assert_eq!(chosen(&mut browsing), [""; 0]);
        press(&mut browsing, &[Button::Confirm]);
        assert_eq!(chosen(&mut browsing), ["Moon 1", "Moon 2"]);
        press(
            &mut browsing,
            &[Button::Down, Button::Down, Button::Confirm],
        );
        assert_eq!(chosen(&mut browsing), ["Moon 2"]);
        press(&mut browsing, &[Button::Up, Button::Up, Button::Right]);
        press(&mut browsing, &[Button::Confirm]);
        let mut mixed = chosen(&mut browsing);
        mixed.sort_unstable();
        assert_eq!(mixed, ["Moon 1", "Moon 2"]);
        press(&mut browsing, &[Button::Back]);
        assert_eq!(browsing.leaf(), None);
        assert_eq!(browsing.take_signs(), []);
    }

    #[test]
    fn back_goes_to_the_menu_then_to_the_home_and_then_out() {
        let mut browsing = browsing();
        press(&mut browsing, &[Button::Up, Button::Right, Button::Right]);
        press(&mut browsing, &[Button::Confirm]);
        assert_eq!(
            (browsing.section(), browsing.entry()),
            (Section::Artists, None)
        );
        press(&mut browsing, &[Button::Confirm, Button::Confirm]);
        assert!(matches!(browsing.leaf(), Some(Leaf::Songs { .. })));
        press(&mut browsing, &[Button::Back, Button::Back]);
        assert_eq!((browsing.leaf(), browsing.entry()), (None, None));
        press(&mut browsing, &[Button::Back]);
        assert_eq!(browsing.entry(), Some(Entry::Page(Section::Artists)));
        press(&mut browsing, &[Button::Back]);
        assert_eq!(browsing.entry(), Some(Entry::Page(Section::Home)));
        assert_eq!(browsing.section(), Section::Home);
        assert_eq!(browsing.take_signs(), []);
        press(&mut browsing, &[Button::Back]);
        assert_eq!(browsing.take_signs(), [Sign::Leave]);
    }

    #[test]
    fn the_menu_is_above_the_first_line_of_a_grid() {
        let mut browsing = browsing();
        press(&mut browsing, &[Button::Up, Button::Right, Button::Confirm]);
        press(&mut browsing, &[Button::Right, Button::Down, Button::Down]);
        assert_eq!(browsing.grid_focus(), 3);
        let down = Sign::Nudge(direction_of(Button::Down));
        assert_eq!(browsing.take_signs(), [down]);
        press(&mut browsing, &[Button::Up, Button::Up]);
        assert_eq!(browsing.entry(), Some(Entry::Page(Section::Albums)));
        press(&mut browsing, &[Button::Down]);
        assert_eq!((browsing.entry(), browsing.grid_focus()), (None, 0));
    }

    #[test]
    fn the_album_that_plays_comes_first() {
        let mut browsing = browsing();
        press(&mut browsing, &[Button::Right]);
        for song in ["Sea 1", "Dawn 1", "Dawn 2", "Sea 2"] {
            let track = browsing.records().tracks().find(|it| it.song().id == song);
            let track = track.cloned();
            browsing.remember(&track.unwrap_or_else(|| track_of(song)));
        }
        assert_eq!(browsing.played(), ["Sea 2", "Dawn 2"]);
        assert_eq!(browsing.rows()[0].about, About::Played);
        assert_eq!(browsing.rows()[0].albums, [3, 0]);
        // The focus stays where it was.
        assert_eq!((browsing.row(), browsing.rows()[1].column), (1, 1));
        press(&mut browsing, &[Button::Back, Button::Down]);
        assert_eq!(browsing.row(), 0);
        // A drive is taken out: its songs are not forgotten.
        browsing.renew(records(&ALL[1..2]));
        assert_eq!(browsing.rows().len(), 1);
        browsing.remember(&track_of("Moon 1"));
        assert_eq!(browsing.played(), ["Moon 1", "Sea 2", "Dawn 2"]);
    }

    fn track_of(id: &str) -> Track {
        track(Song {
            id: id.into(),
            ..Song::default()
        })
    }

    #[test]
    fn the_listener_stays_on_what_is_still_there() {
        let mut browsing = browsing();
        press(
            &mut browsing,
            &[Button::Right, Button::Right, Button::Confirm],
        );
        press(&mut browsing, &[Button::Down, Button::Down]);
        browsing.renew(records(&ALL[2..]));
        let spot = Spot::Song(1);
        assert_eq!(
            browsing.leaf(),
            Some(Leaf::Songs {
                of: Of::Album(0),
                spot
            })
        );
        browsing.renew(records(&ALL[..2]));
        assert_eq!(browsing.leaf(), None);
        browsing.renew(Records::default());
        assert!(browsing.pages().is_empty() && browsing.rows().is_empty());
        press(&mut browsing, &[Button::Confirm, Button::Back]);
        assert_eq!(browsing.take_signs(), [Sign::Fill, Sign::Leave]);
        press(&mut browsing, &[Button::Up, Button::Confirm]);
        assert_eq!(browsing.leaf(), Some(Leaf::Settings));
    }

    #[test]
    fn the_focus_stays_on_its_album_when_the_artist_has_a_new_one() {
        let mut browsing = browsing();
        browsing.renew(records(&ALL[..3]));
        press(&mut browsing, &[Button::Up, Button::Right, Button::Right]);
        press(&mut browsing, &[Button::Confirm, Button::Confirm]);
        let focus = |browsing: &Browsing| match browsing.leaf() {
            Some(Leaf::Artist { focus, .. }) => Some(focus),
            _ => None,
        };
        assert_eq!(focus(&browsing), Some(0));
        // The latest comes first.
        browsing.renew(records(&[ALL[0], ALL[1], ALL[2], ("Ada", "Tide")]));
        assert_eq!(focus(&browsing), Some(1));
    }

    #[test]
    fn a_song_that_is_found_plays_with_the_rest_of_its_album() {
        let mut browsing = browsing();
        press(&mut browsing, &[Button::Up, Button::Left, Button::Confirm]);
        assert_eq!(browsing.section(), Section::Search);
        // "m".
        press(
            &mut browsing,
            &[Button::Down, Button::Down, Button::Confirm],
        );
        press(&mut browsing, &[Button::Up; 3]);
        assert_eq!(browsing.entry(), None);
        press(&mut browsing, &[Button::Right, Button::Right]);
        press(&mut browsing, &[Button::Down, Button::Confirm]);
        assert_eq!(chosen(&mut browsing), ["Moon 1", "Moon 2"]);
        press(&mut browsing, &[Button::Up, Button::Confirm]);
        assert!(matches!(
            browsing.leaf(),
            Some(Leaf::Songs {
                of: Of::Album(1),
                ..
            })
        ));
        press(&mut browsing, &[Button::Back, Button::Left, Button::Up]);
        assert_eq!(browsing.entry(), Some(Entry::Page(Section::Search)));
    }

    #[test]
    fn a_playlist_plays_from_a_song_that_it_has_twice() {
        let song = |id: &str| track_of(id);
        let server = |playlists| Shelf {
            tracks: ["Dawn 1", "Dawn 2"].map(song).into(),
            playlists,
            ..Shelf::default()
        };
        let night = || Listing {
            id: Some("night".to_owned()),
            title: Some("Night".to_owned()),
            songs: ["Dawn 2", "Dawn 1", "Dawn 2"].map(str::to_owned).into(),
        };
        let mut browsing = Browsing::default();
        browsing.renew(Records::join(&Shelf::default(), &server(Vec::new()), &[]));
        assert!(!browsing.pages().contains(&Section::Playlists));
        browsing.renew(Records::join(
            &Shelf::default(),
            &server(vec![night()]),
            &[],
        ));
        press(&mut browsing, &[Button::Up, Button::Right, Button::Right]);
        press(&mut browsing, &[Button::Confirm, Button::Confirm]);
        press(&mut browsing, &[Button::Down; 3]);
        let (of, spot) = (Of::Playlist(0), Spot::Song(2));
        assert_eq!(browsing.leaf(), Some(Leaf::Songs { of, spot }));
        browsing.renew(Records::join(
            &Shelf::default(),
            &server(vec![night()]),
            &[],
        ));
        assert_eq!(browsing.leaf(), Some(Leaf::Songs { of, spot }));
        press(&mut browsing, &[Button::Up, Button::Confirm]);
        let queue = browsing.take_chosen().unwrap_or_default();
        let songs = queue.current().into_iter().chain(queue.upcoming());
        let songs: Vec<_> = songs.map(|track| &*track.song().id).collect();
        assert_eq!(songs, ["Dawn 1", "Dawn 2"]);
        // The server is left.
        browsing.renew(Records::default());
        assert_eq!((browsing.leaf(), browsing.section()), (None, Section::Home));
    }

    #[test]
    fn the_focus_stays_on_a_song_that_a_drive_brings_too() {
        let songs = |source: &str, titles: &[&str]| Shelf {
            tracks: Vec::from_iter(titles.iter().map(|title| {
                track(Song {
                    id: format!("{source} {title}"),
                    title: (*title).to_owned(),
                    album: Some("Dawn".to_owned()),
                    album_artist: Some("Ada".to_owned()),
                    ..Song::default()
                })
            })),
            ..Shelf::default()
        };
        let server = |titles: &[&str]| Shelf {
            playlists: vec![Listing {
                id: None,
                title: None,
                songs: titles.iter().map(|it| format!("server {it}")).collect(),
            }],
            ..songs("server", &["High", "Low", "Slack"])
        };
        let mut browsing = Browsing::default();
        let all = server(&["High", "Low", "Slack"]);
        browsing.renew(Records::join(&Shelf::default(), &all, &[]));
        let of = Of::Playlist(0);
        let spot = Spot::Song(1);
        browsing.leaves.push(Leaf::Songs { of, spot });
        browsing.renew(Records::join(&songs("drive", &["Low"]), &all, &[]));
        assert_eq!(browsing.leaf(), Some(Leaf::Songs { of, spot }));
        browsing.renew(Records::join(&Shelf::default(), &all, &[]));
        assert_eq!(browsing.leaf(), Some(Leaf::Songs { of, spot }));
        // The song is taken out of the list elsewhere.
        browsing.renew(Records::join(&Shelf::default(), &server(&["High"]), &[]));
        let spot = Spot::Song(0);
        assert_eq!(browsing.leaf(), Some(Leaf::Songs { of, spot }));
    }

    fn choices(browsing: &Browsing) -> Vec<Choice> {
        let options = browsing.options();
        options.map_or_else(Vec::new, |options| options.choices().to_vec())
    }

    #[test]
    fn an_album_is_put_in_the_queue_from_where_it_is() {
        let mut browsing = browsing();
        press(&mut browsing, &[Button::Menu]);
        let all = [Choice::Next, Choice::Queue, Choice::Artist];
        assert_eq!(choices(&browsing), all);
        press(&mut browsing, &[Button::Up]);
        assert_eq!(browsing.take_signs(), [Sign::Nudge(Some(Direction::Up))]);
        press(&mut browsing, &[Button::Down, Button::Confirm]);
        let (rank, tracks) = browsing.take_added().unwrap_or((Rank::Next, Vec::new()));
        assert_eq!((rank, tracks.len()), (Rank::Last, 2));
        assert!(browsing.options().is_none() && browsing.leaf().is_none());
        press(&mut browsing, &[Button::Menu, Button::Back]);
        assert!(browsing.options().is_none() && browsing.entry().is_none());
    }

    #[test]
    fn options_lead_to_the_pages_that_are_not_open() {
        let mut browsing = browsing();
        press(&mut browsing, &[Button::Menu, Button::Up]);
        press(
            &mut browsing,
            &[Button::Down, Button::Down, Button::Confirm],
        );
        assert!(matches!(browsing.leaf(), Some(Leaf::Artist { .. })));
        press(&mut browsing, &[Button::Menu]);
        assert_eq!(choices(&browsing), [Choice::Next, Choice::Queue]);
        press(
            &mut browsing,
            &[Button::Back, Button::Confirm, Button::Down],
        );
        press(&mut browsing, &[Button::Menu]);
        // Both the artist and the album are under it.
        let list = Choice::List(true);
        assert_eq!(choices(&browsing), [Choice::Next, Choice::Queue, list]);
        press(&mut browsing, &[Button::Confirm]);
        let (rank, tracks) = browsing.take_added().unwrap_or((Rank::Last, Vec::new()));
        assert_eq!((rank, tracks.len()), (Rank::Next, 1));
    }

    #[test]
    fn what_the_server_has_can_be_copied() {
        let server = Arc::new(Noting::default());
        let records = |tracks| Records::new(tracks, &[]);
        let mut browsing = Browsing::default();
        browsing.renew(records(vec![song(&server, "a")]));
        browsing.open(Of::Album(0));
        press(&mut browsing, &[Button::Right, Button::Right]);
        assert_eq!(browsing.leaf(), at(Action::Download));
        press(&mut browsing, &[Button::Confirm]);
        let asked = browsing
            .take_asked()
            .map(|(deed, tracks)| (deed, tracks.len()));
        assert_eq!(asked, Some((Deed::Start, 1)));

        // Under the main button, with the others.
        browsing.set_upright(true);
        press(&mut browsing, &[Button::Up]);
        assert_eq!(browsing.leaf(), at(Action::Listen));
        press(&mut browsing, &[Button::Down, Button::Right]);
        assert_eq!(browsing.leaf(), at(Action::Download));

        // A drive has it too.
        browsing.renew(records(vec![track_of("a")]));
        assert_eq!(browsing.leaf(), at(Action::Listen));
        press(&mut browsing, &[Button::Down, Button::Right]);
        assert_eq!(browsing.leaf(), at(Action::More));
        assert!(!browsing.point(Target::Spot(Spot::Action(Action::Download))));
    }

    #[test]
    fn a_button_that_is_gone_is_left_on_the_pages_under_the_one_that_is_seen() {
        let of_ada = |track: Track| Song {
            artist: Some("Ada".to_owned()),
            ..track.song().clone()
        };
        let server = song(&Arc::new(Noting::default()), "a");
        let source = Source::Server(Arc::new(Noting::default()), Copies::default());
        let server = Track::new(of_ada(server), source);
        let mut browsing = Browsing::default();
        browsing.renew(Records::new(vec![server], &[]));
        browsing.open(Of::Album(0));
        press(&mut browsing, &[Button::Right, Button::Right, Button::Menu]);
        let place = choices(&browsing)
            .iter()
            .position(|it| *it == Choice::Artist);
        assert!(browsing.point(Target::Choice(place.unwrap_or_default())));
        press(&mut browsing, &[Button::Confirm]);
        assert!(matches!(browsing.leaf(), Some(Leaf::Artist { .. })));
        let drive = track(of_ada(track_of("a")));
        browsing.renew(Records::new(vec![drive], &[]));
        press(&mut browsing, &[Button::Back]);
        assert_eq!(browsing.leaf(), at(Action::Listen));
    }

    #[test]
    fn the_focus_goes_to_the_neighbour_of_a_download_that_is_removed() {
        let mut browsing = browsing();
        let show = |browsing: &mut Browsing, albums: &[&str]| {
            let songs = albums.iter().map(|album| format!("{album} 1"));
            browsing.show_downloaded(songs.collect());
        };
        let focus = |browsing: &Browsing| {
            let row = &browsing.rows()[browsing.row()];
            let album = browsing.featured().and_then(|album| album.title.clone());
            (row.about, album.unwrap_or_default())
        };
        let downloaded = |album: &str| (About::Downloaded, album.to_owned());
        browsing.remember(&track_of("Sea 1"));
        show(&mut browsing, &["Night", "Moon", "Dawn"]);
        assert!(browsing.point(Target::Card { row: 1, column: 1 }));
        show(&mut browsing, &["Night", "Dawn"]);
        assert_eq!(focus(&browsing), downloaded("Dawn"));
        show(&mut browsing, &["Night"]);
        assert_eq!(focus(&browsing), downloaded("Night"));
        show(&mut browsing, &[]);
        assert_eq!(browsing.rows()[browsing.row()].about, About::Added);

        // Without the server, its songs are gone too.
        show(&mut browsing, &["Night", "Moon", "Dawn"]);
        assert!(browsing.point(Target::Card { row: 1, column: 1 }));
        browsing.renew(records(&[ALL[0], ALL[2], ALL[3]]));
        assert_eq!(focus(&browsing), downloaded("Dawn"));
    }

    fn at(action: Action) -> Option<Leaf> {
        Some(Leaf::Songs {
            of: Of::Album(0),
            spot: Spot::Action(action),
        })
    }

    #[test]
    fn what_is_not_music_has_no_options() {
        let mut browsing = browsing();
        press(&mut browsing, &[Button::Up]);
        assert!(!browsing.has_options());
        browsing.take_signs();
        press(&mut browsing, &[Button::Menu]);
        assert_eq!(browsing.take_signs(), [Sign::Nudge(None)]);
        browsing.renew(Records::default());
        assert!(!browsing.has_options());
    }

    #[test]
    fn options_follow_the_records() {
        let mut browsing = browsing();
        press(&mut browsing, &[Button::Menu, Button::Down]);
        browsing.renew(records(&ALL));
        assert_eq!(browsing.options().map(Options::focus), Some(1));
        browsing.renew(Records::default());
        assert!(browsing.options().is_none());
    }

    #[test]
    fn a_finger_only_chooses_what_is_there() {
        let mut browsing = browsing();
        let artists = Target::Entry(Entry::Page(Section::Artists));
        assert!(!browsing.point(Target::Entry(Entry::Page(Section::Playlists))));
        assert!(!browsing.point(Target::Card { row: 0, column: 9 }));
        assert!(!browsing.point(Target::Cell(0)));
        assert!(browsing.point(artists));
        press(&mut browsing, &[Button::Confirm]);
        assert!(!browsing.point(Target::Cell(3)));
        assert!(browsing.point(Target::Cell(2)));
        press(&mut browsing, &[Button::Confirm]);
        // The menu is not seen any more.
        assert!(!browsing.point(artists));
        assert!(browsing.point(Target::Cell(0)));
        press(&mut browsing, &[Button::Confirm]);
        assert!(!browsing.point(Target::Spot(Spot::Song(2))));
        assert!(browsing.point(Target::Spot(Spot::Song(1))));
        press(&mut browsing, &[Button::Menu]);
        assert!(!browsing.point(Target::Spot(Spot::Song(0))));
        assert!(!browsing.point(Target::Choice(3)));
        assert!(browsing.point(Target::Choice(1)));
        press(&mut browsing, &[Button::Confirm]);
        assert_eq!(
            browsing.take_added().map(|(rank, _)| rank),
            Some(Rank::Last)
        );
    }

    #[test]
    fn the_last_button_of_an_album_opens_its_options() {
        let mut browsing = browsing();
        press(&mut browsing, &[Button::Confirm]);
        press(&mut browsing, &[Button::Right, Button::Right]);
        assert!(browsing.options().is_none());
        press(&mut browsing, &[Button::Confirm]);
        assert_eq!(
            browsing.options().map(|options| options.about),
            Some(Subject::Album)
        );
        assert!(browsing.take_chosen().is_none());
    }

    fn page(section: Section) -> Option<Entry> {
        Some(Entry::Page(section))
    }

    #[test]
    fn the_pages_are_under_what_they_show_in_an_upright_window() {
        let mut browsing = browsing();
        browsing.set_upright(true);
        press(&mut browsing, &[Button::Up]);
        assert_eq!(browsing.entry(), page(Section::Search));
        press(&mut browsing, &[Button::Right]);
        assert_eq!(browsing.entry(), page(Section::Search));
        press(&mut browsing, &[Button::Left]);
        assert_eq!(browsing.entry(), Some(Entry::Settings));
        press(&mut browsing, &[Button::Down]);
        assert_eq!(browsing.entry(), None);
        press(&mut browsing, &[Button::Down]);
        assert_eq!(browsing.entry(), page(Section::Home));
        press(&mut browsing, &[Button::Left, Button::Down]);
        assert_eq!(browsing.entry(), page(Section::Home));
        press(&mut browsing, &[Button::Right, Button::Confirm]);
        assert_eq!(browsing.section(), Section::Albums);
        press(&mut browsing, &[Button::Down, Button::Down]);
        assert_eq!(browsing.entry(), page(Section::Albums));
        press(&mut browsing, &[Button::Up]);
        assert_eq!((browsing.entry(), browsing.grid_focus()), (None, 3));
    }

    #[test]
    fn the_other_buttons_are_under_the_main_one_in_an_upright_window() {
        let mut browsing = browsing();
        browsing.set_upright(true);
        press(&mut browsing, &[Button::Confirm, Button::Right]);
        let spot = |browsing: &Browsing| match browsing.leaf() {
            Some(Leaf::Songs { spot, .. }) => Some(spot),
            _ => None,
        };
        assert_eq!(spot(&browsing), Some(Spot::Action(Action::Listen)));
        press(&mut browsing, &[Button::Down, Button::Left]);
        assert_eq!(spot(&browsing), Some(Spot::Action(Action::Shuffle)));
        press(&mut browsing, &[Button::Right, Button::Down]);
        assert_eq!(spot(&browsing), Some(Spot::Song(0)));
        press(&mut browsing, &[Button::Up]);
        assert_eq!(spot(&browsing), Some(Spot::Action(Action::Shuffle)));
        press(&mut browsing, &[Button::Up]);
        assert_eq!(spot(&browsing), Some(Spot::Action(Action::Listen)));
    }
}
