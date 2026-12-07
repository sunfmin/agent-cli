//! A server answers every connection while others are kept open: many
//! kept-alive connections opened at once against a just-started server,
//! each one sending a request while the others stay open, are each
//! answered, none left waiting for another to close. What is not a request
//! it reads is refused and its connection ended (ADR 0033).

use std::{
    io::{Read, Write},
    net::TcpStream,
    sync::Barrier,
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

/// A server on a free port, just started and answering, and its address;
/// its `ping` panics when sent `"panic"`.
fn started() -> String {
    let server = Server::bind("127.0.0.1:0").unwrap();
    let address = server.address().to_string();
    let api = Api::new(&Command::new("tool").subcommand(Command::new("ping")), &[]);
    thread::spawn(move || {
        server.run(&api, |query: Value| {
            assert_ne!(query, "panic");
            Pong
        })
    });
    // One request on a connection it closes: the server is up, idle again.
    let mut probe = TcpStream::connect(&address).unwrap();
    probe
        .write_all(b"GET /healthz HTTP/1.1\r\nHost: tool\r\nConnection: close\r\n\r\n")
        .unwrap();
    probe.read_to_end(&mut Vec::new()).unwrap();
    address
}

/// Whether `connection`, sent one request, is answered its head within
/// `BOUND`; it stays open.
fn answered(mut connection: &TcpStream) -> bool {
    if connection
        .write_all(b"GET /healthz HTTP/1.1\r\nHost: tool\r\n\r\n")
        .is_err()
    {
        return false;
    }
    let deadline = Instant::now() + BOUND;
    let mut read = Vec::new();
    let mut buffer = [0; 1024];
    while !read.windows(4).any(|end| end == b"\r\n\r\n") {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() || connection.set_read_timeout(Some(left)).is_err() {
            return false;
        }
        match connection.read(&mut buffer) {
            Ok(0) | Err(_) => return false,
            Ok(n) => read.extend_from_slice(&buffer[..n]),
        }
    }
    read.starts_with(b"HTTP/1.1 200")
}

#[test]
fn every_kept_alive_connection_opened_at_once_is_answered_while_the_others_stay_open() {
    for run in 0..20 {
        let address = started();
        let (open, done) = (Barrier::new(CONNECTIONS), Barrier::new(CONNECTIONS));
        let answers: Vec<bool> = thread::scope(|scope| {
            let threads: Vec<_> = (0..CONNECTIONS)
                .map(|_| {
                    let (address, open, done) = (&address, &open, &done);
                    scope.spawn(move || {
                        let connection = TcpStream::connect(address).unwrap();
                        // Every first request sent at once.
                        open.wait();
                        let answered = answered(&connection);
                        // Kept open until every connection is through.
                        done.wait();
                        answered
                    })
                })
                .collect();
            threads.into_iter().map(|t| t.join().unwrap()).collect()
        });
        let unanswered = answers.iter().filter(|answered| !**answered).count();
        assert_eq!(
            unanswered, 0,
            "run {run}: {unanswered} of {CONNECTIONS} kept-alive connections unanswered within {BOUND:?}"
        );
    }
}

/// All that `address` answers to `request` on a connection of its own, read
/// until the server ends it.
fn answer_to(address: &str, request: &str) -> String {
    let mut connection = TcpStream::connect(address).unwrap();
    connection.set_read_timeout(Some(BOUND)).unwrap();
    connection.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    connection
        .read_to_string(&mut answer)
        .unwrap_or_else(|error| panic!("{error}: the connection did not end: {answer}"));
    answer
}

#[test]
fn what_is_not_a_request_it_reads_is_refused_400_and_its_connection_ended() {
    let address = started();
    let too_long = "a".repeat(64 * 1024);
    for request in [
        "GET /healthz\r\n\r\n",
        "GET /healthz HTTP/1.1 more\r\n\r\n",
        "GET /healthz HTTP/2\r\n\r\n",
        "GET /healthz HTTP/1.1\r\nHost\r\n\r\n",
        "GET /healthz HTTP/1.1\r\nHost : tool\r\n\r\n",
        "GET /healthz HTTP/1.1\r\n: tool\r\n\r\n",
        "POST /ping HTTP/1.1\r\nContent-Length: two\r\n\r\n",
        "POST /ping HTTP/1.1\r\nTransfer-Encoding: gzip\r\n\r\n",
        "POST /ping HTTP/1.1\r\nTransfer-Encoding: chunked\r\nContent-Length: 2\r\n\r\n",
        &too_long,
    ] {
        assert_eq!(
            answer_to(&address, request),
            "HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            "{:.80}",
            request
        );
    }
}

#[test]
fn a_client_that_waits_to_send_its_body_is_told_to_continue() {
    let mut connection = TcpStream::connect(started()).unwrap();
    connection.set_read_timeout(Some(BOUND)).unwrap();
    connection
        .write_all(
            b"POST /ping HTTP/1.1\r\nExpect: 100-continue\r\nContent-Length: 2\r\nConnection: close\r\n\r\n",
        )
        .unwrap();
    let mut told = [0; b"HTTP/1.1 100 Continue\r\n\r\n".len()];
    connection.read_exact(&mut told).unwrap();
    assert_eq!(&told, b"HTTP/1.1 100 Continue\r\n\r\n");
    connection.write_all(b"{}").unwrap();
    let mut answer = String::new();
    connection.read_to_string(&mut answer).unwrap();
    assert!(answer.starts_with("HTTP/1.1 200 OK\r\n"), "{answer}");
}

#[test]
fn a_request_whose_handler_panics_is_answered_500_and_the_server_goes_on() {
    let address = started();
    let ping = |body: &str| {
        // Kept alive, so only the panic ends the first one's connection.
        let close = if body == "{}" {
            "Connection: close\r\n"
        } else {
            ""
        };
        let length = body.len();
        answer_to(
            &address,
            &format!("POST /ping HTTP/1.1\r\n{close}Content-Length: {length}\r\n\r\n{body}"),
        )
    };
    assert_eq!(
        ping("\"panic\""),
        "HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
    let next = ping("{}");
    assert!(next.starts_with("HTTP/1.1 200 OK\r\n"), "{next}");
}
