//! Sessions: issued by a tool's login, verified by any server sharing its
//! store, refreshed once each, ended by a logout or a revoke.

mod cluster;

use std::{path::Path, thread, time::Duration};

use agent_cli_runtime::{
    Outcome, Refusal, Refused,
    serve::{Api, Call, Server, call_with},
    session::{Issued, Reply, SessionCommand, Sessions},
};
use clap::Command;
use serde::{Deserialize, Serialize};

/// A signing key, 32 bytes in base64, and another.
const KEY: &str = "k1=AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=";
const OTHER: &str = "k2=HxwdHhsaGRgXFhUUExIREA8ODQwLCgkIBwYFBAMCAQA=";

/// Sessions in a fresh SQLite store under `dir`.
fn sqlite(dir: &Path) -> Sessions {
    keyed(dir, KEY).unwrap()
}

/// Sessions in the SQLite store under `dir`, signed with `keys`.
fn keyed(dir: &Path, keys: &str) -> Result<Sessions, Refusal> {
    Sessions::new("notes", Some(&dir.join("notes.db")), &[], Some(keys))
}

fn code(refusal: Refusal) -> &'static str {
    refusal.code()
}

/// The bodies `agent-cli help sessions` gives a client of another language,
/// under a `Request` tagged `command` as the skeleton's is.
#[test]
fn the_session_bodies_are_the_ones_the_help_gives() {
    let refresh = Request::Session(SessionCommand::Refresh {
        refresh: "<token>".to_owned(),
    });
    assert_eq!(
        serde_json::to_value(&refresh).unwrap(),
        serde_json::json!({"command": "session", "verb": "refresh", "refresh": "<token>"})
    );
    let logout = Request::Session(SessionCommand::Logout {
        refresh: "<token>".to_owned(),
        dry_run: agent_cli_runtime::DryRun { dry_run: false },
    });
    assert_eq!(
        serde_json::to_value(&logout).unwrap(),
        serde_json::json!({"command": "session", "verb": "logout", "refresh": "<token>", "dry_run": false})
    );
    let revoke = Request::Session(SessionCommand::Revoke {
        user: "<id>".to_owned(),
        dry_run: agent_cli_runtime::DryRun { dry_run: false },
    });
    assert_eq!(
        serde_json::to_value(&revoke).unwrap(),
        serde_json::json!({"command": "session", "verb": "revoke", "user": "<id>", "dry_run": false})
    );
    // `dry_run` may be left out: it is false.
    let left_out: Request = serde_json::from_value(
        serde_json::json!({"command": "session", "verb": "revoke", "user": "<id>"}),
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(&left_out).unwrap(),
        serde_json::to_value(&revoke).unwrap()
    );
}

/// A refresh token is base64url, so about 1 in 64 starts with `-`: clap
/// still reads it as `--refresh`'s value, not as a flag.
#[test]
fn a_refresh_token_that_starts_with_a_dash_is_read_as_the_value() {
    use clap::{FromArgMatches, Subcommand};
    let session = SessionCommand::augment_subcommands(Command::new("session"));
    for verb in ["refresh", "logout"] {
        let matches = session
            .clone()
            .try_get_matches_from(["session", verb, "--refresh", "-Vx_1"])
            .unwrap_or_else(|error| panic!("session {verb}: {error}"));
        let given = match SessionCommand::from_arg_matches(&matches).unwrap() {
            SessionCommand::Refresh { refresh } | SessionCommand::Logout { refresh, .. } => refresh,
            SessionCommand::Revoke { .. } => unreachable!(),
        };
        assert_eq!(given, "-Vx_1", "session {verb}");
    }
}

#[test]
fn an_expired_access_token_is_refused() {
    let dir = tempdir("expired");
    let sessions = sqlite(&dir).lasting(Duration::from_millis(1), Duration::from_secs(60));
    let issued = sessions.issue("ada").unwrap();
    thread::sleep(Duration::from_millis(5));
    let refusal = sessions.verify(&issued.access).unwrap_err();
    assert_eq!(code(refusal), "credential_expired");
    // Its refresh token still gives a fresh one.
    let next = sessions.refresh(&issued.refresh).unwrap();
    assert_eq!(next.user, "ada");
    assert!(next.access_expires > issued.access_expires);
}

#[test]
fn a_refresh_token_used_again_ends_its_whole_chain() {
    let dir = tempdir("replay");
    let sessions = sqlite(&dir);
    let first = sessions.issue("ada").unwrap();
    let other = sessions.issue("ada").unwrap();
    let second = sessions.refresh(&first.refresh).unwrap();
    assert_ne!(second.refresh, first.refresh);
    let third = sessions.refresh(&second.refresh).unwrap();
    // The first token, used once, given again: a stolen copy.
    let refusal = sessions.refresh(&first.refresh).unwrap_err();
    assert_eq!(code(refusal.clone()), "refresh_reused");
    assert_eq!(refusal.http_status(), 401);
    // Every token of its chain, the newest too, is refused from then on.
    for token in [&first.refresh, &second.refresh, &third.refresh] {
        assert_eq!(code(sessions.refresh(token).unwrap_err()), "bad_credential");
    }
    // Another session of the same user goes on.
    assert!(sessions.refresh(&other.refresh).is_ok());
}

#[test]
fn a_revoke_refuses_every_access_token_its_user_had_and_every_refresh() {
    let dir = tempdir("revoke");
    let sessions = sqlite(&dir);
    let (one, two) = (
        sessions.issue("ada").unwrap(),
        sessions.issue("ada").unwrap(),
    );
    let bob = sessions.issue("bob").unwrap();
    let ended = sessions.revoke("ada", true).unwrap();
    assert_eq!((ended.ended, ended.changed), (2, true));
    // A dry run ended nothing.
    assert_eq!(sessions.verify(&one.access).unwrap(), "ada");
    let ended = sessions.revoke("ada", false).unwrap();
    assert_eq!(ended.ended, 2);
    for token in [&one.access, &two.access] {
        assert_eq!(code(sessions.verify(token).unwrap_err()), "bad_credential");
    }
    for token in [&one.refresh, &two.refresh] {
        assert_eq!(code(sessions.refresh(token).unwrap_err()), "bad_credential");
    }
    assert_eq!(sessions.verify(&bob.access).unwrap(), "bob");
    // A session issued after the revoke admits.
    thread::sleep(Duration::from_millis(2));
    let after = sessions.issue("ada").unwrap();
    assert_eq!(sessions.verify(&after.access).unwrap(), "ada");
}

#[test]
fn a_logout_ends_its_session_once() {
    let dir = tempdir("logout");
    let sessions = sqlite(&dir);
    let issued = sessions.issue("ada").unwrap();
    let dry = sessions.logout(&issued.refresh, true).unwrap();
    assert_eq!((dry.ended, dry.changed), (1, true));
    let ended = sessions.logout(&issued.refresh, false).unwrap();
    assert_eq!((ended.ended, ended.changed), (1, true));
    let again = sessions.logout(&issued.refresh, false).unwrap();
    assert_eq!((again.ended, again.changed), (0, false));
    assert_eq!(
        code(sessions.refresh(&issued.refresh).unwrap_err()),
        "bad_credential"
    );
    assert_eq!(
        code(sessions.logout("never-issued", false).unwrap_err()),
        "bad_credential"
    );
}

#[test]
fn a_key_rotated_in_first_still_verifies_what_the_old_one_signed() {
    let dir = tempdir("keys");
    let old = sqlite(&dir);
    let issued = old.issue("ada").unwrap();
    let rotated = keyed(&dir, &format!("{OTHER},{KEY}")).unwrap();
    assert_eq!(rotated.verify(&issued.access).unwrap(), "ada");
    let newer = rotated.issue("ada").unwrap();
    assert!(newer.access.starts_with("k2."));
    // A server without the new key refuses what it signed.
    assert_eq!(
        code(old.verify(&newer.access).unwrap_err()),
        "bad_credential"
    );
    // A token whose claims were changed does not hold.
    let mut parts: Vec<&str> = issued.access.split('.').collect();
    let forged = parts[1].replacen('e', "f", 1);
    parts[1] = &forged;
    assert_eq!(
        code(old.verify(&parts.join(".")).unwrap_err()),
        "bad_credential"
    );
    for (given, refusal) in [("", "no_session_keys"), ("k=c2hvcnQ=", "bad_session_keys")] {
        assert_eq!(code(keyed(&dir, given).err().unwrap()), refusal);
    }
}

/// The tool's `Request`: its login, its `session` command, `whoami`.
#[derive(Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
enum Request {
    Login { user: String },
    Session(SessionCommand),
    Whoami,
}

/// The tool's `Answer`.
#[derive(Serialize, Deserialize, Debug)]
#[serde(untagged)]
enum Answer {
    Session(Reply),
    Refused(Refused),
    Who { who: Option<String> },
}

impl From<Reply> for Answer {
    fn from(reply: Reply) -> Answer {
        Answer::Session(reply)
    }
}

impl From<Refused> for Answer {
    fn from(refused: Refused) -> Answer {
        Answer::Refused(refused)
    }
}

impl Outcome for Answer {
    fn exit_code(&self) -> u8 {
        u8::from(matches!(self, Answer::Refused(_)))
    }

    fn http_status(&self) -> u16 {
        match self {
            Answer::Refused(refused) => refused.http_status(),
            _ => 200,
        }
    }
}

fn api() -> Api {
    let command = Command::new("notes")
        .subcommand(Command::new("login"))
        .subcommand(
            Command::new("session")
                .subcommand(Command::new("refresh"))
                .subcommand(Command::new("logout"))
                .subcommand(Command::new("revoke")),
        )
        .subcommand(Command::new("whoami"));
    Api::new(&command, &[])
}

/// A server of the tool on a free port, its sessions `sessions`: its URL.
fn serve(sessions: Sessions) -> String {
    let bearer = sessions.clone().bearer(&["/login"]);
    let server = Server::guarded("127.0.0.1:0", bearer).unwrap();
    let url = format!("http://127.0.0.1:{}", server.address().port());
    thread::spawn(move || {
        server.run_as(
            &api(),
            move |call: &Call<Option<String>>, request| match request {
                // The tool's own login verified the user; here, anyone is.
                Request::Login { user } => match sessions.issue(&user) {
                    Ok(issued) => Answer::Session(Reply::Issued(issued)),
                    Err(refusal) => Answer::Refused(refusal.into()),
                },
                Request::Session(command) => sessions.answer(command),
                Request::Whoami => Answer::Who {
                    who: call.identity.clone(),
                },
            },
        )
    });
    url
}

fn post(url: &str, path: &str, request: &Request, access: Option<&str>) -> Answer {
    let bearer = access.map(|access| format!("Bearer {access}"));
    let headers: Vec<(&str, &str)> = bearer
        .iter()
        .map(|bearer| ("Authorization", bearer.as_str()))
        .collect();
    call_with(url, path, request, &headers).unwrap()
}

fn issued(answer: Answer) -> Issued {
    match answer {
        Answer::Session(Reply::Issued(issued)) => issued,
        other => panic!("not a session: {other:?}"),
    }
}

fn refused(answer: Answer) -> String {
    match answer {
        Answer::Refused(refused) => refused.faults[0].code.clone(),
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn the_body_not_the_path_says_which_command_runs() {
    let dir = tempdir("route");
    let server = serve(sqlite(&dir));
    let login = Request::Login {
        user: "ada".to_owned(),
    };
    let issued = issued(post(&server, "/login", &login, None));
    // The path says whether its caller is authenticated: `whoami` sent to
    // the open `/login` runs, as anyone, its token unread.
    match post(&server, "/login", &Request::Whoami, Some(&issued.access)) {
        Answer::Who { who } => assert_eq!(who, None),
        other => panic!("{other:?}"),
    }
}

#[test]
fn two_servers_sharing_one_store_verify_and_refresh_each_other_s_sessions() {
    let cluster = cluster::start("sessions");
    let url = cluster.url();
    let sessions = || Sessions::postgres("notes", Some(Path::new(&url)), &[], Some(KEY)).unwrap();
    let (a, b) = (serve(sessions()), serve(sessions()));
    let login = Request::Login {
        user: "ada".to_owned(),
    };
    let first = issued(post(&a, "/login", &login, None));
    // B verifies what A issued.
    match post(&b, "/whoami", &Request::Whoami, Some(&first.access)) {
        Answer::Who { who } => assert_eq!(who.as_deref(), Some("ada")),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        refused(post(&b, "/whoami", &Request::Whoami, None)),
        "no_credential"
    );
    // B refreshes it, unauthenticated; the old token given to A is a replay.
    let refresh = |token: &str| {
        Request::Session(SessionCommand::Refresh {
            refresh: token.to_owned(),
        })
    };
    let second = issued(post(&b, "/session/refresh", &refresh(&first.refresh), None));
    assert_eq!(
        refused(post(&a, "/session/refresh", &refresh(&first.refresh), None)),
        "refresh_reused"
    );
    assert_eq!(
        refused(post(
            &a,
            "/session/refresh",
            &refresh(&second.refresh),
            None
        )),
        "bad_credential"
    );
    // A logout through one server ends the session once, for both; a dry
    // run ends nothing.
    let other = sessions();
    let bo = other.issue("bo").unwrap();
    let dry = other.logout(&bo.refresh, true).unwrap();
    assert_eq!((dry.ended, dry.changed), (1, true));
    let ended = sessions().logout(&bo.refresh, false).unwrap();
    assert_eq!((ended.ended, ended.changed), (1, true));
    let again = other.logout(&bo.refresh, false).unwrap();
    assert_eq!((again.ended, again.changed), (0, false));
    assert_eq!(
        refused(post(&a, "/session/refresh", &refresh(&bo.refresh), None)),
        "bad_credential"
    );
    // A revoke on A refuses the access token on B.
    let revoke = Request::Session(SessionCommand::Revoke {
        user: "ada".to_owned(),
        dry_run: agent_cli_runtime::DryRun { dry_run: false },
    });
    post(&a, "/session/revoke", &revoke, Some(&second.access));
    assert_eq!(
        refused(post(&b, "/whoami", &Request::Whoami, Some(&second.access))),
        "bad_credential"
    );
}

#[test]
fn a_session_command_s_body_is_the_tool_s_request_its_verb_tagged() {
    // The bodies `agent-cli help sessions` gives, the tool's `Request`
    // tagged `command`, as this test's is.
    let body = |json: &str| serde_json::to_value(serde_json::from_str::<Request>(json).unwrap());
    for (json, command) in [
        (
            r#"{"command": "session", "verb": "refresh", "refresh": "<token>"}"#,
            SessionCommand::Refresh {
                refresh: "<token>".to_owned(),
            },
        ),
        (
            r#"{"command": "session", "verb": "logout", "refresh": "<token>", "dry_run": true}"#,
            SessionCommand::Logout {
                refresh: "<token>".to_owned(),
                dry_run: agent_cli_runtime::DryRun { dry_run: true },
            },
        ),
        (
            r#"{"command": "session", "verb": "revoke", "user": "ada"}"#,
            SessionCommand::Revoke {
                user: "ada".to_owned(),
                dry_run: agent_cli_runtime::DryRun { dry_run: false },
            },
        ),
    ] {
        assert_eq!(
            body(json).unwrap(),
            serde_json::to_value(Request::Session(command)).unwrap(),
            "{json}"
        );
    }
}

/// A fresh directory of this test's own.
fn tempdir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("session-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A client in any language sends the bodies `help sessions` gives: the
/// tool's `Request`, tagged `command`, its `SessionCommand` tagged `verb`,
/// with no `Authorization`.
#[test]
fn a_client_refreshes_and_logs_out_with_the_json_bodies_the_help_gives() {
    let dir = tempdir("wire");
    let server = serve(sqlite(&dir));
    let login = Request::Login {
        user: "ada".to_owned(),
    };
    let first = issued(post(&server, "/login", &login, None));
    let raw = |path: &str, body: serde_json::Value| -> Answer {
        call_with(&server, path, &body, &[]).unwrap()
    };
    let body =
        serde_json::json!({"command": "session", "verb": "refresh", "refresh": first.refresh});
    let second = issued(raw("/session/refresh", body));
    assert_eq!(second.user, "ada");
    let body =
        serde_json::json!({"command": "session", "verb": "logout", "refresh": second.refresh});
    match raw("/session/logout", body) {
        Answer::Session(Reply::Ended(ended)) => assert_eq!(ended.ended, 1),
        other => panic!("not ended: {other:?}"),
    }
}
