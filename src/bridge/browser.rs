//! The `Browser` QObject, implemented in `crate::browser`.

use std::pin::Pin;

use cxx::UniquePtr;

use crate::browser::BrowserRust;

#[cxx_qt::bridge(namespace = "hearth::cinema")]
pub mod ffi {
    // SAFETY: types from cxx-qt-lib, declared with the headers that define
    // them.
    #[namespace = ""]
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qlist.h");
        type QList_i32 = cxx_qt_lib::QList<i32>;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qmap.h");
        type QMap_QString_QVariant = cxx_qt_lib::QMap<cxx_qt_lib::QMapPair_QString_QVariant>;
    }

    // SAFETY: the enum of the other bridge, and a factory defined in
    // cpp/window.cpp with this signature, which only constructs the object.
    unsafe extern "C++" {
        include!("hearth-cinema/src/bridge/player.cxxqt.h");
        #[namespace = "hearth::Cinema"]
        type Button = crate::bridge::player::ffi::Button;
        include!("hearth-cinema/factories.h");
        #[rust_name = "new_browser"]
        fn newBrowser(setup: BrowserSetup) -> UniquePtr<Browser>;
    }

    /// The state a new `Browser` takes over.
    struct BrowserSetup {
        state: Box<BrowserRust>,
    }

    #[qml_element]
    qnamespace!("hearth::Browse");

    /// The entries of the menu, from left to right.
    #[qenum]
    #[namespace = "hearth::Browse"]
    enum Page {
        Settings,
        Search,
        Home,
        Films,
        Series,
        Tv,
        MyList,
    }

    /// What the titles of a row have in common.
    #[qenum]
    #[namespace = "hearth::Browse"]
    enum About {
        Started,
        /// Films that neither the viewer nor their companion has watched.
        Together,
        New,
        /// Those that were copied to it.
        OnConsole,
        OnDrive,
        Like,
        Genre,
        ShortFilms,
        NeverWatched,
        WatchedLongAgo,
        AllFilms,
        AllSeries,
    }

    /// What can be done with a title.
    #[qenum]
    #[namespace = "hearth::Browse"]
    enum Action {
        /// From where the viewer is.
        Play,
        Restart,
        ListEpisodes,
        /// Copies it to the console, or removes the copy.
        Download,
        /// Puts it in the list of the viewer, or takes it off.
        List,
        /// Takes it off what is under way.
        SetAside,
        Watched,
        /// Opens the menu of the rarer ones.
        More,
    }

    /// What has the focus among the episodes.
    #[qenum]
    #[namespace = "hearth::Browse"]
    enum Aim {
        Episode,
        EpisodeDownload,
        SeasonDownload,
    }

    /// Of a copy to the console.
    #[qenum]
    #[namespace = "hearth::Browse"]
    enum Download {
        Waiting,
        Copying,
        Downloaded,
        NoRoom,
        Gone,
    }

    /// Whether the server gave the episodes of the series whose page is shown.
    #[qenum]
    #[namespace = "hearth::Browse"]
    enum EpisodesRead {
        Done,
        Pending,
        Failed,
    }

    /// Where the focus is on the page of a title.
    #[qenum]
    #[namespace = "hearth::Browse"]
    enum Part {
        Actions,
        Alike,
        Seasons,
        Episodes,
    }

    /// What can be touched, by its place, and by its line where it has one.
    #[qenum]
    #[namespace = "hearth::Browse"]
    enum Spot {
        /// By its [`Page`].
        MenuEntry,
        /// A title of a row.
        TitleCard,
        /// Plays the title that the home is about, or opens its page.
        Feature,
        /// A title of the grid.
        GridCard,
        ActionButton,
        /// In the menu of the others: 0 closes it.
        FurtherAction,
        AlikeCard,
        SeasonEntry,
        /// Those of an episode are by their season.
        EpisodeCard,
        DownloadOfEpisode,
        DownloadOfSeason,
        SearchKey,
        SearchIdea,
        /// By its channel.
        GuideCell,
        SettingLine,
        ValueLine,
        /// 0 for no, and 1 for yes.
        Answer,
    }

    /// Where the focus is on the page of the search.
    #[qenum]
    #[namespace = "hearth::Browse"]
    enum SearchPart {
        Keys,
        Ideas,
        Found,
    }

    #[qenum]
    #[namespace = "hearth::Browse"]
    enum Setting {
        Voices,
        Subtitles,
        SubtitlesSize,
        NextEpisode,
        Companion,
        ConfirmButton,
        Drives,
        Updates,
    }

    /// Of the subtitles.
    #[qenum]
    #[namespace = "hearth::Browse"]
    enum Size {
        Small,
        Medium,
        Large,
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(Page, page, READ = page, NOTIFY = changed)]
        /// The entry of the menu that has the focus, -1 when a title has it.
        #[qproperty(i32, menu, READ = menu, NOTIFY = changed)]
        /// The row that has the focus, or gets it back from the menu.
        #[qproperty(i32, row, READ = row, NOTIFY = changed)]
        /// The title that has it in this row.
        #[qproperty(i32, column, READ = column, NOTIFY = changed)]
        /// How many pages of titles are opened, one from the other; the
        /// properties below are about the last one.
        #[qproperty(i32, depth, READ = depth, NOTIFY = changed)]
        #[qproperty(Part, part, READ = part, NOTIFY = changed)]
        #[qproperty(EpisodesRead, episodes_read, cxx_name = "episodesRead", READ = episodes_read, NOTIFY = changed)]
        /// The action, the title like it, the season and the episode of this
        /// season that have the focus, or get it back.
        #[qproperty(i32, action, READ = action, NOTIFY = changed)]
        /// What has the focus in the menu of the other actions, or -1.
        #[qproperty(i32, further, READ = further, NOTIFY = changed)]
        #[qproperty(i32, alike, READ = alike, NOTIFY = changed)]
        #[qproperty(i32, season, READ = season, NOTIFY = changed)]
        #[qproperty(i32, episode, READ = episode, NOTIFY = changed)]
        #[qproperty(Aim, aim, READ = aim, NOTIFY = changed)]
        /// Changes with all that the functions about the downloads tell.
        #[qproperty(i32, downloads_edition, cxx_name = "downloadsEdition", READ = downloads_edition, NOTIFY = changed)]
        /// How many copies the viewer is asked to remove, 0 when they are not,
        /// and whether the focus is on the answer that does.
        #[qproperty(i32, removing, READ = removing, NOTIFY = changed)]
        /// The options of what has the focus are open over the page: the entry
        /// that has the focus, or -1.
        #[qproperty(i32, options, READ = options, NOTIFY = changed)]
        #[qproperty(bool, has_options, cxx_name = "hasOptions", READ = has_options, NOTIFY = changed)]
        /// The viewer is asked about many episodes: 1 for those of a series, 2
        /// for those of a season.
        #[qproperty(i32, marking, READ = marking, NOTIFY = changed)]
        #[qproperty(bool, marking_watched, cxx_name = "markingWatched", READ = marking_watched, NOTIFY = changed)]
        #[qproperty(bool, marking_agreed, cxx_name = "markingAgreed", READ = marking_agreed, NOTIFY = changed)]
        #[qproperty(bool, removal_agreed, cxx_name = "removalAgreed", READ = removal_agreed, NOTIFY = changed)]
        /// The two places that the viewer is asked to choose from, on this
        /// device and on another, and the answer that has the focus.
        #[qproperty(QStringList, places, READ = places, NOTIFY = changed)]
        #[qproperty(i32, place_answer, cxx_name = "placeAnswer", READ = place_answer, NOTIFY = changed)]
        /// The viewer is asked to let the application read the drives, and
        /// whether the focus is on the answer that does.
        #[qproperty(bool, asks_for_drives, cxx_name = "asksForDrives", READ = asks_for_drives, NOTIFY = changed)]
        #[qproperty(bool, drives_agreed, cxx_name = "drivesAgreed", READ = drives_agreed, NOTIFY = changed)]
        #[qproperty(SearchPart, search_part, cxx_name = "searchPart", READ = search_part, NOTIFY = changed)]
        /// The key and the idea that have the focus, or get it back.
        #[qproperty(i32, key, READ = key, NOTIFY = changed)]
        #[qproperty(i32, idea, READ = idea, NOTIFY = changed)]
        /// The title of the grid of the page that has the focus, or gets it
        /// back.
        #[qproperty(i32, grid_place, cxx_name = "gridPlace", READ = grid_place, NOTIFY = changed)]
        /// The pages are laid out for an upright window, which the directions
        /// follow.
        #[qproperty(bool, upright, READ = is_upright, WRITE = turn, NOTIFY = changed)]
        /// There are channels to watch.
        #[qproperty(bool, has_tv, cxx_name = "hasTv", READ = has_tv, NOTIFY = changed)]
        /// The channel that has the focus, or gets it back, and what it shows
        /// at the moment that has it.
        #[qproperty(i32, channel, READ = channel, NOTIFY = changed)]
        #[qproperty(i32, programme, READ = programme, NOTIFY = changed)]
        /// Where the guide starts, where its hours on the screen start, and
        /// the time, in milliseconds as those of a `Date`.
        #[qproperty(f64, guide_start, cxx_name = "guideStart", READ = guide_start, NOTIFY = changed)]
        #[qproperty(f64, guide_from, cxx_name = "guideFrom", READ = guide_from, NOTIFY = changed)]
        #[qproperty(f64, guide_now, cxx_name = "guideNow", READ = guide_now, NOTIFY = changed)]
        /// What the channels show is being read for the first time.
        #[qproperty(bool, programmes_pending, cxx_name = "programmesPending", READ = programmes_pending, NOTIFY = changed)]
        /// The setting that has the focus, or gets it back.
        #[qproperty(i32, setting, READ = setting, NOTIFY = changed)]
        /// The list of the values of this setting is open; `value` has the
        /// focus.
        #[qproperty(bool, listing, READ = listing, NOTIFY = changed)]
        #[qproperty(i32, value, READ = value, NOTIFY = changed)]
        #[qproperty(bool, ticking, READ = ticking, NOTIFY = changed)]
        /// A film is over the titles.
        #[qproperty(bool, playing, READ = playing, NOTIFY = changed)]
        /// There is an account whose titles can be shown.
        #[qproperty(bool, linked, READ = linked, NOTIFY = changed)]
        /// The viewer is linking a server, with the `Linker`, instead.
        #[qproperty(bool, linking, READ = linking, NOTIFY = changed)]
        /// There are no titles yet, and they may still come.
        #[qproperty(bool, awaited, READ = awaited, NOTIFY = changed)]
        /// The library was never read, and cannot be.
        #[qproperty(bool, failed, READ = failed, NOTIFY = changed)]
        /// What is shown is what was read the last time.
        #[qproperty(bool, offline, READ = offline, NOTIFY = changed)]
        /// Then, only what is on the console and on the drives is shown.
        #[qproperty(bool, away, READ = is_away, NOTIFY = changed)]
        /// Changes with all that the functions below tell; 0 as long as there
        /// is no library.
        #[qproperty(i32, edition, READ = edition, NOTIFY = edition_changed)]
        type Browser = super::BrowserRust;

        fn page(self: &Browser) -> Page;
        fn menu(self: &Browser) -> i32;
        fn row(self: &Browser) -> i32;
        fn column(self: &Browser) -> i32;
        fn depth(self: &Browser) -> i32;
        fn part(self: &Browser) -> Part;
        fn episodes_read(self: &Browser) -> EpisodesRead;
        fn action(self: &Browser) -> i32;
        fn further(self: &Browser) -> i32;
        fn alike(self: &Browser) -> i32;
        fn season(self: &Browser) -> i32;
        fn episode(self: &Browser) -> i32;
        fn aim(self: &Browser) -> Aim;
        #[cxx_name = "downloadsEdition"]
        fn downloads_edition(self: &Browser) -> i32;
        fn removing(self: &Browser) -> i32;
        fn options(self: &Browser) -> i32;
        #[cxx_name = "hasOptions"]
        fn has_options(self: &Browser) -> bool;
        fn marking(self: &Browser) -> i32;
        #[cxx_name = "markingWatched"]
        fn marking_watched(self: &Browser) -> bool;
        #[cxx_name = "markingAgreed"]
        fn marking_agreed(self: &Browser) -> bool;
        #[cxx_name = "removalAgreed"]
        fn removal_agreed(self: &Browser) -> bool;
        fn places(self: &Browser) -> QStringList;
        #[cxx_name = "placeAnswer"]
        fn place_answer(self: &Browser) -> i32;
        #[cxx_name = "asksForDrives"]
        fn asks_for_drives(self: &Browser) -> bool;
        #[cxx_name = "drivesAgreed"]
        fn drives_agreed(self: &Browser) -> bool;
        #[cxx_name = "searchPart"]
        fn search_part(self: &Browser) -> SearchPart;
        fn key(self: &Browser) -> i32;
        fn idea(self: &Browser) -> i32;
        #[cxx_name = "gridPlace"]
        fn grid_place(self: &Browser) -> i32;
        fn setting(self: &Browser) -> i32;
        fn listing(self: &Browser) -> bool;
        fn value(self: &Browser) -> i32;
        fn ticking(self: &Browser) -> bool;
        fn playing(self: &Browser) -> bool;
        fn linked(self: &Browser) -> bool;
        fn linking(self: &Browser) -> bool;
        fn awaited(self: &Browser) -> bool;
        fn failed(self: &Browser) -> bool;
        fn offline(self: &Browser) -> bool;
        fn is_away(self: &Browser) -> bool;
        fn edition(self: &Browser) -> i32;

        fn is_upright(self: &Browser) -> bool;
        fn turn(self: Pin<&mut Browser>, upright: bool);

        /// Whether the page of the menu has nothing to show.
        #[qinvokable]
        #[cxx_name = "isEmpty"]
        fn is_empty(self: &Browser) -> bool;
        #[qinvokable]
        #[cxx_name = "rowCount"]
        fn row_count(self: &Browser) -> i32;
        /// `about`, how many titles it has as `count`, and the `subject` of a
        /// `Like` row, the title it starts from, or of a `Genre` one.
        #[qinvokable]
        #[cxx_name = "rowAt"]
        fn row_at(self: &Browser, row: i32) -> QMap_QString_QVariant;
        /// Where the focus comes back to in a row.
        #[qinvokable]
        #[cxx_name = "columnOf"]
        fn column_of(self: &Browser, row: i32) -> i32;
        /// `id`, `name`, `genre`, `year`, `minutes` and `synopsis`, and the
        /// addresses of the pictures `poster`, `backdrop` and `logo`, which a
        /// width in pixels must follow. What is not known is left out.
        #[qinvokable]
        #[cxx_name = "titleAt"]
        fn title_at(self: &Browser, row: i32, column: i32) -> QMap_QString_QVariant;
        /// The title that a page is about for a finger, as `titleAt`, with what is under way
        /// as `openedTitle`; `playable` when it is known what to play of it.
        #[qinvokable]
        fn feature(self: &Browser) -> QMap_QString_QVariant;
        /// Of a title of the `Started` row, its picture `still`, the `season`
        /// and `episode` numbers, the part watched as `progress`, from 0 to 1,
        /// and `minutesLeft`.
        #[qinvokable]
        #[cxx_name = "startedAt"]
        fn started_at(self: &Browser, column: i32) -> QMap_QString_QVariant;

        /// As `titleAt()` and `startedAt()`, with what to watch next, and
        /// whether it is `listed`, in the list of the viewer. Of a series,
        /// the number of its `seasons`, `episodeName` and `episodeSynopsis` too.
        #[qinvokable]
        #[cxx_name = "openedTitle"]
        fn opened_title(self: &Browser) -> QMap_QString_QVariant;
        #[qinvokable]
        #[cxx_name = "actionCount"]
        fn action_count(self: &Browser) -> i32;
        #[qinvokable]
        #[cxx_name = "actionAt"]
        fn action_at(self: &Browser, place: i32) -> Action;
        /// What the menu of the others holds, of `Action`.
        #[qinvokable]
        #[cxx_name = "furtherActions"]
        fn further_actions(self: &Browser) -> QList_i32;
        #[qinvokable]
        #[cxx_name = "alikeCount"]
        fn alike_count(self: &Browser) -> i32;
        /// As `titleAt()`.
        #[qinvokable]
        #[cxx_name = "alikeAt"]
        fn alike_at(self: &Browser, column: i32) -> QMap_QString_QVariant;
        #[qinvokable]
        #[cxx_name = "seasonCount"]
        fn season_count(self: &Browser) -> i32;
        /// Its `number`, 0 for the specials, how many episodes it has as `count`,
        /// and whether some are `downloadable`.
        #[qinvokable]
        #[cxx_name = "seasonAt"]
        fn season_at(self: &Browser, season: i32) -> QMap_QString_QVariant;
        /// `name`, `synopsis`, `minutes`, the picture `still`, the `season`,
        /// but for a special, and `episode` numbers, whether it was `watched` and
        /// is `downloadable`, and `progress` when it was stopped before its end.
        #[qinvokable]
        #[cxx_name = "episodeAt"]
        fn episode_at(self: &Browser, season: i32, episode: i32) -> QMap_QString_QVariant;
        /// How many episodes the player shows, with the one that plays.
        #[qinvokable]
        #[cxx_name = "besideCount"]
        fn beside_count(self: &Browser) -> i32;
        /// One of them, as `episodeAt()` describes it.
        #[qinvokable]
        #[cxx_name = "besideAt"]
        fn beside_at(self: &Browser, place: i32) -> QMap_QString_QVariant;

        /// Of the film whose page is shown: the `state` of its copy, its `size`
        /// in bytes and its `progress` from 0 to 1. Nothing as long as no copy
        /// was asked for.
        #[qinvokable]
        #[cxx_name = "filmDownload"]
        fn film_download(self: &Browser) -> QMap_QString_QVariant;
        /// As `filmDownload()`.
        #[qinvokable]
        #[cxx_name = "episodeDownload"]
        fn episode_download(self: &Browser, season: i32, episode: i32) -> QMap_QString_QVariant;
        /// Of all its episodes: the `state` is `Downloaded` or `Waiting`, once
        /// a copy of each was asked for.
        #[qinvokable]
        #[cxx_name = "seasonDownload"]
        fn season_download(self: &Browser, season: i32) -> QMap_QString_QVariant;

        /// What the viewer has typed.
        #[qinvokable]
        #[cxx_name = "searchText"]
        fn search_text(self: &Browser) -> QString;
        /// The keyboard of the system gives the whole text.
        #[qinvokable]
        #[cxx_name = "searchFor"]
        fn search_for(self: Pin<&mut Browser>, text: &QString);
        /// Genres to look for.
        #[qinvokable]
        fn ideas(self: &Browser) -> QStringList;

        /// The search and the list show their titles in a grid: how many the
        /// window has room for side by side.
        #[qinvokable]
        #[cxx_name = "setColumns"]
        fn set_columns(self: Pin<&mut Browser>, page: i32, columns: i32);
        /// How many titles are in the grid of the page.
        #[qinvokable]
        #[cxx_name = "gridCount"]
        fn grid_count(self: &Browser) -> i32;
        /// As `titleAt()`.
        #[qinvokable]
        #[cxx_name = "gridAt"]
        fn grid_at(self: &Browser, place: i32) -> QMap_QString_QVariant;

        #[cxx_name = "hasTv"]
        fn has_tv(self: &Browser) -> bool;
        fn channel(self: &Browser) -> i32;
        fn programme(self: &Browser) -> i32;
        #[cxx_name = "guideStart"]
        fn guide_start(self: &Browser) -> f64;
        #[cxx_name = "guideFrom"]
        fn guide_from(self: &Browser) -> f64;
        #[cxx_name = "guideNow"]
        fn guide_now(self: &Browser) -> f64;
        #[cxx_name = "programmesPending"]
        fn programmes_pending(self: &Browser) -> bool;
        /// How many milliseconds the guide has, and how many of them are on the
        /// screen.
        #[qinvokable]
        #[cxx_name = "guideLength"]
        fn guide_length(self: &Browser) -> f64;
        #[qinvokable]
        #[cxx_name = "guideShown"]
        fn guide_shown(self: &Browser) -> f64;
        #[qinvokable]
        #[cxx_name = "channelCount"]
        fn channel_count(self: &Browser) -> i32;
        /// Its `name`, its `number` and the address of its `logo`, when it has
        /// them.
        #[qinvokable]
        #[cxx_name = "channelAt"]
        fn channel_at(self: &Browser, channel: i32) -> QMap_QString_QVariant;
        #[qinvokable]
        #[cxx_name = "programmeCount"]
        fn programme_count(self: &Browser, channel: i32) -> i32;
        /// The times `from` and `until` that it takes in the guide; when it is
        /// known, its `id`, its `name`, that of its `episode`, `synopsis`, the
        /// address of its `picture` and its own `start` and `end`.
        #[qinvokable]
        #[cxx_name = "programmeAt"]
        fn programme_at(self: &Browser, channel: i32, place: i32) -> QMap_QString_QVariant;
        /// As `programmeAt()`, what a channel shows at a time, in milliseconds;
        /// nothing when it is not known.
        #[qinvokable]
        #[cxx_name = "programmeShown"]
        fn programme_shown(self: &Browser, channel: i32, time: f64) -> QMap_QString_QVariant;
        /// Moves the guide with the time, due now and then.
        #[qinvokable]
        #[cxx_name = "passTime"]
        fn pass_time(self: Pin<&mut Browser>);

        /// The `name` of the viewer, and the address of their `picture` when they
        /// have one, as those of `titleAt()`.
        #[qinvokable]
        fn viewer(self: &Browser) -> QMap_QString_QVariant;
        /// Written as in the middle of a sentence; empty when it is not known.
        #[qinvokable]
        #[cxx_name = "consoleLanguage"]
        fn console_language(self: &Browser) -> QString;
        #[qinvokable]
        #[cxx_name = "settingCount"]
        fn setting_count(self: &Browser) -> i32;
        /// Which `setting` it is, and its value: a `language`, a `size` with its
        /// `scale` beside the medium one, or `original` for the voices of the
        /// original. Nothing stands for no subtitles. `goesOn` tells whether the
        /// next episode starts by itself. The companion is a
        /// `person`, `nobody` or `someoneElse`. For the button that confirms,
        /// whether it is the one `printed` on the controller. For the drives, whether the
        /// application is `allowed` to read them.
        #[qinvokable]
        #[cxx_name = "settingAt"]
        fn setting_at(self: &Browser, row: i32) -> QMap_QString_QVariant;
        #[qinvokable]
        #[cxx_name = "valueCount"]
        fn value_count(self: &Browser) -> i32;
        /// How many values come before the others, by name.
        #[qinvokable]
        #[cxx_name = "closeValues"]
        fn close_values(self: &Browser) -> i32;
        /// As in `settingAt()`, and whether it is the `current` one.
        #[qinvokable]
        #[cxx_name = "valueAt"]
        fn value_at(self: &Browser, row: i32) -> QMap_QString_QVariant;

        #[qinvokable]
        fn press(self: Pin<&mut Browser>, button: Button);
        #[qinvokable]
        fn release(self: Pin<&mut Browser>, button: Button);
        /// A finger touched this.
        #[qinvokable]
        fn touch(self: Pin<&mut Browser>, spot: Spot, line: i32, place: i32);
        /// A finger stayed on this.
        #[qinvokable]
        fn hold(self: Pin<&mut Browser>, spot: Spot, line: i32, place: i32);
        /// What the options say of their object, below the entry that closes
        /// them: 1 for watched, 0 for not.
        #[qinvokable]
        #[cxx_name = "optionChoices"]
        fn option_choices(self: &Browser) -> QList_i32;
        /// The `name` of what the options are of, or the `season` of one.
        #[qinvokable]
        #[cxx_name = "optionAbout"]
        fn option_about(self: &Browser) -> QMap_QString_QVariant;
        /// Whether this title was watched.
        #[qinvokable]
        #[cxx_name = "isWatched"]
        fn is_watched(self: &Browser, title: &QString) -> bool;
        /// It asks to go back.
        #[qinvokable]
        #[cxx_name = "touchBack"]
        fn touch_back(self: Pin<&mut Browser>);
        /// A finger moves the hours of the guide, from this time.
        #[qinvokable]
        #[cxx_name = "scrollGuide"]
        fn scroll_guide(self: Pin<&mut Browser>, from: f64);
        /// It has let them go.
        #[qinvokable]
        #[cxx_name = "settleGuide"]
        fn settle_guide(self: Pin<&mut Browser>);
        /// Brings the programme that has the focus back, wherever it left the
        /// hours.
        #[qinvokable]
        #[cxx_name = "followGuide"]
        fn follow_guide(self: Pin<&mut Browser>);
        /// Reads the library again, once it has `failed`.
        #[qinvokable]
        #[cxx_name = "tryAgain"]
        fn try_again(self: Pin<&mut Browser>);
        /// Due on every frame while `ticking`.
        #[qinvokable]
        fn tick(self: Pin<&mut Browser>);
        /// Reads the library again from the server, due now and then.
        #[qinvokable]
        fn refresh(self: Pin<&mut Browser>);
        /// The application is seen again after a while.
        #[qinvokable]
        fn wake(self: Pin<&mut Browser>);
        /// The viewer has left the film.
        #[qinvokable]
        #[cxx_name = "comeBack"]
        fn come_back(self: Pin<&mut Browser>);

        #[qsignal]
        fn changed(self: Pin<&mut Browser>);
        #[qsignal]
        #[cxx_name = "editionChanged"]
        fn edition_changed(self: Pin<&mut Browser>);
        /// The viewer presses what has the focus, which is about to act.
        #[qsignal]
        fn confirmed(self: Pin<&mut Browser>);
        /// The viewer leaves the application.
        #[qsignal]
        fn left(self: Pin<&mut Browser>);
    }

    impl cxx_qt::Threading for Browser {}
    impl cxx_qt::Constructor<(BrowserSetup,), NewArguments = (BrowserSetup,)> for Browser {}
}

use ffi::BrowserSetup;

impl cxx_qt::Constructor<(BrowserSetup,)> for ffi::Browser {
    type BaseArguments = ();
    type InitializeArguments = ();
    type NewArguments = (BrowserSetup,);

    fn route_arguments(
        arguments: (BrowserSetup,),
    ) -> (
        Self::NewArguments,
        Self::BaseArguments,
        Self::InitializeArguments,
    ) {
        (arguments, (), ())
    }

    fn new((setup,): (BrowserSetup,)) -> BrowserRust {
        *setup.state
    }

    fn initialize(self: Pin<&mut Self>, (): ()) {}
}

/// A browser with this state, on the thread of the Qt event loop.
pub fn new(state: BrowserRust) -> UniquePtr<ffi::Browser> {
    ffi::new_browser(BrowserSetup {
        state: Box::new(state),
    })
}
