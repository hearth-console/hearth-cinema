//! What the reader can change of the whole application.

use hearth_reader_core::state::Setting;

use super::Scene;
use super::parts::{entry, head};
use crate::action::Action;
use crate::paint::{Painter, Pill, SIDE};

pub fn draw(paint: &mut Painter<'_, Action>, scene: &mut Scene<'_>) {
    let words = scene.words;
    let top = head(paint, scene, words.settings);
    let names = scene.state.server_names();
    let (detail, answer) = if names.is_empty() {
        (words.server_detail.to_owned(), words.link)
    } else {
        (names.join(", "), words.open)
    };
    let settings = scene.state.settings();
    let row = settings
        .iter()
        .position(|it| *it == Setting::Servers)
        .unwrap_or_default();
    let choose = Action::Choose(row, 0);
    let bottom = entry(paint, top, (words.servers, &detail), (answer, choose));
    let quit = Pill {
        icon: Some("power"),
        label: Some(words.quit),
        ..Pill::default()
    };
    let place = (paint.px(SIDE), bottom + paint.px(48));
    paint.pill(place, quit, Action::Quit);
}
