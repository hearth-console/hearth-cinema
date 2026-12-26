//! What an application copies while it may not be shown: `Transfers.java` asks
//! for it, and shows it in the notification.

#![allow(unsafe_code)]

use std::sync::OnceLock;

use jni::EnvUnowned;
use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JClass, JString};

/// The next to be whole.
pub struct Underway {
    /// Empty while nothing is known of it.
    pub name: String,
    pub stage: Stage,
    /// How many are not whole, this one included.
    pub left: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stage {
    /// The part that is here, from 0 to 1.
    Copying(f64),
    Waiting,
    /// For a network that its owner lets it use.
    WaitingForWifi,
}

/// What copies, of an application.
pub trait Transfers: Send + Sync {
    /// `None` when there is nothing left to copy.
    fn underway(&self) -> Option<Underway>;
    /// Gives up all those that are not whole.
    fn cancel(&self);
}

static TRANSFERS: OnceLock<Box<dyn Transfers>> = OnceLock::new();

/// What the notification is about, for the whole process.
pub fn provide(transfers: impl Transfers + 'static) {
    // The first stays.
    let _ = TRANSFERS.set(Box::new(transfers));
}

/// Has the system let the application copy while it is not shown. To call while
/// it is, when there is something to copy.
pub fn keep(allows_metered: bool) {
    crate::android::ffi::keep_transferring(allows_metered);
}

/// As `Transfers.build` reads it: the name comes last, whatever it holds.
fn describe(underway: &Underway) -> String {
    let (stage, part) = match underway.stage {
        Stage::Copying(part) => (0, part),
        Stage::Waiting => (1, 0.0),
        Stage::WaitingForWifi => (2, 0.0),
    };
    let percent = (part * 100.0).clamp(0.0, 100.0).floor();
    format!("{stage}\t{percent}\t{}\t{}", underway.left, underway.name)
}

/// `Transfers.describe`.
// SAFETY: the name that the Java virtual machine gives to that method alone.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_hearth_1console_kit_Transfers_describe<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
) -> JString<'local> {
    env.with_env(|env| -> jni::errors::Result<_> {
        match TRANSFERS.get().and_then(|it| it.underway()) {
            Some(underway) => JString::from_str(env, describe(&underway)),
            None => Ok(JString::null()),
        }
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `Transfers.cancel`.
// SAFETY: the name that the Java virtual machine gives to that method alone.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_hearth_1console_kit_Transfers_cancel<'local>(
    _: EnvUnowned<'local>,
    _: JClass<'local>,
) {
    if let Some(transfers) = TRANSFERS.get() {
        transfers.cancel();
    }
}
