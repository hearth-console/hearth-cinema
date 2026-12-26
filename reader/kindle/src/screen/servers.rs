//! The servers that the reader is signed in to.

use hearth_kit::servers::Account as _;
use hearth_reader_core::state::Notice;

use super::Scene;
use super::parts::{entry, head, label, pages};
use crate::action::Action;
use crate::paint::{Painter, SIDE};

/// How many are on the screen, with the button that links another.
const SEEN: usize = 4;

pub fn draw(paint: &mut Painter<'_, Action>, scene: &mut Scene<'_>) {
    let (state, words) = (scene.state, scene.words);
    let mut top = head(paint, scene, words.servers);
    scene.list.cut(state.servers().len(), SEEN);
    let names = state.server_names();
    let servers = state.servers().iter().zip(&names).enumerate();
    for (at, ((shelf, linked), name)) in servers.skip(scene.list.at * SEEN).take(SEEN) {
        let account = &linked.account;
        let person = words.person_at(account.person(), account.host());
        let standing = match state.trouble(*shelf) {
            _ if state.is_awaited(*shelf) => words.connecting,
            Some(Notice::Unreachable) => words.not_answering,
            Some(Notice::SignInAgain) => words.reconnect,
            Some(Notice::Failed) => words.in_trouble,
            None => words.connected,
        };
        let detail = format!("{standing}\n{person}");
        let choose = Action::Choose(at, 0);
        top = entry(paint, top, (name, &detail), (words.open, choose));
    }
    let link = label(words.link_a_server, false);
    let place = (paint.px(SIDE), top + paint.px(48));
    paint.pill(place, link, Action::Choose(names.len(), 0));
    pages(paint, *scene.list, words);
}
