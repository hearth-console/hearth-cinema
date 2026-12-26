//! The settings of a viewer: what each one is set to, and the list where they
//! choose another value.

use hearth_controller::buttons::Button;
use hearth_kit::mounts::Access;
use hearth_kit_ui::confirm::ConfirmButton;

use crate::language::{self, Language, Names};
use crate::library::Library;
use crate::preferences::{Preferences, Size};
use crate::tracks::{List, TastedSubtitles};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    Voices,
    Subtitles,
    SubtitlesSize,
    /// What happens at the end of an episode.
    NextEpisode,
    /// Who watches with the viewer.
    Companion,
    /// Of the application, whoever watches.
    ConfirmButton,
    /// Whether the application may read the drives.
    Drives,
    /// Those of the application.
    Updates,
    /// Whether the downloads may use what is billed by the byte.
    MobileData,
}

/// What the viewer has done on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Done {
    /// A preference has changed.
    Preferred,
    /// Another button confirms.
    Confirms(ConfirmButton),
    /// Someone else is to watch with them.
    Invites,
    /// They watch alone again.
    Alone,
    /// The system is to ask them whether the application may read the drives.
    AsksForDrives,
    /// The page of the updates is to open.
    SeesUpdates,
    /// The downloads may use mobile data, or not.
    AllowsMobileData(bool),
    /// They want another account.
    LeftAccount,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// The voices in which the film was made.
    Original,
    NoSubtitles,
    Language(Language),
    Size(Size),
    /// Whether the next episode starts by itself.
    GoesOn(bool),
    Nobody,
    /// The name of the companion.
    Companion(String),
    /// Someone who is not the companion yet.
    SomeoneElse,
    ConfirmButton(ConfirmButton),
    /// Whether the application may read them.
    Drives(bool),
    Updates,
    /// Whether the downloads may use mobile data.
    MobileData(bool),
}

/// The values of a setting, as a list.
#[derive(Debug)]
pub struct Values {
    pub setting: Setting,
    pub values: Vec<Value>,
    /// How many are close to the viewer. They come first, and the others by
    /// name.
    pub close: usize,
    /// The one that has the focus.
    pub row: usize,
}

/// More would hide the other languages.
const MOST_CLOSE: usize = 4;

#[derive(Debug, Default)]
pub struct Settings {
    pub preferences: Preferences,
    /// The viewer has a server, where others can watch with them.
    pub has_others: bool,
    /// The name of who watches with the viewer.
    pub companion: Option<String>,
    /// The language of the console.
    console: Option<Language>,
    names: Names,
    /// `None` when it is not decided here.
    confirm_button: Option<ConfirmButton>,
    /// `None` when every application may read the drives.
    access: Option<Access>,
    /// The application updates itself.
    has_updates: bool,
    /// Whether the downloads may use mobile data; `None` where there is none.
    mobile_data: Option<bool>,
    row: usize,
    values: Option<Values>,
}

impl Settings {
    pub fn new(
        console: Option<Language>,
        names: Names,
        confirm_button: Option<ConfirmButton>,
        access: Option<Access>,
        has_updates: bool,
        mobile_data: Option<bool>,
    ) -> Self {
        Self {
            console,
            names,
            confirm_button,
            access,
            has_updates,
            mobile_data,
            ..Self::default()
        }
    }

    /// Those of another viewer, not known yet.
    pub fn of_another(&self) -> Self {
        Self::new(
            self.console.clone(),
            self.names.clone(),
            self.confirm_button,
            self.access,
            self.has_updates,
            self.mobile_data,
        )
    }

    /// From the top to the bottom of the page.
    pub fn all(&self) -> Vec<Setting> {
        [
            (Setting::Voices, true),
            (Setting::Subtitles, true),
            (Setting::SubtitlesSize, true),
            (Setting::NextEpisode, true),
            (Setting::Companion, self.has_others),
            (Setting::ConfirmButton, self.confirm_button.is_some()),
            (
                Setting::Drives,
                self.access.is_some_and(|access| access.ask.is_some()),
            ),
            (Setting::MobileData, self.mobile_data.is_some()),
            (Setting::Updates, self.has_updates),
        ]
        .into_iter()
        .filter_map(|(setting, is_shown)| is_shown.then_some(setting))
        .collect()
    }

    pub fn console(&self) -> Option<&Language> {
        self.console.as_ref()
    }

    pub fn access(&self) -> Option<Access> {
        self.access
    }

    pub fn names(&self) -> &Names {
        &self.names
    }

    /// The setting that has the focus, in [`Self::all`]. The line after them
    /// changes the account.
    pub fn row(&self) -> usize {
        self.row
    }

    /// The list that is open.
    pub fn values(&self) -> Option<&Values> {
        self.values.as_ref()
    }

    pub fn value(&self, setting: Setting) -> Value {
        let Preferences {
            taste,
            subtitles_size,
        } = &self.preferences;
        let named = |list, language: &Language| Value::Language(language.offered_as(list));
        match setting {
            Setting::Voices => taste
                .voices
                .as_ref()
                .map_or(Value::Original, |liked| named(List::Voices, liked)),
            Setting::Subtitles => match &taste.subtitles {
                TastedSubtitles::None => None,
                TastedSubtitles::Console => self.console(),
                TastedSubtitles::In(liked) => Some(liked),
            }
            .map_or(Value::NoSubtitles, |liked| named(List::Subtitles, liked)),
            Setting::SubtitlesSize => Value::Size(*subtitles_size),
            Setting::NextEpisode => Value::GoesOn(!taste.stops),
            Setting::Companion => {
                let name = self.companion.clone();
                name.map_or(Value::Nobody, Value::Companion)
            }
            Setting::ConfirmButton => Value::ConfirmButton(self.confirm_button.unwrap_or_default()),
            Setting::Drives => Value::Drives(self.access.is_some_and(|access| access.is_given)),
            Setting::Updates => Value::Updates,
            Setting::MobileData => Value::MobileData(self.mobile_data.unwrap_or_default()),
        }
    }

    /// Opens the list of the setting that has the focus, or takes the value
    /// that has it there.
    pub fn confirm(&mut self, library: &Library) -> Option<Done> {
        let Some(mut list) = self.values.take() else {
            let Some(setting) = self.all().get(self.row).copied() else {
                return Some(Done::LeftAccount);
            };
            if setting == Setting::Drives {
                return Some(Done::AsksForDrives);
            }
            if setting == Setting::Updates {
                return Some(Done::SeesUpdates);
            }
            // What they like is not known yet.
            let is_of_the_application =
                matches!(setting, Setting::ConfirmButton | Setting::MobileData);
            if is_of_the_application || !library.viewer.id.is_empty() {
                self.values = Some(self.list(setting, library));
            }
            return None;
        };
        let value = list.values.swap_remove(list.row);
        if value == self.value(list.setting) {
            return None;
        }
        match value {
            Value::ConfirmButton(button) => {
                self.confirm_button = Some(button);
                return Some(Done::Confirms(button));
            }
            Value::MobileData(is_allowed) => {
                self.mobile_data = Some(is_allowed);
                return Some(Done::AllowsMobileData(is_allowed));
            }
            Value::SomeoneElse => return Some(Done::Invites),
            Value::Nobody => return Some(Done::Alone),
            _ => {}
        }
        self.set(list.setting, value);
        Some(Done::Preferred)
    }

    /// Closes the list; false when none is open.
    pub fn back(&mut self) -> bool {
        self.values.take().is_some()
    }

    /// Gives the focus to this row of the list that is open, or else of the page.
    pub fn point(&mut self, place: usize) -> bool {
        let (row, count) = self.rows();
        let is_there = place < count;
        if is_there {
            *row = place;
        }
        is_there
    }

    /// The row that has the focus, and how many there are.
    fn rows(&mut self) -> (&mut usize, usize) {
        let settings = self.all().len();
        match &mut self.values {
            Some(list) => (&mut list.row, list.values.len()),
            None => (&mut self.row, settings + 1),
        }
    }

    pub fn move_focus(&mut self, button: Button) {
        let (row, count) = self.rows();
        match button {
            Button::Up => *row = row.saturating_sub(1),
            Button::Down => *row = (*row + 1).min(count - 1),
            _ => {}
        }
    }

    fn set(&mut self, setting: Setting, value: Value) {
        let Preferences {
            taste,
            subtitles_size,
        } = &mut self.preferences;
        match (setting, value) {
            (Setting::Voices, Value::Language(language)) => taste.voices = Some(language),
            (Setting::Voices, _) => taste.voices = None,
            (Setting::Subtitles, Value::Language(language)) => {
                taste.subtitles = TastedSubtitles::In(language);
            }
            (Setting::Subtitles, _) => taste.subtitles = TastedSubtitles::None,
            (Setting::SubtitlesSize, Value::Size(size)) => *subtitles_size = size,
            (Setting::NextEpisode, Value::GoesOn(goes_on)) => taste.stops = !goes_on,
            (
                Setting::NextEpisode
                | Setting::SubtitlesSize
                | Setting::Companion
                | Setting::ConfirmButton
                | Setting::Drives
                | Setting::Updates
                | Setting::MobileData,
                _,
            ) => {}
        }
    }

    fn list(&self, setting: Setting, library: &Library) -> Values {
        let (values, close) = match setting {
            Setting::Voices => self.languages(setting, List::Voices, Value::Original, library),
            Setting::Subtitles => {
                self.languages(setting, List::Subtitles, Value::NoSubtitles, library)
            }
            Setting::SubtitlesSize => (Size::ALL.map(Value::Size).to_vec(), Size::ALL.len()),
            Setting::NextEpisode => (vec![Value::GoesOn(true), Value::GoesOn(false)], 2),
            Setting::Companion => {
                let companion = self.companion.clone().map(Value::Companion);
                let values: Vec<_> = [Value::Nobody]
                    .into_iter()
                    .chain(companion)
                    .chain([Value::SomeoneElse])
                    .collect();
                let count = values.len();
                (values, count)
            }
            Setting::ConfirmButton => {
                let buttons = ConfirmButton::ALL.map(Value::ConfirmButton);
                (buttons.to_vec(), buttons.len())
            }
            Setting::MobileData => (vec![Value::MobileData(false), Value::MobileData(true)], 2),
            // The system has them, or a page of their own.
            Setting::Drives | Setting::Updates => (Vec::new(), 0),
        };
        let current = self.value(setting);
        Values {
            row: values
                .iter()
                .position(|value| *value == current)
                .unwrap_or_default(),
            setting,
            values,
            close,
        }
    }

    /// The value for no language, the languages close to the viewer, and the
    /// others; how many come before the others.
    fn languages(
        &self,
        setting: Setting,
        list: List,
        none: Value,
        library: &Library,
    ) -> (Vec<Value>, usize) {
        let current = match self.value(setting) {
            Value::Language(current) => Some(current),
            _ => None,
        };
        let console = self.console().map(|console| console.offered_as(list));
        let mut close = Vec::new();
        for language in console.into_iter().chain(originals(library, list)) {
            if !close.contains(&language) && close.len() < MOST_CLOSE {
                close.push(language);
            }
        }
        let mut others = language::offered(list);
        others.retain(|language| !close.contains(language));
        // One that nothing here offers was chosen elsewhere.
        close.extend(current.filter(|it| !close.contains(it) && !others.contains(it)));
        self.names.sort(&mut others);
        let first = close.len() + 1;
        let languages = close.into_iter().chain(others).map(Value::Language);
        ([none].into_iter().chain(languages).collect(), first)
    }
}

/// The languages in which the films and the series were made, those of the most
/// of them first.
fn originals(library: &Library, list: List) -> Vec<Language> {
    let mut counts: Vec<(Language, usize)> = Vec::new();
    let made_in = library
        .titles
        .iter()
        .filter_map(|title| title.original_language.as_ref())
        .map(|language| language.offered_as(list));
    for language in made_in {
        match counts.iter_mut().find(|(known, _)| *known == language) {
            Some((_, count)) => *count += 1,
            None => counts.push((language, 1)),
        }
    }
    counts.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    counts.into_iter().map(|(language, _)| language).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::{self, Unknown};
    use crate::library::{Kind, Pictures, Title, Viewer, Watched};

    fn language(code: &str) -> Result<Value, Unknown> {
        Language::try_from(code.to_owned()).map(Value::Language)
    }

    fn library(originals: &[&str]) -> Library {
        let titles = originals.iter().map(|code| Title {
            id: String::new(),
            kind: Kind::Film,
            name: String::new(),
            year: None,
            synopsis: String::new(),
            genres: Vec::new(),
            length: None,
            added: None,
            watched: Watched::Never,
            pictures: Pictures::default(),
            original_language: Language::read(code),
            is_listed: false,
            on_drive: false,
            is_downloaded: false,
        });
        Library {
            titles: titles.collect(),
            viewer: Viewer {
                id: "sam".to_owned(),
                ..Viewer::default()
            },
            ..Library::default()
        }
    }

    fn french() -> Settings {
        let interface = language::interface(&["fr".to_owned()]);
        Settings::new(
            Language::read("fr-FR"),
            Names::of(interface),
            None,
            None,
            false,
            None,
        )
    }

    fn open(settings: &mut Settings, setting: Setting, library: &Library) {
        while settings.all()[settings.row()] != setting {
            settings.move_focus(Button::Down);
        }
        settings.confirm(library);
    }

    #[test]
    fn the_languages_of_the_viewer_come_before_the_others() -> Result<(), Unknown> {
        let library = library(&["ja", "en", "en", "fr", "zh", "zh", "zh"]);
        let mut settings = french();
        open(&mut settings, Setting::Subtitles, &library);
        let list = settings.values().map(|list| &list.values[..list.close]);
        let close = [
            Value::NoSubtitles,
            language("fr")?,
            language("zh-Hans")?,
            language("en")?,
            language("ja")?,
        ];
        assert_eq!(list, Some(&close[..]));
        Ok(())
    }

    #[test]
    fn the_others_are_sorted_as_the_viewer_reads_them() -> Result<(), Unknown> {
        let mut settings = french();
        open(&mut settings, Setting::Voices, &library(&[]));
        let list = settings.values().map(|list| list.values.as_slice());
        let place = |code| {
            let language = language(code)?;
            Ok(list.and_then(|list| list.iter().position(|value| *value == language)))
        };
        // Grec, hébreu, hindi.
        assert!(place("el")? < place("he")?);
        assert!(place("he")? < place("hi")?);
        Ok(())
    }

    #[test]
    fn a_language_chosen_elsewhere_is_in_the_list() -> Result<(), Unknown> {
        let mut settings = french();
        settings.preferences.taste.voices = Some(Language::try_from("br".to_owned())?);
        open(&mut settings, Setting::Voices, &library(&[]));
        let focused = settings.values().map(|list| list.values[list.row].clone());
        assert_eq!(focused, Some(language("br")?));
        Ok(())
    }

    #[test]
    fn a_companion_is_kept_changed_or_left() {
        let library = library(&[]);
        let mut settings = french();
        assert!(!settings.all().contains(&Setting::Companion));
        settings.has_others = true;
        assert_eq!(settings.value(Setting::Companion), Value::Nobody);
        open(&mut settings, Setting::Companion, &library);
        settings.move_focus(Button::Down);
        assert_eq!(settings.confirm(&library), Some(Done::Invites));

        settings.companion = Some("Kim".to_owned());
        open(&mut settings, Setting::Companion, &library);
        assert_eq!(settings.confirm(&library), None, "they are still there");
        open(&mut settings, Setting::Companion, &library);
        settings.move_focus(Button::Up);
        assert_eq!(settings.confirm(&library), Some(Done::Alone));
    }

    #[test]
    fn a_value_is_taken_or_left() -> Result<(), Unknown> {
        let library = library(&["ja"]);
        let mut settings = french();
        assert_eq!(settings.value(Setting::Subtitles), language("fr")?);
        open(&mut settings, Setting::Voices, &library);
        settings.move_focus(Button::Down);
        settings.move_focus(Button::Down);
        assert!(settings.back());
        assert!(!settings.back());
        assert_eq!(settings.value(Setting::Voices), Value::Original);

        open(&mut settings, Setting::Voices, &library);
        assert_eq!(settings.confirm(&library), None, "it is what it was");
        open(&mut settings, Setting::Voices, &library);
        settings.move_focus(Button::Down);
        settings.move_focus(Button::Down);
        assert_eq!(settings.confirm(&library), Some(Done::Preferred));
        assert!(settings.values().is_none());
        assert_eq!(settings.value(Setting::Voices), language("ja")?);
        Ok(())
    }

    #[test]
    fn the_button_that_confirms_is_only_chosen_where_nothing_else_decides_it() {
        assert!(!french().all().contains(&Setting::ConfirmButton));
        let mut settings = Settings {
            confirm_button: Some(ConfirmButton::Printed),
            ..french()
        };
        // Nobody needs to be known for it.
        let library = Library::default();
        open(&mut settings, Setting::ConfirmButton, &library);
        settings.move_focus(Button::Down);
        let chosen = Some(Done::Confirms(ConfirmButton::Bottom));
        assert_eq!(settings.confirm(&library), chosen);
        let kept = Value::ConfirmButton(ConfirmButton::Bottom);
        assert_eq!(settings.of_another().value(Setting::ConfirmButton), kept);
    }

    #[test]
    fn the_updates_have_a_page_of_their_own() {
        assert!(!french().all().contains(&Setting::Updates));
        let mut settings = Settings {
            has_updates: true,
            ..french()
        };
        while settings.all()[settings.row()] != Setting::Updates {
            settings.move_focus(Button::Down);
        }
        let library = Library::default();
        assert_eq!(settings.confirm(&library), Some(Done::SeesUpdates));
        assert!(settings.values().is_none());
    }

    #[test]
    fn the_system_is_the_one_that_lets_the_drives_be_read() {
        assert!(!french().all().contains(&Setting::Drives));
        let mut settings = Settings {
            access: Some(Access {
                is_given: false,
                ask: Some(|| {}),
            }),
            ..french()
        };
        assert_eq!(settings.value(Setting::Drives), Value::Drives(false));
        while settings.all()[settings.row()] != Setting::Drives {
            settings.move_focus(Button::Down);
        }
        let library = Library::default();
        assert_eq!(settings.confirm(&library), Some(Done::AsksForDrives));
        assert!(settings.values().is_none());
    }
}
