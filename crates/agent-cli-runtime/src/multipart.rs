//! A command's body with files, `multipart/form-data`: [`body`] writes one,
//! as [`serve::call`](crate::serve::call) sends it, and [`read`] reads a
//! request's body, JSON or multipart, a chunk at a time, refusing
//! `too_large` as soon as a part is past its limit, or the files together
//! past theirs, before the rest is read.

use std::io::{self, Read};

use crate::{File, JSON, MULTIPART, OCTETS, REQUEST_MAX, REQUEST_PART, Refusal, file};

/// How much of a body is read at a time.
const CHUNK: usize = 64 * 1024;

/// The most bytes of a part's headers, or of what comes before its first
/// boundary.
const HEADERS_MAX: usize = 8 * 1024;

/// A body of `json`, the part `request`, and `files`, each the part it
/// names: its content type and its bytes.
pub(crate) fn body(json: &[u8], files: &[File]) -> (String, Vec<u8>) {
    let mut boundary = "agent-cli-file-boundary".to_owned();
    // A boundary that no part holds, so none ends early.
    while files
        .iter()
        .any(|file| find(&file.bytes, boundary.as_bytes()).is_some())
        || find(json, boundary.as_bytes()).is_some()
    {
        boundary.push('-');
    }
    let mut body = Vec::new();
    let mut part = |headers: String, bytes: &[u8]| {
        body.extend_from_slice(format!("--{boundary}\r\n{headers}\r\n\r\n").as_bytes());
        body.extend_from_slice(bytes);
        body.extend_from_slice(b"\r\n");
    };
    part(
        format!("Content-Disposition: form-data; name=\"{REQUEST_PART}\"\r\nContent-Type: {JSON}"),
        json,
    );
    for file in files {
        let headers = format!(
            "Content-Disposition: form-data; name=\"{}\"; filename=\"{}\"\r\nContent-Type: {}",
            quoted(&file.part),
            quoted(&file.name),
            file.content_type
        );
        part(headers, &file.bytes);
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    (format!("{MULTIPART}; boundary={boundary}"), body)
}

/// `value` as the inside of a quoted string.
fn quoted(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

/// A request's body, its content type `content_type` and its length
/// `length` when it says one: the `Request`'s JSON, and each file of the
/// parts named in `files`, a name once for each time its part may be sent,
/// at most `limit` bytes each and `together` bytes all of them.
pub(crate) fn read(
    body: &mut dyn Read,
    content_type: Option<&str>,
    length: Option<usize>,
    files: &[String],
    limit: u64,
    together: u64,
) -> Result<(Vec<u8>, Vec<File>), Refusal> {
    let boundary = content_type.and_then(boundary);
    let most = match boundary {
        None => REQUEST_MAX,
        Some(_) => {
            let parts = files.len() as u64 + 1;
            let headers = parts * (HEADERS_MAX as u64 + 256);
            REQUEST_MAX
                .saturating_add(limit.saturating_mul(files.len() as u64).min(together))
                .saturating_add(headers)
        }
    };
    if length.is_some_and(|length| length as u64 > most) {
        return Err(Refusal::TooLarge {
            what: "the request's body".to_owned(),
            limit: most,
        });
    }
    let mut reader = Reader {
        body,
        pending: Vec::new(),
    };
    match boundary {
        None => {
            let json = file::capped(reader.body, REQUEST_MAX)
                .map_err(|error| bad(&error.to_string()))?
                .ok_or_else(|| Refusal::TooLarge {
                    what: "the request's JSON".to_owned(),
                    limit: REQUEST_MAX,
                })?;
            Ok((json, Vec::new()))
        }
        Some(boundary) => reader.parts(&boundary, files, limit, together),
    }
}

/// The boundary of a `multipart/form-data` content type.
fn boundary(content_type: &str) -> Option<String> {
    let mut params = params(content_type).into_iter();
    let kind = params.next()?.trim();
    if !kind.eq_ignore_ascii_case(MULTIPART) {
        return None;
    }
    params.find_map(|param| {
        let (name, value) = param.trim().split_once('=')?;
        name.eq_ignore_ascii_case("boundary")
            .then(|| unquoted(value.trim()))
    })
}

/// A parameter's value, its quotes and their escapes taken off.
fn unquoted(value: &str) -> String {
    let Some(inside) = value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
    else {
        return value.to_owned();
    };
    let mut unquoted = String::new();
    let mut chars = inside.chars();
    while let Some(char) = chars.next() {
        unquoted.push(if char == '\\' {
            chars.next().unwrap_or(char)
        } else {
            char
        });
    }
    unquoted
}

/// Where `needle` starts in `haystack`.
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// A body read a chunk at a time, what was read past a delimiter kept.
struct Reader<'a> {
    body: &'a mut dyn Read,
    pending: Vec<u8>,
}

/// A part's headers, as a body's parts are read.
struct Part {
    name: String,
    filename: Option<String>,
    content_type: Option<String>,
}

impl Reader<'_> {
    /// The JSON and the files of a multipart body whose boundary is
    /// `boundary`.
    fn parts(
        &mut self,
        boundary: &str,
        files: &[String],
        limit: u64,
        together: u64,
    ) -> Result<(Vec<u8>, Vec<File>), Refusal> {
        // The first boundary is the start of the body or of a line.
        self.pending.extend_from_slice(b"\r\n");
        let delimiter = format!("\r\n--{boundary}").into_bytes();
        self.until(&delimiter, HEADERS_MAX)?
            .ok_or_else(|| bad("no boundary starts the body"))?;
        let (mut json, mut read, mut sum) = (None, Vec::new(), 0u64);
        loop {
            match &self.exactly(2)?[..] {
                b"--" => break,
                b"\r\n" => {}
                _ => return Err(bad("a boundary is not followed by a line's end")),
            }
            let headers = self
                .until(b"\r\n\r\n", HEADERS_MAX)?
                .ok_or_else(|| bad("a part's headers are too long"))?;
            let part = headers_of(&String::from_utf8_lossy(&headers))?;
            // How much of the part is read, and what a part past it is
            // refused as.
            let (cap, what, bound) = if part.name == REQUEST_PART {
                (REQUEST_MAX, "the request's JSON".to_owned(), REQUEST_MAX)
            } else if files.contains(&part.name) {
                let given = read
                    .iter()
                    .filter(|file: &&File| file.part == part.name)
                    .count();
                let times = files.iter().filter(|file| **file == part.name).count();
                if given >= times {
                    let message = format!("the file {} is sent more than {times} times", part.name);
                    return Err(bad(&message));
                }
                let left = together - sum;
                if left < limit {
                    (left, "the sum of the body's files".to_owned(), together)
                } else {
                    (limit, format!("the file {}", part.name), limit)
                }
            } else {
                let message = format!("the command has no file parameter {}", part.name);
                return Err(bad(&message));
            };
            let bytes = self
                .until(&delimiter, usize::try_from(cap).unwrap_or(usize::MAX))?
                .ok_or(Refusal::TooLarge { what, limit: bound })?;
            if part.name == REQUEST_PART {
                if json.replace(bytes).is_some() {
                    return Err(bad("the part request is sent twice"));
                }
                continue;
            }
            sum += bytes.len() as u64;
            read.push(File {
                name: part.filename.unwrap_or_else(|| part.name.clone()),
                content_type: part.content_type.unwrap_or_else(|| OCTETS.to_owned()),
                part: part.name,
                bytes,
            });
        }
        let json = json.ok_or_else(|| bad("no part request holds the Request"))?;
        Ok((json, read))
    }

    /// Reads more of the body into `pending`: whether there was more.
    fn more(&mut self) -> Result<bool, Refusal> {
        let start = self.pending.len();
        self.pending.resize(start + CHUNK, 0);
        let read = loop {
            match self.body.read(&mut self.pending[start..]) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                read => break read,
            }
        };
        let read = read.map_err(|error| {
            self.pending.truncate(start);
            bad(&error.to_string())
        })?;
        self.pending.truncate(start + read);
        Ok(read > 0)
    }

    /// The bytes before `delimiter`, which is read past, or `None` when
    /// more than `cap` come before it; refused when the body ends first.
    fn until(&mut self, delimiter: &[u8], cap: usize) -> Result<Option<Vec<u8>>, Refusal> {
        let mut searched = 0;
        loop {
            if let Some(at) = find(&self.pending[searched..], delimiter) {
                let at = searched + at;
                if at > cap {
                    return Ok(None);
                }
                let rest = self.pending.split_off(at + delimiter.len());
                let mut before = std::mem::replace(&mut self.pending, rest);
                before.truncate(at);
                return Ok(Some(before));
            }
            // The delimiter starts no earlier than this: all before it is the part's.
            searched = self.pending.len().saturating_sub(delimiter.len() - 1);
            if searched > cap {
                return Ok(None);
            }
            if !self.more()? {
                return Err(bad("the body ends inside a part"));
            }
        }
    }

    /// The next `count` bytes.
    fn exactly(&mut self, count: usize) -> Result<Vec<u8>, Refusal> {
        while self.pending.len() < count {
            if !self.more()? {
                return Err(bad("the body ends before its last boundary"));
            }
        }
        let rest = self.pending.split_off(count);
        Ok(std::mem::replace(&mut self.pending, rest))
    }
}

/// The name, file name and content type a part's `headers` say.
fn headers_of(headers: &str) -> Result<Part, Refusal> {
    let (mut name, mut filename, mut content_type) = (None, None, None);
    for line in headers.split("\r\n") {
        let Some((field, value)) = line.split_once(':') else {
            continue;
        };
        let field = field.trim();
        if field.eq_ignore_ascii_case("Content-Type") {
            content_type = Some(value.trim().to_owned());
        } else if field.eq_ignore_ascii_case("Content-Disposition") {
            for param in params(value).into_iter().skip(1) {
                let Some((key, value)) = param.trim().split_once('=') else {
                    continue;
                };
                let value = unquoted(value.trim());
                match key.trim().to_ascii_lowercase().as_str() {
                    "name" => name = Some(value),
                    "filename" => filename = Some(value),
                    _ => {}
                }
            }
        }
    }
    Ok(Part {
        name: name.ok_or_else(|| bad("a part's Content-Disposition names no part"))?,
        filename,
        content_type,
    })
}

/// A header's value split at each `;` outside a quoted string.
fn params(value: &str) -> Vec<&str> {
    let (mut params, mut start) = (Vec::new(), 0);
    let (mut quoted, mut escaped) = (false, false);
    for (at, char) in value.char_indices() {
        match char {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            ';' if !quoted => {
                params.push(&value[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    params.push(&value[start..]);
    params
}

/// A body that is not one this tool reads.
fn bad(message: &str) -> Refusal {
    Refusal::BadRequest {
        message: message.to_owned(),
    }
}
