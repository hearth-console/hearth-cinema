//! The program: puts the parts together, and runs until the viewer leaves.

use std::ffi::OsString;
use std::path::{self, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{Context, anyhow};
use clap::Parser;
use cxx_qt_lib::QGuiApplication;
use hearth_controller::buttons::Button;
use hearth_kit::files;
use hearth_kit::hearth;
use hearth_kit::jellyfin::Account;
use hearth_kit::mounts::Access;
use hearth_kit::notes::Notes;
use hearth_kit::releases::Line;
#[cfg(target_os = "android")]
use hearth_kit_ui::android;
#[cfg(not(target_os = "android"))]
use hearth_kit_ui::confirm::Confirm;
use hearth_kit_ui::confirm::ConfirmButton;
use hearth_kit_ui::keyboard::{self, Letters};
use hearth_kit_ui::language::{languages, speak};
use hearth_kit_ui::updates::{self, Application};
use serde::Serialize;
use serde::de::DeserializeOwned;
use tracing::{error, warn};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::writer::BoxMakeWriter;

use crate::BUTTONS;
use crate::bridge::{self, window, window::Window};
use crate::browser::Remembered;
use crate::companions::Companions;
use crate::directories::Directories;
use crate::film::Film;
use crate::language::{self, Language, Names};
use crate::owed::Owed;
use crate::places::Places;
use crate::player::PlayerRust;
use crate::settings::Settings;
use crate::source::{Notebook, Source};
use crate::tracks::Wishes;

/// What the viewer chose for each film and series.
const CHOICES: &str = "choices.json";
/// Where each viewer is in the videos of the drives.
const DRIVES: &str = "drives.json";
/// What a server was not told of where its viewers are.
const OWED: &str = "owed.json";
/// What the servers are to be told was watched, or not.
const SAID: &str = "said.json";
/// The button that confirms.
const CONFIRM: &str = "confirm.json";
/// Where the letters of the keyboard stand.
const LETTERS: &str = "letters.json";
/// What each viewer likes in all of them.
const PREFERENCES: &str = "preferences.json";
/// Who watches with each viewer.
const COMPANIONS: &str = "companions.json";
/// What the viewer chose for the updates.
const UPDATES: &str = "updates.json";

#[derive(Debug, Parser)]
#[command(version, about)]
struct Cli {
    /// A film to play, instead of showing those of the server.
    film: Option<PathBuf>,
}

/// Runs with these arguments, the first being the name of the program. Tells
/// whether nothing failed.
pub fn main(arguments: impl IntoIterator<Item = OsString>) -> bool {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(log())
        .with_ansi(false)
        .init();
    match run(Cli::parse_from(arguments)) {
        Ok(0) => true,
        Ok(code) => {
            error!(code, "the event loop failed");
            false
        }
        Err(error) => {
            error!("{error:#}");
            false
        }
    }
}

/// Where to write what happens.
#[cfg(not(any(windows, target_os = "android")))]
fn log() -> BoxMakeWriter {
    BoxMakeWriter::new(std::io::stderr)
}

/// Where to write what happens since the application was opened: Windows shows
/// the standard error to nobody.
#[cfg(windows)]
fn log() -> BoxMakeWriter {
    use std::fs::{self, File};
    use std::io;

    let file = Directories::of_the_user().and_then(|kept_in| {
        fs::create_dir_all(&kept_in.state).ok()?;
        File::create(kept_in.state.join("log.txt")).ok()
    });
    match file {
        Some(file) => BoxMakeWriter::new(Mutex::new(file)),
        None => BoxMakeWriter::new(io::stderr),
    }
}

/// Where to write what happens: Android shows the standard error to nobody.
#[cfg(target_os = "android")]
fn log() -> BoxMakeWriter {
    BoxMakeWriter::new(|| android::Log(c"HearthCinema"))
}

/// Films still play when nothing can be remembered of them.
fn notes<T>(kept_in: Option<&Directories>, file: &str) -> Option<Notes<T>>
where
    T: Clone + PartialEq + Serialize + DeserializeOwned,
{
    Notes::open(kept_in?.state.join(file))
        .inspect_err(|error| warn!(%error, file, "nothing is remembered in this file"))
        .ok()
}

/// Who watches on which server. One that is lost is linked again.
fn account(kept_in: &Directories) -> Option<Account> {
    files::read(&kept_in.account()).unwrap_or_else(|error| {
        warn!(%error, "the account is lost");
        None
    })
}

/// Hears the controllers for the window. `confirm` is the button that confirms,
/// where the viewer chooses it, and the file that keeps it.
#[cfg(not(target_os = "android"))]
fn listen(
    window: &mut Window,
    buttons: &'static [Button],
    confirm: Option<(ConfirmButton, PathBuf)>,
) -> anyhow::Result<()> {
    let hear = window
        .listener()
        .ok_or_else(|| anyhow!("the window is gone"))?;
    let follows_labels = confirm
        .as_ref()
        .is_some_and(|(button, _)| button.follows_labels());
    let listener = hearth_controller::listen(buttons, follows_labels, updates::before(hear))
        .context("cannot listen to the controllers")?;
    if let Some((_, file)) = confirm {
        window.set_confirm(Confirm { file, listener });
    }
    Ok(())
}

/// Hears the remote and the controllers for the window. Android decides which
/// button confirms.
#[cfg(target_os = "android")]
fn listen(
    window: &mut Window,
    buttons: &'static [Button],
    _: Option<(ConfirmButton, PathBuf)>,
) -> anyhow::Result<()> {
    let gone = || anyhow!("the window is gone");
    android::listen(
        buttons,
        updates::before(window.listener().ok_or_else(gone)?),
        Some(window.commander().ok_or_else(gone)?),
        updates::before_going_back(window.returner().ok_or_else(gone)?),
    );
    Ok(())
}

/// Whether the button that confirms is always the bottom one for the
/// application, as Android has it for all.
fn swaps_confirm() -> bool {
    cfg!(target_os = "android") || hearth::swaps_confirm()
}

/// `None` where every application may read the drives.
#[cfg(not(target_os = "android"))]
fn access_to_drives() -> Option<Access> {
    None
}

/// Android asks the viewer.
#[cfg(target_os = "android")]
fn access_to_drives() -> Option<Access> {
    Some(android::access_to_drives())
}

fn run(cli: Cli) -> anyhow::Result<i32> {
    #[cfg(windows)]
    hearth_kit::mounts::never_ask();
    bridge::init();
    let mut app = QGuiApplication::new();
    window::prepare_qt();
    let languages = languages();
    let interface = language::interface(&languages);
    speak(interface.language, interface.translation);
    let console = languages.first().and_then(|code| Language::read(code));
    let film = Film::new().context("cannot start libmpv")?;
    let names = Names::of(interface);
    let player = PlayerRust::new(film, names.clone());
    let kept_in = Directories::of_the_user();
    let confirm_file = kept_in.as_ref().map(|kept_in| kept_in.state.join(CONFIRM));
    // `None` where the system decides it.
    let confirm_button = (!swaps_confirm()).then(|| {
        let kept = confirm_file.as_deref().map(ConfirmButton::read);
        kept.unwrap_or_default()
    });
    let (mut window, buttons) = match cli.film {
        Some(film) => {
            // Its place is found again from any directory.
            let film = path::absolute(film).context("cannot find the film")?;
            let notebook = Notebook {
                places: notes(kept_in.as_ref(), "places.json"),
                choices: notes(kept_in.as_ref(), CHOICES),
            };
            let wishes = Wishes {
                console,
                ..Wishes::default()
            };
            let film = Source::file(film, notebook, wishes);
            (Window::play(player, film)?, BUTTONS)
        }
        None => {
            let kept_in = kept_in.ok_or_else(|| anyhow!("there is no home directory"))?;
            let places = notes(Some(&kept_in), DRIVES)
                .map(Places::new)
                .transpose()
                .context("cannot start a thread")?;
            let remembered = Remembered {
                choices: notes(Some(&kept_in), CHOICES).map(|notes| Arc::new(Mutex::new(notes))),
                places: places.map(Arc::new),
                owed: notes(Some(&kept_in), OWED)
                    .zip(notes(Some(&kept_in), SAID))
                    .map(|(places, said)| Arc::new(Owed::new(places, said))),
                preferences: notes(Some(&kept_in), PREFERENCES),
                companions: notes(Some(&kept_in), COMPANIONS)
                    .map(|notes| Arc::new(Companions::new(notes))),
            };
            let locale = console.as_ref().map(Language::locale).unwrap_or_default();
            let letters = Letters::open(kept_in.state.join(LETTERS), &locale);
            updates::start(Application {
                line: Line {
                    tag: "v",
                    application: "hearth-cinema",
                },
                version: env!("CARGO_PKG_VERSION"),
                state: kept_in.state.join(UPDATES),
                cache: kept_in.cache.join("updates"),
            })
            .context("cannot start a thread")?;
            let settings = Settings::new(
                console,
                names,
                confirm_button,
                access_to_drives(),
                updates::are_offered(),
            );
            let account = account(&kept_in);
            let window = Window::browse(player, account, kept_in, settings, remembered, letters)?;
            (window, keyboard::BUTTONS)
        }
    };
    listen(&mut window, buttons, confirm_button.zip(confirm_file))?;
    let app = app
        .as_mut()
        .ok_or_else(|| anyhow!("the Qt application could not be created"))?;
    Ok(app.exec())
}
