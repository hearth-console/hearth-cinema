//! The `Player` QObject, implemented in `crate::player`.

use std::pin::Pin;

use cxx::UniquePtr;

use crate::player::PlayerRust;

#[cxx_qt::bridge(namespace = "hearth::cinema")]
pub mod ffi {
    // SAFETY: types from cxx-qt-lib, declared with the headers that define
    // them.
    #[namespace = ""]
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qlist.h");
        type QList_f64 = cxx_qt_lib::QList<f64>;
        include!("cxx-qt-lib/qmap.h");
        type QMap_QString_QVariant = cxx_qt_lib::QMap<cxx_qt_lib::QMapPair_QString_QVariant>;
    }

    // SAFETY: the factory is defined in cpp/window.cpp with this
    // signature; it only constructs the object.
    unsafe extern "C++" {
        include!("hearth-cinema/factories.h");
        #[rust_name = "new_player"]
        fn newPlayer(setup: PlayerSetup) -> UniquePtr<Player>;
    }

    /// The state a new `Player` takes over.
    struct PlayerSetup {
        state: Box<PlayerRust>,
    }

    // The view's enums, reached in QML as `Cinema.<value>`; value names are
    // unique across them.
    #[qml_element]
    qnamespace!("hearth::Cinema");

    /// What has the focus over the film.
    #[qenum]
    #[namespace = "hearth::Cinema"]
    enum Control {
        NoControl,
        Bar,
        SkipIntro,
        Restart,
        Next,
        GoLive,
        Episodes,
        Channels,
        Subtitles,
        Voices,
    }

    #[qenum]
    #[namespace = "hearth::Cinema"]
    enum Button {
        Up,
        Down,
        Left,
        Right,
        Confirm,
        Back,
        /// Opens the options of what has the focus.
        Menu,
    }

    // Positions are seconds, and -1 for none. A length of 0 is not known.
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        /// Those of the controller in hand, as `Controller.ButtonLabels`.
        #[qproperty(i32, button_labels, cxx_name = "buttonLabels", READ = button_labels, NOTIFY = hand_changed)]
        /// Its right button confirms, and the bottom one goes back.
        #[qproperty(bool, confirms_right, cxx_name = "confirmsRight", READ = confirms_right, NOTIFY = hand_changed)]
        #[qproperty(QString, title, READ = title, NOTIFY = changed)]
        /// There is a picture of the film.
        #[qproperty(bool, visible, READ = visible, NOTIFY = changed)]
        /// The film stands still, for want of the picture that it is to show.
        #[qproperty(bool, waiting, READ = waiting, NOTIFY = changed)]
        #[qproperty(bool, failed, READ = failed, NOTIFY = changed)]
        /// It is what a channel shows now, without a start or an end.
        #[qproperty(bool, live, READ = live, NOTIFY = changed)]
        /// The first place that the viewer can go to, and the end of the film
        /// or where the channel is now.
        #[qproperty(f64, start, READ = start, NOTIFY = changed)]
        #[qproperty(f64, length, READ = length, NOTIFY = changed)]
        #[qproperty(f64, position, READ = position, NOTIFY = position_changed)]
        #[qproperty(f64, target, READ = target, NOTIFY = changed)]
        #[qproperty(f64, mark, READ = mark, NOTIFY = changed)]
        #[qproperty(bool, seekable, READ = seekable, NOTIFY = changed)]
        #[qproperty(bool, paused, READ = paused, NOTIFY = changed)]
        #[qproperty(bool, ticking, READ = ticking, NOTIFY = changed)]
        #[qproperty(Control, focus, READ = focus, NOTIFY = changed)]
        /// What is offered over the film while the controls are hidden:
        /// `SkipIntro` or `Next`.
        #[qproperty(Control, offer, READ = offer, NOTIFY = changed)]
        /// The focus is on going on with the film, not on the next one.
        #[qproperty(bool, declines, READ = declines, NOTIFY = changed)]
        /// The seconds before the next one starts; -1 when it waits.
        #[qproperty(i32, next_in, cxx_name = "nextIn", READ = next_in, NOTIFY = changed)]
        #[qproperty(bool, in_intro, cxx_name = "inIntro", READ = in_intro, NOTIFY = changed)]
        #[qproperty(bool, has_next, cxx_name = "hasNext", READ = has_next, NOTIFY = changed)]
        #[qproperty(QString, next_title, cxx_name = "nextTitle", READ = next_title, NOTIFY = changed)]
        /// Its picture, whose width is to be added.
        #[qproperty(QString, next_still, cxx_name = "nextStill", READ = next_still, NOTIFY = changed)]
        /// There is something to choose in their lists.
        #[qproperty(bool, has_subtitles, cxx_name = "hasSubtitles", READ = has_subtitles, NOTIFY = changed)]
        #[qproperty(bool, has_voices, cxx_name = "hasVoices", READ = has_voices, NOTIFY = changed)]
        /// The video is an episode of a series that has others.
        #[qproperty(bool, has_episodes, cxx_name = "hasEpisodes", READ = has_episodes, NOTIFY = changed)]
        /// The place of the episode or of the channel that plays, and of the one
        /// that has the focus while their row is open.
        #[qproperty(i32, current, READ = current, NOTIFY = changed)]
        #[qproperty(i32, chosen, READ = chosen, NOTIFY = changed)]
        /// Whose list is open.
        #[qproperty(Control, list, READ = list, NOTIFY = changed)]
        /// The list was opened from another, where back goes.
        #[qproperty(bool, second_list, cxx_name = "secondList", READ = second_list, NOTIFY = changed)]
        #[qproperty(i32, list_row, cxx_name = "listRow", READ = list_row, NOTIFY = changed)]
        #[qproperty(i32, list_count, cxx_name = "listCount", READ = list_count, NOTIFY = changed)]
        /// The name of the language that the viewer likes, when the film does
        /// not speak it.
        #[qproperty(QString, missing_voices, cxx_name = "missingVoices", READ = missing_voices, NOTIFY = changed)]
        #[qproperty(QList_f64, scenes, READ = scenes, NOTIFY = changed)]
        #[qproperty(i32, thumbnail_count, cxx_name = "thumbnailCount", READ = thumbnail_count, NOTIFY = changed)]
        type Player = super::PlayerRust;

        #[cxx_name = "buttonLabels"]
        fn button_labels(self: &Player) -> i32;
        #[cxx_name = "confirmsRight"]
        fn confirms_right(self: &Player) -> bool;
        fn title(self: &Player) -> QString;
        fn visible(self: &Player) -> bool;
        fn waiting(self: &Player) -> bool;
        fn failed(self: &Player) -> bool;
        fn live(self: &Player) -> bool;
        fn start(self: &Player) -> f64;
        fn length(self: &Player) -> f64;
        fn position(self: &Player) -> f64;
        fn target(self: &Player) -> f64;
        fn mark(self: &Player) -> f64;
        fn seekable(self: &Player) -> bool;
        fn paused(self: &Player) -> bool;
        #[cxx_name = "isPlaying"]
        fn is_playing(self: &Player) -> bool;
        fn ticking(self: &Player) -> bool;
        fn focus(self: &Player) -> Control;
        fn offer(self: &Player) -> Control;
        fn declines(self: &Player) -> bool;
        #[cxx_name = "nextIn"]
        fn next_in(self: &Player) -> i32;
        #[cxx_name = "inIntro"]
        fn in_intro(self: &Player) -> bool;
        #[cxx_name = "hasNext"]
        fn has_next(self: &Player) -> bool;
        #[cxx_name = "nextTitle"]
        fn next_title(self: &Player) -> QString;
        #[cxx_name = "nextStill"]
        fn next_still(self: &Player) -> QString;
        #[cxx_name = "hasEpisodes"]
        fn has_episodes(self: &Player) -> bool;
        fn current(self: &Player) -> i32;
        fn chosen(self: &Player) -> i32;
        #[cxx_name = "hasSubtitles"]
        fn has_subtitles(self: &Player) -> bool;
        #[cxx_name = "hasVoices"]
        fn has_voices(self: &Player) -> bool;
        fn list(self: &Player) -> Control;
        #[cxx_name = "secondList"]
        fn second_list(self: &Player) -> bool;
        #[cxx_name = "listRow"]
        fn list_row(self: &Player) -> i32;
        #[cxx_name = "listCount"]
        fn list_count(self: &Player) -> i32;
        #[cxx_name = "missingVoices"]
        fn missing_voices(self: &Player) -> QString;
        fn scenes(self: &Player) -> QList_f64;
        #[cxx_name = "thumbnailCount"]
        fn thumbnail_count(self: &Player) -> i32;

        /// A line of the open list: whether it is `current`, and `allLanguages`,
        /// `second` with its `language`, `clearVoices`, or a track with its `language`, its `title` when the rest does not
        /// tell it from another, `original`, `impaired`, `commentary` and
        /// `channels`. `chosen` tells that `second` or `clearVoices` is on. The
        /// line without any of these hides the subtitles, or the second ones
        /// with `noSecond`.
        #[qinvokable]
        #[cxx_name = "listRowAt"]
        fn list_row_at(self: &Player, row: i32) -> QMap_QString_QVariant;
        #[qinvokable]
        #[cxx_name = "thumbnailAt"]
        fn thumbnail_at(self: &Player, position: f64) -> i32;
        #[qinvokable]
        #[cxx_name = "hasThumbnail"]
        fn has_thumbnail(self: &Player, index: i32) -> bool;
        /// The scene at a position, from 1; 0 in a film without scenes.
        #[qinvokable]
        #[cxx_name = "sceneAt"]
        fn scene_at(self: &Player, position: f64) -> i32;
        /// How far a position is behind what the channel shows now; 0 when it is
        /// live.
        #[qinvokable]
        fn behind(self: &Player, position: f64) -> f64;
        /// A position or a length as a clock shows it.
        #[qinvokable]
        fn clock(self: &Player, seconds: f64) -> QString;

        /// Whether films can be drawn in the window.
        #[qinvokable]
        #[cxx_name = "setDrawable"]
        fn set_drawable(self: Pin<&mut Player>, drawable: bool);
        #[qinvokable]
        fn press(self: Pin<&mut Player>, button: Button);
        #[qinvokable]
        fn release(self: Pin<&mut Player>, button: Button);
        /// A finger touched nothing but the film.
        #[qinvokable]
        #[cxx_name = "touchFilm"]
        fn touch_film(self: Pin<&mut Player>);
        /// It touched a control, or what is offered in place of them.
        #[qinvokable]
        #[cxx_name = "touchControl"]
        fn touch_control(self: Pin<&mut Player>, control: Control);
        /// It is on the bar, at this position, until `leaveBar` or `cancelBar`.
        #[qinvokable]
        #[cxx_name = "touchBar"]
        fn touch_bar(self: Pin<&mut Player>, position: f64);
        #[qinvokable]
        #[cxx_name = "leaveBar"]
        fn leave_bar(self: Pin<&mut Player>);
        /// The system took it.
        #[qinvokable]
        #[cxx_name = "cancelBar"]
        fn cancel_bar(self: Pin<&mut Player>);
        /// It scrolls the open list or row, which stays open.
        #[qinvokable]
        #[cxx_name = "touchList"]
        fn touch_list(self: Pin<&mut Player>);
        /// It chooses a line of the open list, or a card of the open row.
        #[qinvokable]
        #[cxx_name = "touchPlace"]
        fn touch_place(self: Pin<&mut Player>, place: i32);
        /// It chooses to go on with the film in place of the next one.
        #[qinvokable]
        fn decline(self: Pin<&mut Player>);
        #[qinvokable]
        #[cxx_name = "touchBack"]
        fn touch_back(self: Pin<&mut Player>);
        /// The system shows something else: the film waits.
        #[qinvokable]
        fn suspend(self: Pin<&mut Player>);
        /// Due on every frame while `ticking`.
        #[qinvokable]
        fn tick(self: Pin<&mut Player>);

        #[qsignal]
        #[cxx_name = "handChanged"]
        fn hand_changed(self: Pin<&mut Player>);
        #[qsignal]
        fn changed(self: Pin<&mut Player>);
        #[qsignal]
        #[cxx_name = "positionChanged"]
        fn position_changed(self: Pin<&mut Player>);
        #[qsignal]
        #[cxx_name = "thumbnailMade"]
        fn thumbnail_made(self: Pin<&mut Player>, index: i32);
        /// The viewer leaves the film.
        #[qsignal]
        fn left(self: Pin<&mut Player>);
    }

    impl cxx_qt::Threading for Player {}
    impl cxx_qt::Constructor<(PlayerSetup,), NewArguments = (PlayerSetup,)> for Player {}
}

use ffi::PlayerSetup;

impl cxx_qt::Constructor<(PlayerSetup,)> for ffi::Player {
    type BaseArguments = ();
    type InitializeArguments = ();
    type NewArguments = (PlayerSetup,);

    fn route_arguments(
        arguments: (PlayerSetup,),
    ) -> (
        Self::NewArguments,
        Self::BaseArguments,
        Self::InitializeArguments,
    ) {
        (arguments, (), ())
    }

    fn new((setup,): (PlayerSetup,)) -> PlayerRust {
        *setup.state
    }

    fn initialize(self: Pin<&mut Self>, (): ()) {
        self.follow_films();
    }
}

/// A player with this state, on the thread of the Qt event loop.
pub fn new(state: PlayerRust) -> UniquePtr<ffi::Player> {
    ffi::new_player(PlayerSetup {
        state: Box::new(state),
    })
}
