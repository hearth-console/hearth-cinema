//! What the keys of Android do: those of the remote of a television, and the
//! buttons of a controller, which Android tells as keys too.

use hearth_controller::buttons::Button;

/// What a key of a remote asks of what plays, whatever has the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Play,
    Pause,
    PlayOrPause,
    Rewind,
    Forward,
}

/// What a key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Button(Button),
    /// Of what plays.
    Command(Command),
}

/// The keys that are down on one device.
#[derive(Debug, Default)]
pub struct Down(Vec<i32>);

impl Down {
    /// Whether a key of these acts as it is pressed. One of what plays does
    /// nothing with others, nor another with it: the remote lies under someone.
    pub fn press(&mut self, code: i32) -> bool {
        if self.0.contains(&code) {
            return false;
        }
        let acts = self
            .0
            .iter()
            .all(|other| !is_command(*other) && !is_command(code));
        self.0.push(code);
        acts
    }

    pub fn release(&mut self, code: i32) {
        self.0.retain(|other| *other != code);
    }
}

fn is_command(code: i32) -> bool {
    matches!(key(code), Some(Key::Command(_)))
}

/// That of a remote, and of the gesture of the system.
pub const BACK: i32 = 4;

/// The key of this code, from `android.view.KeyEvent`. Those of the volume, and
/// others, are left to the system.
///
/// Android names the buttons of every controller by their places, whatever is
/// printed on them.
pub fn key(code: i32) -> Option<Key> {
    Some(match code {
        19 => Key::Button(Button::Up),
        20 => Key::Button(Button::Down),
        21 => Key::Button(Button::Left),
        22 => Key::Button(Button::Right),
        // The centre of the pad of a remote, enter, and the bottom button.
        23 | 66 | 96 => Key::Button(Button::Confirm),
        // And the right button.
        BACK | 97 => Key::Button(Button::Back),
        99 => Key::Button(Button::Context),
        100 => Key::Button(Button::Action),
        102 => Key::Button(Button::Previous),
        103 => Key::Button(Button::Next),
        104 => Key::Button(Button::LeftTrigger),
        105 => Key::Button(Button::RightTrigger),
        // Start, or the menu key of a remote.
        82 | 108 => Key::Button(Button::Menu),
        85 => Key::Command(Command::PlayOrPause),
        126 => Key::Command(Command::Play),
        // Pause and stop: only going back leaves it.
        127 | 86 => Key::Command(Command::Pause),
        89 => Key::Command(Command::Rewind),
        90 => Key::Command(Command::Forward),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remote_and_a_controller_confirm_and_go_back() {
        for code in [23, 66, 96] {
            assert_eq!(key(code), Some(Key::Button(Button::Confirm)));
        }
        for code in [4, 97] {
            assert_eq!(key(code), Some(Key::Button(Button::Back)));
        }
    }

    #[test]
    fn a_key_of_what_plays_only_acts_alone() {
        const FORWARD: i32 = 90;
        const PLAY: i32 = 126;
        const LEFT: i32 = 21;
        const RIGHT: i32 = 22;
        let mut down = Down::default();
        assert!(down.press(FORWARD));
        assert!(!down.press(FORWARD));
        assert!(!down.press(PLAY));
        assert!(!down.press(LEFT));
        for code in [FORWARD, PLAY, LEFT] {
            down.release(code);
        }
        // `Buttons` judges the others among them.
        assert!(down.press(LEFT));
        assert!(down.press(RIGHT));
        assert!(!down.press(PLAY));
    }

    #[test]
    fn the_system_keeps_its_keys() {
        // Home, the two of the volume, power and mute.
        for code in [3, 24, 25, 26, 164] {
            assert_eq!(key(code), None);
        }
    }
}
