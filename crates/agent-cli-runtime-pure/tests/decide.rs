//! What the runtime decides.

use std::path::{Path, PathBuf};

use agent_cli_runtime_pure::{
    Cancel, Db, LEASE_MS, Network, OCTETS, Places, Refusal, Replay, Status, admit, api_item,
    beat_ms, cancel, cap, client_ip, content_type_of, default_cap, env_name, job_to_take, lease_ms,
    listen, may_start, next_step, path_of, replay, resume, route, status_of, store_path, store_url,
    waited,
};
use agent_help::Table;

#[test]
fn a_store_runs_the_step_after_its_version_and_refuses_one_past_them() {
    assert_eq!(next_step(0, 2), Ok(Some(0)));
    assert_eq!(next_step(1, 2), Ok(Some(1)));
    assert_eq!(next_step(2, 2), Ok(None));
    assert_eq!(next_step(0, 0), Ok(None));
    assert_eq!(
        next_step(3, 2),
        Err(Refusal::StoreNewer { store: 3, known: 2 })
    );
    assert_eq!(
        next_step(-1, 2),
        Err(Refusal::StoreNewer {
            store: -1,
            known: 2
        })
    );
}

#[test]
fn with_nothing_to_say_where_the_store_is_it_is_refused() {
    let refusal = store_path("my-tool", &Db::default(), &Places::default()).unwrap_err();
    assert_eq!(
        refusal,
        Refusal::NoStorePath {
            env: "MY_TOOL_DB".to_owned()
        }
    );
    assert_eq!(refusal.fix(), "pass --db <path>, or set MY_TOOL_DB");
    assert_eq!(refusal.http_status(), 400);
}

#[test]
fn a_postgres_store_is_at_db_else_the_environment_and_has_no_default() {
    let url = |db: Option<&str>, env_db: Option<&str>| {
        let db = Db {
            db: db.map(PathBuf::from),
        };
        let places = Places {
            env_db: env_db.map(PathBuf::from),
            xdg_data_home: Some("/xdg".into()),
            home: Some("/home/u".into()),
        };
        store_url("my-tool", &db, &places)
    };
    assert_eq!(
        url(Some("postgres://a"), Some("postgres://b")).unwrap(),
        Path::new("postgres://a")
    );
    assert_eq!(
        url(Some(""), Some("postgres://b")).unwrap(),
        Path::new("postgres://b")
    );
    let refusal = url(None, Some("")).unwrap_err();
    assert_eq!(
        refusal,
        Refusal::NoStoreUrl {
            env: "MY_TOOL_DB".to_owned()
        }
    );
    assert_eq!(refusal.code(), "no_store_url");
    assert_eq!(refusal.http_status(), 400);
}

#[test]
fn a_tool_s_env_name_is_its_name_in_capitals() {
    assert_eq!(env_name("my-tool", "SERVER"), "MY_TOOL_SERVER");
}

#[test]
fn only_a_loopback_ip_and_port_is_listened_on_without_an_authenticator() {
    assert_eq!(listen("127.0.0.1:7878", false).unwrap().port(), 7878);
    assert!(listen("[::1]:0", false).is_ok());
    assert_eq!(
        listen("0.0.0.0:1", false),
        Err(Refusal::NotLoopback {
            listen: "0.0.0.0:1".to_owned()
        })
    );
    assert_eq!(
        listen("localhost:1", false),
        Err(Refusal::BadListen {
            listen: "localhost:1".to_owned()
        })
    );
}

#[test]
fn with_an_authenticator_any_ip_and_port_is_listened_on() {
    assert_eq!(listen("0.0.0.0:7878", true).unwrap().port(), 7878);
    assert!(listen("127.0.0.1:0", true).is_ok());
    assert_eq!(
        listen("localhost:1", true),
        Err(Refusal::BadListen {
            listen: "localhost:1".to_owned()
        })
    );
}

#[test]
fn a_command_s_path_is_its_names_and_only_a_post_to_one_is_routed() {
    let paths = [path_of(&["db", "export"]), path_of(&["note"])];
    assert_eq!(paths, ["/db/export", "/note"]);
    assert_eq!(route("POST", "/note", &paths), Ok(()));
    let unknown = |method: &str, path: &str| Refusal::UnknownPath {
        method: method.to_owned(),
        path: path.to_owned(),
    };
    assert_eq!(route("POST", "/db", &paths), Err(unknown("POST", "/db")));
    assert_eq!(route("GET", "/note", &paths), Err(unknown("GET", "/note")));
    assert_eq!(
        api_item("/note", "Adds a note.", false),
        "- `POST /note`: Adds a note.\n"
    );
    assert_eq!(
        api_item("/note/count", "Counts lines.", true),
        "- `POST /note/count`, a stream: Counts lines.\n"
    );
}

/// One value of every refusal, in the table's order.
fn every_refusal() -> Vec<Refusal> {
    let s = || "s".to_owned();
    vec![
        Refusal::StoreNewer { store: 3, known: 2 },
        Refusal::NoStorePath { env: s() },
        Refusal::NoStoreUrl { env: s() },
        Refusal::Store { message: s() },
        Refusal::BadListen { listen: s() },
        Refusal::ListenFailed {
            listen: s(),
            message: s(),
        },
        Refusal::NotLoopback { listen: s() },
        Refusal::BadProxy { given: s() },
        Refusal::NotReady { message: s() },
        Refusal::NoCredential,
        Refusal::BadCredential { message: s() },
        Refusal::CredentialExpired { message: s() },
        Refusal::Forbidden { message: s() },
        Refusal::RefreshReused,
        Refusal::NoSessionKeys { env: s() },
        Refusal::BadSessionKeys {
            env: s(),
            message: s(),
        },
        Refusal::RoleNeeded {
            needs: s(),
            has: s(),
        },
        Refusal::UnknownRole {
            role: s(),
            roles: s(),
        },
        Refusal::RevealForbidden {
            needs: s(),
            has: s(),
        },
        Refusal::ModelNotAllowed {
            model: s(),
            allowed: s(),
        },
        Refusal::Unredactable { message: s() },
        Refusal::NoPlan { plan: s() },
        Refusal::PlanUsed { plan: s() },
        Refusal::PlanExpired { plan: s() },
        Refusal::PlanChanged {
            plan: s(),
            what: s(),
        },
        Refusal::EmptyText { what: s() },
        Refusal::TextTooLong {
            what: s(),
            limit: 4000,
        },
        Refusal::TooManyScreenshots { given: 6, limit: 5 },
        Refusal::NotAnImage {
            name: s(),
            content_type: s(),
        },
        Refusal::NoUser,
        Refusal::NoTicket { ticket: 1 },
        Refusal::NoMessage { message: 1 },
        Refusal::NoAttachment { attachment: 1 },
        Refusal::UnknownPath {
            method: s(),
            path: s(),
        },
        Refusal::BadRequest { message: s() },
        Refusal::TooLarge {
            what: s(),
            limit: 9,
        },
        Refusal::BadFile {
            path: s(),
            message: s(),
        },
        Refusal::Unreachable {
            server: s(),
            message: s(),
        },
        Refusal::BadAnswer {
            status: 200,
            message: s(),
        },
        Refusal::NoSuchJob { job: s() },
        Refusal::NotLost {
            job: s(),
            status: s(),
        },
        Refusal::JobEnded {
            job: s(),
            status: s(),
        },
        Refusal::JobLost { job: s() },
        Refusal::LostUnrepeatable { job: s(), step: 2 },
        Refusal::JobCancelled { job: s() },
        Refusal::BadCap { given: s() },
        Refusal::BadLease { given: s() },
        Refusal::BadCursor { cursor: s() },
        Refusal::CursorExpired {
            cursor: s(),
            kept: s(),
        },
        Refusal::BadRetention { given: s() },
        Refusal::Closed,
        Refusal::BadInput {
            from: s(),
            message: s(),
        },
        Refusal::UnknownKind {
            kind: s(),
            known: s(),
        },
        Refusal::UnknownVersion {
            kind: s(),
            version: s(),
            known: 1,
        },
        Refusal::UnknownField {
            kind: s(),
            field: s(),
        },
    ]
}

#[test]
fn every_refusal_has_its_code_status_message_and_fix() {
    let refusals = every_refusal();
    let codes: Vec<_> = refusals.iter().map(Refusal::code).collect();
    let names: Vec<_> = Refusal::ENTRIES.iter().map(|entry| entry.name).collect();
    assert_eq!(codes, names);
    let statuses: Vec<_> = refusals.iter().map(Refusal::http_status).collect();
    assert_eq!(
        statuses,
        [
            409, 400, 400, 500, 400, 500, 400, 400, 503, 401, 401, 401, 403, 401, 500, 500, 403,
            400, 403, 403, 500, 404, 409, 409, 409, 400, 400, 400, 400, 400, 404, 404, 404, 404,
            400, 413, 400, 502, 502, 404, 409, 409, 409, 409, 409, 400, 400, 400, 410, 400, 499,
            400, 400, 400, 400
        ]
    );
    assert_eq!(status_of("a_tool_s_own"), 500);
    let said: Vec<_> = refusals
        .iter()
        .map(|r| format!("{} | {}", r.message(), r.fix()))
        .collect();
    assert_eq!(
        said,
        [
            "the store is at version 3, and this binary knows versions 0 to 2 | upgrade the tool to the version that wrote the store, then run the command again",
            "no --db, no s, no XDG_DATA_HOME and no home directory say where the store is | pass --db <path>, or set s",
            "no --db and no s say which Postgres database is the store | pass --db <url>, such as postgres://user@host/db, or set s",
            "the store: s | check that the store's path is a file this user can write, or its URL a Postgres database this user can write, then run the command again",
            "s is not an IP address and a port | listen on an IP address and a port, such as 127.0.0.1:7878",
            "s could not be listened on: s | listen on a port no other process holds, or on port 0 for a free one",
            "s is not a loopback address, and the server has no authenticator | listen on 127.0.0.1, or serve with the tool's authenticator, which its own decision record on auth decides",
            "s is not an IP address or a network in CIDR notation | name each trusted proxy as an IP address or a network, such as 10.0.0.0/8 or fd00::/8",
            "the server is not ready: s | send the request to another server, or again once this one is ready",
            "the request carries no credential, and its command needs the caller's identity | send the credential the tool's login gives, as its help says (such as `Authorization: Bearer <token>`)",
            "the request's credential is not one the server knows: s | log in again for a credential the server knows",
            "the request's credential expired: s | log in again, or renew the credential as the tool's help says",
            "the caller may not do this: s | call it as a caller allowed to, as the tool's help says",
            "the refresh token was used before, so someone else holds a copy: its session was ended | log in again; if no one else should hold the token, find where it leaked",
            "no s gives the session signing keys | set s to `<id>=<key>`, the key 32 random bytes in base64 (`openssl rand -base64 32`), from the tool's secrets",
            "s is not a list of session signing keys: s | set s to `<id>=<key>`, comma-separated, the signing key first, each key at least 32 bytes in base64",
            "the operator's role is s, and the command needs s or a role above it | run it as an operator whose role is s or above, or ask an admin for such a credential",
            "s is not one of the tool's roles: s | give one of s",
            "the operator's role is s, and revealing personal fields needs s or a role above it | call it without the reveal for its personal fields masked, or as an operator whose role is s or above",
            "the client is driven by s, and the server admits only s | drive the client with a model the server admits, and declare it as <NAME>_AI_MODEL",
            "the answer could not be masked as its own type: s | mark only text fields personal, then run the command again",
            "no plan has the id s | run the command again without --confirm for its plan, then confirm that plan's id",
            "the plan s was confirmed once already | run the command again without --confirm for a new plan, if it is to run again",
            "the plan s expired before it was confirmed | run the command again without --confirm for a new plan, read it, then confirm it",
            "the plan s does not hold: s | run the command again without --confirm for a new plan, read it, then confirm it with the same request",
            "the s has no text | write what the s says",
            "the s is longer than 4000 characters | write the s in at most 4000 characters",
            "the feedback has 6 screenshots, more than 5 | attach at most 5, those that show it best",
            "the screenshot s is s, not an image | attach the screenshot as the PNG or JPEG the device saved",
            "an operator reads a user's inbox, and none was named | name the user with --user <id>",
            "no ticket has the id 1 | run `<name> support tickets` for the tickets there are",
            "no message of this inbox has the id 1 | run `<name> support inbox` for its messages",
            "no attachment has the id 1 | run `<name> support show --ticket <id>` for a ticket's attachments",
            "no command answers s s | POST to one of the paths `<name> help api` lists",
            "the request is not one this tool reads: s | send the request the tool's own client sends: run the same command with --server",
            "s is larger than the 9 bytes it may be | give one of at most 9 bytes",
            "the file s could not be read: s | give the path of a file this user can read",
            "the server s could not be reached: s | start the server with `<name> serve`, or check --server",
            "the server answered HTTP 200 with something that is not this tool's answer: s | point --server at a server of this tool, at the same version as this binary",
            "no job s is in the store | run `<name> job list` for the jobs there are",
            "job s is s, not lost | run `<name> job wait s` for its answer",
            "job s already ended: s | run `<name> job wait s` for its answer",
            "job s is lost: its runner stopped beating its lease | run `<name> job resume s`",
            "job s was lost in step 2, which cannot be repeated | check whether that step happened, then run the command again",
            "job s was cancelled | run the command again",
            "s is not a number of jobs above 0 | give a whole number above 0, such as 2",
            "s is not a lease of milliseconds above 0 | give a whole number of milliseconds above 0, such as 10000",
            "s is not a cursor a read or `changes` answered | pass the cursor a read or `<name> changes` answered, as it was",
            "the changes after s were pruned: the store keeps those after s | read the store whole again, then `<name> changes --since` the cursor that read answers",
            "s is not a retention of days above 0 | keep the changes a whole number of days above 0, such as 7",
            "the stream's reader closed it before its answer | read a stream to its last line, its answer",
            "the input s is not one answer this command reads: s | give it the answer, one JSON object, of the command its help names",
            "the input is a s answer, and this command reads s | give it the answer of the command that answers s",
            "the input is s at format version s, and this command reads version 1 | run the command that produced it and this one at the same version of the tool",
            "the input has the field s, which no s answer has | give it a s answer as its producer printed it, at the same version of the tool",
        ]
    );
}

#[test]
fn a_running_job_past_its_lease_is_lost() {
    assert_eq!(Status::Running.at(100, 100), Status::Running);
    assert_eq!(Status::Running.at(99, 100), Status::Lost);
    assert_eq!(Status::Queued.at(0, 100), Status::Queued);
    assert_eq!(Status::Done.at(0, 100), Status::Done);
    for status in [
        Status::Queued,
        Status::Running,
        Status::Lost,
        Status::Done,
        Status::Failed,
        Status::Cancelled,
    ] {
        assert_eq!(Status::named(status.name()), Some(status));
    }
    assert_eq!(Status::named("paused"), None);
    assert_eq!(Status::of_exit(0), Status::Done);
    assert_eq!(Status::of_exit(1), Status::Failed);
}

#[test]
fn the_lease_and_the_cap_are_given_or_defaulted() {
    assert_eq!(lease_ms(None), Ok(LEASE_MS));
    assert_eq!(lease_ms(Some("600")), Ok(600));
    let bad_lease = |given: &str| Refusal::BadLease {
        given: given.to_owned(),
    };
    assert_eq!(lease_ms(Some("0")), Err(bad_lease("0")));
    assert_eq!(lease_ms(Some("soon")), Err(bad_lease("soon")));
    assert_eq!((beat_ms(600), beat_ms(3), beat_ms(1)), (200, 1, 1));

    assert_eq!(cap("2"), Ok(2));
    assert_eq!(
        cap("0"),
        Err(Refusal::BadCap {
            given: "0".to_owned()
        })
    );
    assert_eq!(
        (
            default_cap(0),
            default_cap(1),
            default_cap(2),
            default_cap(9)
        ),
        (1, 1, 1, 4)
    );
    assert!(may_start(0, 1));
    assert!(!may_start(1, 1));
}

#[test]
fn a_runner_takes_its_job_else_the_oldest_queued_or_lost_while_the_cap_allows() {
    use Status::{Lost, Queued, Running};
    let jobs = [(1, Lost), (2, Running), (3, Queued), (4, Queued)];
    // The job it was started for, while it may be taken.
    assert_eq!(job_to_take(Some(4), &jobs, 2), Some(4));
    // Taken by another runner since, or not one there is: the oldest.
    assert_eq!(job_to_take(Some(2), &jobs, 2), Some(1));
    assert_eq!(job_to_take(Some(9), &jobs, 2), Some(1));
    assert_eq!(job_to_take(None, &jobs[1..], 2), Some(3));
    // A lost job is no runner's: it does not count against the cap.
    assert_eq!(job_to_take(None, &[(1, Lost), (2, Lost)], 1), Some(1));
    // The cap full, or nothing to take.
    assert_eq!(job_to_take(Some(4), &jobs, 1), None);
    assert_eq!(job_to_take(None, &[(2, Running)], 2), None);
    assert_eq!(job_to_take(None, &[], 1), None);
}

#[test]
fn cancel_resume_and_wait_go_by_the_job_s_status() {
    assert_eq!(cancel("1", Status::Queued), Ok(Cancel::Now));
    assert_eq!(cancel("1", Status::Lost), Ok(Cancel::Now));
    assert_eq!(cancel("1", Status::Running), Ok(Cancel::Ask));
    assert_eq!(cancel("1", Status::Cancelled), Ok(Cancel::Already));
    assert_eq!(
        cancel("1", Status::Done),
        Err(Refusal::JobEnded {
            job: "1".to_owned(),
            status: "done".to_owned()
        })
    );
    assert_eq!(resume("1", Status::Lost), Ok(()));
    assert_eq!(
        resume("1", Status::Running),
        Err(Refusal::NotLost {
            job: "1".to_owned(),
            status: "running".to_owned()
        })
    );
    assert_eq!(waited("1", Status::Running), Ok(false));
    assert_eq!(waited("1", Status::Failed), Ok(true));
    assert_eq!(
        waited("1", Status::Lost),
        Err(Refusal::JobLost {
            job: "1".to_owned()
        })
    );
}

#[test]
fn a_step_runs_answers_what_it_did_or_fails_where_it_cannot_be_repeated() {
    assert_eq!(replay("1", 0, None), Ok(Replay::Run));
    assert_eq!(replay("1", 0, Some(Some("[1]"))), Ok(Replay::Ran("[1]")));
    assert_eq!(
        replay("1", 4, Some(None)),
        Err(Refusal::LostUnrepeatable {
            job: "1".to_owned(),
            step: 4
        })
    );
}

#[test]
fn an_answer_is_admitted_only_at_its_kind_and_version() {
    assert_eq!(admit(Some("t.moved"), "2", "t.moved", 2), Ok(()));
    let unknown = |kind: &str| Refusal::UnknownKind {
        kind: kind.to_owned(),
        known: "t.moved".to_owned(),
    };
    assert_eq!(
        admit(Some("t.added"), "2", "t.moved", 2),
        Err(unknown("t.added"))
    );
    assert_eq!(admit(None, "2", "t.moved", 2), Err(unknown("kindless")));
    for version in ["1", "\"2\"", "none"] {
        assert_eq!(
            admit(Some("t.moved"), version, "t.moved", 2),
            Err(Refusal::UnknownVersion {
                kind: "t.moved".to_owned(),
                version: version.to_owned(),
                known: 2,
            })
        );
    }
}

#[test]
fn a_file_s_content_type_is_what_its_extension_says_else_octets() {
    for (name, expected) in [
        ("meal.jpg", "image/jpeg"),
        ("MEAL.JPEG", "image/jpeg"),
        ("a.b.png", "image/png"),
        ("anim.gif", "image/gif"),
        ("still.webp", "image/webp"),
        ("scan.heic", "image/heic"),
        ("form.pdf", "application/pdf"),
        ("data.json", "application/json"),
        ("notes.txt", "text/plain"),
        ("rows.csv", "text/csv"),
        ("archive.tar", OCTETS),
        ("README", OCTETS),
        ("", OCTETS),
    ] {
        assert_eq!(content_type_of(name), expected, "{name}");
    }
}

#[test]
fn a_network_s_prefix_is_at_most_its_address_s_bits() {
    for given in ["10.0.0.0/32", "10.0.0.0/0", "fd00::/128", "fd00::/0", "::1"] {
        assert!(Network::parse(given).is_ok(), "{given}");
    }
    for given in ["10.0.0.0/33", "fd00::/129", "10.0.0.0/x", "the balancer"] {
        assert_eq!(
            Network::parse(given),
            Err(Refusal::BadProxy {
                given: given.to_owned()
            }),
            "{given}"
        );
    }
}

#[test]
fn a_v6_network_holds_the_v6_addresses_under_its_prefix() {
    let network = Network::parse("fd00::/16").unwrap();
    assert!(network.contains("fd00::7".parse().unwrap()));
    assert!(!network.contains("fe00::7".parse().unwrap()));
    assert!(!network.contains("10.0.0.1".parse().unwrap()));
    // A trusted v6 proxy's forwarded address is the client.
    let peer = "fd00::1".parse().unwrap();
    assert_eq!(
        client_ip(peer, Some("203.0.113.9"), &[network]),
        "203.0.113.9".parse::<std::net::IpAddr>().unwrap()
    );
}
