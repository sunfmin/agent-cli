//! Operators: each one's credential and role checked on every command,
//! every write a row of an audit only ever appended to, and an irreversible
//! command planned before it runs, served and in this process alike.

mod cluster;

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    thread,
    time::Duration,
};

use agent_cli_runtime::{
    File, Outcome, Refused,
    operator::{
        AI_MODEL_HEADER, AI_SESSION_HEADER, Confirm, Mode, Needs, Operated, Operator,
        OperatorCommand, Operators, Reply, Reveal, TOKEN_HEADER,
    },
    serve::{Api, Call, Server, call_with},
};
use clap::{Command, Subcommand};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The tool's `Request`: a read, a write, an irreversible write, and the
/// runtime's `operator` command.
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
enum Request {
    Show,
    Customer,
    Note {
        text: String,
    },
    Attach {
        photo: File,
    },
    Refund {
        order: String,
        #[serde(flatten)]
        confirm: Confirm,
    },
    Operator(OperatorCommand),
}

impl Operated for Request {
    fn needs(&self) -> Needs {
        match self {
            Request::Show => Needs::read("reader"),
            Request::Customer => Needs::read("reader"),
            Request::Note { .. } => Needs::write("support"),
            Request::Attach { .. } => Needs::write("support"),
            Request::Refund { .. } => Needs::irreversible("support"),
            Request::Operator(command) => command.needs(),
        }
    }

    fn confirm(&mut self) -> Option<String> {
        match self {
            Request::Refund { confirm, .. } => confirm.take(),
            Request::Operator(command) => command.confirm(),
            _ => None,
        }
    }
}

/// A customer, each of whose fields but its id is personal.
#[derive(Serialize, Deserialize, Debug, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
struct Customer {
    id: u32,
    #[schemars(extend("x-personal" = "name"))]
    name: String,
    #[schemars(extend("x-personal" = "phone"))]
    phone: String,
    #[schemars(extend("x-personal" = "email"))]
    email: Option<String>,
    #[schemars(extend("x-personal" = "text"))]
    notes: Vec<String>,
}

/// The tool's `Answer`.
#[derive(Serialize, Deserialize, Debug, JsonSchema)]
#[serde(untagged)]
enum Answer {
    Operator(Reply),
    Refused(Refused),
    Done {
        done: String,
        changed: bool,
    },
    Customer(Customer),
    /// A field marked personal that is not text: its mask is none of its type.
    Age {
        #[schemars(extend("x-personal" = "text"))]
        age: u32,
    },
}

impl From<Reply> for Answer {
    fn from(reply: Reply) -> Answer {
        Answer::Operator(reply)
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

/// The tool: its `handle`, which counts the refunds it made.
#[derive(Clone)]
struct Tool {
    operators: Operators,
    refunds: Arc<AtomicU32>,
}

impl Tool {
    fn new(operators: Operators) -> Tool {
        Tool {
            operators,
            refunds: Arc::new(AtomicU32::new(0)),
        }
    }

    fn handle(&self, request: Request, mode: Mode) -> Answer {
        match request {
            Request::Show => Answer::Done {
                done: "shown".to_owned(),
                changed: false,
            },
            Request::Customer => Answer::Customer(customer()),
            Request::Note { text } => Answer::Done {
                done: text,
                changed: true,
            },
            Request::Attach { photo } => Answer::Done {
                done: photo.name,
                changed: true,
            },
            Request::Refund { order, .. } => {
                if mode == Mode::Run {
                    self.refunds.fetch_add(1, Ordering::SeqCst);
                }
                Answer::Done {
                    done: format!("refund {order}"),
                    changed: mode == Mode::Run,
                }
            }
            Request::Operator(command) => self.operators.answer(command, mode),
        }
    }

    /// Runs `request` as `by`, at the command `path`.
    fn run(&self, by: &Operator, path: &str, request: Request) -> Answer {
        self.operators.dispatch(by, path, request, |request, mode| {
            self.handle(request, mode)
        })
    }
}

fn api() -> Api {
    let command = Command::new("shop")
        .subcommand(Command::new("show"))
        .subcommand(Command::new("customer"))
        .subcommand(Command::new("note"))
        .subcommand(Command::new("refund"))
        .subcommand(OperatorCommand::augment_subcommands(Command::new(
            "operator",
        )));
    Api::new(&command, &[])
}

/// A server of `tool` on a free port, its commands at `open` any caller's:
/// its URL.
fn serve(tool: Tool, open: &[&'static str]) -> String {
    let guard = tool.operators.clone().guard(open);
    let server = Server::guarded("127.0.0.1:0", guard).unwrap();
    let url = format!("http://127.0.0.1:{}", server.address().port());
    thread::spawn(move || {
        server.run_as(
            &api(),
            move |call: &Call<Option<Operator>>, request| match &call.identity {
                Some(by) => tool.run(by, &call.path, request),
                None => tool.handle(request, Mode::Run),
            },
        )
    });
    url
}

/// Sends `request` to `path` with the credential `token`, as the AI
/// session `session`.
fn post(url: &str, path: &str, request: &Request, token: Option<&str>, session: &str) -> Answer {
    post_with(url, path, request, token, &[(AI_SESSION_HEADER, session)])
}

/// Sends `request` to `path` with the credential `token` and the headers
/// `given`.
fn post_with(
    url: &str,
    path: &str,
    request: &Request,
    token: Option<&str>,
    given: &[(&str, &str)],
) -> Answer {
    let mut headers = given.to_vec();
    if let Some(token) = token {
        headers.push((TOKEN_HEADER, token));
    }
    call_with(url, path, request, &headers).unwrap()
}

fn refused(answer: &Answer) -> (String, String) {
    match answer {
        Answer::Refused(refused) => (refused.faults[0].code.clone(), refused.error.clone()),
        other => panic!("not refused: {other:?}"),
    }
}

fn token(operators: &Operators, operator: &str, role: &str) -> String {
    operators
        .issue(operator, role, Duration::from_secs(60))
        .unwrap()
        .token
}

fn refund(order: &str, confirm: Option<&str>) -> Request {
    Request::Refund {
        order: order.to_owned(),
        confirm: Confirm {
            confirm: confirm.map(str::to_owned),
        },
    }
}

/// The plan-id an irreversible command answered, and its plan.
fn planned(answer: &Answer) -> (String, Value) {
    match answer {
        Answer::Operator(Reply::Planned(planned)) => {
            assert!(!planned.changed);
            assert_eq!(planned.confirm, format!("--confirm {}", planned.plan_id));
            // Never read as a flag where `--confirm` takes it: base64url may start with `-`.
            assert!(planned.plan_id.starts_with("plan_"), "{}", planned.plan_id);
            (planned.plan_id.clone(), planned.plan.clone())
        }
        other => panic!("not a plan: {other:?}"),
    }
}

#[test]
fn a_role_too_low_is_refused_naming_the_role_and_every_write_is_one_audit_row() {
    let dir = tempdir("roles");
    let operators = sqlite(&dir);
    let tool = Tool::new(operators.clone());
    let url = serve(tool, &[]);
    let reader = token(&operators, "rui", "reader");
    let support = token(&operators, "sam", "support");
    let note = Request::Note {
        text: "called back".to_owned(),
    };
    // A reader reads, and may not write: the refusal names the role it needs.
    assert!(matches!(
        post(&url, "/show", &Request::Show, Some(&reader), "ai-1"),
        Answer::Done { .. }
    ));
    let denied = post(&url, "/note", &note, Some(&reader), "ai-1");
    let (code, message) = refused(&denied);
    assert_eq!(code, "role_needed");
    assert!(message.contains("needs support"), "{message}");
    assert_eq!(denied.http_status(), 403);
    // An admin's command is no support's.
    let list = Request::Operator(OperatorCommand::List);
    assert_eq!(
        refused(&post(&url, "/operator/list", &list, Some(&support), "ai-2")).0,
        "role_needed"
    );
    // No credential, or one never issued, is refused before any command.
    assert_eq!(
        refused(&post(&url, "/note", &note, None, "ai-2")).0,
        "no_credential"
    );
    assert_eq!(
        refused(&post(&url, "/note", &note, Some("op_forged"), "ai-2")).0,
        "bad_credential"
    );
    assert!(matches!(
        post(&url, "/note", &note, Some(&support), "ai-2"),
        Answer::Done { changed: true, .. }
    ));
    // Two writes called, one refused and one answered: two rows, the read
    // none, newest first.
    let rows = operators.audit(None, 10).unwrap().rows;
    let seen: Vec<_> = rows
        .iter()
        .map(|row| {
            (
                row.who.as_str(),
                row.role.as_str(),
                row.ai_session.as_deref(),
                row.command.as_str(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            ("sam", "support", Some("ai-2"), "/note"),
            ("rui", "reader", Some("ai-1"), "/note"),
        ]
    );
    assert_eq!(
        rows[0].request,
        r#"{"command":"note","text":"called back"}"#
    );
    assert!(rows[0].answer.contains("called back"));
    assert!(rows[1].answer.contains("role_needed"));
}

#[test]
fn an_open_command_answers_a_caller_with_no_credential_and_no_other_does() {
    let dir = tempdir("open");
    let url = serve(Tool::new(sqlite(&dir)), &["/show"]);
    assert!(
        matches!(
            post(&url, "/show", &Request::Show, None, "ai"),
            Answer::Done { .. }
        ),
        "an open command is anyone's"
    );
    assert_eq!(
        refused(&post(&url, "/customer", &Request::Customer, None, "ai")).0,
        "no_credential"
    );
}

#[test]
fn an_irreversible_command_answers_its_plan_and_runs_only_that_plan_confirmed() {
    let dir = tempdir("plans");
    let operators = sqlite(&dir);
    let tool = Tool::new(operators.clone());
    let url = serve(tool.clone(), &[]);
    let sam = token(&operators, "sam", "support");
    let ada = token(&operators, "ada", "admin");
    // Without --confirm: its plan, and nothing done.
    let (plan, what) = planned(&post(
        &url,
        "/refund",
        &refund("A1", None),
        Some(&sam),
        "ai",
    ));
    assert_eq!(what["done"], "refund A1");
    assert_eq!(what["changed"], false);
    assert_eq!(tool.refunds.load(Ordering::SeqCst), 0);
    // Another request, another operator or another command does not
    // confirm it.
    let changed = post(
        &url,
        "/refund",
        &refund("B2", Some(&plan)),
        Some(&sam),
        "ai",
    );
    assert_eq!(refused(&changed).0, "plan_changed");
    assert_eq!(
        refused(&post(
            &url,
            "/refund",
            &refund("A1", Some(&plan)),
            Some(&ada),
            "ai"
        ))
        .0,
        "plan_changed"
    );
    assert_eq!(
        refused(&post(
            &url,
            "/refund",
            &refund("A1", Some("never")),
            Some(&sam),
            "ai"
        ))
        .0,
        "no_plan"
    );
    assert_eq!(tool.refunds.load(Ordering::SeqCst), 0);
    // The same request confirmed runs, once.
    let ran = post(
        &url,
        "/refund",
        &refund("A1", Some(&plan)),
        Some(&sam),
        "ai",
    );
    assert!(matches!(ran, Answer::Done { changed: true, .. }), "{ran:?}");
    assert_eq!(tool.refunds.load(Ordering::SeqCst), 1);
    assert_eq!(
        refused(&post(
            &url,
            "/refund",
            &refund("A1", Some(&plan)),
            Some(&sam),
            "ai"
        ))
        .0,
        "plan_used"
    );
    assert_eq!(tool.refunds.load(Ordering::SeqCst), 1);
    // Each call is a row: the plan's, the refused confirms', the run's.
    let rows = operators.audit(Some("sam"), 10).unwrap().rows;
    assert_eq!(rows.len(), 5);
    assert!(rows.iter().all(|row| row.command == "/refund"));
    assert_eq!(rows[1].plan.as_deref(), Some(plan.as_str()));
    assert_eq!(rows[4].plan.as_deref(), Some(plan.as_str()));
    assert!(rows[4].answer.contains("plan_id"));
}

#[test]
fn a_plan_past_its_time_is_refused() {
    let dir = tempdir("expired");
    let operators = sqlite(&dir).planning_for(Duration::from_millis(1));
    let tool = Tool::new(operators.clone());
    let sam = by("sam", "support");
    let (plan, _) = planned(&tool.run(&sam, "/refund", refund("A1", None)));
    thread::sleep(Duration::from_millis(5));
    let answer = tool.run(&sam, "/refund", refund("A1", Some(&plan)));
    assert_eq!(refused(&answer).0, "plan_expired");
    assert_eq!(tool.refunds.load(Ordering::SeqCst), 0);
}

#[test]
fn a_plan_is_confirmable_for_five_minutes_unless_the_tool_says() {
    let dir = tempdir("lifetime");
    let tool = Tool::new(sqlite(&dir));
    let ms = || {
        let since = std::time::UNIX_EPOCH.elapsed().unwrap();
        i64::try_from(since.as_millis()).unwrap()
    };
    let before = ms();
    let answer = tool.run(&by("sam", "support"), "/refund", refund("A1", None));
    let after = ms();
    let Answer::Operator(Reply::Planned(planned)) = answer else {
        panic!("not a plan: {answer:?}");
    };
    let five_minutes = 5 * 60 * 1000;
    assert!(
        (before + five_minutes..=after + five_minutes).contains(&planned.plan_expires),
        "{} not 5 minutes after {before}..={after}",
        planned.plan_expires
    );
}

#[test]
fn a_plan_whose_world_changed_is_refused() {
    let dir = tempdir("world");
    let operators = sqlite(&dir);
    let tool = Tool::new(operators.clone());
    let admin = operators.local();
    assert!(admin.name.starts_with("local:"));
    assert_eq!(admin.role, "admin");
    operators
        .issue("sam", "support", Duration::from_secs(60))
        .unwrap();
    let revoke = || {
        Request::Operator(OperatorCommand::Revoke {
            operator: "sam".to_owned(),
            confirm: Confirm::default(),
        })
    };
    let (plan, what) = planned(&tool.run(&admin, "/operator/revoke", revoke()));
    assert_eq!(what["revoked"], 1);
    // Another credential issued since: the revoke would end two, not the
    // one its plan said.
    operators
        .issue("sam", "support", Duration::from_secs(60))
        .unwrap();
    let mut confirmed = revoke();
    if let Request::Operator(OperatorCommand::Revoke { confirm, .. }) = &mut confirmed {
        confirm.confirm = Some(plan);
    }
    let answer = tool.run(&admin, "/operator/revoke", confirmed);
    let (code, message) = refused(&answer);
    assert_eq!(code, "plan_changed");
    assert!(message.contains("not what was planned"), "{message}");
    assert_eq!(operators.credentials().unwrap().credentials.len(), 2);
    assert!(
        operators
            .credentials()
            .unwrap()
            .credentials
            .iter()
            .all(|held| !held.revoked)
    );
}

#[test]
fn a_revoked_or_expired_credential_admits_no_one() {
    let dir = tempdir("revoke");
    let operators = sqlite(&dir);
    let sam = token(&operators, "sam", "support");
    assert_eq!(
        operators.verify(&sam).unwrap(),
        ("sam".to_owned(), "support".to_owned())
    );
    let revoked = operators.revoke("sam", false).unwrap();
    assert_eq!((revoked.revoked, revoked.changed), (1, true));
    assert_eq!(operators.verify(&sam).unwrap_err().code(), "bad_credential");
    let brief = operators
        .issue("sam", "support", Duration::from_millis(1))
        .unwrap();
    thread::sleep(Duration::from_millis(5));
    assert_eq!(
        operators.verify(&brief.token).unwrap_err().code(),
        "credential_expired"
    );
    assert_eq!(
        operators
            .issue("sam", "root", Duration::from_secs(1))
            .unwrap_err()
            .code(),
        "unknown_role"
    );
}

#[test]
fn the_audit_refuses_every_update_and_delete() {
    let dir = tempdir("append");
    let operators = sqlite(&dir);
    let tool = Tool::new(operators.clone());
    let note = Request::Note {
        text: "x".to_owned(),
    };
    tool.run(&by("sam", "support"), "/note", note);
    let connection = rusqlite::Connection::open(dir.join("shop.db")).unwrap();
    for sql in [
        "UPDATE operator_audit SET operator = 'someone else'",
        "DELETE FROM operator_audit",
    ] {
        let error = connection.execute(sql, []).unwrap_err().to_string();
        assert!(error.contains("only ever appended to"), "{error}");
    }
    assert_eq!(operators.audit(None, 10).unwrap().rows.len(), 1);
}

#[test]
fn on_postgres_two_servers_share_credentials_plans_and_one_audit_that_refuses_changes() {
    let cluster = cluster::start("operators");
    let url = cluster.url();
    let operators = || Operators::postgres("shop", Some(Path::new(&url)), &[]).unwrap();
    let (a, b) = (Tool::new(operators()), Tool::new(operators()));
    let (to_a, to_b) = (serve(a.clone(), &[]), serve(b.clone(), &[]));
    let sam = token(&operators(), "sam", "support");
    let reader = token(&operators(), "rui", "reader");
    // Planned on A, confirmed on B.
    let (plan, _) = planned(&post(
        &to_a,
        "/refund",
        &refund("A1", None),
        Some(&sam),
        "ai",
    ));
    let ran = post(
        &to_b,
        "/refund",
        &refund("A1", Some(&plan)),
        Some(&sam),
        "ai",
    );
    assert!(matches!(ran, Answer::Done { changed: true, .. }), "{ran:?}");
    assert_eq!(b.refunds.load(Ordering::SeqCst), 1);
    assert_eq!(
        refused(&post(
            &to_a,
            "/refund",
            &refund("A1", Some(&plan)),
            Some(&sam),
            "ai"
        ))
        .0,
        "plan_used"
    );
    assert_eq!(
        refused(&post(
            &to_b,
            "/refund",
            &refund("A1", None),
            Some(&reader),
            "ai"
        ))
        .0,
        "role_needed"
    );
    assert_eq!(operators().audit(None, 10).unwrap().rows.len(), 4);
    let mut store = agent_cli_runtime::pg::Store::open("shop", Some(Path::new(&url)), &[]).unwrap();
    for sql in [
        "UPDATE operator_audit SET operator = 'someone else'",
        "DELETE FROM operator_audit",
        "TRUNCATE operator_audit",
    ] {
        let error = store.client().batch_execute(sql).unwrap_err();
        let message = error.as_db_error().map(|db| db.message().to_owned());
        assert_eq!(
            message.as_deref(),
            Some("operator_audit is only ever appended to")
        );
    }
}

#[test]
fn personal_fields_are_masked_unless_a_role_that_may_reveals_them_and_each_reveal_is_audited() {
    let dir = tempdir("reveal");
    let operators = sqlite(&dir).revealing_to("support");
    let url = serve(Tool::new(operators.clone()), &[]);
    let reader = token(&operators, "rui", "reader");
    let support = token(&operators, "sam", "support");
    // `--reveal` is the header that asks; without it, none is sent.
    assert_eq!(Reveal::default().header(), None);
    let (name, value) = Reveal { reveal: true }.header().unwrap();
    let reveal = [(AI_SESSION_HEADER, "ai"), (name, value.as_str())];
    // Masked by default, for any role, and a read unrevealed is no row.
    let masked = Customer {
        id: 7,
        name: "张**".to_owned(),
        phone: "*******5678".to_owned(),
        email: Some("z***@example.com".to_owned()),
        notes: vec!["[redacted]".to_owned(), "[redacted]".to_owned()],
    };
    for who in [&reader, &support] {
        let answer = post(&url, "/customer", &Request::Customer, Some(who), "ai");
        assert!(
            matches!(&answer, Answer::Customer(c) if *c == masked),
            "{answer:?}"
        );
    }
    assert!(operators.audit(None, 10).unwrap().rows.is_empty());
    // A role that may reveal is answered whole; one that may not is refused.
    let whole = post_with(
        &url,
        "/customer",
        &Request::Customer,
        Some(&support),
        &reveal,
    );
    assert!(
        matches!(&whole, Answer::Customer(c) if *c == customer()),
        "{whole:?}"
    );
    let denied = post_with(
        &url,
        "/customer",
        &Request::Customer,
        Some(&reader),
        &reveal,
    );
    let (code, message) = refused(&denied);
    assert_eq!(code, "reveal_forbidden");
    assert!(message.contains("needs support"), "{message}");
    assert_eq!(denied.http_status(), 403);
    // Both are rows, the revealed one marked, and neither keeps a personal
    // value: the audit's answer is masked.
    let rows = operators.audit(None, 10).unwrap().rows;
    let seen: Vec<_> = rows
        .iter()
        .map(|row| (row.who.as_str(), row.command.as_str(), row.revealed))
        .collect();
    assert_eq!(
        seen,
        [("rui", "/customer", false), ("sam", "/customer", true)]
    );
    assert!(rows[1].answer.contains("*******5678"), "{}", rows[1].answer);
    assert!(!rows[1].answer.contains("13812345678"));
    assert!(rows[0].answer.contains("reveal_forbidden"));
}

#[test]
fn an_answer_whose_masked_field_is_not_text_is_refused_and_none_of_it_sent() {
    let operators = sqlite(&tempdir("unredactable"));
    let answer = operators.dispatch(
        &by("rui", "reader"),
        "/show",
        Request::Show,
        |_: Request, _| Answer::Age { age: 41 },
    );
    let (code, message) = refused(&answer);
    assert_eq!(code, "unredactable");
    assert!(!message.contains("41"), "{message}");
    assert_eq!(answer.http_status(), 500);
}

#[test]
fn an_issued_credential_is_answered_once_and_its_audit_row_keeps_no_token() {
    let dir = tempdir("issue-audit");
    let operators = sqlite(&dir);
    let tool = Tool::new(operators.clone());
    let issue = Request::Operator(OperatorCommand::Issue {
        operator: "rui".to_owned(),
        role: "reader".to_owned(),
        days: 1,
    });
    // The caller is answered the token whole, and it admits.
    let answer = tool.run(&by("ada", "admin"), "/operator/issue", issue);
    let Answer::Operator(Reply::Issued(issued)) = answer else {
        panic!("{answer:?}");
    };
    assert!(issued.token.starts_with("op_"), "{}", issued.token);
    assert_eq!(operators.verify(&issued.token).unwrap().0, "rui");
    // The audit row of the issue keeps the call, never the token.
    let rows = operators.audit(None, 10).unwrap().rows;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].command, "/operator/issue");
    assert!(
        !rows[0].answer.contains(&issued.token),
        "{}",
        rows[0].answer
    );
    assert!(
        rows[0].answer.contains(r#""token":"[redacted]""#),
        "{}",
        rows[0].answer
    );
    assert!(rows[0].answer.contains(r#""operator":"rui""#));
}

#[test]
fn a_client_driven_by_a_model_the_server_does_not_list_is_refused() {
    let dir = tempdir("models");
    let operators = sqlite(&dir).admitting_models(&["deepseek-v3", "qwen-max"]);
    let tool = Tool::new(operators.clone());
    let url = serve(tool.clone(), &[]);
    let sam = token(&operators, "sam", "support");
    let driven = |model: &str| {
        let headers = [(AI_SESSION_HEADER, "ai"), (AI_MODEL_HEADER, model)];
        post_with(&url, "/show", &Request::Show, Some(&sam), &headers)
    };
    assert!(matches!(driven("qwen-max"), Answer::Done { .. }));
    let answer = driven("claude-opus-5-5");
    let (code, message) = refused(&answer);
    assert_eq!(code, "model_not_allowed");
    assert!(message.contains("claude-opus-5-5"), "{message}");
    assert_eq!(answer.http_status(), 403);
    // A client that declares no model is refused as one not listed, and so
    // is a local run's, before its command runs.
    assert_eq!(
        refused(&post(&url, "/show", &Request::Show, Some(&sam), "ai")).0,
        "model_not_allowed"
    );
    let refund = tool.run(&by("sam", "support"), "/refund", refund("A1", None));
    assert_eq!(refused(&refund).0, "model_not_allowed");
}

/// The customer `customer` answers, whole.
fn customer() -> Customer {
    Customer {
        id: 7,
        name: "张三丰".to_owned(),
        phone: "13812345678".to_owned(),
        email: Some("zhang.san@example.com".to_owned()),
        notes: vec![
            "called about A1".to_owned(),
            "lives at 1 Main St".to_owned(),
        ],
    }
}
/// An operator of `role` called `name`, as a guard answers one.
fn by(name: &str, role: &str) -> Operator {
    Operator {
        name: name.to_owned(),
        role: role.to_owned(),
        ai_session: None,
        ai_model: None,
        reveal: false,
    }
}

/// Operators in a fresh SQLite store under `dir`.
fn sqlite(dir: &Path) -> Operators {
    Operators::new("shop", Some(&dir.join("shop.db")), &[]).unwrap()
}

/// A fresh directory of this test's own.
fn tempdir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("operators-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_write_that_carries_a_file_is_audited_naming_its_part_without_its_bytes() {
    let dir = tempdir("file-audit");
    let operators = sqlite(&dir);
    let tool = Tool::new(operators.clone());
    let attach = Request::Attach {
        photo: File {
            part: "photo".to_owned(),
            name: "meal.jpg".to_owned(),
            content_type: "image/jpeg".to_owned(),
            bytes: b"\xff\xd8 secret bytes".to_vec(),
        },
    };
    let answer = tool.run(&by("sam", "support"), "/attach", attach);
    assert!(
        matches!(answer, Answer::Done { changed: true, .. }),
        "{answer:?}"
    );
    let rows = operators.audit(None, 10).unwrap().rows;
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].request,
        r#"{"command":"attach","photo":{"part":"photo","name":"meal.jpg","content_type":"image/jpeg","bytes":15}}"#
    );
}

#[test]
fn a_tool_s_own_roles_replace_the_runtime_s_and_its_last_is_a_local_run_s() {
    let dir = tempdir("own-roles");
    let operators = sqlite(&dir).with_roles(&["guest", "owner"]);
    assert_eq!(operators.local().role, "owner");
    let refusal = operators
        .issue("sam", "admin", Duration::from_secs(60))
        .unwrap_err();
    assert_eq!(refusal.code(), "unknown_role");
    assert!(
        operators
            .issue("sam", "guest", Duration::from_secs(60))
            .is_ok()
    );
}
