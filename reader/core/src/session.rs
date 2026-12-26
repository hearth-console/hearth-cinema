//! A run of the application, whatever shows it: the state, and the threads that work
//! for it.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use hearth_design::text_entry::Input;
use hearth_kit::notes::Notes;
use hearth_kit::servers::Servers;
use tracing::warn;

use crate::copies::Store;
use crate::drive::Drives;
use crate::gallery::{Gallery, Limits};
use crate::novel::Novels;
use crate::reading::Habit;
use crate::server::Account;
use crate::shelf;
use crate::shelves::Shelves;
use crate::state::{DRIVES, News, Page, Preferences, State};
use crate::worker::{Kept, Tell, Workers};

/// How many spreads after the one that is seen are read before they are asked
/// for.
const AHEAD: usize = 3;

pub struct Session {
    pub state: State,
    started: Instant,
    drives: Arc<Drives>,
    shelves: Arc<Shelves>,
    novels: Arc<Novels>,
    /// What the threads need, until there is something to hear them.
    kept: Option<(Kept, Servers<Account>, Notes<Habit>)>,
    workers: Option<Workers>,
    gallery: Option<Arc<Gallery>>,
    /// How many pixels of the screen there are in each of the view.
    pub density: f64,
    /// What the gallery was told to prepare last.
    prepared: Option<(shelf::Key, Vec<(usize, u32)>)>,
}

impl Session {
    /// The preferences are those of a reader who chose nothing yet.
    pub fn open(
        kept: Kept,
        store: Store,
        drives: Arc<Drives>,
        preferences: Preferences,
    ) -> io::Result<Self> {
        let shelves = Arc::new(Shelves::new(Arc::clone(&drives), store, kept.read()?));
        let servers = kept.servers();
        let preferences = kept
            .preferences()
            .unwrap_or_else(|error| {
                warn!(%error, "the settings have to be chosen again");
                None
            })
            .unwrap_or(preferences);
        let habits = kept.habits()?;
        let linked = servers.all().iter();
        let linked = linked.map(|it| Ok((shelves.link(&it.account)?, it.clone())));
        let linked = linked.collect::<io::Result<Vec<_>>>()?;
        if servers.are_all()
            && let Err(error) = shelves.forget_others()
        {
            warn!(%error, "books that nobody can read are left on this device");
        }
        Ok(Self {
            state: State::new(linked, preferences),
            started: Instant::now(),
            drives,
            novels: Arc::new(Novels::new(Arc::clone(&shelves))),
            shelves,
            kept: Some((kept, servers, habits)),
            workers: None,
            gallery: None,
            density: 1.0,
            prepared: None,
        })
    }

    /// Starts the threads, which end with this, and gives the pictures that
    /// they read. Only these directories are shown, if any, and else the drives.
    pub fn start(
        &mut self,
        directories: Vec<PathBuf>,
        limits: Limits,
        tell: Tell,
    ) -> io::Result<Arc<Gallery>> {
        let learn = Arc::clone(&tell);
        let gallery = Arc::new(Gallery::open(
            Arc::clone(&self.shelves),
            Arc::clone(&self.novels),
            limits,
            Box::new(move |book, page, size| {
                learn(News::Size(book, page, size));
            }),
        )?);
        self.gallery = Some(Arc::clone(&gallery));
        if let Some((kept, servers, habits)) = self.kept.take() {
            let shelves = Arc::clone(&self.shelves);
            let novels = Arc::clone(&self.novels);
            let tell = Arc::clone(&tell);
            self.workers = Some(Workers::start(
                shelves, novels, kept, servers, habits, tell,
            )?);
        }
        if directories.is_empty() {
            let drives = Arc::clone(&self.drives);
            let novels = Arc::clone(&self.novels);
            let follow = move |is_plugged| {
                novels.let_go(DRIVES);
                tell(News::Drives { is_plugged })
            };
            if let Err(error) = drives.follow(follow) {
                warn!(%error, "the drives are not shown");
            }
        } else {
            self.drives.show(&directories);
        }
        self.obey();
        Ok(gallery)
    }

    /// Gives the threads what the state asks for.
    fn obey(&mut self) {
        let orders = self.state.take_orders();
        if let Some(workers) = &self.workers {
            for order in orders {
                workers.send(order);
            }
        }
        self.prepare();
    }

    /// Has the pages read that are seen and those that come next, before the view
    /// asks for them.
    fn prepare(&mut self) {
        let Some(gallery) = &self.gallery else {
            return;
        };
        let ahead = self.state.reading().map(|reading| {
            let pages = reading.ahead(AHEAD).into_iter();
            let pages = pages.map(|(page, width)| (page, (width * self.density).round() as u32));
            (reading.book.key.clone(), pages.collect())
        });
        if self.prepared != ahead {
            gallery.prepare(ahead.clone());
            self.prepared = ahead;
        }
    }

    pub fn learn(&mut self, news: News) {
        if let Some(gallery) = &self.gallery {
            match &news {
                News::Drives { .. } => gallery.forget(DRIVES),
                News::Linked { replaced, .. } => {
                    replaced.iter().for_each(|shelf| gallery.forget(*shelf));
                }
                _ => {}
            }
        }
        self.state.learn(news);
        self.obey();
    }

    /// Changes the state, and has done what it asks for.
    pub fn act(&mut self, act: impl FnOnce(&mut State)) {
        act(&mut self.state);
        self.obey();
    }

    /// Gives what the reader does to the on-screen keyboard. False when it is not
    /// there.
    pub fn type_in(&mut self, input: Input) -> bool {
        let is_there = self.state.page() == Page::Asking;
        if is_there {
            let now = self.now_ms();
            self.act(|state| state.type_in(now, input));
        }
        is_there
    }

    /// Since the start.
    pub fn now_ms(&self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX)
    }
}
