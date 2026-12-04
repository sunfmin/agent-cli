//! A server behind a load balancer: the client's address is read from
//! `X-Forwarded-For` only when the request comes from a trusted proxy, and
//! each request has an id, the one it gave or one made up, which `handle`
//! takes and its answer carries.

use std::thread;

use agent_cli_runtime::{
    Outcome, Refusal,
    serve::{Api, Call, Server},
};
use clap::Command;
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize)]
struct Answer {
    client: String,
    request_id: String,
}

impl Outcome for Answer {
    fn exit_code(&self) -> u8 {
        0
    }
    fn http_status(&self) -> u16 {
        200
    }
}

/// A server on a free port, trusting `proxies`, whose one command answers
/// what `handle` takes of the call: its URL.
fn trusting(proxies: &[&str]) -> String {
    let server = Server::bind("127.0.0.1:0")
        .unwrap()
        .trusting(proxies)
        .unwrap();
    let url = format!("http://{}", server.address());
    let api = Api::new(
        &Command::new("tool").subcommand(Command::new("whoami")),
        &[],
    );
    thread::spawn(move || {
        server.run_as(&api, |call: &Call<()>, _: Value| Answer {
            client: call.client.to_string(),
            request_id: call.request_id.clone(),
        })
    });
    url
}

/// What `/whoami` answers, sent with `headers`, and its `X-Request-Id`.
fn whoami(url: &str, headers: &[(&str, &str)]) -> (Value, String) {
    let mut request = ureq::post(format!("{url}/whoami"));
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let mut response = request.send("{}").unwrap();
    let id = response.headers()["X-Request-Id"]
        .to_str()
        .unwrap()
        .to_owned();
    let body = response.body_mut().read_to_string().unwrap();
    (serde_json::from_str(&body).unwrap(), id)
}

#[test]
fn a_trusted_proxy_s_forwarded_address_is_the_client() {
    let url = trusting(&["127.0.0.0/8"]);
    let (answer, _) = whoami(&url, &[("X-Forwarded-For", "198.51.100.7")]);
    assert_eq!(answer["client"], "198.51.100.7");
    // A second header carries the hops after the first's.
    let forwarded = [
        ("X-Forwarded-For", "6.6.6.6"),
        ("X-Forwarded-For", "203.0.113.4"),
    ];
    assert_eq!(whoami(&url, &forwarded).0["client"], "203.0.113.4");
    assert_eq!(whoami(&url, &[]).0["client"], "127.0.0.1");
}

#[test]
fn a_source_that_is_not_a_trusted_proxy_is_the_client_whatever_it_forwards() {
    for url in [trusting(&["10.0.0.0/8"]), trusting(&[] as &[&str])] {
        let (answer, _) = whoami(&url, &[("X-Forwarded-For", "198.51.100.7")]);
        assert_eq!(answer["client"], "127.0.0.1");
    }
}

#[test]
fn a_proxy_that_is_not_an_address_or_a_network_is_refused() {
    let refused = Server::bind("127.0.0.1:0")
        .unwrap()
        .trusting(["10.0.0.0/8", "the balancer"])
        .err()
        .unwrap();
    assert_eq!(
        refused,
        Refusal::BadProxy {
            given: "the balancer".to_owned()
        }
    );
}

#[test]
fn a_request_s_id_is_the_one_it_gave_or_one_made_up_and_its_answer_carries_it() {
    let url = trusting(&[] as &[&str]);
    let (answer, id) = whoami(&url, &[("X-Request-Id", "lb-7f3a")]);
    assert_eq!(
        (answer["request_id"].as_str(), id.as_str()),
        (Some("lb-7f3a"), "lb-7f3a")
    );
    let (first, id) = whoami(&url, &[]);
    assert_eq!(first["request_id"].as_str(), Some(id.as_str()));
    assert_eq!(id.len(), 32);
    assert!(id.bytes().all(|byte| byte.is_ascii_hexdigit()));
    // One that is not one token of a log line is replaced.
    let (_, other) = whoami(&url, &[("X-Request-Id", "a b")]);
    assert_ne!(other, "a b");
    assert_ne!(other, id);
}
