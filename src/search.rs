//! The page where the viewer looks for a title by its name, its genre or who is
//! in it: the keys on the left, with some genres or people below them, and what
//! is found on the right.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use hearth_controller::buttons::Button;
use hearth_kit::words::{has_word, words_of};
use hearth_kit_ui::letter_pad::LetterPad;

use crate::grid::Grid;
use crate::library::{Library, People, Title};

/// How many genres and people are below the keys.
const MOST_IDEAS: usize = 5;
/// There are many more people, who would leave the genres no room.
const MOST_GENRES_TYPED: usize = 2;
/// The genres and the people are looked for from the third letter: before, they
/// hide the titles.
const LEAST: usize = 3;

/// What the page offers to look for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Idea {
    Genre(String),
    Person(String),
}

impl Idea {
    pub fn name(&self) -> &str {
        match self {
            Self::Genre(name) | Self::Person(name) => name,
        }
    }
}

/// Someone in the titles of the library.
#[derive(Debug)]
struct Person {
    name: String,
    /// The name, as [`words`] gives it.
    words: String,
    /// Their places in the library.
    titles: Vec<usize>,
}

/// Where the focus is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Part {
    #[default]
    Keys,
    Ideas,
    Found,
}

#[derive(Debug)]
pub struct Search {
    pad: LetterPad,
    /// The idea that gave the text, when it was not typed.
    chosen: Option<Idea>,
    /// What was typed last, which the ideas follow.
    typed: String,
    part: Part,
    /// The part on the left where the focus comes back to.
    left: Part,
    ideas: Vec<Idea>,
    /// What is found is over the keys, and the ideas are side by side.
    pub upright: bool,
    /// Made once they are looked for, and again with another library: a large
    /// one has many.
    people: Option<Vec<Person>>,
    idea: usize,
    found: Grid,
}

impl Default for Search {
    fn default() -> Self {
        Self {
            pad: LetterPad::default(),
            chosen: None,
            typed: String::new(),
            part: Part::Keys,
            left: Part::Keys,
            ideas: Vec::new(),
            upright: false,
            people: None,
            idea: 0,
            found: Grid::default(),
        }
    }
}

impl Search {
    pub fn text(&self) -> &str {
        self.pad.text()
    }

    pub fn set_columns(&mut self, columns: usize) {
        self.found.set_columns(columns);
    }

    pub fn part(&self) -> Part {
        self.part
    }

    pub fn key(&self) -> usize {
        self.pad.key()
    }

    pub fn ideas(&self) -> &[Idea] {
        &self.ideas
    }

    pub fn idea(&self) -> usize {
        self.idea
    }

    pub fn found(&self) -> &Grid {
        &self.found
    }

    pub fn is_in_found(&self) -> bool {
        self.part == Part::Found
    }

    /// The library was `before`, and was read again.
    pub fn renew(&mut self, before: &Library, library: &Library) {
        self.people = None;
        // The viewer may be about to choose one.
        if self.part != Part::Ideas {
            let idea = self.ideas.get(self.idea).cloned();
            self.offer(library);
            let same = self.ideas.iter().position(|it| Some(it) == idea.as_ref());
            self.idea = same.unwrap_or(self.idea.min(self.ideas.len().saturating_sub(1)));
        }

        let found = self.find(library);
        if self.part != Part::Found && self.found.place() == 0 {
            // The viewer has not looked at them yet: what is new comes first.
            self.found.show(found);
        } else {
            self.found.renew(found, before, library);
        }
        self.leave_what_is_empty();
    }

    /// Whether nothing on the page is above the focus.
    pub fn is_at_top(&self) -> bool {
        match self.part {
            Part::Keys => self.pad.is_on_first_line() && (!self.upright || self.found.is_empty()),
            Part::Ideas => false,
            Part::Found => self.found.is_at_top(),
        }
    }

    /// Whether the key that has the focus acts again while it is held.
    pub fn repeats(&self) -> bool {
        self.part == Part::Keys && self.pad.repeats()
    }

    /// Types, or gives the title that has the focus, for its page to open.
    pub fn confirm(&mut self, library: &Library) -> Option<String> {
        match self.part {
            Part::Found => return self.found.title(library).map(str::to_owned),
            Part::Ideas => {
                let idea = self.ideas.get(self.idea)?.clone();
                self.pad.fill(idea.name());
                self.chosen = Some(idea);
            }
            Part::Keys => {
                self.chosen = None;
                self.pad.press();
                self.follow_typed(library);
            }
        }
        self.look(library);
        None
    }

    /// The keyboard of the system gives the whole text.
    pub fn retype(&mut self, text: &str, library: &Library) {
        self.chosen = None;
        self.pad.type_all(text);
        self.part = Part::Keys;
        self.left = Part::Keys;
        self.follow_typed(library);
        self.look(library);
    }

    fn follow_typed(&mut self, library: &Library) {
        self.pad.text().clone_into(&mut self.typed);
        self.offer(library);
        self.idea = 0;
    }

    fn look(&mut self, library: &Library) {
        let found = self.find(library);
        self.found.show(found);
    }

    /// Those whose name has a word that starts as `text`.
    fn people(&mut self, library: &Library, text: &str) -> Vec<&Person> {
        if !is_enough(text) {
            return Vec::new();
        }
        let people = self.people.get_or_insert_with(|| people(library)).iter();
        people.filter(|it| has_word(&it.words, text)).collect()
    }

    /// The genres and the people that have a word that starts as what is typed,
    /// those of the most titles first; the most common genres when there are
    /// none.
    fn offer(&mut self, library: &Library) {
        let typed = words_of(&self.typed);
        let genres = common_genres(library);
        let mut ideas = Vec::new();
        if is_enough(&typed) {
            let meant = genres
                .iter()
                .filter(|name| has_word(&words_of(name), &typed));
            ideas.extend(meant.take(MOST_GENRES_TYPED).cloned().map(Idea::Genre));
        }
        let mut people = self.people(library, &typed);
        people.sort_by_key(|person| std::cmp::Reverse(person.titles.len()));
        ideas.extend(people.into_iter().map(|it| Idea::Person(it.name.clone())));
        if ideas.is_empty() {
            ideas.extend(genres.into_iter().map(Idea::Genre));
        }
        ideas.truncate(MOST_IDEAS);
        self.ideas = ideas;
    }

    fn find(&mut self, library: &Library) -> Vec<usize> {
        match self.chosen.clone() {
            Some(Idea::Genre(genre)) => (0..library.titles.len())
                .filter(|&item| library.titles[item].genres.contains(&genre))
                .collect(),
            Some(Idea::Person(name)) => {
                let people = self.people.get_or_insert_with(|| people(library));
                let person = people.iter().find(|person| person.name == name);
                person.map_or_else(Vec::new, |person| person.titles.clone())
            }
            None => {
                let text = words_of(self.pad.text());
                let people = self.people(library, &text);
                let theirs = people.iter().flat_map(|person| &person.titles);
                find(library, &text, &theirs.copied().collect())
            }
        }
    }

    pub fn move_focus(&mut self, button: Button) {
        match self.part {
            Part::Keys if self.pad.move_focus(button) => {}
            Part::Keys => match button {
                Button::Up if self.upright => self.go_to_found(),
                Button::Right if !self.upright => self.go_to_found(),
                Button::Down => {
                    self.part = Part::Ideas;
                    self.idea = 0;
                }
                _ => {}
            },
            Part::Ideas if self.upright => match button {
                Button::Up => self.go_to_last_keys(),
                Button::Left => self.idea = self.idea.saturating_sub(1),
                Button::Right => self.idea = (self.idea + 1).min(self.ideas.len() - 1),
                _ => {}
            },
            Part::Ideas => match button {
                Button::Up if self.idea == 0 => self.go_to_last_keys(),
                Button::Up => self.idea -= 1,
                Button::Down => self.idea = (self.idea + 1).min(self.ideas.len() - 1),
                Button::Right => self.go_to_found(),
                _ => {}
            },
            Part::Found if button == Button::Down && self.found.is_at_bottom() => {
                self.leave_found();
            }
            Part::Found if !self.upright && button == Button::Left && self.found.is_at_left() => {
                self.part = self.left;
            }
            Part::Found => self.found.move_focus(button),
        }
        self.leave_what_is_empty();
    }

    /// Gives the focus to what is at this place of a part.
    pub fn point(&mut self, part: Part, place: usize) -> bool {
        let is_there = match part {
            Part::Keys => self.pad.point(place),
            Part::Ideas => place < self.ideas.len(),
            Part::Found => self.found.point(place),
        };
        if !is_there {
            return false;
        }
        if part == Part::Ideas {
            self.idea = place;
        }
        if part != Part::Found {
            self.left = part;
        }
        self.part = part;
        true
    }

    /// Goes from what is found to the keys under it, in an upright window: false
    /// when the focus is not there.
    pub fn leave_found(&mut self) -> bool {
        let leaves = self.upright && self.part == Part::Found;
        if leaves {
            self.part = Part::Keys;
            self.pad.go_to_first_line();
        }
        leaves
    }

    fn go_to_last_keys(&mut self) {
        self.part = Part::Keys;
        self.pad.go_to_last_line();
    }

    fn go_to_found(&mut self) {
        if !self.found.is_empty() {
            self.left = self.part;
            self.part = Part::Found;
        }
    }

    fn leave_what_is_empty(&mut self) {
        let is_empty = match self.part {
            Part::Keys => false,
            Part::Ideas => self.ideas.is_empty(),
            Part::Found => self.found.is_empty(),
        };
        if is_empty {
            self.part = Part::Keys;
        }
    }
}

/// Every genre, those of the most titles first.
fn common_genres(library: &Library) -> Vec<String> {
    let mut carriers = BTreeMap::<&str, usize>::new();
    for genre in library.titles.iter().flat_map(|title| &title.genres) {
        *carriers.entry(genre).or_default() += 1;
    }
    let mut genres: Vec<_> = carriers.into_iter().collect();
    genres.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    genres
        .into_iter()
        .map(|(name, _)| name.to_owned())
        .collect()
}

fn people(library: &Library) -> Vec<Person> {
    let mut titles_of = BTreeMap::<&str, BTreeSet<usize>>::new();
    for (item, title) in library.titles.iter().enumerate() {
        let names = library.people.get(&title.id).map(People::names);
        for name in names.into_iter().flatten() {
            titles_of.entry(name).or_default().insert(item);
        }
    }
    let people = titles_of.into_iter().map(|(name, titles)| Person {
        name: name.to_owned(),
        words: words_of(name),
        titles: titles.into_iter().collect(),
    });
    people.collect()
}

fn is_enough(text: &str) -> bool {
    text.chars().filter(|letter| *letter != ' ').count() >= LEAST
}

/// The titles that have a word that starts as `text`, those whose name starts
/// so first, then those of such a genre, then those `of_people` so named.
/// Without a text, all of them, the last added first.
fn find(library: &Library, text: &str, of_people: &HashSet<usize>) -> Vec<usize> {
    if text.is_empty() {
        let mut all: Vec<_> = (0..library.titles.len()).collect();
        all.sort_by_key(|&item| std::cmp::Reverse(library.titles[item].added));
        return all;
    }
    let joined = text.replace(' ', "");
    let is_enough = is_enough(text);
    let rank = |item: usize, title: &Title, name: &str| {
        let mut genres = title.genres.iter().map(|genre| words_of(genre));
        // "Spider-Man" is also written in one word.
        if name.starts_with(text) || name.replace(' ', "").starts_with(&joined) {
            Some(0)
        } else if has_word(name, text) {
            Some(1)
        } else if is_enough && genres.any(|genre| has_word(&genre, text)) {
            Some(2)
        } else {
            of_people.contains(&item).then_some(3)
        }
    };
    let titles = library.titles.iter().enumerate();
    let mut found: Vec<_> = titles
        .filter_map(|(item, title)| {
            let name = words_of(&title.name);
            Some((rank(item, title, &name)?, name, item))
        })
        .collect();
    found.sort();
    found.into_iter().map(|(.., item)| item).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{Kind, Pictures, Watched};
    use hearth_kit_ui::letter_pad::{COLUMNS as COLUMNS_OF_KEYS, Key, LONGEST};

    fn library(titles: &[(&str, &str)]) -> Library {
        Library {
            titles: titles
                .iter()
                .map(|(name, genre)| Title {
                    id: (*name).to_owned(),
                    kind: Kind::Film,
                    name: (*name).to_owned(),
                    year: None,
                    synopsis: String::new(),
                    genres: vec![(*genre).to_owned()],
                    length: None,
                    added: None,
                    watched: Watched::Never,
                    pictures: Pictures::default(),
                    original_language: None,
                    is_listed: false,
                    on_drive: false,
                    is_downloaded: false,
                })
                .collect(),
            ..Library::default()
        }
    }

    fn films() -> Library {
        library(&[
            ("L’Été dernier", "Drame"),
            ("Le Cœur des hommes", "Comédie"),
            ("Spider-Man", "Action"),
            ("La Dernière Vague", "Drame"),
            ("Vaisseau spatial", "Science-fiction"),
            ("Action Man", "Comédie"),
            ("Miłość", "SF"),
        ])
    }

    fn found(library: &Library, text: &str) -> Vec<String> {
        let found = find(library, &words_of(text), &HashSet::new()).into_iter();
        found
            .map(|item| library.titles[item].name.clone())
            .collect()
    }

    fn genre(name: &str) -> Idea {
        Idea::Genre(name.to_owned())
    }

    fn search(library: &Library) -> Search {
        let mut search = Search::default();
        search.set_columns(4);
        search.renew(&Library::default(), library);
        search
    }

    fn press_on(search: &mut Search, key: Key) {
        let place = LetterPad::keys().position(|it| it == key);
        assert!(place.is_some_and(|place| search.point(Part::Keys, place)));
    }

    fn type_text(search: &mut Search, library: &Library, text: &str) {
        for letter in text.chars() {
            let key = match letter {
                ' ' => Key::Space,
                letter => Key::Letter(letter),
            };
            press_on(search, key);
            assert_eq!(search.confirm(library), None);
        }
    }

    #[test]
    fn a_title_is_found_without_its_accents_nor_its_signs() {
        let films = films();
        assert_eq!(found(&films, "lete"), ["L’Été dernier"]);
        assert_eq!(found(&films, "coeur"), ["Le Cœur des hommes"]);
        for text in ["spider man", "spiderm", "man"] {
            assert!(found(&films, text).contains(&"Spider-Man".to_owned()));
        }
        assert_eq!(found(&films, "milosc"), ["Miłość"]);
        assert_eq!(found(&films, "xyz"), [""; 0]);
    }

    #[test]
    fn the_names_come_before_the_words_and_the_genres() {
        assert_eq!(
            found(&films(), "der"),
            ["La Dernière Vague", "L’Été dernier"]
        );
        assert_eq!(found(&films(), "action"), ["Action Man", "Spider-Man"]);
        // Too short for the genres.
        assert_eq!(found(&films(), "ac"), ["Action Man"]);
        assert_eq!(found(&films(), "Science-fiction"), ["Vaisseau spatial"]);
    }

    #[test]
    fn what_is_typed_is_found_at_once_and_can_be_erased() {
        let films = films();
        let mut search = search(&films);
        assert_eq!(search.found().items().len(), films.titles.len());
        type_text(&mut search, &films, " la  d");
        assert_eq!(search.text(), "la d");
        assert_eq!(search.found().items(), [3]);
        press_on(&mut search, Key::Erase);
        assert!(search.repeats());
        for _ in 0..9 {
            search.confirm(&films);
        }
        assert_eq!(search.text(), "");
        assert_eq!(search.found().items().len(), films.titles.len());
    }

    #[test]
    fn what_the_keyboard_of_the_system_gives_is_found() {
        let films = films();
        let mut search = search(&films);
        search.retype(" L’Été  der ", &films);
        assert_eq!(search.text(), " L’Été  der ");
        assert_eq!(search.found().items().len(), 1);
        search.retype("", &films);
        assert_eq!(search.found().items().len(), films.titles.len());
        search.retype(&"a".repeat(100), &films);
        assert_eq!(search.text().len(), LONGEST);
    }

    #[test]
    fn the_focus_goes_from_the_keys_to_what_is_found_and_back() {
        let films = films();
        let mut search = search(&films);
        assert!(!search.is_at_top());
        search.move_focus(Button::Up);
        assert!(search.is_at_top());
        search.move_focus(Button::Down);
        for _ in 0..COLUMNS_OF_KEYS {
            search.move_focus(Button::Right);
        }
        assert_eq!(search.part(), Part::Found);
        search.move_focus(Button::Down);
        search.move_focus(Button::Right);
        search.move_focus(Button::Right);
        search.move_focus(Button::Right);
        // The last line has three titles.
        assert_eq!(search.found().place(), 6);
        let title = films.titles[search.found().items()[6]].id.clone();
        assert_eq!(search.confirm(&films), Some(title));
        for _ in 0..3 {
            search.move_focus(Button::Left);
        }
        assert_eq!(search.part(), Part::Keys);
        assert_eq!(search.key(), 1 + COLUMNS_OF_KEYS);
    }

    #[test]
    fn what_is_found_is_over_the_keys_of_an_upright_window() {
        let films = films();
        let mut search = search(&films);
        search.upright = true;
        for _ in 0..COLUMNS_OF_KEYS {
            search.move_focus(Button::Right);
        }
        assert_eq!(search.part(), Part::Keys);
        search.move_focus(Button::Up);
        assert!(!search.is_at_top());
        search.move_focus(Button::Up);
        assert_eq!(search.part(), Part::Found);
        assert!(search.is_at_top());
        search.move_focus(Button::Left);
        assert_eq!(search.part(), Part::Found);
        assert!(search.leave_found());
        assert_eq!(search.part(), Part::Keys);
        assert!(!search.leave_found());
        search.move_focus(Button::Up);
        while search.part() == Part::Found {
            search.move_focus(Button::Down);
        }
        while search.part() == Part::Keys {
            search.move_focus(Button::Down);
        }
        assert_eq!(search.idea(), 0);
        search.move_focus(Button::Right);
        assert_eq!(search.idea(), 1);
        search.move_focus(Button::Up);
        assert_eq!(search.part(), Part::Keys);
    }

    #[test]
    fn a_genre_is_chosen_under_the_keys() {
        let films = films();
        let mut search = search(&films);
        for _ in 0..COLUMNS_OF_KEYS {
            search.move_focus(Button::Down);
        }
        assert_eq!(search.part(), Part::Ideas);
        assert_eq!(search.ideas()[..2], ["Comédie", "Drame"].map(genre));
        search.confirm(&films);
        assert_eq!(search.found().items().len(), 2);
        // The next one is close.
        search.move_focus(Button::Right);
        search.move_focus(Button::Left);
        assert_eq!(search.part(), Part::Ideas);
        while search.ideas()[search.idea()] != genre("SF") {
            search.move_focus(Button::Down);
        }
        search.confirm(&films);
        assert_eq!(search.found().items(), [6]);
        while search.part() == Part::Ideas {
            search.move_focus(Button::Up);
        }
        assert_eq!(search.part(), Part::Keys);
    }

    #[test]
    fn someone_is_found_by_their_name_and_then_all_their_titles() {
        let mut films = films();
        for (title, maker, actor) in [
            ("Spider-Man", "Sam Raimi", "Léa Martin"),
            ("Action Man", "Léa Martin", "Ann Lee"),
            ("Vaisseau spatial", "Martine Roy", "Martine Roy"),
        ] {
            let people = People {
                makers: vec![maker.to_owned()],
                actors: vec![actor.to_owned()],
            };
            films.people.insert(title.to_owned(), people);
        }
        let person = |name: &str| Idea::Person(name.to_owned());
        let mut search = search(&films);
        type_text(&mut search, &films, "ma");
        assert_eq!(search.ideas()[0], genre("Comédie"));
        type_text(&mut search, &films, "rt");
        assert_eq!(
            search.ideas(),
            [person("Léa Martin"), person("Martine Roy")]
        );
        assert_eq!(search.found().items(), [5, 2, 4]);

        search.part = Part::Ideas;
        search.confirm(&films);
        assert_eq!(
            (search.text(), search.found().items()),
            ("Léa Martin", &[2, 5][..])
        );
        // The other one is still offered.
        search.renew(&films, &films);
        assert_eq!(search.ideas()[1], person("Martine Roy"));
        assert_eq!(search.found().items(), [2, 5]);
    }

    #[test]
    fn a_genre_is_offered_before_the_people_who_would_hide_it() {
        let mut films = films();
        let people = People {
            makers: Vec::new(),
            actors: ["Coma", "Comb", "Come", "Comi", "Como"]
                .map(str::to_owned)
                .into(),
        };
        films.people.insert("Spider-Man".to_owned(), people);
        let mut search = search(&films);
        type_text(&mut search, &films, "com");
        assert_eq!(search.ideas().len(), MOST_IDEAS);
        assert_eq!(search.ideas()[0], genre("Comédie"));

        // What has the focus does not change under the viewer.
        search.part = Part::Ideas;
        search.renew(&films, &library(&[("Heat", "Action")]));
        assert_eq!(search.ideas()[0], genre("Comédie"));
    }

    #[test]
    fn nothing_found_leaves_the_focus_on_the_keys() {
        let films = films();
        let mut search = search(&films);
        type_text(&mut search, &films, "xyz");
        search.move_focus(Button::Right);
        press_on(&mut search, Key::Erase);
        search.move_focus(Button::Right);
        assert_eq!(search.part(), Part::Keys);
    }

    #[test]
    fn the_focus_stays_on_its_title_when_the_library_is_read_again() {
        let films = films();
        let mut search = search(&films);
        type_text(&mut search, &films, "la");
        search.part = Part::Found;
        let more = library(&[("La Belle Équipe", ""), ("La Dernière Vague", "")]);
        search.renew(&films, &more);
        assert_eq!(
            more.titles[search.found().items()[search.found().place()]].id,
            "La Dernière Vague"
        );
        // The place they left is kept too, but what is new comes first for who
        // has not looked yet.
        search.part = Part::Keys;
        search.renew(&more, &more);
        assert_eq!(search.found().place(), 1);
        type_text(&mut search, &more, " ");
        let newer = library(&[("La Aa", ""), ("La Belle Équipe", "")]);
        search.renew(&more, &newer);
        assert_eq!(search.found().place(), 0);
        search.part = Part::Found;
        search.renew(&films, &Library::default());
        assert_eq!(search.part(), Part::Keys);
    }
}
