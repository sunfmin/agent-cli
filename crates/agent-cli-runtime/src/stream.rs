//! A tool's stream commands (`agent-cli help streams`): a command whose
//! `handle` also takes a reader and an event sink, [`Events`], and whose
//! output is NDJSON, one `{"event": …}` per line, then its answer as the
//! last line, the exit code derived from it. [`here`] runs one in this
//! process on stdin and stdout; with `serve`, [`call`] carries one to a
//! server, stdin as the chunked body of the request after the request's own
//! line, and prints the chunked body it answers, byte for byte what [`here`]
//! prints.

use std::io::{BufRead, Write};

use serde::Serialize;

use crate::{Outcome, Refusal};

/// The most a stream reads or writes at a time: what a reader of stdin is
/// fed at once, and the largest chunk of a body.
pub const CHUNK: usize = 64 * 1024;

/// Where a stream command's events go: stdout here, the response's body
/// served, the job's rows in the store when it runs as a job.
pub struct Events<'a> {
    out: &'a mut dyn Write,
}

/// One line of a stream before its answer.
#[derive(Serialize)]
struct Event<'e, E> {
    event: &'e E,
}

impl<'a> Events<'a> {
    /// Events written to `out`, each a line flushed as it is emitted.
    pub fn to(out: &'a mut dyn Write) -> Events<'a> {
        Events { out }
    }

    /// Emits `{"event": <event>}` as one line. Once the stream's reader has
    /// closed it, refuses `closed`: the command stops there, and its answer
    /// is that refusal, which no one reads.
    pub fn emit(&mut self, event: &impl Serialize) -> Result<(), Refusal> {
        self.line(&Event { event })
    }

    /// Writes `value` as one line, flushed.
    pub(crate) fn line(&mut self, value: &impl Serialize) -> Result<(), Refusal> {
        let mut line = serde_json::to_vec(value).unwrap_or_default();
        line.push(b'\n');
        self.raw(&line)
    }

    /// Writes `line`, a whole line already, flushed.
    pub(crate) fn raw(&mut self, line: &[u8]) -> Result<(), Refusal> {
        self.out
            .write_all(line)
            .and_then(|()| self.out.flush())
            .map_err(|_| Refusal::Closed)
    }
}

/// Runs a stream command in this process: `handle` reads `input` (stdin) a
/// chunk at a time and emits on `output` (stdout), and its answer is
/// printed as the last line. Answers its exit code; a reader that closed
/// `output` early reads nothing more, and the process ends quietly.
pub fn here<A: Serialize + Outcome>(
    input: &mut dyn BufRead,
    output: &mut dyn Write,
    handle: impl FnOnce(&mut dyn BufRead, &mut Events<'_>) -> A,
) -> u8 {
    let mut events = Events::to(output);
    let answer = handle(input, &mut events);
    // A reader that has gone reads no answer.
    let _ = events.line(&answer);
    answer.exit_code()
}

#[cfg(feature = "serve")]
pub(crate) use http::serve;
#[cfg(feature = "serve")]
pub use http::{call, call_with};

/// A stream over HTTP/1.1: both bodies chunked, read and written at once,
/// which `ureq` cannot do, so the client is the socket's own.
#[cfg(feature = "serve")]
mod http {
    use std::{
        cell::RefCell,
        io::{self, BufRead, BufReader, Read, Write},
        net::{Shutdown, TcpStream},
        rc::Rc,
        thread,
    };

    use serde::{Serialize, de::DeserializeOwned};

    use super::{CHUNK, Events, here};
    use crate::{NDJSON, Outcome, REFUSED, REQUEST_ID, Refusal, Refused};

    /// Carries the stream command `request`, at `path`, to the server at
    /// `server` (`http://127.0.0.1:7878`): its body is the request as one
    /// line, then `input` (stdin) as it is read, a chunk at a time, while
    /// what the server answers is printed on `output` as it arrives. Answers
    /// the exit code of the last line, the answer; `unreachable` or
    /// `bad_answer`, printed as the answer, when there is none.
    pub fn call<Q, A>(
        server: &str,
        path: &str,
        request: &Q,
        input: impl Read + Send + 'static,
        output: &mut dyn Write,
    ) -> u8
    where
        Q: Serialize,
        A: Serialize + DeserializeOwned + Outcome + From<Refused>,
    {
        call_with::<Q, A>(server, path, request, &[], input, output)
    }

    /// Carries a stream command as [`call`] does, with `headers` besides,
    /// such as `("Authorization", "Bearer <token>")` to a guarded server:
    /// each name and value one line of the request's head, but one holding
    /// a line break, which is not sent.
    pub fn call_with<Q, A>(
        server: &str,
        path: &str,
        request: &Q,
        headers: &[(&str, &str)],
        input: impl Read + Send + 'static,
        output: &mut dyn Write,
    ) -> u8
    where
        Q: Serialize,
        A: Serialize + DeserializeOwned + Outcome + From<Refused>,
    {
        let unreachable = |message: String| Refusal::Unreachable {
            server: server.to_owned(),
            message,
        };
        let answered = authority(server)
            .ok_or_else(|| unreachable("not an http:// URL".to_owned()))
            .and_then(|authority| {
                let socket = TcpStream::connect(authority)
                    .map_err(|error| unreachable(error.to_string()))?;
                let sending = socket
                    .try_clone()
                    .map_err(|error| unreachable(error.to_string()))?;
                let extra: String = headers
                    .iter()
                    .filter(|(name, value)| {
                        !(name.contains(['\r', '\n']) || value.contains(['\r', '\n']))
                    })
                    .map(|(name, value)| format!("{name}: {value}\r\n"))
                    .collect();
                let head = format!(
                    "POST {path} HTTP/1.1\r\nHost: {authority}\r\nContent-Type: {NDJSON}\r\n\
                     Transfer-Encoding: chunked\r\nConnection: close\r\n{extra}\r\n"
                );
                let mut line = serde_json::to_vec(request).unwrap_or_default();
                line.push(b'\n');
                thread::spawn(move || send(sending, head.as_bytes(), &line, input));
                let read = received::<A>(&socket, output);
                // The sender stops at its next write, the server at its next.
                let _ = socket.shutdown(Shutdown::Both);
                read
            });
        match answered {
            Ok(Some(code)) => code,
            // The reader of `output` closed it: nothing more is printed.
            Ok(None) => REFUSED,
            Err(refusal) => {
                let answer = A::from(Refused::from(refusal));
                let _ = Events::to(output).line(&answer);
                answer.exit_code()
            }
        }
    }

    /// `host:port` of `server`, an `http://` URL.
    fn authority(server: &str) -> Option<&str> {
        let rest = server.strip_prefix("http://")?;
        Some(rest.split('/').next().unwrap_or(rest))
    }

    /// Writes the request's `head`, its body's first `line`, then `input`
    /// as chunks, then the last chunk; stops at the first write that fails.
    fn send(socket: TcpStream, head: &[u8], line: &[u8], mut input: impl Read) -> io::Result<()> {
        let mut body = Chunked(io::BufWriter::with_capacity(CHUNK + 16, socket));
        body.0.write_all(head)?;
        body.write_all(line)?;
        // The server reads the request before any of stdin, which may never come.
        body.flush()?;
        let mut buffer = vec![0; CHUNK];
        loop {
            let read = match input.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => read,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            };
            body.write_all(&buffer[..read])?;
            body.flush()?;
        }
        body.finish()
    }

    /// Reads the server's answer to a stream and prints its body on
    /// `output` as it arrives: the exit code of its last line, or none
    /// once `output` is closed.
    fn received<A>(socket: &TcpStream, output: &mut dyn Write) -> Result<Option<u8>, Refusal>
    where
        A: Serialize + DeserializeOwned + Outcome + From<Refused>,
    {
        let mut reader = BufReader::with_capacity(CHUNK, socket);
        let bad = |status: u16, message: String| Refusal::BadAnswer { status, message };
        let mut line = String::new();
        reader
            .read_line(&mut line)
            .map_err(|error| bad(0, error.to_string()))?;
        let status = line
            .split(' ')
            .nth(1)
            .and_then(|status| status.parse().ok())
            .ok_or_else(|| bad(0, format!("not an HTTP status line: {line}")))?;
        let (mut chunked, mut length) = (false, None);
        loop {
            line.clear();
            reader
                .read_line(&mut line)
                .map_err(|error| bad(status, error.to_string()))?;
            let header = line.trim_end();
            if header.is_empty() {
                break;
            }
            let (name, value) = header.split_once(':').unwrap_or((header, ""));
            let value = value.trim();
            if name.eq_ignore_ascii_case("transfer-encoding") {
                chunked = value.eq_ignore_ascii_case("chunked");
            } else if name.eq_ignore_ascii_case("content-length") {
                length = value.parse::<u64>().ok();
            }
        }
        let mut body: Box<dyn Read + '_> = if chunked {
            Box::new(chunked_transfer::Decoder::new(reader))
        } else if let Some(length) = length {
            Box::new(reader.take(length))
        } else {
            Box::new(reader)
        };
        let mut lines = Lines::default();
        let mut buffer = vec![0; CHUNK];
        loop {
            let read = match body.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => read,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(bad(status, error.to_string())),
            };
            let printed = output
                .write_all(&buffer[..read])
                .and_then(|()| output.flush());
            if printed.is_err() {
                return Ok(None);
            }
            lines.read(&buffer[..read]);
        }
        // An answer that is not a stream's ends without its newline.
        if !lines.open.is_empty() {
            if output.write_all(b"\n").is_err() {
                return Ok(None);
            }
            lines.last = std::mem::take(&mut lines.open);
        }
        let answer: A = serde_json::from_slice(&lines.last).map_err(|error| {
            bad(
                status,
                format!("{error}: {}", String::from_utf8_lossy(&lines.last)),
            )
        })?;
        Ok(Some(answer.exit_code()))
    }

    /// The last whole line of what was read, and what follows it.
    #[derive(Default)]
    struct Lines {
        last: Vec<u8>,
        open: Vec<u8>,
    }

    impl Lines {
        fn read(&mut self, bytes: &[u8]) {
            let Some(end) = bytes.iter().rposition(|&byte| byte == b'\n') else {
                self.open.extend_from_slice(bytes);
                return;
            };
            match bytes[..end].iter().rposition(|&byte| byte == b'\n') {
                Some(start) => self.last = bytes[start + 1..end].to_vec(),
                None => {
                    self.open.extend_from_slice(&bytes[..end]);
                    self.last = std::mem::take(&mut self.open);
                }
            }
            self.open = bytes[end + 1..].to_vec();
        }
    }

    /// A body in HTTP/1.1 chunks: each write one chunk, flushed through.
    struct Chunked<W: Write>(W);

    impl<W: Write> Chunked<W> {
        /// Writes the last chunk.
        fn finish(mut self) -> io::Result<()> {
            self.0.write_all(b"0\r\n\r\n")?;
            self.0.flush()
        }
    }

    impl<W: Write> Write for Chunked<W> {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if bytes.is_empty() {
                return Ok(0);
            }
            write!(self.0, "{:x}\r\n", bytes.len())?;
            self.0.write_all(bytes)?;
            self.0.write_all(b"\r\n")?;
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            self.0.flush()
        }
    }

    /// One half of a connection both read and written by one thread.
    struct Half(Rc<RefCell<Box<dyn tiny_http::ReadWrite + Send>>>);

    impl Read for Half {
        fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
            self.0.borrow_mut().read(bytes)
        }
    }

    impl Write for Half {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.borrow_mut().write(bytes)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.0.borrow_mut().flush()
        }
    }

    /// Serves `request`, routed to a stream command: its body's first line
    /// is the `Request` (`bad_request` otherwise, answered as any refusal
    /// is), the rest the command's reader; the answer, status 200, is its
    /// events and its answer as chunks, each written as it is emitted.
    /// Answers the status: 200, or the refusal's.
    /// tiny_http answers only once a request's body is read; the
    /// connection, taken whole as an upgrade, is read and written at once.
    pub(crate) fn serve<Q, A>(
        mut request: tiny_http::Request,
        request_id: &str,
        handle: &dyn Fn(Q, &mut dyn BufRead, &mut Events<'_>) -> A,
    ) -> u16
    where
        Q: DeserializeOwned,
        A: Serialize + Outcome,
    {
        let parsed = first_line(request.as_reader()).and_then(|line| {
            serde_json::from_slice::<Q>(&line).map_err(|error| io::Error::other(error.to_string()))
        });
        let query = match parsed {
            Ok(query) => query,
            Err(error) => {
                let refusal = Refusal::BadRequest {
                    message: error.to_string(),
                };
                return crate::serve::respond::<A>(request, Err(refusal), request_id);
            }
        };
        let response = tiny_http::Response::empty(200)
            .with_header(crate::serve::header("Content-Type", NDJSON))
            .with_header(crate::serve::header(REQUEST_ID, request_id));
        // tiny_http drops a `Transfer-Encoding` a response names, and writes
        // no body of an upgrade: the header goes in as the line after the
        // upgrade's, and the body's chunks are this crate's.
        let upgrade = "ndjson\r\nTransfer-Encoding: chunked";
        let connection = Rc::new(RefCell::new(request.upgrade(upgrade, response)));
        let mut input = BufReader::with_capacity(CHUNK, Half(Rc::clone(&connection)));
        let mut output = Chunked(Half(connection));
        here(&mut input, &mut output, |input, events| {
            handle(query, input, events)
        });
        // A client that left has no one to end the body for.
        let _ = output.finish();
        200
    }

    /// The bytes up to the first newline of `body`, read a byte at a time
    /// so that none past it is taken from the command's reader.
    fn first_line(body: &mut dyn Read) -> io::Result<Vec<u8>> {
        let mut line = Vec::new();
        let mut byte = [0];
        loop {
            match body.read(&mut byte)? {
                0 => return Ok(line),
                _ if byte[0] == b'\n' => return Ok(line),
                _ => line.push(byte[0]),
            }
        }
    }
}
