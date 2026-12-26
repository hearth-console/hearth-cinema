//! The copy of a file of a server to the disk: it goes on where it was after the
//! server, the network or the application has gone away.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use ureq::http::Response;
use ureq::http::header::{
    ACCEPT_ENCODING, CONTENT_LENGTH, CONTENT_RANGE, HeaderName, IF_RANGE, LAST_MODIFIED, RANGE,
};
use ureq::typestate::WithoutBody;
use ureq::{Body, RequestBuilder};

use crate::http::Error;

/// How much of a file is asked for at once, in bytes: little enough to arrive
/// within the time that a request is given, on a slow network too.
const STEP: u64 = 4 << 20;
const BUFFER: usize = 256 << 10;
/// What the disk keeps free for all the rest, in bytes.
const RESERVE: u64 = 1 << 30;
/// After a failure, twice as long each time.
const SHORTEST_REST: Duration = Duration::from_secs(5);
const LONGEST_REST: Duration = Duration::from_secs(5 * 60);

/// What is known of a file on its server.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Original {
    /// In bytes, once it is known.
    pub size: Option<u64>,
    /// Changes with the file, when the server tells it.
    pub version: Option<String>,
}

/// A part of a file.
pub struct Part {
    /// Where it is in the file, in bytes: at its beginning when the file is no
    /// more the one that was asked for.
    pub start: u64,
    /// The size of the whole file.
    pub size: u64,
    /// As in [`Original`].
    pub version: Option<String>,
    pub content: Box<dyn Read>,
}

impl Part {
    /// Asks for a file from `start` on, `length` bytes at most. `version` is that of
    /// what was read before `start`.
    pub fn request(
        request: RequestBuilder<WithoutBody>,
        start: u64,
        length: u64,
        version: Option<&str>,
    ) -> RequestBuilder<WithoutBody> {
        let end = start.saturating_add(length) - 1;
        let request = request
            .header(ACCEPT_ENCODING, "identity")
            .header(RANGE, format!("bytes={start}-{end}"));
        match version {
            Some(version) => request.header(IF_RANGE, version),
            None => request,
        }
    }
}

impl TryFrom<Response<Body>> for Part {
    type Error = Error;

    fn try_from(answer: Response<Body>) -> Result<Self, Error> {
        let (start, size) = extent(&answer).ok_or(Error::Missing)?;
        Ok(Self {
            start,
            size,
            version: header(&answer, LAST_MODIFIED).map(ToOwned::to_owned),
            content: Box::new(answer.into_body().into_reader()),
        })
    }
}

/// Where an answer starts in the file, and the size of the file. A server that
/// does not cut it gives it whole.
fn extent(answer: &Response<Body>) -> Option<(u64, u64)> {
    match header(answer, CONTENT_RANGE) {
        Some(range) => {
            let (extent, size) = range.strip_prefix("bytes ")?.split_once('/')?;
            let (start, _) = extent.split_once('-')?;
            Some((start.parse().ok()?, size.parse().ok()?))
        }
        None => Some((0, header(answer, CONTENT_LENGTH)?.parse().ok()?)),
    }
}

fn header(answer: &Response<Body>, name: HeaderName) -> Option<&str> {
    answer.headers().get(name)?.to_str().ok()
}

/// Why a file is not whole.
#[derive(Debug, thiserror::Error)]
pub enum Halt {
    /// Nobody wants it now.
    #[error("the copy is not to go on now")]
    Stopped,
    #[error("the disk has not enough room")]
    NoRoom,
    #[error("the server has the file no more")]
    Gone,
    #[error(transparent)]
    Server(Error),
    #[error(transparent)]
    Disk(io::Error),
    /// The connection was lost.
    #[error("the file is cut short: {0}")]
    Short(io::Error),
}

impl Halt {
    /// Whether it may go better later.
    pub fn is_trouble(&self) -> bool {
        matches!(self, Self::Server(_) | Self::Disk(_) | Self::Short(_))
    }
}

impl From<Error> for Halt {
    fn from(error: Error) -> Self {
        match error {
            Error::Missing => Self::Gone,
            error => Self::Server(error),
        }
    }
}

impl From<io::Error> for Halt {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Self::NoRoom,
            _ => Self::Disk(error),
        }
    }
}

/// What is copied, which the application knows.
pub trait Copying {
    fn original(&mut self) -> &mut Original;

    /// As in [`Part::request`].
    fn part(&self, start: u64, length: u64, version: Option<&str>) -> Result<Part, Halt>;

    /// Remembers what is known of the original from now on.
    fn note(&mut self) -> Result<(), Halt>;

    /// This much is here, in bytes: more than when the copy started, or not.
    fn tell(&mut self, received: u64, has_progressed: bool) -> Result<(), Halt>;
}

/// Copies what is missing of a file. It is in `part`, in the same directory, until it
/// is whole.
pub fn copy(copying: &mut impl Copying, part: &Path, whole: &Path) -> Result<(), Halt> {
    let mut file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(part)?;
    // What is here is of no use without the size and the version.
    let mut received = match copying.original().size {
        Some(_) => file.metadata()?.len(),
        None => 0,
    };
    let had = received;
    while copying.original().size != Some(received) {
        let Original { size, version } = copying.original().clone();
        let next = match copying.part(received, STEP, version.as_deref()) {
            // The file has shrunk.
            Err(Halt::Server(Error::Failed(ureq::Error::StatusCode(416)))) if received > 0 => {
                *copying.original() = Original::default();
                received = 0;
                continue;
            }
            next => next?,
        };
        if next.start > received {
            return Err(Halt::Gone);
        }
        let is_same = size == Some(next.size) && version == next.version;
        if !is_same && next.start > 0 {
            *copying.original() = Original::default();
            received = 0;
            continue;
        }
        file.set_len(next.start)?;
        file.seek(SeekFrom::Start(next.start))?;
        if !is_same {
            // What was here must never pass for a part of this version.
            file.sync_all()?;
            *copying.original() = Original {
                size: Some(next.size),
                version: next.version.clone(),
            };
            copying.note()?;
        }
        let directory = whole.parent().unwrap_or(Path::new("."));
        if fs4::available_space(directory)? < next.size.saturating_sub(next.start) + RESERVE {
            return Err(Halt::NoRoom);
        }
        received = write(copying, &mut file, next, had)?;
    }
    file.sync_all()?;
    fs::rename(part, whole)?;
    Ok(())
}

/// Gives how much of the file is here then.
fn write(copying: &mut impl Copying, file: &mut File, part: Part, had: u64) -> Result<u64, Halt> {
    let Part {
        start,
        size,
        mut content,
        ..
    } = part;
    let mut received = start;
    let mut buffer = vec![0; BUFFER];
    copying.tell(received, received > had)?;
    while received < size {
        let read = content.read(&mut buffer).map_err(Halt::Short)?;
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read])?;
        received += read as u64;
        copying.tell(received, received > had)?;
    }
    if received == start {
        return Err(Halt::Short(io::ErrorKind::UnexpectedEof.into()));
    }
    Ok(received)
}

/// How long the server is left alone after each failure.
#[derive(Debug)]
pub struct Rests(Duration);

impl Default for Rests {
    fn default() -> Self {
        Self(SHORTEST_REST)
    }
}

impl Rests {
    pub fn take(&mut self) -> Duration {
        let rest = self.0;
        self.0 = LONGEST_REST.min(rest * 2);
        rest
    }
}
