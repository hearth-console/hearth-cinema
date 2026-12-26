//! The servers that an application is linked to, in the order in which they were
//! linked, and what each of them is called.

use std::io;
use std::path::PathBuf;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::files;

/// Someone who is signed in to a server.
pub trait Account: Clone + Serialize + DeserializeOwned {
    /// Tells this account from any other, of this server or not.
    fn owner(&self) -> String;
    /// The kind of the server, as those who use it know it.
    fn kind(&self) -> &str;
    /// The address of the server, as it can be shown.
    fn site(&self) -> &str;
    /// The same without how it is reached, which tells its reader nothing.
    fn host(&self) -> &str {
        let site = self.site();
        site.split_once("://").map_or(site, |(_, host)| host)
    }
    /// Who is signed in; empty where anyone may enter.
    fn person(&self) -> &str;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Linked<A> {
    /// The one that was chosen for it, if any.
    pub name: Option<String>,
    pub account: A,
}

/// Kept in a file from one run to the next.
#[derive(Debug)]
pub struct Servers<A> {
    file: PathBuf,
    all: Vec<Linked<A>>,
    is_kept: bool,
}

impl<A: Account> Servers<A> {
    /// Those of this file; none when it cannot be read.
    pub fn open(file: PathBuf) -> Self {
        let all = files::read_undamaged(&file).unwrap_or_else(|error| {
            warn!(%error, "the servers have to be linked again");
            None
        });
        Self {
            is_kept: all.is_some(),
            all: all.unwrap_or_default(),
            file,
        }
    }

    /// Whether the file holds just these.
    pub fn is_kept(&self) -> bool {
        self.is_kept
    }

    /// Whether a server that is not among them is one that the user has not linked.
    /// After a damaged file, some may still have to be linked again.
    pub fn are_all(&self) -> bool {
        self.is_kept && !files::aside(&self.file).exists()
    }

    pub fn all(&self) -> &[Linked<A>] {
        &self.all
    }

    /// Links a server, in the place of that of the owner `before`, or of the same
    /// account: it keeps the name that was chosen for it.
    pub fn link(&mut self, account: A, before: Option<&str>) -> io::Result<()> {
        let owner = account.owner();
        let is_same = |it: &Linked<A>| it.account.owner() == owner;
        let place = before.and_then(|before| self.place(before));
        match place.or_else(|| self.all.iter().position(is_same)) {
            Some(place) => {
                self.all[place].account = account;
                let mut index = 0;
                // Two of them may have become the same.
                self.all.retain(|it| {
                    index += 1;
                    index - 1 == place || it.account.owner() != owner
                });
            }
            None => self.all.push(Linked {
                name: None,
                account,
            }),
        }
        self.write()
    }

    /// `None` gives back the name that it has by itself.
    pub fn rename(&mut self, owner: &str, name: Option<String>) -> io::Result<()> {
        if let Some(place) = self.place(owner) {
            self.all[place].name = name;
        }
        self.write()
    }

    /// What was set aside may hold its key too.
    pub fn unlink(&mut self, owner: &str) -> io::Result<()> {
        self.all.retain(|it| it.account.owner() != owner);
        self.write().and(files::remove(&files::aside(&self.file)))
    }

    fn place(&self, owner: &str) -> Option<usize> {
        self.all.iter().position(|it| it.account.owner() == owner)
    }

    fn write(&mut self) -> io::Result<()> {
        self.is_kept = false;
        files::keep(&self.file, &self.all)?;
        self.is_kept = true;
        Ok(())
    }
}

/// What each of these servers is called: the name that was chosen for it, or else
/// its kind, with as much of where it is and who is signed in as tells it from the
/// others, and a number when nothing that can be shown does.
pub fn names<A: Account>(all: &[&Linked<A>]) -> Vec<String> {
    let by_itself = |it: &Linked<A>, detail: usize| {
        let account = &it.account;
        let parts = [account.kind(), account.host(), account.person()];
        let parts = parts.into_iter().take(detail + 1);
        let parts: Vec<&str> = parts.filter(|part| !part.is_empty()).collect();
        parts.join(" · ")
    };
    let others = |index: usize| {
        let others = all.iter().enumerate();
        others.filter_map(move |(at, it)| (at != index).then_some(*it))
    };
    let name = |(index, it): (usize, &&Linked<A>)| {
        if let Some(name) = &it.name {
            return name.clone();
        }
        let is_alone = |detail: &usize| {
            let name = by_itself(it, *detail);
            others(index).all(|other| match &other.name {
                Some(chosen) => *chosen != name,
                None => by_itself(other, *detail) != name,
            })
        };
        by_itself(it, (0..2).find(is_alone).unwrap_or(2))
    };
    let mut names: Vec<String> = all.iter().enumerate().map(name).collect();
    for at in 0..names.len() {
        let is_taken = |name: &String| names[..at].contains(name);
        if all[at].name.is_none() && is_taken(&names[at]) {
            let numbered = (2..).map(|number| format!("{} {number}", names[at]));
            if let Some(free) = numbered.into_iter().find(|name| !is_taken(name)) {
                names[at] = free;
            }
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    struct Someone(String, String, String);

    impl Account for Someone {
        fn owner(&self) -> String {
            format!("{} {}", self.1, self.2)
        }

        fn kind(&self) -> &str {
            &self.0
        }

        fn site(&self) -> &str {
            &self.1
        }

        fn person(&self) -> &str {
            &self.2
        }
    }

    fn someone(kind: &str, site: &str, person: &str) -> Someone {
        Someone(kind.to_owned(), site.to_owned(), person.to_owned())
    }

    fn called(servers: &Servers<Someone>) -> Vec<String> {
        names(&servers.all().iter().collect::<Vec<_>>())
    }

    #[test]
    fn a_name_says_as_much_as_it_takes() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let mut servers = Servers::open(directory.path().join("servers.json"));
        servers.link(someone("Komga", "http://nas", "Ada"), None)?;
        servers.link(someone("Kavita", "http://nas:5000", "Ada"), None)?;
        assert_eq!(called(&servers), ["Komga", "Kavita"]);
        servers.link(someone("Komga", "https://books.home", ""), None)?;
        assert_eq!(
            called(&servers),
            ["Komga · nas", "Kavita", "Komga · books.home"]
        );
        servers.link(someone("Komga", "http://nas", "Bob"), None)?;
        assert_eq!(called(&servers)[0], "Komga · nas · Ada");

        servers.rename("http://nas Ada", Some("Attic".to_owned()))?;
        assert_eq!(called(&servers)[0], "Attic");
        assert_eq!(called(&servers)[3], "Komga · nas");

        // Two that show nothing else are still told apart.
        servers.unlink("http://nas Bob")?;
        servers.link(someone("Komga", "ftp://books.home", ""), None)?;
        let last = ["Komga · books.home", "Komga · books.home 2"];
        assert_eq!(called(&servers)[2..], last);
        Ok(())
    }

    #[test]
    fn a_server_keeps_its_place_and_its_name() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let file = directory.path().join("servers.json");
        let mut servers = Servers::open(file.clone());
        assert!(!servers.is_kept());
        for site in ["one", "two", "three"] {
            servers.link(someone("Komga", site, "Ada"), None)?;
        }
        servers.rename("one Ada", Some("Attic".to_owned()))?;
        // It has moved, and then another account signs in.
        servers.link(someone("Komga", "four", "Ada"), Some("one Ada"))?;
        servers.link(someone("Kavita", "four", "Ada"), None)?;
        assert_eq!(called(&servers)[0], "Attic");
        assert_eq!(servers.all()[0].account.0, "Kavita");
        assert_eq!(servers.all().len(), 3);
        // It takes the place of one that was linked already.
        servers.link(someone("Komga", "three", "Ada"), Some("four Ada"))?;
        servers.unlink("two Ada")?;

        let again = Servers::<Someone>::open(file);
        assert!(again.is_kept());
        let again = again.all();
        assert_eq!(again, servers.all());
        assert_eq!(again.len(), 1);
        assert_eq!(again[0].name.as_deref(), Some("Attic"));
        Ok(())
    }

    #[test]
    fn a_damaged_list_is_not_an_empty_one() -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let file = directory.path().join("servers.json");
        fs::write(&file, r#"[{"name":"#)?;
        let mut servers = Servers::open(file.clone());
        assert!(!servers.is_kept() && servers.all().is_empty());
        assert!(directory.path().join("servers.damaged").exists());
        servers.link(someone("Komga", "nas", "Ada"), None)?;
        assert!(servers.is_kept() && !servers.are_all());
        // It held the key too.
        servers.unlink("nas Ada")?;
        assert!(!directory.path().join("servers.damaged").exists());
        assert!(servers.are_all());
        Ok(())
    }
}
