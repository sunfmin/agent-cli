//! What the runtime decides.

use std::path::Path;

use agent_cli_runtime_pure::{
    Places, Refusal, api_item, env_name, listen, next_step, path_of, route, status_of, store_path,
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
fn the_store_path_is_db_then_env_then_xdg_then_home() {
    let all = Places {
        db: Some(Path::new("/flag.db")),
        env_db: Some(Path::new("/env.db")),
        xdg_data_home: Some(Path::new("/xdg")),
        home: Some(Path::new("/home/u")),
    };
    let path = |places| store_path("my-tool", places).unwrap();
    assert_eq!(path(all), Path::new("/flag.db"));
    assert_eq!(
        path(Places {
            db: Some(Path::new("")),
            ..all
        }),
        Path::new("/env.db")
    );
    let no_env = Places {
        db: None,
        env_db: None,
        ..all
    };
    assert_eq!(path(no_env), Path::new("/xdg/my-tool/my-tool.db"));
    assert_eq!(
        path(Places {
            xdg_data_home: Some(Path::new("")),
            ..no_env
        }),
        Path::new("/home/u/.local/share/my-tool/my-tool.db")
    );
    let refusal = store_path("my-tool", Places::default()).unwrap_err();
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
fn a_tool_s_env_name_is_its_name_in_capitals() {
    assert_eq!(env_name("my-tool", "SERVER"), "MY_TOOL_SERVER");
}

#[test]
fn only_a_loopback_ip_and_port_is_listened_on() {
    assert_eq!(listen("127.0.0.1:7878").unwrap().port(), 7878);
    assert!(listen("[::1]:0").is_ok());
    assert_eq!(
        listen("0.0.0.0:1"),
        Err(Refusal::NotLoopback {
            listen: "0.0.0.0:1".to_owned()
        })
    );
    assert_eq!(
        listen("localhost:1"),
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
        api_item("/note", "Adds a note."),
        "- `POST /note`: Adds a note.\n"
    );
}

/// One value of every refusal, in the table's order.
fn every_refusal() -> Vec<Refusal> {
    let s = || "s".to_owned();
    vec![
        Refusal::StoreNewer { store: 3, known: 2 },
        Refusal::NoStorePath { env: s() },
        Refusal::Store { message: s() },
        Refusal::BadListen { listen: s() },
        Refusal::ListenFailed {
            listen: s(),
            message: s(),
        },
        Refusal::NotLoopback { listen: s() },
        Refusal::UnknownPath {
            method: s(),
            path: s(),
        },
        Refusal::BadRequest { message: s() },
        Refusal::Unreachable {
            server: s(),
            message: s(),
        },
        Refusal::BadAnswer {
            status: 200,
            message: s(),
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
    assert_eq!(statuses, [409, 400, 500, 400, 500, 400, 404, 400, 502, 502]);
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
            "the store: s | check that the store's path is a file this user can write, then run the command again",
            "s is not an IP address and a port | listen on an IP address and a port, such as 127.0.0.1:7878",
            "s could not be listened on: s | listen on a port no other process holds, or on port 0 for a free one",
            "s is not a loopback address | listen on 127.0.0.1; serving another machine needs the tool's own decision record on its auth first",
            "no command answers s s | POST to one of the paths `<name> help api` lists",
            "the request is not one this tool reads: s | send the request the tool's own client sends: run the same command with --server",
            "the server s could not be reached: s | start the server with `<name> serve`, or check --server",
            "the server answered HTTP 200 with something that is not this tool's answer: s | point --server at a server of this tool, at the same version as this binary",
        ]
    );
}
