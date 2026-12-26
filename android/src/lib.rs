//! The library that Android starts: Qt loads it, and calls its `main`.

#![cfg(target_os = "android")]
#![allow(unsafe_code)]

use std::ffi::{c_char, c_int, c_void};

use hearth_kit_ui::android;

/// Runs the application, on the thread of its interface.
///
/// # Safety
///
/// `values` must hold `count` strings, as for the `main` of any program.
// SAFETY: no other library of the application has a function of this name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn main(count: c_int, values: *const *const c_char) -> c_int {
    // SAFETY: Qt gives them as to any program.
    unsafe { android::run(count, values, hearth_cinema::app::main) }
}

/// `Transfers.prepare`: Android may start the application for its downloads
/// alone, without Qt.
// SAFETY: the name that the Java virtual machine gives to that method alone.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_hearth_1console_kit_Transfers_prepare(
    _: *mut c_void,
    _: *mut c_void,
) {
    hearth_cinema::app::log_to_android();
    hearth_cinema::transfers::prepare();
}
