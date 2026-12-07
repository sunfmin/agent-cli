//! Ends a server a test spawned as a container being stopped ends it, with
//! SIGTERM: it drains and returns from `main`, so its coverage is written.
//! Killed, it writes none, and what its tests check reads as untested.

use std::{
    process::Child,
    thread,
    time::{Duration, Instant},
};

/// How long a server has to end before it is killed.
const BOUND: Duration = Duration::from_secs(5);

/// Sends `child` SIGTERM: whether it was sent.
#[cfg(unix)]
pub fn terminate(child: &Child) -> bool {
    std::process::Command::new("kill")
        .args(["-TERM", &child.id().to_string()])
        .status()
        .is_ok_and(|status| status.success())
}

/// Nothing to send here: the child is killed.
#[cfg(not(unix))]
pub fn terminate(_: &Child) -> bool {
    false
}

/// Ends `child`, unless it has ended: sent SIGTERM, and killed when it has
/// not ended within [`BOUND`].
pub fn stop(child: &mut Child) {
    // One that ended is waited for: its id may be another process's now.
    if matches!(child.try_wait(), Ok(None)) && terminate(child) {
        let start = Instant::now();
        while matches!(child.try_wait(), Ok(None)) && start.elapsed() < BOUND {
            thread::sleep(Duration::from_millis(10));
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}
