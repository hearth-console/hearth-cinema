//! The `Reader` QObject, whose state is a [`Table`].

use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;

use cxx::UniquePtr;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use hearth_controller::buttons::{Button, Device};
use hearth_controller::labels::Labels;
use hearth_controller::{Change, Heard};
use hearth_design::bridge::ffi::{ButtonLabels, Direction as DesignDirection};
use hearth_design::navigation::Direction;
use hearth_design::text_entry::{HardwareKey, Input, TextEntryView, TouchPhase, char_index};
use hearth_kit_ui::keyboard::retype;
use hearth_kit_ui::touch;

use crate::bridge::view;
use crate::table::{Outcome, Table};
use hearth_reader_core::gallery::{Gallery, Limits};
use hearth_reader_core::reading::{Paged, Reading};
use hearth_reader_core::state::{Dialog, Page, Sign, State, Unreadable};

#[cxx_qt::bridge(namespace = "hearth::reader")]
pub mod ffi {
    // SAFETY: types from cxx-qt-lib, declared with the headers that define
    // them.
    #[namespace = ""]
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qmap.h");
        type QMap_QString_QVariant = cxx_qt_lib::QMap<cxx_qt_lib::QMapPair_QString_QVariant>;
    }

    // SAFETY: a QObject of `Hearth.Design`, declared with its header.
    #[namespace = "hearth"]
    unsafe extern "C++" {
        include!("hearth-design/src/text_entry_bridge.cxxqt.h");
        type TextEntryView = hearth_design::text_entry::TextEntryView;
    }

    // SAFETY: the factory is defined in cpp/window.cpp with this signature; it
    // only constructs the object.
    unsafe extern "C++" {
        include!("hearth-reader/window.h");
        #[rust_name = "new_reader"]
        fn newReader(setup: ReaderSetup) -> UniquePtr<Reader>;
    }

    /// The state a new `Reader` takes over.
    struct ReaderSetup {
        state: Box<ReaderRust>,
    }

    // The enums of the view, reached in QML as `Reading.<value>`; the names of
    // the values are unique across them.
    #[qml_element]
    qnamespace!("hearth::Reading");

    #[qenum]
    #[namespace = "hearth::Reading"]
    enum Page {
        Home,
        Library,
        Settings,
    }

    /// What stands over the page.
    #[qenum]
    #[namespace = "hearth::Reading"]
    enum Over {
        NothingOver,
        Quitting,
        /// What can be done with a server.
        OfServer,
        SigningOut,
        Replacing,
        AskingForDrives,
        /// What can be done with a book.
        OfBook,
        RemovingSeries,
        RemovingBook,
        /// From where to go on with a book, among the `places`.
        ChoosingPlace,
        Damaged,
        Unsupported,
        Refused,
        Unreachable,
        Failed,
    }

    /// Those that a key can stand for.
    #[qenum]
    #[namespace = "hearth::Reading"]
    enum Button {
        Up,
        Down,
        Left,
        Right,
        Confirm,
        Back,
        Action,
        Menu,
        Previous,
        Next,
        Smaller,
        Larger,
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(i32, button_labels, cxx_name = "buttonLabels", READ = button_labels, NOTIFY = hand_changed)]
        #[qproperty(bool, confirms_right, cxx_name = "confirmsRight", READ = confirms_right, NOTIFY = hand_changed)]
        /// The page of the menu that is open.
        #[qproperty(Page, root, READ = root, NOTIFY = changed)]
        /// The one that is seen over it, if there is one, by its kind and how many
        /// there are.
        #[qproperty(QString, above, READ = above, NOTIFY = changed)]
        #[qproperty(Over, over, READ = over, NOTIFY = changed)]
        /// The button of the dialog that has the focus.
        #[qproperty(i32, over_focus, cxx_name = "overFocus", READ = over_focus, NOTIFY = changed)]
        /// A book is about to be read.
        #[qproperty(bool, opening, READ = opening, NOTIFY = changed)]
        /// Changes with what the cards that are there show: those of the home, and those
        /// of the other pages.
        #[qproperty(i32, home_edition, cxx_name = "homeEdition", READ, NOTIFY)]
        #[qproperty(i32, edition, READ, NOTIFY)]
        /// What each page draws, as `src/bridge/view.rs` describes it.
        #[qproperty(QMap_QString_QVariant, menu, READ, NOTIFY)]
        #[qproperty(QMap_QString_QVariant, home, READ, NOTIFY)]
        #[qproperty(QMap_QString_QVariant, featured, READ, NOTIFY)]
        #[qproperty(QMap_QString_QVariant, library, READ, NOTIFY)]
        #[qproperty(QMap_QString_QVariant, grid, READ, NOTIFY)]
        #[qproperty(QMap_QString_QVariant, series, READ, NOTIFY)]
        #[qproperty(QMap_QString_QVariant, reading, READ, NOTIFY)]
        #[qproperty(QMap_QString_QVariant, settings, READ, NOTIFY)]
        #[qproperty(QMap_QString_QVariant, servers, READ, NOTIFY)]
        #[qproperty(QMap_QString_QVariant, asking, READ, NOTIFY)]
        /// The two places that the dialog is about.
        #[qproperty(QMap_QString_QVariant, places, READ, NOTIFY)]
        #[qproperty(*mut TextEntryView, text_entry, cxx_name = "textEntry", READ = text_entry, CONSTANT)]
        /// What the reader presses goes to the on-screen keyboard.
        #[qproperty(bool, typing, READ = typing, NOTIFY = changed)]
        /// What is held repeats: the view calls `tick()` at each
        /// frame.
        #[qproperty(bool, ticking, READ = ticking, NOTIFY = ticking_changed)]
        type Reader = super::ReaderRust;

        #[cxx_name = "buttonLabels"]
        fn button_labels(self: &Reader) -> i32;
        #[cxx_name = "confirmsRight"]
        fn confirms_right(self: &Reader) -> bool;
        fn root(self: &Reader) -> Page;
        fn above(self: &Reader) -> QString;
        /// Whether the pages of a book are seen.
        #[cxx_name = "isRead"]
        fn is_read(self: &Reader) -> bool;
        fn over(self: &Reader) -> Over;
        #[cxx_name = "overFocus"]
        fn over_focus(self: &Reader) -> i32;
        fn opening(self: &Reader) -> bool;
        #[cxx_name = "textEntry"]
        fn text_entry(self: &Reader) -> *mut TextEntryView;
        fn typing(self: &Reader) -> bool;
        fn ticking(self: &Reader) -> bool;

        // Each thing of a list, by its index.
        #[qinvokable]
        #[cxx_name = "homeTopAt"]
        fn home_top_at(self: &Reader, top: i32) -> QMap_QString_QVariant;
        #[qinvokable]
        #[cxx_name = "homeRowAt"]
        fn home_row_at(self: &Reader, row: i32) -> QMap_QString_QVariant;
        #[qinvokable]
        #[cxx_name = "homeCardAt"]
        fn home_card_at(self: &Reader, row: i32, column: i32) -> QMap_QString_QVariant;
        #[qinvokable]
        #[cxx_name = "gridCardAt"]
        fn grid_card_at(self: &Reader, place: i32, index: i32) -> QMap_QString_QVariant;
        #[qinvokable]
        #[cxx_name = "bookAt"]
        fn book_at(self: &Reader, index: i32) -> QMap_QString_QVariant;
        #[qinvokable]
        #[cxx_name = "spreadAt"]
        fn spread_at(self: &Reader, index: i32) -> QMap_QString_QVariant;
        /// An entry of the contents of a novel.
        #[qinvokable]
        #[cxx_name = "entryAt"]
        fn entry_at(self: &Reader, index: i32) -> QMap_QString_QVariant;
        /// The number of the page at a place on the slider of a novel.
        #[qinvokable]
        #[cxx_name = "pageAt"]
        fn page_at(self: &Reader, place: i32) -> i32;
        #[qinvokable]
        #[cxx_name = "stripPageAt"]
        fn strip_page_at(self: &Reader, index: i32) -> QMap_QString_QVariant;

        /// The key of a keyboard that stands for a button.
        #[qinvokable]
        fn press(self: Pin<&mut Reader>, button: Button);
        #[qinvokable]
        fn release(self: Pin<&mut Reader>, button: Button);
        /// A key of a keyboard, as `Qt::Key` numbers it, and what it types.
        #[qinvokable]
        #[cxx_name = "typeKey"]
        fn type_key(self: Pin<&mut Reader>, key: i32, text: &QString, pressed: bool);
        /// A finger on the on-screen keyboard, whose sides are 0 and 1.
        #[qinvokable]
        #[cxx_name = "touchKeyboard"]
        fn touch_keyboard(self: Pin<&mut Reader>, finger: i32, phase: i32, x: f64, y: f64);
        /// A finger on the text, at this position.
        #[qinvokable]
        #[cxx_name = "placeCaret"]
        fn place_caret(self: Pin<&mut Reader>, position: i32);
        /// The keyboard of the system gives the whole text.
        #[qinvokable]
        fn retype(self: Pin<&mut Reader>, text: &QString);
        #[qinvokable]
        #[cxx_name = "acceptTyping"]
        fn accept_typing(self: Pin<&mut Reader>);
        #[qinvokable]
        #[cxx_name = "cancelTyping"]
        fn cancel_typing(self: Pin<&mut Reader>);
        /// The window lost the focus: no key tells any more that it is up.
        #[qinvokable]
        #[cxx_name = "letKeysGo"]
        fn let_keys_go(self: Pin<&mut Reader>);
        #[qinvokable]
        fn tick(self: Pin<&mut Reader>);

        /// A finger touched a card or a button. On the page of a series, the row 0
        /// is that of the buttons.
        #[qinvokable]
        fn choose(self: Pin<&mut Reader>, row: i32, column: i32);
        /// A finger touched an entry of the menu.
        #[qinvokable]
        #[cxx_name = "chooseTop"]
        fn choose_top(self: Pin<&mut Reader>, top: i32);
        /// A finger stayed on a book.
        #[qinvokable]
        #[cxx_name = "chooseLong"]
        fn choose_long(self: Pin<&mut Reader>, column: i32);
        #[qinvokable]
        #[cxx_name = "goBack"]
        fn go_back(self: Pin<&mut Reader>);
        /// A finger asks to quit, among the settings.
        #[qinvokable]
        fn quit(self: Pin<&mut Reader>);

        // A finger on the pages.
        #[qinvokable]
        #[cxx_name = "goAside"]
        fn go_aside(self: Pin<&mut Reader>, right: bool);
        #[qinvokable]
        #[cxx_name = "turnPage"]
        fn turn_page(self: Pin<&mut Reader>, forward: bool);
        #[qinvokable]
        #[cxx_name = "toggleControls"]
        fn toggle_controls(self: Pin<&mut Reader>);
        /// Enlarges the pages around this point.
        #[qinvokable]
        #[cxx_name = "zoomAt"]
        fn zoom_at(self: Pin<&mut Reader>, zoom: f64, x: f64, y: f64);
        #[qinvokable]
        fn drag(self: Pin<&mut Reader>, x: f64, y: f64);
        #[qinvokable]
        #[cxx_name = "seekTo"]
        fn seek_to(self: Pin<&mut Reader>, spread: i32);
        #[qinvokable]
        #[cxx_name = "comeBack"]
        fn come_back(self: Pin<&mut Reader>);

        /// This page is at the middle of the strip.
        #[qinvokable]
        fn see(self: Pin<&mut Reader>, page: i32);
        /// The reader goes on from the end of the strip.
        #[qinvokable]
        fn end(self: Pin<&mut Reader>);

        /// The view has this size, and so many pixels in each of its own.
        #[qinvokable]
        fn resize(self: Pin<&mut Reader>, width: f64, height: f64, density: f64);

        /// How many cards the page that is seen has side by side.
        #[qinvokable]
        #[cxx_name = "setColumns"]
        fn set_columns(self: Pin<&mut Reader>, columns: i32);

        /// A finger chooses a series that is this far down the grid.
        #[qinvokable]
        #[cxx_name = "leaveAt"]
        fn leave_at(self: Pin<&mut Reader>, at: f64);

        /// The focus has not moved for a while.
        #[qinvokable]
        fn rest(self: Pin<&mut Reader>);

        #[qsignal]
        fn changed(self: Pin<&mut Reader>);
        #[qsignal]
        #[cxx_name = "handChanged"]
        fn hand_changed(self: Pin<&mut Reader>);
        #[qsignal]
        #[cxx_name = "tickingChanged"]
        fn ticking_changed(self: Pin<&mut Reader>);
        /// The reader pressed the button that accepts.
        #[qsignal]
        fn confirmed(self: Pin<&mut Reader>);
        /// There is nothing in this `Controller.Direction`.
        #[qsignal]
        fn nudged(self: Pin<&mut Reader>, direction: i32);
        /// The strip has to show the start of this page.
        #[qsignal]
        fn placed(self: Pin<&mut Reader>, page: i32);
        /// The strip has to move by most of a screen.
        #[qsignal]
        fn leapt(self: Pin<&mut Reader>, down: bool);
        /// The page of the menu has to show its start.
        #[qsignal]
        fn returned(self: Pin<&mut Reader>);
        /// The reader leaves the application.
        #[qsignal]
        fn left(self: Pin<&mut Reader>);
    }

    impl cxx_qt::Threading for Reader {}
    impl cxx_qt::Constructor<(ReaderSetup,), NewArguments = (ReaderSetup,)> for Reader {}
}

use ffi::{Reader, ReaderSetup};

type Object = cxx_qt_lib::QMap<cxx_qt_lib::QMapPair_QString_QVariant>;

/// A type of this module, which cxx-qt asks for.
pub struct ReaderRust {
    table: Table,
    home_edition: i32,
    edition: i32,
    menu: Object,
    home: Object,
    featured: Object,
    library: Object,
    grid: Object,
    series: Object,
    reading: Object,
    settings: Object,
    servers: Object,
    asking: Object,
    places: Object,
    ticking: bool,
    text_entry: UniquePtr<TextEntryView>,
}

/// An index that QML gives; nothing is at that of a negative one.
fn index(index: i32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

impl Reader {
    fn state(&self) -> &State {
        &self.table.session.state
    }

    pub fn button_labels(&self) -> i32 {
        match self.table.hand.labels {
            Labels::Position => ButtonLabels::Position,
            Labels::Xbox => ButtonLabels::Xbox,
            Labels::PlayStation => ButtonLabels::PlayStation,
            Labels::Nintendo => ButtonLabels::Nintendo,
            Labels::Remote => ButtonLabels::Remote,
        }
        .repr
    }

    pub fn confirms_right(&self) -> bool {
        self.table.hand.confirms_right
    }

    pub fn root(&self) -> ffi::Page {
        match self.state().root() {
            Page::Grid => ffi::Page::Library,
            Page::Settings => ffi::Page::Settings,
            _ => ffi::Page::Home,
        }
    }

    pub fn is_read(&self) -> bool {
        self.state().page() == Page::Reading
    }

    pub fn above(&self) -> QString {
        view::above(self.state())
    }

    pub fn over(&self) -> ffi::Over {
        match self.state().dialog().map(|(dialog, _)| dialog) {
            None => ffi::Over::NothingOver,
            Some(Dialog::Quit) => ffi::Over::Quitting,
            Some(Dialog::Server(_)) => ffi::Over::OfServer,
            Some(Dialog::SignOut(_)) => ffi::Over::SigningOut,
            Some(Dialog::Replace(_)) => ffi::Over::Replacing,
            Some(Dialog::Drives) => ffi::Over::AskingForDrives,
            Some(Dialog::Book { .. }) => ffi::Over::OfBook,
            Some(Dialog::Removal { of_series: true }) => ffi::Over::RemovingSeries,
            Some(Dialog::Removal { of_series: false }) => ffi::Over::RemovingBook,
            Some(Dialog::Places) => ffi::Over::ChoosingPlace,
            Some(Dialog::Unreadable(Unreadable::Damaged)) => ffi::Over::Damaged,
            Some(Dialog::Unreadable(Unreadable::Unsupported)) => ffi::Over::Unsupported,
            Some(Dialog::Unreadable(Unreadable::Refused)) => ffi::Over::Refused,
            Some(Dialog::Unreadable(Unreadable::Unreachable)) => ffi::Over::Unreachable,
            Some(Dialog::Unreadable(Unreadable::Failed)) => ffi::Over::Failed,
        }
    }

    pub fn over_focus(&self) -> i32 {
        let focus = self.state().dialog().map(|(_, focus)| focus);
        focus.and_then(|it| i32::try_from(it).ok()).unwrap_or(-1)
    }

    pub fn opening(&self) -> bool {
        self.state().is_opening()
    }

    pub fn text_entry(&self) -> *mut TextEntryView {
        self.text_entry.as_mut_ptr()
    }

    pub fn typing(&self) -> bool {
        self.state().is_typing()
    }

    pub fn ticking(&self) -> bool {
        self.ticking
    }

    pub fn home_top_at(&self, top: i32) -> Object {
        view::home_top(self.state(), index(top))
    }

    pub fn home_row_at(&self, row: i32) -> Object {
        view::home_row(self.state(), index(row))
    }

    pub fn home_card_at(&self, row: i32, column: i32) -> Object {
        view::home_card(self.state(), index(row), index(column))
    }

    pub fn grid_card_at(&self, place: i32, card: i32) -> Object {
        view::grid_card(self.state(), index(place), index(card))
    }

    pub fn book_at(&self, book: i32) -> Object {
        view::series_book(self.state(), index(book))
    }

    pub fn spread_at(&self, spread: i32) -> Object {
        view::spread(self.state(), index(spread))
    }

    pub fn entry_at(&self, entry: i32) -> Object {
        view::entry(self.state(), index(entry))
    }

    pub fn page_at(&self, place: i32) -> i32 {
        view::page_at(self.state(), index(place))
    }

    pub fn strip_page_at(&self, page: i32) -> Object {
        view::strip_page(self.state(), index(page))
    }

    /// Starts the threads that work for the reader, as [`Table::start`].
    pub fn start(
        mut self: Pin<&mut Self>,
        directories: Vec<PathBuf>,
    ) -> std::io::Result<Arc<Gallery>> {
        let reader = self.qt_thread();
        self.as_mut().rust_mut().table.session.start(
            directories,
            Limits::default(),
            Arc::new(move |news| {
                let taken = reader.queue(move |mut reader| {
                    reader.as_mut().rust_mut().table.session.learn(news);
                    reader.show();
                });
                taken.is_ok()
            }),
        )
    }

    pub fn press(self: Pin<&mut Self>, button: ffi::Button) {
        if let Some(button) = button.meaning() {
            self.hear(Heard::Button(Device::Keyboard, Change::Pressed(button)));
        }
    }

    pub fn release(self: Pin<&mut Self>, button: ffi::Button) {
        if let Some(button) = button.meaning() {
            self.hear(Heard::Button(Device::Keyboard, Change::Released(button)));
        }
    }

    pub fn hear(mut self: Pin<&mut Self>, heard: Heard) {
        if matches!(heard, Heard::Button(_, Change::Pressed(_))) {
            touch::set_touched(false);
        }
        let outcome = self.as_mut().rust_mut().table.hear(heard);
        if matches!(heard, Heard::Hand(_)) {
            self.as_mut().hand_changed();
        }
        if matches!(
            (heard, outcome),
            (
                Heard::Button(_, Change::Pressed(_)),
                Outcome::Acted(Button::Confirm)
            )
        ) {
            self.as_mut().confirmed();
        }
        self.show_after(outcome != Outcome::Nothing);
    }

    pub fn type_key(mut self: Pin<&mut Self>, key: i32, text: &QString, pressed: bool) {
        let key = HardwareKey { repr: key };
        for input in Input::of_key(key, &text.to_string(), pressed) {
            self.as_mut().type_in(input);
        }
    }

    pub fn touch_keyboard(self: Pin<&mut Self>, finger: i32, phase: i32, x: f64, y: f64) {
        self.type_in(Input::Touch {
            finger,
            phase: TouchPhase { repr: phase }.into(),
            x,
            y,
        });
    }

    pub fn place_caret(self: Pin<&mut Self>, position: i32) {
        if let Some(asking) = self.state().asking() {
            let index = char_index(&asking.entry.text(), position);
            self.type_in(Input::PlaceCaret(index));
        }
    }

    pub fn retype(mut self: Pin<&mut Self>, text: &QString) {
        let inputs = match self.state().asking() {
            Some(asking) => retype(&asking.entry, &text.to_string()),
            None => return,
        };
        let table = &mut self.as_mut().rust_mut().table;
        for input in inputs {
            table.type_in(input);
        }
        self.show_after(true);
    }

    pub fn accept_typing(self: Pin<&mut Self>) {
        self.type_in(Input::Done);
    }

    pub fn cancel_typing(self: Pin<&mut Self>) {
        self.type_in(Input::Cancel);
    }

    pub fn let_keys_go(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().table.let_keys_go();
        self.show();
    }

    fn type_in(mut self: Pin<&mut Self>, input: Input) {
        let outcome = self.as_mut().rust_mut().table.type_in(input);
        self.show_after(outcome != Outcome::Nothing);
    }

    pub fn tick(mut self: Pin<&mut Self>) {
        let has_acted = self.as_mut().rust_mut().table.tick();
        self.show_after(has_acted);
    }

    pub fn choose(self: Pin<&mut Self>, row: i32, column: i32) {
        self.adapt(|state| state.choose(index(row), index(column)));
    }

    pub fn choose_top(self: Pin<&mut Self>, top: i32) {
        self.adapt(|state| state.choose_top(index(top)));
    }

    pub fn choose_long(self: Pin<&mut Self>, column: i32) {
        self.adapt(|state| state.choose_long(index(column)));
    }

    pub fn go_back(self: Pin<&mut Self>) {
        self.adapt(State::choose_back);
    }

    pub fn quit(self: Pin<&mut Self>) {
        self.adapt(State::choose_quit);
    }

    /// For the gesture of the system.
    #[cfg(target_os = "android")]
    pub fn go_back_or_leave(self: Pin<&mut Self>) {
        if self.typing() {
            self.cancel_typing();
        } else {
            self.adapt(State::go_back_or_leave);
        }
    }

    pub fn go_aside(self: Pin<&mut Self>, right: bool) {
        self.touch_pages(|reading| reading.go_aside(right));
    }

    pub fn turn_page(self: Pin<&mut Self>, forward: bool) {
        self.touch_pages(|reading| reading.turn(forward));
    }

    pub fn toggle_controls(self: Pin<&mut Self>) {
        self.touch_pages(|reading| reading.toggle_controls());
    }

    pub fn zoom_at(self: Pin<&mut Self>, zoom: f64, x: f64, y: f64) {
        self.touch_pictures(|reading| reading.zoom_at(zoom, (x, y)));
    }

    pub fn drag(self: Pin<&mut Self>, x: f64, y: f64) {
        self.touch_pictures(|reading| reading.drag(x, y));
    }

    pub fn seek_to(self: Pin<&mut Self>, spread: i32) {
        self.touch_pages(|reading| reading.seek_to(index(spread)));
    }

    pub fn come_back(self: Pin<&mut Self>) {
        self.touch_pages(|reading| reading.come_back());
    }

    pub fn see(self: Pin<&mut Self>, page: i32) {
        self.adapt(|state| state.with_pictures(|reading| reading.see(index(page))));
    }

    pub fn end(self: Pin<&mut Self>) {
        self.adapt(|state| state.with_pictures(Reading::end));
    }

    pub fn resize(mut self: Pin<&mut Self>, width: f64, height: f64, density: f64) {
        self.as_mut().rust_mut().table.session.density = density;
        self.adapt(|state| state.resize((width, height), density));
    }

    /// Nothing that is seen changes with it.
    pub fn set_columns(mut self: Pin<&mut Self>, columns: i32) {
        let mut reader = self.as_mut().rust_mut();
        reader.table.session.state.set_columns(index(columns));
    }

    pub fn leave_at(mut self: Pin<&mut Self>, at: f64) {
        let mut reader = self.as_mut().rust_mut();
        reader.table.session.state.leave_at(at);
    }

    /// Nothing that is seen changes until the answer.
    pub fn rest(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().table.session.act(State::rest);
    }

    fn touch_pages(self: Pin<&mut Self>, act: impl FnOnce(&mut dyn Paged)) {
        self.adapt(|state| state.with_pages(act));
    }

    fn touch_pictures(self: Pin<&mut Self>, act: impl FnOnce(&mut Reading)) {
        self.adapt(|state| state.with_pictures(act));
    }

    fn adapt(mut self: Pin<&mut Self>, act: impl FnOnce(&mut State)) {
        self.as_mut().rust_mut().table.session.act(act);
        self.show_after(true);
    }

    fn show_after(mut self: Pin<&mut Self>, has_acted: bool) {
        let ticking = self.table.is_ticking();
        if self.ticking != ticking {
            self.as_mut().rust_mut().ticking = ticking;
            self.as_mut().ticking_changed();
        }
        if has_acted {
            self.show();
        }
    }

    fn show(mut self: Pin<&mut Self>) {
        let mut state = self.as_mut().rust_mut();
        let ReaderRust {
            table, text_entry, ..
        } = &mut *state;
        if let Some(view) = text_entry.as_mut() {
            view.publish(table.session.state.asking().map(|asking| &asking.entry));
        }
        let signs = table.session.state.take_signs();
        let has_left = table.session.state.has_left();
        let differs = self.as_mut().describe();
        self.as_mut().changed();
        // Only what is about a change is made again.
        for tell in differs {
            tell(self.as_mut());
        }
        // Once the pages are there.
        for sign in signs {
            match sign {
                Sign::Nudge(direction) => self.as_mut().nudged(design_direction(direction)),
                Sign::Place(page) => {
                    let page = i32::try_from(page).unwrap_or(i32::MAX);
                    self.as_mut().placed(page);
                }
                Sign::Leap(down) => self.as_mut().leapt(down),
                Sign::Start => self.as_mut().returned(),
            }
        }
        if has_left {
            self.left();
        }
    }
}

macro_rules! describe {
    ($reader:ident, $($name:ident: $describe:expr => $tell:path,)*) => {{
        let mut state = $reader.as_mut().rust_mut();
        let ReaderRust { table, $($name,)* .. } = &mut *state;
        let state = &table.session.state;
        let mut differs: Vec<fn(Pin<&mut Reader>)> = Vec::new();
        $(
            let described = ($describe)(state);
            if *$name != described {
                *$name = described;
                differs.push($tell);
            }
        )*
        differs
    }};
}

impl Reader {
    /// Describes what is seen, and has the signals of what differs from before.
    fn describe(mut self: Pin<&mut Self>) -> Vec<fn(Pin<&mut Self>)> {
        describe!(
            self,
            home_edition: |state: &State| state.home.edition => Self::home_edition_changed,
            edition: State::edition => Self::edition_changed,
            menu: view::menu => Self::menu_changed,
            home: view::home => Self::home_changed,
            featured: view::featured => Self::featured_changed,
            library: view::library => Self::library_changed,
            grid: view::grid => Self::grid_changed,
            series: view::series_page => Self::series_changed,
            reading: view::reading => Self::reading_changed,
            settings: view::settings => Self::settings_changed,
            servers: view::servers => Self::servers_changed,
            asking: view::asking => Self::asking_changed,
            places: view::places => Self::places_changed,
        )
    }
}

fn design_direction(direction: Option<Direction>) -> i32 {
    match direction {
        None => DesignDirection::InPlace,
        Some(Direction::Up) => DesignDirection::Up,
        Some(Direction::Down) => DesignDirection::Down,
        Some(Direction::Left) => DesignDirection::Left,
        Some(Direction::Right) => DesignDirection::Right,
    }
    .repr
}

impl ffi::Button {
    fn meaning(self) -> Option<Button> {
        match self {
            Self::Up => Some(Button::Up),
            Self::Down => Some(Button::Down),
            Self::Left => Some(Button::Left),
            Self::Right => Some(Button::Right),
            Self::Confirm => Some(Button::Confirm),
            Self::Back => Some(Button::Back),
            Self::Action => Some(Button::Action),
            Self::Menu => Some(Button::Menu),
            Self::Previous => Some(Button::Previous),
            Self::Next => Some(Button::Next),
            Self::Smaller => Some(Button::LeftTrigger),
            Self::Larger => Some(Button::RightTrigger),
            _ => None,
        }
    }
}

impl cxx_qt::Constructor<(ReaderSetup,)> for Reader {
    type BaseArguments = ();
    type InitializeArguments = ();
    type NewArguments = (ReaderSetup,);

    fn route_arguments(
        arguments: (ReaderSetup,),
    ) -> (
        Self::NewArguments,
        Self::BaseArguments,
        Self::InitializeArguments,
    ) {
        (arguments, (), ())
    }

    fn new((setup,): (ReaderSetup,)) -> ReaderRust {
        *setup.state
    }

    /// Nothing shows it yet: no signal is needed.
    fn initialize(self: Pin<&mut Self>, (): ()) {
        self.describe();
    }
}

/// A reader with this state, on the thread of the Qt event loop.
pub fn new(table: Table) -> UniquePtr<Reader> {
    ffi::new_reader(ReaderSetup {
        state: Box::new(ReaderRust {
            table,
            home_edition: 0,
            edition: 0,
            menu: Object::default(),
            home: Object::default(),
            featured: Object::default(),
            library: Object::default(),
            grid: Object::default(),
            series: Object::default(),
            reading: Object::default(),
            settings: Object::default(),
            servers: Object::default(),
            asking: Object::default(),
            places: Object::default(),
            ticking: false,
            text_entry: TextEntryView::create(),
        }),
    })
}
