//! What the system says of the network, for what should not cost the viewer.
//!
//! Where nothing tells, it is free: only Android bills by the byte, and it does.

use std::sync::{Mutex, PoisonError};

type Listener = Box<dyn Fn(bool) + Send>;

struct Network {
    is_metered: bool,
    listeners: Vec<Listener>,
}

/// Until Android tells, nothing is taken to be free.
static NETWORK: Mutex<Network> = Mutex::new(Network {
    is_metered: cfg!(target_os = "android"),
    listeners: Vec::new(),
});

/// Calls `listener` with whether the network is billed by the byte, at once and
/// then whenever it changes.
pub fn follow(listener: impl Fn(bool) + Send + 'static) {
    let mut network = NETWORK.lock().unwrap_or_else(PoisonError::into_inner);
    listener(network.is_metered);
    network.listeners.push(Box::new(listener));
}

/// What the system says of the network now.
pub fn tell(is_metered: bool) {
    let mut network = NETWORK.lock().unwrap_or_else(PoisonError::into_inner);
    if network.is_metered != is_metered {
        network.is_metered = is_metered;
        for listener in &network.listeners {
            listener(is_metered);
        }
    }
}
