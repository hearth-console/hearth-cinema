//! hearth-cinema: films, series and live TV on a television, with a
//! controller.

use hearth_controller::buttons::Button;

pub mod app;
pub mod artwork;
pub mod bridge;
pub mod browse;
pub mod browser;
pub mod clock;
pub mod companions;
pub mod descriptions;
pub mod directories;
pub mod downloads;
pub mod drive;
pub mod film;
pub mod frames;
pub mod grid;
pub mod guide;
pub mod home;
pub mod jellyfin;
pub mod language;
pub mod library;
pub mod link;
pub mod linker;
pub mod mounts;
pub mod owed;
pub mod pictures;
pub mod places;
pub mod playback;
pub mod player;
pub mod preferences;
pub mod question;
pub mod search;
pub mod settings;
pub mod source;
pub mod thumbnails;
pub mod title;
pub mod title_page;
pub mod tone;
pub mod tracks;
#[cfg(target_os = "android")]
pub mod transfers;
pub mod tv;
pub mod twins;

/// The buttons of a controller that do something, but on the keyboard, which has
/// [others](keyboard::BUTTONS).
pub const BUTTONS: &[Button] = &[
    Button::Up,
    Button::Down,
    Button::Left,
    Button::Right,
    Button::Confirm,
    Button::Back,
];
