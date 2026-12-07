//! A tool's own pages beside its commands, on one server: a page and a
//! command answered on one kept-alive connection in either order, a page
//! behind the same authenticator, logged with its request's id, and
//! drained on SIGTERM as a command is.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    path::PathBuf,
    process::{Child, Command, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

/// How long a test waits for what it waits for.
const UNTIL: Duration = Duration::from_secs(10);

/// A served copy of `pages`, killed when dropped, its hold directory
/// removed.
struct Served {
    child: Child,
    address: String,
    hold: PathBuf,
}

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.hold);
    }
}

/// Serves `pages`, its stderr piped, under the name `name`.
fn served(name: &str) -> Served {
    let hold = std::env::temp_dir().join(format!(
        "agent-cli-runtime-pages-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&hold);
    std::fs::create_dir_all(&hold).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_pages"))
        .arg(&hold)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let said: Value = serde_json::from_str(&line).unwrap();
    let url = said["serving"].as_str().unwrap();
    Served {
        child,
        address: url.trim_start_matches("http://").to_owned(),
        hold,
    }
}

/// An answer read off a connection: its status, its headers and its body.
struct Answer {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl Answer {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(field, _)| field.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// Sends `method` of `target` with `headers` and `body` on `connection`, kept
/// alive, and reads its answer, whose body is as long as it says unless it
/// is a `HEAD`'s.
fn send(
    connection: &mut BufReader<TcpStream>,
    method: &str,
    target: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> Answer {
    let mut request = format!(
        "{method} {target} HTTP/1.1\r\nHost: pages\r\nContent-Length: {}\r\n",
        body.len()
    );
    for (name, value) in headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    request.push_str("\r\n");
    request.push_str(body);
    connection.get_mut().write_all(request.as_bytes()).unwrap();
    let mut line = String::new();
    connection.read_line(&mut line).unwrap();
    let status = line.split(' ').nth(1).unwrap().parse().unwrap();
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        connection.read_line(&mut line).unwrap();
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        let (name, value) = line.split_once(':').unwrap();
        headers.push((name.to_owned(), value.trim().to_owned()));
    }
    let mut answer = Answer {
        status,
        headers,
        body: String::new(),
    };
    if method != "HEAD" {
        let length: u64 = answer.header("Content-Length").unwrap().parse().unwrap();
        connection
            .take(length)
            .read_to_string(&mut answer.body)
            .unwrap();
    }
    answer
}

fn connect(served: &Served) -> BufReader<TcpStream> {
    BufReader::new(TcpStream::connect(&served.address).unwrap())
}

const ADA: (&str, &str) = ("X-Who", "ada");

#[test]
fn a_page_and_a_command_are_answered_on_one_kept_alive_connection_in_either_order() {
    let served = served("kept");
    let mut connection = connect(&served);
    let page = |connection: &mut _| send(connection, "GET", "/?tab=1", &[ADA], "");
    let ping = |connection: &mut _| send(connection, "POST", "/ping", &[ADA], "{}");
    for answer in [
        page(&mut connection),
        ping(&mut connection),
        page(&mut connection),
    ] {
        assert_eq!(answer.status, 200, "{}", answer.body);
        assert_eq!(answer.header("Connection"), None, "it ends the connection");
    }
    let (page, ping) = (page(&mut connection), ping(&mut connection));
    assert_eq!(page.body, "<p>ada at /?tab=1</p>");
    assert_eq!(
        page.header("Content-Type"),
        Some("text/html; charset=utf-8")
    );
    assert_eq!(
        serde_json::from_str::<Value>(&ping.body).unwrap(),
        json!({"pong": true})
    );
    // A form's `POST`, its body read by the page, and its headers answered.
    let posted = send(&mut connection, "POST", "/form", &[ADA], "name=ada");
    assert_eq!(
        (
            posted.status,
            posted.body.as_str(),
            posted.header("Location")
        ),
        (303, "name=ada", Some("/"))
    );
    // A `HEAD` is answered the head alone, its length the `GET`'s.
    let head = send(&mut connection, "HEAD", "/?tab=1", &[ADA], "");
    assert_eq!(
        (head.status, head.header("Content-Length")),
        (200, Some("21"))
    );
    assert_eq!(
        send(&mut connection, "GET", "/nothing", &[ADA], "").status,
        404
    );
    // Still the commands' answer to a command's path.
    let ping = send(&mut connection, "POST", "/ping", &[ADA], "{}");
    assert_eq!(ping.status, 200, "{}", ping.body);
}

#[test]
fn a_page_is_answered_only_to_a_caller_the_authenticator_knows_or_on_an_open_path() {
    let served = served("auth");
    let mut connection = connect(&served);
    let refused = send(&mut connection, "GET", "/", &[], "");
    let body: Value = serde_json::from_str(&refused.body).unwrap();
    assert_eq!(
        (refused.status, &body["faults"][0]["code"]),
        (401, &json!("no_credential")),
        "{body}"
    );
    let open = send(&mut connection, "GET", "/login?next=%2F", &[], "");
    assert_eq!(
        (open.status, open.body.as_str()),
        (200, "<p>anyone at /login?next=%2F</p>")
    );
}

/// Sends the served copy SIGTERM, as a container being stopped is.
#[cfg(unix)]
fn terminate(served: &Served) {
    let sent = Command::new("kill")
        .args(["-TERM", &served.child.id().to_string()])
        .status()
        .unwrap();
    assert!(sent.success());
}

/// Waits, at most [`UNTIL`], until the served copy ends: its exit status.
#[cfg(unix)]
fn ended(served: &mut Served) -> ExitStatus {
    let start = Instant::now();
    loop {
        if let Some(status) = served.child.try_wait().unwrap() {
            return status;
        }
        assert!(start.elapsed() < UNTIL, "it did not end in {UNTIL:?}");
        thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(unix)]
#[test]
fn a_page_s_request_is_logged_with_its_id_and_answered_it() {
    let mut served = served("log");
    let mut connection = connect(&served);
    let id = ("X-Request-Id", "page-1");
    let answer = send(&mut connection, "GET", "/", &[ADA, id], "");
    assert_eq!(answer.header("X-Request-Id"), Some("page-1"));
    drop(connection);
    terminate(&served);
    assert!(ended(&mut served).success());
    let mut stderr = String::new();
    served
        .child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .unwrap();
    let lines: Vec<Value> = stderr
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines.len(), 1, "{stderr}");
    let line = &lines[0];
    assert_eq!(
        (
            &line["request_id"],
            &line["method"],
            &line["path"],
            &line["status"]
        ),
        (&json!("page-1"), &json!("GET"), &json!("/"), &json!(200)),
        "{line}"
    );
}

#[cfg(unix)]
#[test]
fn sent_sigterm_a_server_answers_the_page_it_is_answering_refuses_the_next_and_ends() {
    let mut served = served("drain");
    let held = {
        let mut connection = connect(&served);
        thread::spawn(move || send(&mut connection, "GET", "/held", &[ADA], ""))
    };
    let start = Instant::now();
    while !served.hold.join("reached").exists() {
        assert!(start.elapsed() < UNTIL, "the page was never reached");
        thread::sleep(Duration::from_millis(10));
    }
    terminate(&served);
    while TcpStream::connect(&served.address).is_ok() {
        assert!(start.elapsed() < UNTIL, "it still takes new connections");
        thread::sleep(Duration::from_millis(10));
    }
    assert!(
        served.child.try_wait().unwrap().is_none(),
        "it ended before it answered its page"
    );
    std::fs::write(served.hold.join("release"), "").unwrap();
    let answer = held.join().unwrap();
    assert_eq!((answer.status, answer.body.as_str()), (200, "released"));
    assert!(ended(&mut served).success());
}
