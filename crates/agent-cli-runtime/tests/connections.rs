//! A server answers every connection while others are kept open: many
//! kept-alive connections opened at once against a just-started server,
//! each one sending a request while the others stay open, are each
//! answered, none left waiting for another to close.

use std::{
    io::{ErrorKind, Read, Write},
    net::TcpStream,
    thread,
    time::{Duration, Instant},
};

use agent_cli_runtime::{
    Outcome,
    serve::{Api, Server},
};
use clap::Command;
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize)]
struct Pong;

impl Outcome for Pong {
    fn exit_code(&self) -> u8 {
        0
    }
    fn http_status(&self) -> u16 {
        200
    }
}

/// More connections than the pool of tiny_http, the server before, started
/// workers for (4).
const CONNECTIONS: usize = 16;

/// How long a connection may wait for its answer.
const BOUND: Duration = Duration::from_secs(3);

/// A server on a free port, just started, and its address.
fn started() -> String {
    let server = Server::bind("127.0.0.1:0").unwrap();
    let address = server.address().to_string();
    let api = Api::new(&Command::new("tool").subcommand(Command::new("ping")), &[]);
    thread::spawn(move || server.run(&api, |_: Value| Pong));
    address
}

/// Whether `connection`, sent one request, is answered its head within
/// `BOUND`; it stays open.
fn answered(mut connection: &TcpStream) -> bool {
    connection
        .write_all(b"GET /healthz HTTP/1.1\r\nHost: tool\r\n\r\n")
        .unwrap();
    let deadline = Instant::now() + BOUND;
    let mut read = Vec::new();
    let mut buffer = [0; 1024];
    while !read.windows(4).any(|end| end == b"\r\n\r\n") {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return false;
        }
        connection.set_read_timeout(Some(left)).unwrap();
        match connection.read(&mut buffer) {
            Ok(0) => return false,
            Ok(n) => read.extend_from_slice(&buffer[..n]),
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                return false;
            }
            Err(error) => panic!("reading an answer: {error}"),
        }
    }
    read.starts_with(b"HTTP/1.1 200")
}

#[test]
fn every_kept_alive_connection_opened_at_once_is_answered_while_the_others_stay_open() {
    for run in 0..8 {
        let address = started();
        let connections: Vec<TcpStream> = (0..CONNECTIONS)
            .map(|_| TcpStream::connect(&address).unwrap())
            .collect();
        let unanswered: Vec<usize> = connections
            .iter()
            .enumerate()
            .filter(|(_, connection)| !answered(connection))
            .map(|(index, _)| index)
            .collect();
        assert!(
            unanswered.is_empty(),
            "run {run}: connections {unanswered:?} of {CONNECTIONS} unanswered within {BOUND:?}"
        );
    }
}
