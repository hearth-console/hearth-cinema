//! What goes between an application and its activity, `HearthActivity.java`: its
//! start and its end, the keys, the drives and the log.

#![allow(unsafe_code)]

#[cfg(feature = "decoders")]
mod decoders;

use std::collections::HashMap;
use std::ffi::{CStr, CString, OsStr, OsString, c_char, c_int, c_void};
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::slice;
use std::sync::{Mutex, PoisonError};

use hearth_controller::buttons::{Button, Device};
use hearth_controller::labels::{self, Labels};
use hearth_controller::{Change, Hand, Heard};
use hearth_kit::mounts::{self, Access};

use crate::keys::{self, Command, Down, Key};
use crate::touch;

/// Who takes the commands of a remote, from any thread: false once it is gone.
pub type Commanded = Box<dyn Fn(Command) -> bool + Send + Sync>;

/// Who is told of the keys.
struct Listener {
    used: &'static [Button],
    labels: Labels,
    /// By device.
    down: HashMap<usize, Down>,
    hear: Box<dyn Fn(Heard) -> bool + Send + Sync>,
    command: Option<Commanded>,
    go_back: Box<dyn Fn() -> bool + Send + Sync>,
}

static LISTENER: Mutex<Option<Listener>> = Mutex::new(None);

#[cxx::bridge(namespace = "hearth::kit")]
pub(crate) mod ffi {
    // SAFETY: declared with the header that defines them; they only call the
    // methods of the activity, which any thread may do.
    unsafe extern "C++" {
        include!("hearth-kit-ui/drives_android.h");
        fn drives() -> Vec<String>;
        #[rust_name = "can_read_drives"]
        fn canReadDrives() -> bool;
        #[rust_name = "can_ask_for_drives"]
        fn canAskForDrives() -> bool;
        #[rust_name = "ask_for_drives"]
        fn askForDrives();

        include!("hearth-kit-ui/updates_android.h");
        #[rust_name = "may_install"]
        fn mayInstall() -> bool;
        #[rust_name = "allow_installing"]
        fn allowInstalling();
        fn install(file: &str);

        include!("hearth-kit-ui/transfers_android.h");
        #[rust_name = "keep_transferring"]
        fn keepTransferring(allows_metered: bool);
    }
}

#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

unsafe extern "C" {
    fn atexit(last: extern "C" fn()) -> c_int;
    fn _exit(status: c_int) -> !;
}

/// Runs an application, on the thread of its interface: what the `main` of its
/// library does, with what Qt calls it with. `application` tells whether nothing
/// failed.
///
/// # Safety
///
/// `values` must hold `count` strings, as for the `main` of any program.
pub unsafe fn run(
    count: c_int,
    values: *const *const c_char,
    application: impl FnOnce(Vec<OsString>) -> bool,
) -> c_int {
    let count = usize::try_from(count).unwrap_or_default();
    // SAFETY: the caller gives as many strings, which last as long as it runs.
    let arguments = unsafe { slice::from_raw_parts(values, count) }
        .iter()
        .map(|value| unsafe { CStr::from_ptr(*value) })
        .map(|value| OsStr::from_bytes(value.to_bytes()).to_owned())
        .collect();
    let status = c_int::from(!application(arguments));
    // The last function given is the first that `exit`, which Qt calls next, runs.
    // SAFETY: `end` lasts as long as the process. Without room for it, the
    // process ends as any other.
    unsafe { atexit(end) };
    status
}

/// Ends the process at once. The threads that Android starts to decode what
/// plays outlive it, and `exit` destroys what they still use. Android has no use
/// for the status.
extern "C" fn end() {
    // SAFETY: it may be called at any time.
    unsafe { _exit(0) }
}

/// The log of the device, under this name. Each write is a line of its own.
pub struct Log(pub &'static CStr);

impl Write for Log {
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        const INFO: c_int = 4;
        let text = CString::new(line.trim_ascii_end())?;
        // SAFETY: both strings last until it returns.
        unsafe { __android_log_write(INFO, self.0.as_ptr(), text.as_ptr()) };
        Ok(line.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Tells `hear` the presses of the buttons in `used`, and `command` those of the
/// keys that act on what plays: without it, they are left to the system.
/// `go_back` is for the gesture of the system, while the application is used by
/// touch. The remote is taken to be in hand.
pub fn listen(
    used: &'static [Button],
    hear: Box<dyn Fn(Heard) -> bool + Send + Sync>,
    command: Option<Commanded>,
    go_back: Box<dyn Fn() -> bool + Send + Sync>,
) {
    let mut listener = Listener {
        used,
        labels: Labels::default(),
        down: HashMap::new(),
        hear,
        command,
        go_back,
    };
    listener.hold(Labels::Remote);
    *LISTENER.lock().unwrap_or_else(PoisonError::into_inner) = Some(listener);
}

/// Whether its owner lets the application read the drives.
pub fn access_to_drives() -> Access {
    Access {
        is_given: ffi::can_read_drives(),
        ask: ffi::can_ask_for_drives().then_some(ffi::ask_for_drives),
    }
}

/// Tells [`hearth_kit::mounts`] where the drives are.
pub(crate) fn tell_drives() {
    mounts::tell(|| ffi::drives().into_iter().map(PathBuf::from).collect());
}

impl Listener {
    fn hold(&mut self, labels: Labels) {
        if labels != self.labels {
            self.labels = labels;
            (self.hear)(Heard::Hand(Hand {
                labels,
                confirms_right: false,
            }));
        }
    }

    /// Whether the key does something. `change` is `None` when it is still down.
    fn take(&mut self, code: i32, change: Option<bool>, device: usize, labels: Labels) -> bool {
        let Some(key) = keys::key(code) else {
            return false;
        };
        if code == keys::BACK && labels == Labels::Remote && touch::is_used() {
            if change == Some(true) {
                (self.go_back)();
            }
            return true;
        }
        if let Key::Button(button) = key
            && !self.used.contains(&button)
        {
            return false;
        }
        if matches!(key, Key::Command(_)) && self.command.is_none() {
            return false;
        }
        let down = self.down.entry(device).or_default();
        let acts = match change {
            Some(true) => down.press(code),
            Some(false) => {
                down.release(code);
                true
            }
            None => false,
        };
        if !acts {
            return true;
        }
        let is_down = change == Some(true);
        if is_down {
            self.hold(labels);
        }
        match key {
            Key::Button(button) => {
                let change = if is_down {
                    Change::Pressed(button)
                } else {
                    Change::Released(button)
                };
                (self.hear)(Heard::Button(Device::Controller(device), change));
            }
            Key::Command(asked) => {
                if let Some(command) = self.command.as_ref().filter(|_| is_down) {
                    command(asked);
                }
            }
        }
        true
    }
}

/// `HearthActivity.take`, as [`Listener::take`].
// SAFETY: the name that the Java virtual machine gives to that method alone.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_hearth_1console_kit_HearthActivity_take(
    _: *mut c_void,
    _: *mut c_void,
    code: c_int,
    is_down: u8,
    repeats: u8,
    device: c_int,
    is_controller: u8,
    vendor: c_int,
    product: c_int,
) -> u8 {
    let labels = if is_controller != 0 {
        labels::of(u16::try_from(vendor).ok(), u16::try_from(product).ok())
    } else {
        Labels::Remote
    };
    let change = (repeats == 0).then_some(is_down != 0);
    // Negative for the keys that come from no device.
    let device = usize::try_from(device).unwrap_or(usize::MAX);
    LISTENER
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_mut()
        .is_some_and(|listener| listener.take(code, change, device, labels))
        .into()
}

/// `Connection.changed`.
// SAFETY: the name that the Java virtual machine gives to that method alone.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_hearth_1console_kit_Connection_changed(
    _: *mut c_void,
    _: *mut c_void,
    is_metered: u8,
) {
    hearth_kit::network::tell(is_metered != 0);
}

/// `Drives.changed`.
// SAFETY: the name that the Java virtual machine gives to that method alone.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_hearth_1console_kit_Drives_changed(
    _: *mut c_void,
    _: *mut c_void,
) {
    tell_drives();
}
