//! The server's HTTP/1.1: each connection read on a thread of its own for
//! its whole life, its requests one after another, so a connection kept
//! open holds no other one back (ADR 0033).

use std::{
    io::{self, BufRead, BufReader, ErrorKind, Read, Write},
    net::{Shutdown, SocketAddr, TcpStream},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use super::Headers;

/// The most bytes a request's line and headers may be together.
const HEAD_MAX: u64 = 64 * 1024;

/// How long an answer written as chunks waits, once written, for its
/// client to end the rest of the request's body or close: one that sends
/// on, a terminal's stdin that never ends, is not waited for past it.
const LINGER: Duration = Duration::from_secs(5);

/// What a request says before its body.
struct Head {
    method: String,
    url: String,
    headers: Vec<(String, String)>,
    length: Option<u64>,
    chunked: bool,
    close: bool,
}

/// A request read from a connection, answered on it.
pub(crate) struct Request<'c> {
    head: Head,
    peer: SocketAddr,
    body: Body<'c>,
    writer: &'c TcpStream,
    close: &'c mut bool,
    answered: bool,
}

/// A request's body, framed by its length or its chunks.
pub(crate) struct Body<'c> {
    framing: Framing<'c>,
    ended: bool,
}

type Reader<'c> = BufReader<&'c TcpStream>;

enum Framing<'c> {
    Length(io::Take<&'c mut dyn BufRead>),
    Chunked(chunked_transfer::Decoder<&'c mut dyn BufRead>),
}

/// Answers each request of the connection `stream`, from `peer`, with
/// `serve` until it ends: its client closes it or says `close`, a request
/// is not HTTP/1.x (answered 400), or, while no request is begun,
/// `draining` is set, looked at every `poll`.
pub(crate) fn connection(
    stream: &TcpStream,
    peer: SocketAddr,
    draining: &AtomicBool,
    poll: Duration,
    serve: impl Fn(Request<'_>),
) {
    let mut reader = BufReader::new(stream);
    let mut writer = stream;
    let mut close = false;
    while !close && begun(&mut reader, draining, poll) {
        let Ok(head) = head(&mut reader) else {
            let _ = writer.write_all(
                b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            return;
        };
        close = head.close;
        if Headers(&head.headers)
            .get("Expect")
            .is_some_and(|value| value.eq_ignore_ascii_case("100-continue"))
        {
            let _ = writer.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
        }
        let framing = if head.chunked {
            Framing::Chunked(chunked_transfer::Decoder::new(
                &mut reader as &mut dyn BufRead,
            ))
        } else {
            Framing::Length((&mut reader as &mut dyn BufRead).take(head.length.unwrap_or(0)))
        };
        serve(Request {
            head,
            peer,
            body: Body {
                framing,
                ended: false,
            },
            writer: stream,
            close: &mut close,
            answered: false,
        });
    }
}

/// Whether a request has begun on `reader`: its first byte is here, before
/// the client closed the connection or the server began to drain.
fn begun(reader: &mut Reader<'_>, draining: &AtomicBool, poll: Duration) -> bool {
    if reader.get_ref().set_read_timeout(Some(poll)).is_err() {
        return false;
    }
    let begun = loop {
        match reader.fill_buf() {
            Ok(bytes) => break !bytes.is_empty(),
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                if draining.load(Ordering::SeqCst) {
                    break false;
                }
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(_) => break false,
        }
    };
    begun && reader.get_ref().set_read_timeout(None).is_ok()
}

/// Reads a request's line and headers, refusing any that is not HTTP/1.x,
/// is past [`HEAD_MAX`], or frames its body two ways or in a way not known.
fn head(reader: &mut Reader<'_>) -> io::Result<Head> {
    let bad = |what: &str| io::Error::new(ErrorKind::InvalidData, what.to_owned());
    let mut limited = reader.take(HEAD_MAX);
    let mut line = || -> io::Result<String> {
        let mut line = String::new();
        limited.read_line(&mut line)?;
        let line = line
            .strip_suffix('\n')
            .ok_or_else(|| bad("a head cut short"))?;
        Ok(line.strip_suffix('\r').unwrap_or(line).to_owned())
    };
    let first = line()?;
    let mut words = first.split(' ');
    let (Some(method), Some(url), Some(version), None) =
        (words.next(), words.next(), words.next(), words.next())
    else {
        return Err(bad("a request line that is not three words"));
    };
    let mut close = match version {
        "HTTP/1.1" => false,
        "HTTP/1.0" => true,
        _ => return Err(bad("a version that is not HTTP/1.x")),
    };
    let mut headers = Vec::new();
    loop {
        let line = line()?;
        if line.is_empty() {
            break;
        }
        let (name, value) = line
            .split_once(':')
            .ok_or_else(|| bad("a header without ':'"))?;
        if name.is_empty() || name.contains(char::is_whitespace) {
            return Err(bad("a header's name with a space"));
        }
        headers.push((name.to_owned(), value.trim().to_owned()));
    }
    let said = Headers(&headers);
    close |= said
        .get("Connection")
        .is_some_and(|value| value.to_ascii_lowercase().contains("close"));
    let (length, chunked) = match (said.get("Transfer-Encoding"), said.get("Content-Length")) {
        (Some(_), Some(_)) => return Err(bad("a body framed both ways")),
        (Some(coding), None) if coding.eq_ignore_ascii_case("chunked") => (None, true),
        (Some(_), None) => return Err(bad("a transfer coding not known")),
        (None, Some(length)) => (
            Some(length.parse().map_err(|_| bad("a length not a number"))?),
            false,
        ),
        (None, None) => (None, false),
    };
    Ok(Head {
        method: method.to_owned(),
        url: url.to_owned(),
        headers,
        length,
        chunked,
        close,
    })
}

impl<'c> Request<'c> {
    pub(crate) fn method(&self) -> &str {
        &self.head.method
    }

    /// Its target, its path and query, as sent.
    pub(crate) fn url(&self) -> &str {
        &self.head.url
    }

    /// Every header, name and value, in the order sent.
    pub(crate) fn headers(&self) -> &[(String, String)] {
        &self.head.headers
    }

    /// The length its body says, when it says one.
    pub(crate) fn body_length(&self) -> Option<usize> {
        self.head
            .length
            .and_then(|length| usize::try_from(length).ok())
    }

    pub(crate) fn peer(&self) -> SocketAddr {
        self.peer
    }

    /// Its body, read as it comes.
    pub(crate) fn body(&mut self) -> &mut Body<'c> {
        &mut self.body
    }

    /// Answers `body` under `status` with `headers`, a `HEAD` its head
    /// alone, its length the body's. A body not read to its
    /// end, as a refused one, is read to it after the answer, so that a
    /// client still sending it reads the answer, and ends the connection,
    /// as the answer says.
    pub(crate) fn respond(mut self, status: u16, headers: &[(&str, &str)], body: &[u8]) {
        if !self.body.ended() {
            *self.close = true;
        }
        let length = body.len().to_string();
        let head = self.head(status, headers, &[("Content-Length", &length)]);
        // A client that left has no one to answer.
        let body = if self.head.method == "HEAD" {
            &[][..]
        } else {
            body
        };
        let _ = self.writer.write_all(&[head.as_bytes(), body].concat());
        if *self.close {
            let _ = io::copy(&mut self.body, &mut io::sink());
        }
    }

    /// Answers the head of a body written as chunks by its caller, under
    /// `status` with `headers`, the body's reader and the writer of the
    /// chunks beside it: the connection ends after it, once
    /// [`Request::linger`] has ended the answer.
    pub(crate) fn chunked(
        &mut self,
        status: u16,
        headers: &[(&str, &str)],
    ) -> (&mut Body<'c>, &'c TcpStream) {
        *self.close = true;
        let head = self.head(status, headers, &[("Transfer-Encoding", "chunked")]);
        let _ = self.writer.write_all(head.as_bytes());
        (&mut self.body, self.writer)
    }

    /// Ends the answer [`Request::chunked`] began, its last chunk written:
    /// the connection's writing half is shut, so the client reads all of
    /// the answer, then what is left of the body is read and dropped, until
    /// the client ends it or closes, or [`LINGER`] has passed. A connection
    /// closed with bytes of the body unread in it is reset, and the client
    /// loses what of the answer it had not read yet.
    pub(crate) fn linger(&mut self) {
        // A client that left has nothing more to send.
        let _ = self.writer.shutdown(Shutdown::Write);
        let deadline = Instant::now() + LINGER;
        let mut dropped = [0; 8 * 1024];
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() || self.writer.set_read_timeout(Some(left)).is_err() {
                return;
            }
            match self.body.read(&mut dropped) {
                Ok(0) => return,
                Ok(_) => {}
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(_) => return,
            }
        }
    }

    /// The head of an answer under `status`, with `headers` and `framing`,
    /// the request answered.
    fn head(&mut self, status: u16, headers: &[(&str, &str)], framing: &[(&str, &str)]) -> String {
        self.answered = true;
        let mut head = format!("HTTP/1.1 {status} {}\r\n", reason(status));
        for (name, value) in headers.iter().chain(framing) {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        if *self.close {
            head.push_str("Connection: close\r\n");
        }
        head + "\r\n"
    }
}

impl Drop for Request<'_> {
    /// A request its server did not answer, its handler having panicked,
    /// is answered 500, and its connection ended.
    fn drop(&mut self) {
        if !self.answered {
            *self.close = true;
            let head = self.head(500, &[], &[("Content-Length", "0")]);
            let _ = self.writer.write_all(head.as_bytes());
        }
    }
}

impl Body<'_> {
    /// Whether it is read to its end.
    fn ended(&self) -> bool {
        self.ended || matches!(&self.framing, Framing::Length(rest) if rest.limit() == 0)
    }
}

impl Read for Body<'_> {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        let read = match &mut self.framing {
            Framing::Length(body) => body.read(bytes)?,
            Framing::Chunked(body) => body.read(bytes)?,
        };
        self.ended |= read == 0 && !bytes.is_empty();
        Ok(read)
    }
}

/// The reason phrase of `status`, empty for one the runtime does not
/// answer.
fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        409 => "Conflict",
        413 => "Payload Too Large",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, net::TcpListener, sync::mpsc, thread};

    use super::*;

    /// A connection kept open with no request begun ends once the server
    /// drains, though its client never closes it: the server closes it,
    /// and serves nothing on it.
    #[test]
    fn an_idle_connection_is_closed_once_the_server_drains() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (stream, peer) = listener.accept().unwrap();
        let (ended, end) = mpsc::channel();
        thread::spawn(move || {
            let served = Cell::new(0);
            let draining = AtomicBool::new(true);
            connection(&stream, peer, &draining, Duration::from_millis(1), |_| {
                served.set(served.get() + 1);
            });
            ended.send(served.get()).unwrap();
        });

        let served = end.recv_timeout(Duration::from_secs(10));
        assert_eq!(served, Ok(0), "the idle connection was not ended");
        client
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        assert_eq!(client.read(&mut [0; 1]).unwrap(), 0, "it was not closed");
    }
}
