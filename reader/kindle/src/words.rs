//! What the interface says, in each language that it speaks. The words that the
//! applications share are in `docs/interface.md`.

use hearth_reader_core::naming::{Kind, Name};
use hearth_reader_core::novel::PAGES;
use hearth_reader_core::shelf::Progress;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    English,
    French,
}

impl Language {
    /// Of a locale, as the system writes it.
    pub fn of_locale(locale: &str) -> Self {
        if locale.starts_with("fr") {
            Self::French
        } else {
            Self::English
        }
    }

    pub const fn words(self) -> &'static Words {
        match self {
            Self::English => &ENGLISH,
            Self::French => &FRENCH,
        }
    }
}

macro_rules! words {
    ($($name:ident: $english:literal, $french:literal;)*) => {
        pub struct Words {
            language: Language,
            $(pub $name: &'static str,)*
        }

        const ENGLISH: Words = Words {
            language: Language::English,
            $($name: $english,)*
        };

        const FRENCH: Words = Words {
            language: Language::French,
            $($name: $french,)*
        };
    };
}

words! {
    home: "Home", "Accueil";
    see_all: "See all", "Tout voir";
    resume: "Continue reading", "Reprendre";
    downloaded: "Downloaded", "Téléchargées";
    on_kindle: "On the Kindle", "Sur la Kindle";
    search: "Search for a series", "Rechercher une série";
    settings: "Settings", "Paramètres";
    close: "Close", "Fermer";
    back: "Back", "Retour";
    cancel: "Cancel", "Annuler";
    previous: "Previous", "Précédent";
    next: "Next", "Suivant";
    read: "Read", "Lire";
    finished: "Finished", "Lu";
    loading: "Loading…", "Chargement…";
    brightness: "Brightness", "Luminosité";
    warmth: "Warmth", "Chaleur";
    airplane: "Airplane mode", "Mode avion";
    contents: "Contents", "Sommaire";
    text: "Text", "Texte";
    typeface: "Typeface", "Police";
    size: "Size", "Taille";
    margins: "Margins", "Marges";
    narrow: "Narrow", "Étroites";
    medium: "Medium", "Moyennes";
    wide: "Wide", "Larges";
    spacing: "Line spacing", "Interligne";
    tight: "Tight", "Serré";
    normal: "Normal", "Normal";
    loose: "Loose", "Aéré";
    theme: "Theme", "Thème";
    light: "Light", "Clair";
    dark: "Dark", "Sombre";
    page_number: "Page number", "Numéro de page";
    shown: "Shown", "Affiché";
    hidden: "Hidden", "Masqué";
    one_page: "One page", "Une page";
    two_pages: "Two pages", "Deux pages";
    strip: "Strip", "Défilement";
    right_to_left: "Right to left", "De droite à gauche";
    left_to_right: "Left to right", "De gauche à droite";
    shift: "Shift by one page", "Décaler d’une page";
    read_on: "Read on", "Lire la suite";
    close_book: "Close the book", "Fermer le livre";
    download: "Download", "Télécharger";
    download_series: "Download the series", "Télécharger la série";
    cancel_download: "Cancel the download", "Annuler le téléchargement";
    cancel_downloads: "Cancel the downloads", "Annuler les téléchargements";
    remove_download: "Remove the download", "Supprimer le téléchargement";
    remove_downloads: "Remove the downloads", "Supprimer les téléchargements";
    to_read_away: "To read away from home, download again.",
        "Pour lire loin de chez vous, il faudra télécharger à nouveau.";
    remove: "Remove", "Supprimer";
    copied: "Downloaded", "Téléchargé";
    waiting: "Waiting", "En attente";
    copy_failed: "Not downloaded", "Non téléchargé";
    no_room: "Not enough space", "Pas assez d’espace";
    mark_read: "Mark as read", "Marquer comme lu";
    mark_unread: "Mark as unread", "Marquer comme non lu";
    nothing_matches: "Nothing matches.", "Rien ne correspond.";
    nothing_here: "There is nothing to read here yet.",
        "Il n’y a encore rien à lire ici.";
    nothing_to_read: "Nothing to read yet", "Rien à lire pour l’instant";
    how_to_start: "Copy your books to the “books” folder of the Kindle, or link your Komga, Kavita, Jellyfin or OPDS server.",
        "Copiez vos livres dans le dossier «\u{a0}books\u{a0}» de la Kindle, ou reliez votre serveur Komga, Kavita, Jellyfin ou OPDS.";
    link_server: "Link a comic server", "Relier un serveur de BD";
    unreachable: "The comic server isn't answering.", "Le serveur de BD ne répond pas.";
    check_server: "Check that it is turned on, and on the same network.",
        "Vérifiez qu’il est allumé, et sur le même réseau.";
    sign_in_again: "The comic server asks you to sign in again.",
        "Le serveur de BD vous demande de vous reconnecter.";
    went_wrong: "Something went wrong with your comics.",
        "Un problème est survenu avec vos BD.";
    sign_in: "Sign in", "Se connecter";
    try_again: "Try again", "Réessayer";
    quit: "Quit", "Quitter";
    quit_question: "Quit Hearth Reader?", "Quitter Hearth Reader\u{a0}?";
    quit_detail: "Your place in each book is kept.",
        "Votre page est conservée dans chaque livre.";
    sign_out: "Sign out", "Se déconnecter";
    sign_out_detail: "Your comics stay on the server, and your place in each of them too. The downloads are removed.",
        "Vos BD restent sur le serveur, et la page où vous en êtes aussi. Les téléchargements sont supprimés.";
    sign_out_detail_places: "Your comics stay on the server. Your place in each of them and the downloads are removed.",
        "Vos BD restent sur le serveur. La page où vous en êtes dans chacune et les téléchargements sont supprimés.";
    places_question: "Where do you want to resume?", "D’où voulez-vous reprendre\u{a0}?";
    places_detail: "You have read this on another device too.",
        "Vous l’avez aussi lu sur un autre appareil.";
    at_the_start: "At the start", "Au début";
    at_the_end: "At the end", "À la fin";
    damaged: "This book is damaged", "Ce livre est endommagé";
    damaged_detail: "Its pages cannot be read.", "Ses pages sont illisibles.";
    page_missing: "This page cannot be read.", "Cette page est illisible.";
    cannot_open: "This book cannot be opened", "Impossible d’ouvrir ce livre";
    unsupported: "Its file is protected, or of a kind that is not supported.",
        "Son fichier est protégé, ou d’un type non pris en charge.";
    refused: "The server doesn't let your account read it. Ask the person who runs the server, or sign in again in the settings.",
        "Le serveur ne laisse pas votre compte le lire. Demandez à la personne qui s’occupe du serveur, ou reconnectez-vous dans les réglages.";
    in_a_moment: "Try again in a moment.", "Réessayez dans un instant.";
    servers: "Servers", "Serveurs";
    open: "Open", "Ouvrir";
    link_a_server: "Link a server", "Relier un serveur";
    rename: "Rename", "Renommer";
    change_account: "Change account", "Changer de compte";
    reconnect: "Sign in again", "Se reconnecter";
    connected: "Connected", "Connecté";
    not_answering: "Not answering", "Ne répond pas";
    in_trouble: "In trouble", "En difficulté";
    server_detail: "Komga, Kavita, Jellyfin or OPDS, on a computer of your home or elsewhere. Several can be linked.",
        "Komga, Kavita, Jellyfin ou OPDS, sur un ordinateur chez vous ou ailleurs. Vous pouvez en relier plusieurs.";
    link: "Link", "Relier";
    ask_address: "What is the address of your server?",
        "Quelle est l’adresse de votre serveur\u{a0}?";
    ask_name: "What is the name of your account?", "Quel est le nom de votre compte\u{a0}?";
    ask_server_name: "What do you want to call this server?",
        "Comment voulez-vous appeler ce serveur\u{a0}?";
    ask_password: "What is the password?", "Quel est le mot de passe\u{a0}?";
    address_detail: "Komga, Kavita, Jellyfin or an OPDS catalogue, such as 192.168.1.5 or comics.example.org",
        "Komga, Kavita, Jellyfin ou un catalogue OPDS, par exemple 192.168.1.5 ou comics.example.org";
    no_answer: "Nothing answers at this address.", "Rien ne répond à cette adresse.";
    untrusted: "The certificate of this server cannot be trusted.",
        "Le certificat de ce serveur n’est pas fiable.";
    no_server: "There is no server of comics or novels at this address.",
        "Il n’y a pas de serveur de BD ou de romans à cette adresse.";
    too_old: "This server is too old. Its owner can update it.",
        "Ce serveur est trop ancien. Son propriétaire peut le mettre à jour.";
    wrong_password: "The name or the password is wrong.",
        "Le nom ou le mot de passe est incorrect.";
    server_failed: "Something went wrong on the server. Try again.",
        "Le serveur a rencontré un problème. Réessayez.";
    connecting: "Connecting…", "Connexion…";
    space: "Space", "Espace";
    done: "Done", "OK";
    letters: "abc", "abc";
}

/// Spaces where a line may not end.
const NO_BREAK: char = '\u{a0}';

impl Words {
    /// Where a book was left.
    pub fn left_at(&self, progress: Progress, is_novel: bool) -> String {
        if progress.finished {
            return self.at_the_end.to_owned();
        }
        if progress.page == 0 {
            return self.at_the_start.to_owned();
        }
        if !is_novel {
            return format!("Page {}", self.number(progress.page + 1));
        }
        let share = (progress.page * 100 / (PAGES - 1)).clamp(1, 100);
        let share = self.percent(share as u8);
        match self.language {
            Language::English => format!("At {share}"),
            Language::French => format!("À {share}"),
        }
    }

    pub fn on_this_device(&self, place: &str) -> String {
        match self.language {
            Language::English => format!("{place}, on this device"),
            Language::French => format!("{place}, sur cet appareil"),
        }
    }

    pub fn on_another_device(&self, place: &str) -> String {
        match self.language {
            Language::English => format!("{place}, on another device"),
            Language::French => format!("{place}, sur un autre appareil"),
        }
    }

    pub fn percent(&self, share: u8) -> String {
        match self.language {
            Language::English => format!("{share}%"),
            Language::French => format!("{share}{NO_BREAK}%"),
        }
    }

    /// The thousands apart.
    pub fn number(&self, number: usize) -> String {
        let digits = number.to_string();
        let gap = match self.language {
            Language::English => ',',
            Language::French => NO_BREAK,
        };
        let mut written = String::new();
        for (at, digit) in digits.char_indices() {
            if at > 0 && (digits.len() - at).is_multiple_of(3) {
                written.push(gap);
            }
            written.push(digit);
        }
        written
    }

    /// Where one is, from 1, and how many there are.
    pub fn place(&self, at: usize, of: usize) -> String {
        let (at, of) = (self.number(at), self.number(of));
        match self.language {
            Language::English => format!("{at} of {of}"),
            Language::French => format!("{at} sur {of}"),
        }
    }

    pub fn volume(&self, name: &Name) -> String {
        let Name {
            kind,
            number,
            title,
        } = name;
        let numbered = match (self.language, kind) {
            (_, Kind::Other) => return title.clone(),
            (_, Kind::Volume) => format!("Volume {number}"),
            (Language::English, Kind::Chapter) => format!("Chapter {number}"),
            (Language::French, Kind::Chapter) => format!("Chapitre {number}"),
        };
        match (self.language, title.as_str()) {
            (_, "") => numbered,
            (Language::English, _) => format!("{numbered}: {title}"),
            (Language::French, _) => format!("{numbered}{NO_BREAK}: {title}"),
        }
    }

    /// How many there are of what is read, in one word: a book, or its pages.
    pub fn books(&self, count: usize) -> String {
        let number = self.number(count);
        match (self.language, count) {
            (Language::English, 1) => "1 book".to_owned(),
            (Language::English, _) => format!("{number} books"),
            (Language::French, 0 | 1) => format!("{number} livre"),
            (Language::French, _) => format!("{number} livres"),
        }
    }

    pub fn pages(&self, count: usize) -> String {
        format!("{} pages", self.number(count))
    }

    /// What the first button of a series does with a book.
    pub fn read_book(&self, book: &str, progress: &Progress) -> String {
        match self.language {
            Language::English if progress.finished => format!("Read {book} again"),
            Language::English if progress.is_started() => format!("Resume {book}"),
            Language::English => format!("Read {book}"),
            Language::French if progress.finished => format!("Relire {book}"),
            Language::French if progress.is_started() => format!("Reprendre {book}"),
            Language::French => format!("Lire {book}"),
        }
    }

    pub fn recent(&self, library: &str) -> String {
        match self.language {
            Language::English => format!("Recently added: {library}"),
            Language::French => format!("Ajoutées récemment{NO_BREAK}: {library}"),
        }
    }

    pub fn quoted(&self, text: &str) -> String {
        match self.language {
            Language::English => format!("“{text}”"),
            Language::French => format!("«{NO_BREAK}{text}{NO_BREAK}»"),
        }
    }

    pub fn end_of(&self, book: &str) -> String {
        let book = self.quoted(book);
        match self.language {
            Language::English => format!("End of {book}"),
            Language::French => format!("Fin de {book}"),
        }
    }

    pub fn remove_download_of(&self, book: &str) -> String {
        let book = self.quoted(book);
        match self.language {
            Language::English => format!("Remove the download of {book}?"),
            Language::French => format!("Supprimer le téléchargement de {book}{NO_BREAK}?"),
        }
    }

    pub fn remove_downloads_of(&self, count: usize) -> String {
        let books = self.books(count);
        match self.language {
            Language::English => format!("Remove the download of {books}?"),
            Language::French => format!("Supprimer le téléchargement de {books}{NO_BREAK}?"),
        }
    }

    pub fn sign_out_of(&self, server: &str) -> String {
        let server = self.quoted(server);
        match self.language {
            Language::English => format!("Sign out of {server}?"),
            Language::French => format!("Se déconnecter de {server}{NO_BREAK}?"),
        }
    }

    pub fn change_account_of(&self, server: &str) -> String {
        let server = self.quoted(server);
        match self.language {
            Language::English => format!("Change the account of {server}?"),
            Language::French => format!("Changer le compte de {server}{NO_BREAK}?"),
        }
    }

    pub fn unreachable_named(&self, server: &str) -> String {
        let server = self.quoted(server);
        match self.language {
            Language::English => format!("The {server} server isn't answering."),
            Language::French => format!("Le serveur {server} ne répond pas."),
        }
    }

    pub fn sign_in_again_to(&self, server: &str) -> String {
        let server = self.quoted(server);
        match self.language {
            Language::English => format!("The {server} server asks you to sign in again."),
            Language::French => format!("Le serveur {server} vous demande de vous reconnecter."),
        }
    }

    /// An account, and the address of its server.
    pub fn person_at(&self, person: &str, host: &str) -> String {
        match (self.language, person) {
            (_, "") => host.to_owned(),
            (Language::English, _) => format!("{person}, at {host}"),
            (Language::French, _) => format!("{person}, sur {host}"),
        }
    }

    pub fn name_on(&self, server: &str, is_email: bool) -> String {
        match (self.language, is_email) {
            (Language::English, false) => format!("The one you use on {server}."),
            (Language::English, true) => format!("On {server}, it is an email address."),
            (Language::French, false) => format!("Celui que vous utilisez sur {server}."),
            (Language::French, true) => format!("Sur {server}, c’est une adresse e-mail."),
        }
    }

    pub fn low_battery(&self, level: u8) -> String {
        let level = self.percent(level);
        match self.language {
            Language::English => format!("Low battery: {level}"),
            Language::French => format!("Batterie faible{NO_BREAK}: {level}"),
        }
    }

    pub fn left_in_chapter(&self, pages: usize) -> String {
        let count = self.number(pages);
        match (self.language, pages) {
            (Language::English, 0) => "Last page of this chapter".to_owned(),
            (Language::English, 1) => "1 more page in this chapter".to_owned(),
            (Language::English, _) => format!("{count} more pages in this chapter"),
            (Language::French, 0) => "Dernière page de ce chapitre".to_owned(),
            (Language::French, 1) => "Encore 1 page dans ce chapitre".to_owned(),
            (Language::French, _) => format!("Encore {count} pages dans ce chapitre"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_as_each_language_does() {
        let (english, french) = (Language::English.words(), Language::French.words());
        assert_eq!(english.place(152, 1078), "152 of 1,078");
        assert_eq!(french.place(152, 1_234_078), "152 sur 1\u{a0}234\u{a0}078");
        assert_eq!(french.percent(8), "8\u{a0}%");
        assert_eq!(french.number(0), "0");
        assert_eq!(Language::of_locale("fr_FR.UTF-8"), Language::French);
        assert_eq!(Language::of_locale("en_GB.UTF-8"), Language::English);
        assert_eq!(Language::of_locale(""), Language::English);
    }

    #[test]
    fn a_place_is_told_as_the_book_is_read() {
        let french = Language::French.words();
        let at = |page| Progress {
            page,
            ..Progress::default()
        };
        assert_eq!(french.left_at(at(0), false), "Au début");
        assert_eq!(french.left_at(at(11), false), "Page 12");
        assert_eq!(french.left_at(at(3), true), "À 1\u{a0}%");
        assert_eq!(french.left_at(at(425), true), "À 42\u{a0}%");
    }
}
