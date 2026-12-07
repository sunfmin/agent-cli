//! A tool's own routes beside its commands (ADR 0035): a request that is
//! not a command's, a health check's or a stream's is handed to the tool's
//! page handler ([`super::Server::pages`]), on the same connection's
//! thread, behind the same authenticator, and its [`Reply`] answered with
//! the request's id.

use std::io::Read;

use super::{Authenticator, Call, Headers, REQUEST_ID, caller, http::Request, respond};
use crate::Refused;

/// What a tool's page handler is: who calls and the request, its answer.
pub(super) type Handler<I> = dyn Fn(&Call<I>, &mut Page<'_>) -> Reply + Send + Sync;

/// A request for one of the tool's own routes, such as a browser's `GET`
/// of a page or a form's `POST`.
pub struct Page<'r> {
    method: String,
    target: String,
    headers: Vec<(String, String)>,
    body: &'r mut dyn Read,
}

impl Page<'_> {
    /// Its method, `GET`, `HEAD`, `POST` or any other.
    pub fn method(&self) -> &str {
        &self.method
    }

    /// Its target, its path and query, as sent: `/notes?page=2`.
    pub fn target(&self) -> &str {
        &self.target
    }

    /// Its path, the target without its query: `/notes`.
    pub fn path(&self) -> &str {
        path_of(&self.target)
    }

    /// Its query, after the `?`, as sent, undecoded: `page=2`.
    pub fn query(&self) -> Option<&str> {
        self.target.split_once('?').map(|(_, query)| query)
    }

    /// Its headers, as its authenticator read them.
    pub fn headers(&self) -> Headers<'_> {
        Headers(&self.headers)
    }

    /// Its body, as it comes, unbounded: the handler reads what it takes,
    /// and bounds it. What it leaves unread is read after its reply, and
    /// the connection then ends.
    pub fn body(&mut self) -> &mut dyn Read {
        &mut *self.body
    }
}

/// A page's answer: its status, its headers and its body. The runtime adds
/// its `Content-Length` and `X-Request-Id`, and answers a `HEAD` the head
/// alone.
pub struct Reply {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Reply {
    /// `body` under `status`, its `Content-Type` `content_type`
    /// (`text/html; charset=utf-8`).
    pub fn new(status: u16, content_type: &str, body: impl Into<Vec<u8>>) -> Reply {
        Reply {
            status,
            headers: vec![("Content-Type".to_owned(), content_type.to_owned())],
            body: body.into(),
        }
    }

    /// The same reply, the header `name` with `value` besides, such as
    /// `Location` or `Set-Cookie`.
    pub fn header(mut self, name: &str, value: &str) -> Reply {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }
}

/// The path of `target`, without its query.
pub(super) fn path_of(target: &str) -> &str {
    target.split_once('?').map_or(target, |(path, _)| path)
}

/// Answers `request` with `handler`, its caller the one `auth` answers, or
/// the authenticator's refusal: the status answered.
pub(super) fn answer<Au: Authenticator>(
    handler: &Handler<Au::Identity>,
    auth: &Au,
    mut request: Request<'_>,
    seen: &Call<()>,
) -> u16 {
    let id = &seen.request_id;
    let call = match caller(auth, &request) {
        Ok(identity) => seen.of(identity),
        Err(refusal) => return respond::<Refused>(request, Err(refusal), id),
    };
    let (method, target) = (request.method().to_owned(), request.url().to_owned());
    let headers = request.headers().to_vec();
    let reply = handler(
        &call,
        &mut Page {
            method,
            target,
            headers,
            body: request.body(),
        },
    );
    let mut headers: Vec<(&str, &str)> = reply
        .headers
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    headers.push((REQUEST_ID, id));
    request.respond(reply.status, &headers, &reply.body);
    reply.status
}
