//! A server guarded by a tool's authenticator: who calls is the
//! authenticator's answer, handed to `handle` beside the `Request`; a
//! command the tool declares open is called by anyone, unauthenticated.

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};

use agent_cli_runtime::{
    Outcome, Refusal,
    serve::{Api, Authenticator, Call, Headers, Server, call_with},
};
use clap::Command;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The tool's identity of a caller, its core's type.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Caller {
    Anyone,
    User(String),
}

/// Tokens: `ada` is Ada's, `old` expired, `eve` banned, any other unknown.
struct Tokens {
    asked: Arc<AtomicUsize>,
}

impl Authenticator for Tokens {
    type Identity = Caller;

    fn open(&self) -> &[&str] {
        &["/health"]
    }

    fn anyone(&self) -> Caller {
        Caller::Anyone
    }

    fn authenticate(&self, headers: &Headers<'_>) -> Result<Caller, Refusal> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        match headers.bearer() {
            None => Err(Refusal::NoCredential),
            Some("ada") => Ok(Caller::User("ada".to_owned())),
            Some("old") => Err(Refusal::CredentialExpired {
                message: "expired at 2026-01-01".to_owned(),
            }),
            Some("eve") => Err(Refusal::Forbidden {
                message: "eve is banned".to_owned(),
            }),
            Some(_) => Err(Refusal::BadCredential {
                message: "no such token".to_owned(),
            }),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Answer {
    who: String,
}

impl Outcome for Answer {
    fn exit_code(&self) -> u8 {
        0
    }
    fn http_status(&self) -> u16 {
        200
    }
}

fn api() -> Api {
    let command = Command::new("tool")
        .subcommand(Command::new("health"))
        .subcommand(Command::new("whoami"));
    Api::new(&command, &[])
}

/// A guarded server on a free port, its URL and how often it authenticated.
fn guarded(listen: &str) -> (String, Arc<AtomicUsize>) {
    let asked = Arc::new(AtomicUsize::new(0));
    let tokens = Tokens {
        asked: Arc::clone(&asked),
    };
    let server = Server::guarded(listen, tokens).unwrap();
    let url = format!("http://127.0.0.1:{}", server.address().port());
    thread::spawn(move || {
        server.run_as(&api(), |call: &Call<Caller>, _: Value| Answer {
            who: format!("{:?}", call.identity),
        })
    });
    (url, asked)
}

/// What `path` answers, its status and body, sent with `authorization`.
fn post(url: &str, path: &str, authorization: Option<&str>) -> (u16, Value) {
    let mut request = ureq::post(format!("{url}{path}"))
        .config()
        .http_status_as_error(false)
        .build();
    if let Some(authorization) = authorization {
        request = request.header("Authorization", authorization);
    }
    let mut response = request.send("{}").unwrap();
    let body = response.body_mut().read_to_string().unwrap();
    (
        response.status().as_u16(),
        serde_json::from_str(&body).unwrap(),
    )
}

#[test]
fn a_caller_without_a_good_credential_is_refused_with_its_status() {
    let (url, _) = guarded("127.0.0.1:0");
    for (authorization, status, code) in [
        (None, 401, "no_credential"),
        (Some("Basic ada"), 401, "no_credential"),
        (Some("Bearer nobody"), 401, "bad_credential"),
        (Some("Bearer old"), 401, "credential_expired"),
        (Some("Bearer eve"), 403, "forbidden"),
    ] {
        let (got, body) = post(&url, "/whoami", authorization);
        assert_eq!(
            (got, &body["faults"][0]["code"]),
            (status, &json!(code)),
            "{authorization:?}"
        );
    }
}

#[test]
fn handle_takes_the_identity_of_a_good_credential() {
    let (url, _) = guarded("127.0.0.1:0");
    let (status, body) = post(&url, "/whoami", Some("Bearer ada"));
    assert_eq!((status, body), (200, json!({"who": "User(\"ada\")"})));
    let answer: Answer = call_with(
        &url,
        "/whoami",
        &json!({}),
        &[("Authorization", "Bearer ada")],
    )
    .unwrap();
    assert_eq!(answer.who, "User(\"ada\")");
}

#[test]
fn an_open_command_is_not_authenticated() {
    let (url, asked) = guarded("127.0.0.1:0");
    let (status, body) = post(&url, "/health", None);
    assert_eq!((status, body), (200, json!({"who": "Anyone"})));
    let (status, _) = post(&url, "/health", Some("Bearer nobody"));
    assert_eq!(status, 200);
    assert_eq!(asked.load(Ordering::SeqCst), 0);
}

#[test]
fn only_a_guarded_server_listens_on_an_address_that_is_not_loopback() {
    let refused = Server::bind("0.0.0.0:0").err().unwrap();
    assert_eq!(refused.code(), "not_loopback");
    let (url, _) = guarded("0.0.0.0:0");
    let (status, _) = post(&url, "/whoami", Some("Bearer ada"));
    assert_eq!(status, 200);
}

#[test]
fn a_load_balancer_s_checks_are_not_authenticated() {
    let (url, asked) = guarded("127.0.0.1:0");
    for (path, body) in [
        ("/healthz", json!({"live": true})),
        ("/readyz", json!({"ready": true})),
    ] {
        let mut response = ureq::get(format!("{url}{path}")).call().unwrap();
        let got: Value =
            serde_json::from_str(&response.body_mut().read_to_string().unwrap()).unwrap();
        assert_eq!(got, body, "{path}");
    }
    assert_eq!(asked.load(Ordering::SeqCst), 0);
}
