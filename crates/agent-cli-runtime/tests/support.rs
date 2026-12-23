//! Support, on SQLite and on Postgres alike: feedback opens a ticket with
//! its files, an operator reads it masked, a reply is planned, then sent
//! once into the inbox and queued once by the tool's push, and the inbox's
//! unread count follows what its user marked read. Each command runs
//! through the operators' dispatch, as a tool's server runs it.

mod cluster;

use std::path::{Path, PathBuf};

use agent_cli_runtime::{
    File, Outcome, REDACTED, Refusal, Refused,
    operator::{self, Mode, Needs, Operated, Operator, Operators},
    support::{self, Push, Pushed, Support, SupportRequest, Tx, UserDeleted, Who},
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The tool's own table, which its push writes beside the reply.
const SQLITE: &[&str] = &["CREATE TABLE push (message bigint NOT NULL, user_id text NOT NULL)"];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
enum Request {
    Support(SupportRequest),
}

impl Operated for Request {
    fn needs(&self) -> Needs {
        let Request::Support(request) = self;
        request.needs()
    }

    fn confirm(&mut self) -> Option<String> {
        let Request::Support(request) = self;
        request.confirm()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
enum Answer {
    Operator(operator::Reply),
    Support(support::Reply),
    Refused(Refused),
}

impl From<operator::Reply> for Answer {
    fn from(reply: operator::Reply) -> Answer {
        Answer::Operator(reply)
    }
}

impl From<support::Reply> for Answer {
    fn from(reply: support::Reply) -> Answer {
        Answer::Support(reply)
    }
}

impl From<Refused> for Answer {
    fn from(refused: Refused) -> Answer {
        Answer::Refused(refused)
    }
}

impl Outcome for Answer {
    fn exit_code(&self) -> u8 {
        match self {
            Answer::Support(reply) => reply.exit_code(),
            Answer::Refused(refused) => refused.exit_code(),
            Answer::Operator(_) => 0,
        }
    }

    fn http_status(&self) -> u16 {
        match self {
            Answer::Refused(refused) => refused.http_status(),
            _ => 200,
        }
    }
}

/// The tool's push: a row of its own table, in the reply's transaction.
struct Queued;

impl Push for Queued {
    fn queue(&self, tx: Tx<'_>, reply: &Pushed) -> Result<(), Refusal> {
        let failed = |error: String| Refusal::Store { message: error };
        match tx {
            Tx::Sqlite(connection) => connection
                .execute(
                    "INSERT INTO push (message, user_id) VALUES (?1, ?2)",
                    (reply.message, &reply.user),
                )
                .map(|_| ())
                .map_err(|error| failed(error.to_string())),
            Tx::Postgres(client) => client
                .execute(
                    "INSERT INTO push (message, user_id) VALUES ($1, $2)",
                    &[&reply.message, &reply.user],
                )
                .map(|_| ())
                .map_err(|error| failed(error.to_string())),
        }
    }
}

/// A push that refuses: the reply it was to queue is not sent.
struct Down;

impl Push for Down {
    fn queue(&self, _: Tx<'_>, _: &Pushed) -> Result<(), Refusal> {
        Err(Refusal::Store {
            message: "the push queue is down".to_owned(),
        })
    }
}

/// Deletes a user's support in a tool's own transaction, committed or not.
type Within = dyn Fn(bool, &str) -> UserDeleted;

/// A tool with support, in one store: its operators and its support.
struct Tool {
    operators: Operators,
    support: Support,
    /// How many pushes its table holds.
    pushes: Box<dyn Fn() -> i64>,
    /// Deletes a user's support in a transaction of the tool's own, on a
    /// fresh connection, then commits it, or rolls it back.
    within: Box<Within>,
}

impl Tool {
    /// Runs `request` as `who`, dispatched as `by`, as a server does.
    fn run(&self, by: &Operator, who: &Who, request: SupportRequest) -> Answer {
        let path = format!("/support/{}", verb(&request));
        let request = Request::Support(request);
        self.operators
            .dispatch(by, &path, request, |request, mode| {
                let Request::Support(request) = request;
                self.support.answer(who, request, mode)
            })
    }

    /// `user`'s inbox, as they read it.
    fn inbox(&self, user: &str) -> Value {
        let who = Who::User(user.to_owned());
        let request = SupportRequest::Inbox { user: None };
        json!(self.run(&as_user(user), &who, request))
    }
}

/// The verb of `request`, its path's last name.
fn verb(request: &SupportRequest) -> String {
    let name = format!("{request:?}");
    let name = name.split([' ', '{']).next().unwrap_or_default();
    name.to_lowercase()
}

/// A user, as a server dispatches one: the least role.
fn as_user(user: &str) -> Operator {
    by(&format!("user:{user}"), "reader")
}

/// An operator of `role`.
fn by(name: &str, role: &str) -> Operator {
    Operator {
        name: name.to_owned(),
        role: role.to_owned(),
        ai_session: None,
        ai_model: None,
        reveal: false,
    }
}

fn file(part: &str, name: &str, content_type: &str, bytes: &[u8]) -> File {
    File {
        part: part.to_owned(),
        name: name.to_owned(),
        content_type: content_type.to_owned(),
        bytes: bytes.to_vec(),
    }
}

/// The code of a refused answer.
fn code(answer: &Answer) -> String {
    match answer {
        Answer::Refused(refused) => refused.faults[0].code.clone(),
        other => panic!("not refused: {other:?}"),
    }
}

/// Every step of support, on `tool`'s store.
fn support_end_to_end(tool: &Tool) {
    let ada = Who::User("ada".to_owned());
    let feedback = SupportRequest::Feedback {
        text: "  the scale reads twice  ".to_owned(),
        screenshot: vec![
            file("screenshot", "one.png", "image/png", b"\x89PNG one"),
            file("screenshot", "two.png", "image/png", b"\x89PNG two"),
        ],
        diagnostics: Some(file("diagnostics", "log.txt", "text/plain", b"log")),
    };
    let submitted = tool.run(&as_user("ada"), &ada, feedback);
    assert_eq!(submitted.exit_code(), 0, "a reply exits 0: {submitted:?}");
    let submitted = json!(submitted);
    assert_eq!(submitted["attachments"], 3, "{submitted}");
    assert_eq!(submitted["undo"], Value::Null, "{submitted}");
    let ticket = submitted["submitted"].as_i64().expect("its ticket");

    // A reader sees what the user gave masked: the text, the files' names.
    let show = SupportRequest::Show { ticket };
    let reader = by("rita", "reader");
    let shown = json!(tool.run(&reader, &Who::Operator, show.clone()));
    let shown = &shown["ticket"];
    assert_eq!(shown["text"], REDACTED, "{shown}");
    assert_eq!(shown["state"], "open", "{shown}");
    let names: Vec<&Value> = shown["attachments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| &file["name"])
        .collect();
    assert_eq!(names, [REDACTED, REDACTED, REDACTED], "{shown}");
    let kinds: Vec<&Value> = shown["attachments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| &file["kind"])
        .collect();
    assert_eq!(kinds, ["screenshot", "screenshot", "diagnostics"]);
    // A user reads no ticket, not even their own.
    let refused = tool.run(&as_user("ada"), &ada, show.clone());
    assert_eq!(code(&refused), "forbidden");

    // A reply without --confirm answers its plan and sends nothing.
    let sam = by("sam", "support");
    let reply = |confirm: Option<&str>| SupportRequest::Reply {
        ticket,
        text: "Fixed in 1.2".to_owned(),
        confirm: operator::Confirm {
            confirm: confirm.map(str::to_owned),
        },
    };
    let planned = json!(tool.run(&sam, &Who::Operator, reply(None)));
    assert_eq!(planned["changed"], false, "{planned}");
    assert_eq!(planned["plan"]["user"], "ada", "{planned}");
    assert_eq!(planned["plan"]["text"], "Fixed in 1.2", "{planned}");
    assert_eq!(tool.inbox("ada")["messages"], json!([]));
    assert_eq!((tool.pushes)(), 0, "a plan queued a push");

    // Confirmed, it reaches the inbox once and the push seam once.
    let plan = planned["plan_id"].as_str().unwrap();
    let sent = json!(tool.run(&sam, &Who::Operator, reply(Some(plan))));
    assert_eq!(sent, planned["plan"], "the confirm runs what was planned");
    let again = tool.run(&sam, &Who::Operator, reply(Some(plan)));
    assert_eq!(code(&again), "plan_used");
    let inbox = tool.inbox("ada");
    let messages = inbox["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 1, "{inbox}");
    assert_eq!(messages[0]["kind"], "reply");
    assert_eq!(messages[0]["ticket"], ticket);
    assert_eq!(messages[0]["text"], "Fixed in 1.2");
    assert_eq!(
        (messages[0]["read"].clone(), inbox["unread"].clone()),
        (json!(false), json!(1))
    );
    assert_eq!((tool.pushes)(), 1);
    let shown = json!(tool.run(&reader, &Who::Operator, show.clone()));
    assert_eq!(shown["ticket"]["state"], "answered", "{shown}");
    assert_eq!(shown["ticket"]["replies"][0]["text"], "Fixed in 1.2");

    // Another user reads no inbox but their own, and none of its messages.
    let bob = Who::User("bob".to_owned());
    let theirs = SupportRequest::Inbox {
        user: Some("ada".to_owned()),
    };
    assert_eq!(code(&tool.run(&as_user("bob"), &bob, theirs)), "forbidden");
    let message = messages[0]["id"].as_i64().unwrap();
    let mark = |dry_run| SupportRequest::Read { message, dry_run };
    assert_eq!(
        code(&tool.run(&as_user("bob"), &bob, mark(false))),
        "no_message"
    );
    assert_eq!(tool.inbox("bob"), json!({ "messages": [], "unread": 0 }));

    // Read is kept, and the unread count follows it.
    let dry = json!(tool.run(&as_user("ada"), &ada, mark(true)));
    assert_eq!(dry["changed"], true, "{dry}");
    assert_eq!(tool.inbox("ada")["unread"], 1, "a dry run marked it");
    let read = json!(tool.run(&as_user("ada"), &ada, mark(false)));
    assert_eq!(
        (read["changed"].clone(), read["undo"].clone()),
        (json!(true), Value::Null)
    );
    let inbox = tool.inbox("ada");
    assert_eq!(
        (
            inbox["messages"][0]["read"].clone(),
            inbox["unread"].clone()
        ),
        (json!(true), json!(0))
    );
    let read = json!(tool.run(&as_user("ada"), &ada, mark(false)));
    assert_eq!(read, json!({ "read": message, "changed": false }));

    // The tool's own system messages share the inbox.
    let reminder = tool
        .support
        .notify("ada", "Your plan renews in 7 days")
        .unwrap();
    let inbox = tool.inbox("ada");
    assert_eq!(inbox["messages"][1]["id"], reminder, "{inbox}");
    assert_eq!(inbox["messages"][1]["kind"], "system", "{inbox}");
    assert_eq!(inbox["messages"][1]["ticket"], Value::Null, "{inbox}");
    assert_eq!(inbox["unread"], 1, "{inbox}");

    // Closed, a ticket stays closed; a reply still reaches its user.
    let close = SupportRequest::Close {
        ticket,
        dry_run: false,
    };
    let closed = json!(tool.run(&sam, &Who::Operator, close.clone()));
    assert_eq!(closed["changed"], true, "{closed}");
    let closed = json!(tool.run(&sam, &Who::Operator, close));
    assert_eq!(closed, json!({ "closed": ticket, "changed": false }));
    let tickets = SupportRequest::Tickets {
        state: Some("closed".to_owned()),
        user: Some("ada".to_owned()),
        limit: 10,
    };
    let listed = json!(tool.run(&reader, &Who::Operator, tickets));
    assert_eq!(listed["tickets"][0]["id"], ticket, "{listed}");
    assert_eq!(listed["tickets"][0]["attachments"], 3, "{listed}");
    assert_eq!(listed["tickets"][0]["replies"], 1, "{listed}");

    // An attachment's bytes come masked, and whole to a role that reveals.
    let id = shown["ticket"]["attachments"][2]["id"].as_i64().unwrap();
    let fetch = SupportRequest::Attachment { attachment: id };
    let masked = json!(tool.run(&reader, &Who::Operator, fetch.clone()));
    assert_eq!(masked["base64"], REDACTED, "{masked}");
    let admin = Operator {
        reveal: true,
        ..by("ann", "admin")
    };
    let whole = json!(tool.run(&admin, &Who::Operator, fetch));
    assert_eq!(whole["base64"], "bG9n", "{whole}");
    assert_eq!(whole["attachment"]["bytes"], 3, "{whole}");
}

/// Feedback beyond the limits, and a reply whose push refuses, change
/// nothing.
fn support_refuses(tool: &Tool, down: &Support) {
    let ada = Who::User("ada".to_owned());
    let feedback = |text: &str, screenshot: Vec<File>| SupportRequest::Feedback {
        text: text.to_owned(),
        screenshot,
        diagnostics: None,
    };
    let refused = tool.run(&as_user("ada"), &ada, feedback(" ", Vec::new()));
    assert_eq!(code(&refused), "empty_text");
    let log = file("screenshot", "log.txt", "text/plain", b"log");
    let refused = tool.run(&as_user("ada"), &ada, feedback("hi", vec![log]));
    assert_eq!(code(&refused), "not_an_image");
    let png = file("screenshot", "a.png", "image/png", b"png");
    let refused = tool.run(&as_user("ada"), &ada, feedback("hi", vec![png; 6]));
    assert_eq!(code(&refused), "too_many_screenshots");
    let refused = tool.run(
        &by("sam", "admin"),
        &Who::Operator,
        feedback("hi", Vec::new()),
    );
    assert_eq!(code(&refused), "forbidden");
    let listed = SupportRequest::Tickets {
        state: None,
        user: None,
        limit: 100,
    };
    let listed = json!(tool.run(&by("rita", "reader"), &Who::Operator, listed));
    assert_eq!(listed, json!({ "tickets": [] }));

    let submitted = json!(tool.run(&as_user("ada"), &ada, feedback("hi", Vec::new())));
    let ticket = submitted["submitted"].as_i64().unwrap();
    let refused = down
        .reply(&Who::Operator, ticket, "on it", Mode::Run)
        .unwrap_err();
    assert_eq!(refused.code(), "store");
    assert_eq!(
        tool.inbox("ada")["messages"],
        json!([]),
        "a refused push sent the reply"
    );
    let shown = tool.support.show(&Who::Operator, ticket).unwrap();
    assert_eq!(
        shown.ticket.state, "open",
        "a refused push answered the ticket"
    );
    let missing = tool
        .support
        .reply(&Who::Operator, ticket + 1, "hi", Mode::Plan);
    assert_eq!(
        missing.unwrap_err(),
        Refusal::NoTicket { ticket: ticket + 1 }
    );
}

/// What `user` has in support, as an operator reads it: their tickets,
/// each with its attachments' ids, and their inbox's messages.
fn held(tool: &Tool, user: &str) -> (Vec<(i64, Vec<i64>)>, usize) {
    let support = &tool.support;
    let tickets = support
        .tickets(&Who::Operator, None, Some(user), 100)
        .unwrap();
    let tickets = tickets
        .tickets
        .iter()
        .map(|ticket| {
            let shown = support.show(&Who::Operator, ticket.id).unwrap().ticket;
            (ticket.id, shown.attachments.iter().map(|a| a.id).collect())
        })
        .collect();
    let inbox = support.inbox(&Who::Operator, Some(user)).unwrap();
    (tickets, inbox.messages.len())
}

/// Ada and Bo each with a ticket with files, a reply to it and a system
/// message; deleting Ada's support, in the tool's transaction rolled back
/// then committed, then again on its own, deletes all of hers, and none of
/// Bo's.
fn support_deletes_one_user(tool: &Tool) {
    let operator = by("grace", "support");
    for user in ["ada", "bo"] {
        let who = Who::User(user.to_owned());
        let feedback = SupportRequest::Feedback {
            text: format!("{user}'s scale"),
            screenshot: vec![file("screenshot", "one.png", "image/png", b"\x89PNG")],
            diagnostics: Some(file("diagnostics", "log.txt", "text/plain", b"log")),
        };
        let ticket = json!(tool.run(&as_user(user), &who, feedback))["submitted"]
            .as_i64()
            .expect("its ticket");
        let reply = |confirm: Option<&str>| SupportRequest::Reply {
            ticket,
            text: "fixed".to_owned(),
            confirm: operator::Confirm {
                confirm: confirm.map(str::to_owned),
            },
        };
        let plan = json!(tool.run(&operator, &Who::Operator, reply(None)));
        let sent = tool.run(&operator, &Who::Operator, reply(plan["plan_id"].as_str()));
        assert_eq!(json!(sent)["replied"], ticket, "{}", json!(sent));
        tool.support.notify(user, "renew soon").unwrap();
    }
    let ada = held(tool, "ada");
    let bo = held(tool, "bo");
    assert_eq!((ada.0.len(), ada.0[0].1.len(), ada.1), (1, 2, 2), "{ada:?}");

    let expected = UserDeleted {
        tickets: 1,
        attachments: 2,
        messages: 2,
    };
    for (commit, left) in [(false, ada.clone()), (true, (Vec::new(), 0))] {
        assert_eq!((tool.within)(commit, "ada"), expected);
        assert_eq!(held(tool, "ada"), left, "goes with the tool's commit");
    }
    for attachment in &ada.0[0].1 {
        let gone = tool.support.attachment(&Who::Operator, *attachment);
        assert_eq!(
            gone.unwrap_err(),
            Refusal::NoAttachment {
                attachment: *attachment
            }
        );
    }
    assert_eq!(held(tool, "bo"), bo, "another user's support is kept");

    // Bo's, in support's own transaction; again, nothing left to delete.
    let deleted = tool.support.delete_user("bo").unwrap();
    assert_eq!(deleted, expected);
    assert_eq!(held(tool, "bo"), (Vec::new(), 0));
    let nothing = tool.support.delete_user("bo").unwrap();
    assert_eq!(nothing, UserDeleted::default());
}

/// A fresh directory of this test's own.
fn tempdir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("support-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A tool on a fresh SQLite store under `dir`, its support pushing with
/// `push`.
fn sqlite(dir: &Path, push: impl Push + 'static) -> Tool {
    let db = dir.join("shop.db");
    let count = db.clone();
    let at = db.clone();
    Tool {
        operators: Operators::new("shop", Some(&db), SQLITE).unwrap(),
        support: Support::new("shop", Some(&db), SQLITE)
            .unwrap()
            .pushing(push),
        pushes: Box::new(move || {
            let mut store =
                agent_cli_runtime::db::Store::open("shop", Some(&count), SQLITE).unwrap();
            store
                .connection()
                .query_row("SELECT count(*) FROM push", [], |row| row.get(0))
                .unwrap()
        }),
        within: Box::new(move |commit, user| {
            let mut store = agent_cli_runtime::db::Store::open("shop", Some(&at), SQLITE).unwrap();
            let connection = store.connection();
            connection.execute_batch("BEGIN IMMEDIATE").unwrap();
            let deleted = Support::delete_user_in(Tx::Sqlite(connection), user).unwrap();
            let end = if commit { "COMMIT" } else { "ROLLBACK" };
            connection.execute_batch(end).unwrap();
            deleted
        }),
    }
}

/// A tool on the Postgres store at `url`.
fn postgres(url: &str, push: impl Push + 'static) -> Tool {
    let at = Path::new(url);
    let count = url.to_owned();
    let within = url.to_owned();
    Tool {
        operators: Operators::postgres("shop", Some(at), SQLITE).unwrap(),
        support: Support::postgres("shop", Some(at), SQLITE)
            .unwrap()
            .pushing(push),
        pushes: Box::new(move || {
            let store = agent_cli_runtime::pg::Store::open("shop", Some(Path::new(&count)), SQLITE);
            let row = store
                .unwrap()
                .client()
                .query_one("SELECT count(*) FROM push", &[]);
            row.unwrap().get(0)
        }),
        within: Box::new(move |commit, user| {
            let store =
                agent_cli_runtime::pg::Store::open("shop", Some(Path::new(&within)), SQLITE);
            let mut store = store.unwrap();
            let client = store.client();
            client.batch_execute("BEGIN").unwrap();
            let deleted = Support::delete_user_in(Tx::Postgres(&mut *client), user).unwrap();
            let end = if commit { "COMMIT" } else { "ROLLBACK" };
            client.batch_execute(end).unwrap();
            deleted
        }),
    }
}

#[test]
fn on_sqlite_feedback_reaches_a_ticket_and_a_confirmed_reply_the_inbox_once() {
    let dir = tempdir("sqlite");
    support_end_to_end(&sqlite(&dir, Queued));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn on_postgres_feedback_reaches_a_ticket_and_a_confirmed_reply_the_inbox_once() {
    let cluster = cluster::start("support");
    support_end_to_end(&postgres(&cluster.url(), Queued));
}

#[test]
fn on_sqlite_what_support_refuses_changes_nothing() {
    let dir = tempdir("refused");
    let tool = sqlite(&dir, Queued);
    let down = sqlite(&dir, Down).support;
    support_refuses(&tool, &down);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn on_postgres_what_support_refuses_changes_nothing() {
    let cluster = cluster::start("refused");
    let tool = postgres(&cluster.url(), Queued);
    let down = postgres(&cluster.url(), Down).support;
    support_refuses(&tool, &down);
}

#[test]
fn on_sqlite_deleting_a_user_s_support_deletes_theirs_alone() {
    let dir = tempdir("delete");
    support_deletes_one_user(&sqlite(&dir, Queued));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn on_postgres_deleting_a_user_s_support_deletes_theirs_alone() {
    let cluster = cluster::start("delete");
    support_deletes_one_user(&postgres(&cluster.url(), Queued));
}

#[test]
fn a_tool_s_limits_hold_feedback_to_less() {
    let dir = tempdir("limits");
    let mut tool = sqlite(&dir, Queued);
    tool.support = tool.support.limited_to(support::LIMITS.lowered(5, 1, 2));
    let ada = Who::User("ada".to_owned());
    let feedback = |text: &str, bytes: &[u8]| SupportRequest::Feedback {
        text: text.to_owned(),
        screenshot: Vec::new(),
        diagnostics: Some(file("diagnostics", "log.txt", "text/plain", bytes)),
    };
    let refused = tool.run(&as_user("ada"), &ada, feedback("too long", b"ok"));
    assert_eq!(code(&refused), "text_too_long");
    let refused = tool.run(&as_user("ada"), &ada, feedback("short", b"big"));
    assert_eq!(code(&refused), "too_large");
    let _ = std::fs::remove_dir_all(dir);
}

/// The schema a client reads takes for `--state` what the request does: each
/// state's name, or none.
#[test]
fn tickets_schema_takes_each_state_or_none_and_no_other() {
    let url = "https://example.com/support.json";
    let mut compiler = boon::Compiler::new();
    compiler.set_default_draft(boon::Draft::V2020_12);
    let schema = schemars::schema_for!(SupportRequest);
    compiler.add_resource(url, json!(schema)).unwrap();
    let mut schemas = boon::Schemas::new();
    let index = compiler.compile(url, &mut schemas).unwrap();
    let listed = json!(SupportRequest::Tickets {
        state: None,
        user: None,
        limit: 1,
    });
    let takes = |state: Value| {
        let mut request = listed.clone();
        request["state"] = state;
        schemas.validate(&request, index).is_ok()
    };
    for state in ["open", "answered", "closed"] {
        assert!(takes(json!(state)), "{state}");
    }
    assert!(takes(Value::Null), "null is no state asked for");
    assert!(!takes(json!("lost")), "a name that is no state's");
}

/// `support …` as a tool's command line parses it, then reads it into its
/// request.
fn requested(args: &[&str], limits: support::Limits) -> Result<SupportRequest, String> {
    use clap::{FromArgMatches, Subcommand};
    let tool = support::SupportCommand::augment_subcommands(clap::Command::new("support"));
    let matches = tool
        .try_get_matches_from([&["support"], args].concat())
        .map_err(|error| format!("{:?}", error.kind()))?;
    support::SupportCommand::from_arg_matches(&matches)
        .map_err(|error| error.to_string())?
        .request(limits)
        .map_err(|refusal| refusal.code().to_owned())
}

#[test]
fn each_support_command_reads_into_its_request_its_files_read() {
    let dir = tempdir("command");
    let (shot, log) = (dir.join("shot.png"), dir.join("app.txt"));
    std::fs::write(&shot, b"png").unwrap();
    std::fs::write(&log, b"trace").unwrap();
    let (shot, log) = (shot.to_str().unwrap(), log.to_str().unwrap());
    let feedback = ["feedback", "--text", "hi", "--screenshot", shot];
    assert_eq!(
        requested(
            &[&feedback[..], &["--diagnostics", log]].concat(),
            support::LIMITS
        ),
        Ok(SupportRequest::Feedback {
            text: "hi".to_owned(),
            screenshot: vec![file("screenshot", "shot.png", "image/png", b"png")],
            diagnostics: Some(file("diagnostics", "app.txt", "text/plain", b"trace")),
        })
    );
    let small = support::LIMITS.lowered(4000, 5, 2);
    assert_eq!(requested(&feedback, small), Err("too_large".to_owned()));
    let gone = dir.join("gone.png");
    let gone = [
        "feedback",
        "--text",
        "hi",
        "--screenshot",
        gone.to_str().unwrap(),
    ];
    assert_eq!(
        requested(&gone, support::LIMITS),
        Err("bad_file".to_owned())
    );
    for (args, request) in [
        (
            &["inbox", "--user", "ada"][..],
            SupportRequest::Inbox {
                user: Some("ada".to_owned()),
            },
        ),
        (
            &["read", "--message", "3", "--dry-run"],
            SupportRequest::Read {
                message: 3,
                dry_run: true,
            },
        ),
        (
            &["tickets", "--state", "answered"],
            SupportRequest::Tickets {
                state: Some("answered".to_owned()),
                user: None,
                limit: support::TICKETS_LISTED,
            },
        ),
        (
            &["show", "--ticket", "4"],
            SupportRequest::Show { ticket: 4 },
        ),
        (
            &["attachment", "--attachment", "5"],
            SupportRequest::Attachment { attachment: 5 },
        ),
        (
            &[
                "reply",
                "--ticket",
                "4",
                "--text",
                "done",
                "--confirm",
                "p1",
            ],
            SupportRequest::Reply {
                ticket: 4,
                text: "done".to_owned(),
                confirm: operator::Confirm {
                    confirm: Some("p1".to_owned()),
                },
            },
        ),
        (
            &["close", "--ticket", "4"],
            SupportRequest::Close {
                ticket: 4,
                dry_run: false,
            },
        ),
    ] {
        assert_eq!(requested(args, support::LIMITS), Ok(request), "{args:?}");
    }
    // `--state` takes a ticket's states alone.
    assert_eq!(
        requested(&["tickets", "--state", "pending"], support::LIMITS),
        Err("InvalidValue".to_owned())
    );
    // A body that leaves `limit` out lists as many as the flag's default.
    assert_eq!(
        serde_json::from_value::<SupportRequest>(json!({"verb": "tickets"})).unwrap(),
        SupportRequest::Tickets {
            state: None,
            user: None,
            limit: support::TICKETS_LISTED,
        }
    );
    let _ = std::fs::remove_dir_all(dir);
}
