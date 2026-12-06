//! The server's HTTP/1.1: each connection read on a thread of its own for
//! its whole life, its requests one after another, so a connection kept
//! open holds no other one back (ADR 0033).

use std::{
    io::{self, BufRead, BufReader, ErrorKind, Read, Write},
    net::{SocketAddr, TcpStream},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

/// The most bytes a request's line and headers may be together.
const HEAD_MAX: u64 = 64 * 1024;

/// One client's connection.
pub(crate) struct Connection {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
    peer: SocketAddr,
    /// Whether the connection ends after the request being answered.
    close: bool,
}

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
    writer: &'c mut TcpStream,
    close: &'c mut bool,
    answered: bool,
}

/// A request's body, framed by its length or its chunks.
pub(crate) struct Body<'c> {
    framing: Framing<'c>,
    ended: bool,
}

enum Framing<'c> {
    Length(io::Take<&'c mut BufReader<TcpStream>>),
    Chunked(chunked_transfer::Decoder<&'c mut BufReader<TcpStream>>),
}

impl Connection {
    /// The connection `stream` accepted.
    pub(crate) fn of(stream: TcpStream) -> io::Result<Connection> {
        Ok(Connection {
            peer: stream.peer_addr()?,
            writer: stream.try_clone()?,
            reader: BufReader::new(stream),
            close: false,
        })
    }

    /// Answers each request of the connection with `serve` until it ends:
    /// its client closes it or says `close`, a request is not HTTP/1.x
    /// (answered 400), or, while no request is begun, `draining` is set,
    /// looked at every `poll`.
    pub(crate) fn serve(
        mut self,
        draining: &AtomicBool,
        poll: Duration,
        serve: impl Fn(Request<'_>),
    ) {
        while !self.close && self.begun(draining, poll) {
            let head = match head(&mut self.reader) {
                Ok(head) => head,
                Err(_) => {
                    let _ = self.writer.write_all(
                        b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    );
                    return;
                }
            };
            self.close = head.close;
            if head
                .header("Expect")
                .is_some_and(|value| value.eq_ignore_ascii_case("100-continue"))
            {
                let _ = self.writer.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
            }
            let framing = if head.chunked {
                Framing::Chunked(chunked_transfer::Decoder::new(&mut self.reader))
            } else {
                Framing::Length((&mut self.reader).take(head.length.unwrap_or(0)))
            };
            serve(Request {
                head,
                peer: self.peer,
                body: Body {
                    framing,
                    ended: false,
                },
                writer: &mut self.writer,
                close: &mut self.close,
                answered: false,
            });
        }
    }

    /// Whether a request has begun: its first byte is here, before the
    /// client closed the connection or the server began to drain.
    fn begun(&mut self, draining: &AtomicBool, poll: Duration) -> bool {
        let stream = self.reader.get_ref();
        if stream.set_read_timeout(Some(poll)).is_err() {
            return false;
        }
        let begun = loop {
            match self.reader.fill_buf() {
                Ok(bytes) => break !bytes.is_empty(),
                Err(error)
                    if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
                {
                    if draining.load(Ordering::SeqCst) {
                        break false;
                    }
                }
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(_) => break false,
            }
        };
        begun && self.reader.get_ref().set_read_timeout(None).is_ok()
    }
}

/// Reads a request's line and headers, refusing any that is not HTTP/1.x,
/// is past [`HEAD_MAX`], or frames its body two ways or in a way not known.
fn head(reader: &mut BufReader<TcpStream>) -> io::Result<Head> {
    let bad = |what: &str| io::Error::new(ErrorKind::InvalidData, what.to_owned());
    let mut limited = reader.take(HEAD_MAX);
    let mut line = || -> io::Result<String> {
        let mut bytes = Vec::new();
        limited.read_until(b'\n', &mut bytes)?;
        let line = bytes
            .strip_suffix(b"\n")
            .ok_or_else(|| bad("a head cut short"))?;
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        String::from_utf8(line.to_vec()).map_err(|_| bad("a head that is not UTF-8"))
    };
    let first = line()?;
    let mut words = first.split(' ');
    let (Some(method), Some(url), Some(version), None) =
        (words.next(), words.next(), words.next(), words.next())
    else {
        return Err(bad("a request line that is not three words"));
    };
    let close = match version {
        "HTTP/1.1" => false,
        "HTTP/1.0" => true,
        _ => return Err(bad("a version that is not HTTP/1.x")),
    };
    let mut head = Head {
        method: method.to_owned(),
        url: url.to_owned(),
        headers: Vec::new(),
        length: None,
        chunked: false,
        close,
    };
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
        head.headers
            .push((name.to_owned(), value.trim().to_owned()));
    }
    if head
        .header("Connection")
        .is_some_and(|value| value.to_ascii_lowercase().contains("close"))
    {
        head.close = true;
    }
    match (
        head.header("Transfer-Encoding"),
        head.header("Content-Length"),
    ) {
        (Some(_), Some(_)) => return Err(bad("a body framed both ways")),
        (Some(coding), None) if coding.eq_ignore_ascii_case("chunked") => head.chunked = true,
        (Some(_), None) => return Err(bad("a transfer coding not known")),
        (None, Some(length)) => {
            head.length = Some(length.parse().map_err(|_| bad("a length not a number"))?);
        }
        (None, None) => {}
    }
    Ok(head)
}

impl Head {
    /// The first value of the header `name`, its case ignored.
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(field, _)| field.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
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

    /// Answers `body` under `status` with `headers`. A body not read to its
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
        let _ = self.writer.write_all(&[head.as_bytes(), body].concat());
        if *self.close {
            let _ = io::copy(&mut self.body, &mut io::sink());
        }
    }

    /// Answers the head of a body written as chunks by its caller, under
    /// `status` with `headers`, the body's reader and the writer of the
    /// chunks beside it: the connection ends after it.
    pub(crate) fn chunked(
        &mut self,
        status: u16,
        headers: &[(&str, &str)],
    ) -> (&mut Body<'c>, &mut TcpStream) {
        *self.close = true;
        let head = self.head(status, headers, &[("Transfer-Encoding", "chunked")]);
        let _ = self.writer.write_all(head.as_bytes());
        (&mut self.body, &mut *self.writer)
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
