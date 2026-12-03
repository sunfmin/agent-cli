//! `{{name}}`'s effect crate: `handle` answers every command. It reads the
//! world, asks `{{crate}}_core` what to do, and does it; the binary calls it
//! in-process.

use {{crate}}_core::{Answer, Request};

/// Answers `request`: the one function every command runs through.
pub fn handle(request: Request) -> Answer {
    match request {
        Request::Doctor => Answer::Doctor {
            findings: Vec::new(),
        },
    }
}
