//! How the view is told what there is to play. The places of the albums and of the
//! artists are those of the records.

use std::pin::Pin;
use std::time::Duration;

use cxx_qt::CxxQtType;
use hearth_kit_ui::described::{Describe, Described, number};

use super::music::ffi::{self, Music};
use super::music::{cover_of, index_or_none};
use crate::browsing::{About, Action, Browsing, Entry, Leaf, Of, Section, Setting, Spot};
use crate::downloads::Progress;
use crate::library::Album;
use crate::track::Track;

fn section(section: Section) -> ffi::Section {
    match section {
        Section::Home => ffi::Section::Home,
        Section::Albums => ffi::Section::Albums,
        Section::Artists => ffi::Section::Artists,
        Section::Playlists => ffi::Section::Playlists,
        Section::Search => ffi::Section::Search,
    }
}

fn setting(setting: Setting) -> ffi::Setting {
    match setting {
        Setting::Server => ffi::Setting::Server,
        Setting::Drives => ffi::Setting::Drives,
        Setting::Updates => ffi::Setting::Updates,
    }
}

/// Its `title`, unless its songs are outside any album, its `artist`, or whether it
/// has `several`, its `year` and its `cover`; how many songs it has (`count`), and its `length` in seconds;
/// whether it was `downloaded` from the server.
fn described(browsing: &Browsing, album: Option<&Album>) -> Described {
    let Some(album) = album else {
        return Described::default();
    };
    let cover = browsing.records().face_of(album).map(cover_of);
    let tracks = browsing.records().tracks_of(album);
    let year = album.year.map(|year| year.to_string());
    Described::default()
        .text_if("title", album.title.as_deref())
        .text_if("artist", album.artist.as_deref())
        .text_if("year", year.as_deref())
        .text_if("cover", cover.as_deref())
        .number("count", album.songs.len())
        .with("several", &album.has_several_artists)
        .with("downloaded", &browsing.are_downloaded(&tracks))
        .with("length", &album.length.as_secs_f64())
}

impl Music {
    fn browsing(&self) -> &Browsing {
        &self.rust().stage.browsing
    }

    fn album(&self, place: Option<usize>) -> Described {
        let albums = self.browsing().records().albums();
        described(self.browsing(), place.and_then(|place| albums.get(place)))
    }

    /// The page of the menu (`section`) and how many there are beside the search
    /// (`pages`); whether the focus is in the menu (`inMenu`), on the entry of a page
    /// (`entry`, or -1) or on that of the settings (`onSettings`); how many `rows` the
    /// home has, the `row` that has the focus, and the album that it tells about
    /// (`featured`); how many `albums`, `artists` and `playlists` there are, and the one
    /// of the grid that has the focus (`focus`); whether what has the focus has options
    /// (`hasOptions`); what stands over the page (`leaf`), how many do (`depth`), its
    /// `artist`, with the `card` that has the focus, `album` or `playlist`, and on the
    /// page of songs, the `spot` and the
    /// `song` that have the focus, whether the server has some of them
    /// (`downloadable`), how far they are, a `Browse.Progress` (`state`), and from 0 to 1
    /// (`progress`); among the settings, the `setting` that has it,
    /// whether the drives are one of them (`offersDrives`), and whether the application
    /// may read them (`mayReadDrives`).
    pub fn browse(&self) -> Described {
        let browsing = self.browsing();
        let entry = match browsing.entry() {
            Some(Entry::Page(page)) => section(page).repr,
            Some(Entry::Settings) | None => -1,
        };
        let records = browsing.records();
        let told = Described::default()
            .with("section", &section(browsing.section()).repr)
            .with("inMenu", &browsing.entry().is_some())
            .with("entry", &entry)
            .with("onSettings", &(browsing.entry() == Some(Entry::Settings)))
            .number("pages", browsing.pages().len().saturating_sub(1))
            .number("rows", browsing.rows().len())
            .number("row", browsing.row())
            .with("featured", &described(browsing, browsing.featured()))
            .number("albums", records.albums().len())
            .number("artists", records.artists().len())
            .number("playlists", records.playlists().len())
            .number("focus", browsing.grid_focus())
            .number("depth", browsing.depth())
            .with("hasOptions", &browsing.has_options());
        match browsing.leaf() {
            None => told.with("leaf", &ffi::Leaf::Nothing.repr),
            Some(Leaf::Settings) => {
                let stage = &self.rust().stage;
                told.with("leaf", &ffi::Leaf::Settings.repr)
                    .with("setting", &setting(browsing.setting()).repr)
                    .with("offersDrives", &stage.may_read_drives().is_some())
                    .with("offersUpdates", &stage.offers_updates())
                    .with("mayReadDrives", &(stage.may_read_drives() == Some(true)))
            }
            Some(Leaf::Artist { artist, focus }) => told
                .with("leaf", &ffi::Leaf::Artist.repr)
                .number("artist", artist)
                .number("card", focus),
            Some(Leaf::Songs { of, spot }) => {
                let (spot, song) = match spot {
                    Spot::Action(Action::Listen) => (ffi::Spot::Listen, None),
                    Spot::Action(Action::Shuffle) => (ffi::Spot::Shuffle, None),
                    Spot::Action(Action::Download) => (ffi::Spot::Download, None),
                    Spot::Action(Action::More) => (ffi::Spot::More, None),
                    Spot::Song(song) => (ffi::Spot::Song, Some(song)),
                };
                let told = match of {
                    Of::Album(album) => told
                        .with("leaf", &ffi::Leaf::Album.repr)
                        .number("album", album),
                    Of::Playlist(playlist) => told
                        .with("leaf", &ffi::Leaf::Playlist.repr)
                        .number("playlist", playlist),
                };
                let (state, progress) = match browsing.progress_of(of) {
                    None => (ffi::Progress::Absent, 0.0),
                    Some(Progress::Waiting) => (ffi::Progress::Waiting, 0.0),
                    Some(Progress::Copying(progress)) => (ffi::Progress::Copying, progress),
                    Some(Progress::Done) => (ffi::Progress::Done, 1.0),
                    Some(Progress::NoRoom) => (ffi::Progress::NoRoom, 0.0),
                    Some(Progress::Refused) => (ffi::Progress::Refused, 0.0),
                    Some(Progress::Gone) => (ffi::Progress::Gone, 0.0),
                };
                told.with("spot", &spot.repr)
                    .with("song", &index_or_none(song))
                    .with("downloadable", &browsing.has_download(of))
                    .with("state", &state.repr)
                    .with("progress", &progress)
            }
        }
    }

    pub fn row_at(&self, row: i32) -> Described {
        let row = usize::try_from(row).ok();
        let Some(row) = row.and_then(|row| self.browsing().rows().get(row)) else {
            return Described::default();
        };
        let about = match row.about {
            About::Played => ffi::About::Played,
            About::Downloaded => ffi::About::Downloaded,
            About::Added => ffi::About::Added,
        };
        Described::default()
            .with("about", &about.repr)
            .number("count", row.albums.len())
    }

    pub fn column_of(&self, row: i32) -> i32 {
        let row = usize::try_from(row).ok();
        let row = row.and_then(|row| self.browsing().rows().get(row));
        number(row.map_or(0, |row| row.column))
    }

    pub fn card_at(&self, row: i32, column: i32) -> Described {
        let place = || {
            let row = self.browsing().rows().get(usize::try_from(row).ok()?)?;
            row.albums.get(usize::try_from(column).ok()?).copied()
        };
        self.album(place())
    }

    pub fn album_at(&self, place: i32) -> Described {
        self.album(usize::try_from(place).ok())
    }

    /// Its `name`, the `cover` of its latest album, how many it has (`count`), and
    /// whether they were all `downloaded` from the server.
    pub fn artist_at(&self, place: i32) -> Described {
        let browsing = self.browsing();
        let records = browsing.records();
        let place = usize::try_from(place).ok();
        let Some(artist) = place.and_then(|place| records.artists().get(place)) else {
            return Described::default();
        };
        let albums = artist.albums.iter();
        let albums = albums.filter_map(|&album| records.albums().get(album));
        let tracks: Vec<_> = albums.flat_map(|album| records.tracks_of(album)).collect();
        let latest = artist.albums.first();
        let latest = latest.and_then(|&latest| records.albums().get(latest));
        let cover = latest
            .and_then(|album| records.face_of(album))
            .map(cover_of);
        Described::default()
            .text("name", &artist.name)
            .text_if("cover", cover.as_deref())
            .number("count", artist.albums.len())
            .with("downloaded", &browsing.are_downloaded(&tracks))
    }

    pub fn album_of(&self, artist: i32, index: i32) -> Described {
        let place = || {
            let artists = self.browsing().records().artists();
            let artist = artists.get(usize::try_from(artist).ok()?)?;
            artist.albums.get(usize::try_from(index).ok()?).copied()
        };
        self.album(place())
    }

    /// Its `title`, its `artist` when the album has several, its `number` in the
    /// album, its `length` in seconds, whether it is the one that plays (`playing`), and
    /// whether it was `downloaded` from the server.
    pub fn song_of(&self, album: i32, index: i32) -> Described {
        let find = || {
            let albums = self.browsing().records().albums();
            let album = albums.get(usize::try_from(album).ok()?)?;
            Some((album, album.songs.get(usize::try_from(index).ok()?)?))
        };
        let Some((album, song)) = find() else {
            return Described::default();
        };
        let artist = song.artist.as_deref();
        let artist = artist.filter(|_| song.artist != album.artist);
        let number = song.track.map(|number| number.to_string());
        let playing = self.rust().stage.playing.song();
        let is_playing = playing.is_some_and(|track| track.song().id == song.id);
        Described::default()
            .text("title", &song.title)
            .text_if("artist", artist)
            .text_if("number", number.as_deref())
            .with("length", &song.length.as_secs_f64())
            .with("playing", &is_playing)
            .with("downloaded", &self.browsing().is_downloaded(&song.id))
    }

    /// Its `title`, unless it is the list of the listener; the `covers` of its first
    /// albums; how many songs it has (`count`), its `length` in seconds, and whether they
    /// were all `downloaded` from the server.
    pub fn playlist_at(&self, place: i32) -> Described {
        let records = self.browsing().records();
        let place = usize::try_from(place).ok();
        let Some(playlist) = place.and_then(|place| records.playlists().get(place)) else {
            return Described::default();
        };
        let covers: Vec<_> = playlist.faces.iter().map(cover_of).collect();
        let songs = playlist.tracks.iter().map(Track::song);
        let length: Duration = songs.map(|song| song.length).sum();
        Described::default()
            .text_if("title", playlist.title.as_deref())
            .texts("covers", &covers)
            .number("count", playlist.tracks.len())
            .with(
                "downloaded",
                &self.browsing().are_downloaded(&playlist.tracks),
            )
            .with("length", &length.as_secs_f64())
    }

    /// Its `title`, its `artist`, its `album` and the `cover` of that; its `length` in
    /// seconds, whether it is the one that plays (`playing`), and whether it was
    /// `downloaded` from the server.
    pub fn listed_at(&self, playlist: i32, index: i32) -> Described {
        let records = self.browsing().records();
        let find = || {
            let playlist = records.playlists().get(usize::try_from(playlist).ok()?)?;
            playlist.tracks.get(usize::try_from(index).ok()?)
        };
        let Some(track) = find() else {
            return Described::default();
        };
        let song = track.song();
        let cover = records.face_of_song(song).map(cover_of);
        let playing = self.rust().stage.playing.song();
        Described::default()
            .text("title", &song.title)
            .text_if("artist", song.artist.as_deref())
            .text_if("album", song.album.as_deref())
            .text_if("cover", cover.as_deref())
            .with("length", &song.length.as_secs_f64())
            .with(
                "playing",
                &playing.is_some_and(|it| it.song().id == song.id),
            )
            .with("downloaded", &self.browsing().is_downloaded(&song.id))
    }

    pub fn set_columns(self: Pin<&mut Self>, columns: i32) {
        let columns = usize::try_from(columns).unwrap_or(1);
        self.rust_mut().stage.browsing.set_columns(columns);
    }

    pub fn set_upright(self: Pin<&mut Self>, is_upright: bool) {
        self.rust_mut().stage.browsing.set_upright(is_upright);
    }
}
