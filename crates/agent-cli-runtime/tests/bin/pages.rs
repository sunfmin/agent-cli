//! `pages`, the tool tests/pages.rs serves: one command, `ping`, and pages
//! of its own on the same server, guarded by a header naming the caller.
//! `pages <hold>` prints `{"serving": <url>}` and serves until SIGTERM; the
//! page `/held` marks `<hold>/reached` and answers once `<hold>/release`
//! exists.

use std::{
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use agent_cli_runtime::{
    Outcome, Refusal,
    serve::{Api, Authenticator, Call, Headers, Page, Reply, Server},
};
use clap::Command;
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Serialize)]
struct Pong {
    pong: bool,
}

impl Outcome for Pong {
    fn exit_code(&self) -> u8 {
        0
    }
    fn http_status(&self) -> u16 {
        200
    }
}

/// A caller is the name its `X-Who` gives; `/login` is open to anyone.
struct Who;

impl Authenticator for Who {
    type Identity = String;

    fn open(&self) -> &[&str] {
        &["/login"]
    }

    fn anyone(&self) -> String {
        "anyone".to_owned()
    }

    fn authenticate(&self, headers: &Headers<'_>) -> Result<String, Refusal> {
        headers
            .get("X-Who")
            .map(str::to_owned)
            .ok_or(Refusal::NoCredential)
    }
}

/// The tool's pages.
fn page(hold: &Path, call: &Call<String>, page: &mut Page<'_>) -> Reply {
    let html = "text/html; charset=utf-8";
    match (page.method(), page.path()) {
        ("GET" | "HEAD", "/" | "/login") => Reply::new(
            200,
            html,
            format!("<p>{} at {}</p>", call.identity, page.target()),
        ),
        ("POST", "/form") => {
            // Back to the page the form was on.
            let from = page.headers().get("Referer").unwrap_or("/").to_owned();
            let mut body = String::new();
            page.body().read_to_string(&mut body).unwrap();
            Reply::new(303, html, body).header("Location", &from)
        }
        ("GET", "/held") => {
            std::fs::write(hold.join("reached"), "").unwrap();
            while !hold.join("release").exists() {
                thread::sleep(Duration::from_millis(10));
            }
            Reply::new(200, html, "released")
        }
        _ => Reply::new(404, html, "no such page"),
    }
}

fn main() {
    let hold = PathBuf::from(std::env::args().nth(1).expect("pages <hold>"));
    let server = Server::guarded("127.0.0.1:0", Who).unwrap();
    let api = Api::new(&Command::new("pages").subcommand(Command::new("ping")), &[]);
    println!(
        "{}",
        json!({ "serving": format!("http://{}", server.address()) })
    );
    server
        .pages(move |call, request| page(&hold, call, request))
        .run_as(&api, |_: &Call<String>, _: Value| Pong { pong: true });
}
