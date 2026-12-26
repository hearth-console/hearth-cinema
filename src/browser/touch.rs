//! What a finger does on the pages of titles.

use std::pin::Pin;
use std::time::Duration;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;

use crate::bridge::browser::ffi::{Browser, Spot as ViewSpot};
#[cfg(target_os = "android")]
use crate::bridge::{linker::ffi::Linker, player::ffi::Player};
use crate::browse::{Browse, Page, Spot, Wish};
use crate::title_page::{Aim, Target};

fn spot(spot: ViewSpot, line: usize, place: usize) -> Option<Spot> {
    let of_episode = |aim| {
        let season = line;
        Spot::OfTitle(Target::Episode { season, place, aim })
    };
    Some(match spot {
        ViewSpot::MenuEntry => Spot::Menu(*Page::ALL.get(place)?),
        ViewSpot::TitleCard => Spot::Card {
            row: line,
            column: place,
        },
        ViewSpot::Feature => Spot::Feature,
        ViewSpot::GridCard => Spot::Cell(place),
        ViewSpot::ActionButton => Spot::OfTitle(Target::Action(place)),
        ViewSpot::FurtherAction => Spot::OfTitle(Target::Further(place)),
        ViewSpot::AlikeCard => Spot::OfTitle(Target::Alike(place)),
        ViewSpot::SeasonEntry => Spot::OfTitle(Target::Season(place)),
        ViewSpot::EpisodeCard => of_episode(Aim::Episode),
        ViewSpot::DownloadOfEpisode => of_episode(Aim::Download),
        ViewSpot::DownloadOfSeason => of_episode(Aim::Season),
        ViewSpot::SearchKey => Spot::Key(place),
        ViewSpot::SearchIdea => Spot::Idea(place),
        ViewSpot::GuideCell => Spot::Programme {
            channel: line,
            cell: place,
        },
        ViewSpot::SettingLine => Spot::Setting(place),
        ViewSpot::ValueLine => Spot::Value(place),
        ViewSpot::Answer => Spot::Answer(place),
        _ => return None,
    })
}

impl Browser {
    pub fn touch(self: Pin<&mut Self>, spot: ViewSpot, line: i32, place: i32) {
        self.finger(spot, line, place, Browse::touch);
    }

    /// A finger stayed on this.
    pub fn hold(self: Pin<&mut Self>, spot: ViewSpot, line: i32, place: i32) {
        self.finger(spot, line, place, Browse::hold);
    }

    fn finger(
        self: Pin<&mut Self>,
        spot: ViewSpot,
        line: i32,
        place: i32,
        act: fn(&mut Browse, Spot, Duration) -> Option<Wish>,
    ) {
        let at = |place| usize::try_from(place).ok();
        let spot = at(line)
            .zip(at(place))
            .and_then(|(line, place)| self::spot(spot, line, place));
        let Some(spot) = spot else {
            return;
        };
        if self.takes_touch() {
            self.browse(|browse, now| act(browse, spot, now));
        }
    }

    /// Goes back from what the viewer sees, whichever shows it.
    #[cfg(target_os = "android")]
    pub fn go_back(self: Pin<&mut Self>) {
        // The player and the linker last as long as the window.
        if self.asks_for_drives() {
            self.browse(Browse::go_back);
        } else if self.playing() {
            let _ = self.rust().player.queue(Player::touch_back);
        } else if self.linking() {
            let _ = self.rust().linker.queue(Linker::touch_back);
        } else if self.failed() {
            self.left();
        } else {
            self.browse(Browse::go_back);
        }
    }

    pub fn is_upright(&self) -> bool {
        self.rust().browse.is_upright()
    }

    pub fn search_for(self: Pin<&mut Self>, text: &QString) {
        if self.takes_touch() {
            self.browse(|browse, _| {
                browse.search_for(&text.to_string());
                None
            });
        }
    }

    pub fn turn(mut self: Pin<&mut Self>, upright: bool) {
        if upright != self.is_upright() {
            self.as_mut().rust_mut().browse.turn(upright);
            self.changed();
        }
    }

    pub fn set_columns(mut self: Pin<&mut Self>, page: i32, columns: i32) {
        let page = usize::try_from(page).ok().and_then(|it| Page::ALL.get(it));
        if let (Some(&page), Ok(columns)) = (page, usize::try_from(columns)) {
            self.as_mut().rust_mut().browse.set_columns(page, columns);
        }
    }

    /// Goes back, without a stop at the menu.
    pub fn touch_back(self: Pin<&mut Self>) {
        if self.takes_touch() {
            self.browse(Browse::touch_back);
        } else if self.failed() {
            self.left();
        }
    }

    /// Reads the library again, which could not be.
    pub fn try_again(self: Pin<&mut Self>) {
        if self.failed() {
            self.load();
        }
    }

    fn takes_touch(&self) -> bool {
        self.asks_for_drives() || !(self.playing() || self.linking() || self.failed())
    }
}
