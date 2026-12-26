//! What the reader types: the way to a server, or what to look for.

use hearth_design::text_entry::{
    self, Button as Key, Charset, Input, Kind, Limit, Reply, TextEntry,
};
use hearth_kit::servers::{Account as _, Linked};

use super::{Dialog, Order, Page, Request, Sign, State, Subject};
use crate::server::{self, Account, Found, Password};
use crate::shelf::ShelfId;

/// Longer than any address, name, password or title, in characters.
const LONGEST: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    Address,
    Name,
    Password,
    Search,
    /// What a server is to be called.
    ServerName,
}

/// Why what was typed did not do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    Unreachable,
    Untrusted,
    /// Something else answers at this address.
    NoServer,
    TooOld,
    Refused,
    Failed,
}

impl From<&server::Error> for Trouble {
    fn from(error: &server::Error) -> Self {
        match error {
            server::Error::Unreachable(_) => Self::Unreachable,
            server::Error::Untrusted(_) => Self::Untrusted,
            server::Error::Refused => Self::Refused,
            server::Error::TooOld => Self::TooOld,
            server::Error::Unknown => Self::NoServer,
            server::Error::Failed(_) => Self::Failed,
        }
    }
}

#[derive(Debug)]
pub struct Asking {
    pub question: Question,
    pub entry: TextEntry,
    /// What the server is to answer.
    request: Option<Request>,
    pub trouble: Option<Trouble>,
    way: Way,
    /// The one that signed in, until the reader agrees that it takes the place of
    /// another.
    account: Option<Account>,
}

/// What was typed so far on the way to a server.
#[derive(Debug, Default)]
struct Way {
    found: Option<Found>,
    address: String,
    name: String,
    /// The server that is linked already, when it is about one.
    linked: Option<ShelfId>,
}

impl Asking {
    /// Whether the server is to answer.
    pub fn is_waiting(&self) -> bool {
        self.request.is_some()
    }

    /// The kind of the server that was found, if any.
    pub fn server(&self) -> Option<server::Kind> {
        self.way.found.as_ref().map(|found| found.kind)
    }
}

impl State {
    /// What the reader types, if this answers their last question and they did
    /// not give up.
    fn answered(&mut self, request: Request) -> Option<&mut Asking> {
        let asking = self.asking.as_mut()?;
        asking.request.take_if(|awaited| *awaited == request)?;
        Some(asking)
    }

    pub(super) fn learn_found(&mut self, request: Request, found: server::Result<Found>) {
        let Some(asking) = self.answered(request) else {
            return;
        };
        match found {
            Ok(found) if found.is_open => {
                asking.request = Some(request);
                self.orders.push(Order::SignIn {
                    request,
                    found,
                    name: String::new(),
                    password: Password(String::new()),
                });
            }
            Ok(found) => {
                asking.way.found = Some(found);
                self.ask_text(Question::Name);
            }
            Err(error) => asking.trouble = Some(Trouble::from(&error)),
        }
    }

    pub(super) fn learn_account(&mut self, request: Request, account: server::Result<Account>) {
        let Some(asking) = self.answered(request) else {
            return;
        };
        match account {
            Ok(account) => {
                let before = asking.way.linked;
                let known = before.and_then(|before| Some((before, self.account(before)?)));
                match known {
                    Some((before, known)) if known.owner() != account.owner() => {
                        if let Some(asking) = &mut self.asking {
                            asking.account = Some(account);
                        }
                        self.ask(Dialog::Replace(before));
                    }
                    _ => self.order_link(account, before),
                }
            }
            Err(error) => asking.trouble = Some(Trouble::from(&error)),
        }
    }

    /// The reader agrees that the one that signed in takes the place of this server.
    pub(super) fn replace(&mut self, before: ShelfId) {
        let asking = self.asking.as_mut();
        if let Some(account) = asking.and_then(|asking| asking.account.take()) {
            self.order_link(account, Some(before));
        }
    }

    fn order_link(&mut self, account: Account, before: Option<ShelfId>) {
        self.asking = None;
        self.open_page_of_menu(Page::Home);
        self.home.row = None;
        self.orders.push(Order::Link { account, before });
    }

    pub(super) fn link(&mut self, shelf: ShelfId, replaced: &[ShelfId], account: Account) {
        let place_of = |shelf: &ShelfId| self.servers.iter().position(|(id, _)| id == shelf);
        // The first is the one that the reader changed.
        let place = replaced.iter().find_map(place_of);
        let place = place.unwrap_or(self.servers.len());
        let before = self.servers.get(place);
        let name = before.and_then(|(_, before)| before.name.clone());
        self.servers
            .insert(place, (shelf, Linked { name, account }));
        for server in replaced {
            self.forget_server(*server);
        }
        self.change_books();
        self.load_row(shelf);
        self.home.arrange(&self.shelves());
    }

    pub(super) fn next_request(&mut self) -> Request {
        self.request += 1;
        self.request
    }

    pub(super) fn ask_text(&mut self, question: Question) {
        let way = self.asking.take().map(|asking| asking.way);
        self.ask_on(question, way.unwrap_or_default());
    }

    /// Asks for the way to a server, from what is known of it when it is `linked`
    /// already.
    pub(super) fn ask_server(&mut self, linked: Option<ShelfId>) {
        let known = linked.and_then(|server| self.account(server));
        let way = known.map(|account| Way {
            found: None,
            address: account.site().to_owned(),
            name: account.name.clone(),
            linked,
        });
        self.ask_on(Question::Address, way.unwrap_or_default());
    }

    /// Asks what a server is to be called.
    pub(super) fn ask_name(&mut self, server: ShelfId) {
        let way = Way {
            name: self.server_name(server).unwrap_or_default(),
            linked: Some(server),
            ..Way::default()
        };
        self.ask_on(Question::ServerName, way);
    }

    fn ask_on(&mut self, question: Question, way: Way) {
        let (text, kind, charset) = match question {
            Question::Address => (&*way.address, Kind::Address, Charset::VisibleAscii),
            Question::Name | Question::ServerName => (&*way.name, Kind::Text, Charset::Any),
            Question::Password => ("", Kind::Password, Charset::Any),
            Question::Search => ("", Kind::Text, Charset::Any),
        };
        let request = text_entry::Request {
            text: text.to_owned(),
            kind,
            // Without a name, a server is called as it is by itself.
            min_chars: usize::from(question != Question::ServerName),
            max: Limit::Chars(LONGEST),
            charset,
        };
        self.asking = Some(Asking {
            question,
            entry: TextEntry::new(request, self.preferences.arrangement),
            request: None,
            trouble: None,
            way,
            account: None,
        });
        if self.page() != Page::Asking {
            self.pages.push(Page::Asking);
        }
    }

    fn search(&mut self, words: String) {
        self.pages.push(Page::Grid);
        let request = self.open_grid(Subject::Search(words.clone()));
        let shelves = self.shelves();
        if let Some(grid) = self.grids.last_mut() {
            grid.found = shelves.iter().map(|shelf| (*shelf, None)).collect();
        }
        self.orders
            .extend(shelves.into_iter().map(|shelf| Order::Search {
                request,
                shelf,
                words: words.clone(),
            }));
    }

    fn rename(&mut self, server: ShelfId, name: &str) {
        let name = (!name.is_empty()).then(|| name.to_owned());
        // The one that it has by itself is not a choice.
        if name == self.server_name(server) {
            return;
        }
        if let Some((_, linked)) = self.servers.iter_mut().find(|(id, _)| *id == server) {
            linked.name.clone_from(&name);
            self.orders.push(Order::Rename(server, name));
            // The libraries of the same name have that of their server.
            self.home.arrange(&self.shelves());
        }
    }

    /// Gives the keyboard what happens while it is open.
    pub fn type_in(&mut self, now_ms: u64, input: Input) {
        let Some(asking) = &mut self.asking else {
            return;
        };
        if asking.is_waiting() && input != Input::Tick {
            if matches!(input, Input::Pressed(Key::Back) | Input::Cancel) {
                // Only the last choice is taken back.
                asking.request = None;
            }
            return;
        }
        let before = asking.entry.given_back();
        let reply = asking.entry.handle(now_ms, input);
        if asking.entry.given_back() != before {
            asking.trouble = None;
        }
        match reply {
            Reply::Nothing => {}
            Reply::Boundary(direction) => self.signs.push(Sign::Nudge(direction)),
            Reply::Arranged(arrangement) => {
                self.preferences.arrangement = arrangement;
                self.orders.push(Order::Keep(self.preferences));
            }
            Reply::Cancelled => match asking.question {
                Question::Password => self.ask_text(Question::Name),
                Question::Name => self.ask_text(Question::Address),
                Question::Address | Question::Search | Question::ServerName => self.go_back(),
            },
            Reply::Done(text) => {
                // It stays open under the answer, which may ask to correct it.
                asking.entry.handle(now_ms, Input::ReleaseAll);
                self.typed(text);
            }
        }
    }

    /// When [`Input::Tick`] is due, if ever.
    pub fn typing_deadline_ms(&self) -> Option<u64> {
        self.asking.as_ref()?.entry.next_deadline_ms()
    }

    fn typed(&mut self, text: String) {
        let request = self.next_request();
        let Some(asking) = &mut self.asking else {
            return;
        };
        asking.trouble = None;
        match asking.question {
            Question::Address => {
                asking.way.address.clone_from(&text);
                asking.request = Some(request);
                self.orders.push(Order::Find {
                    request,
                    address: text,
                });
            }
            Question::Name => {
                asking.way.name = text;
                self.ask_text(Question::Password);
            }
            Question::Password => {
                if let Some(found) = asking.way.found.clone() {
                    asking.request = Some(request);
                    self.orders.push(Order::SignIn {
                        request,
                        found,
                        name: asking.way.name.clone(),
                        password: Password(text),
                    });
                }
            }
            Question::Search => {
                self.go_back();
                self.search(text);
            }
            Question::ServerName => {
                let server = asking.way.linked;
                self.go_back();
                if let Some(server) = server {
                    self.rename(server, text.trim());
                }
            }
        }
    }
}
