//! What a touch does.

use hearth_reader_core::novel::text::{Setting, Step, Text, Theme, Typeface};

/// Of a button, or of another place on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// The place only covers what is under it.
    Nothing,
    /// Opens the card of the light, or closes it.
    Status,
    Brightness,
    Warmth,
    Airplane,
    /// Closes the notice.
    Notice,
    /// What is at this row and this column of the page, as the state counts them.
    Choose(usize, usize),
    /// The page at this place among those of the menu.
    Top(usize),
    /// Shows what can be done with a book.
    Options(usize),
    /// Asks whether to leave.
    Quit,
    /// Closes what is open.
    Back,
    /// A side of the page that is read.
    Aside(Side),
    /// Shows the controls over the page, or takes them away.
    Controls,
    /// Goes to where the finger is on the slider.
    Seek,
    Contents,
    /// How the text looks.
    Text,
    Set(TextAction),
    /// Closes the dialog without an answer.
    Dismiss,
    /// Goes back to the last page from the end of the book.
    LastPage,
    /// The keyboard, which follows the finger by itself.
    Keyboard,
    CancelTyping,
    /// The parts of a list that does not fit on the screen.
    ListNext,
    ListPrevious,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAction {
    Smaller,
    Larger,
    Typeface(Typeface),
    Margins(Step),
    Spacing(Step),
    Theme(Theme),
    Count(bool),
}

impl TextAction {
    pub fn change(self, text: &mut Text) {
        match self {
            Self::Smaller => text.change(Setting::Size, false, false),
            Self::Larger => text.change(Setting::Size, true, false),
            Self::Typeface(typeface) => text.typeface = typeface,
            Self::Margins(margins) => text.margins = margins,
            Self::Spacing(spacing) => text.spacing = spacing,
            Self::Theme(theme) => text.theme = theme,
            Self::Count(is_counted) => text.is_counted = is_counted,
        }
    }
}
