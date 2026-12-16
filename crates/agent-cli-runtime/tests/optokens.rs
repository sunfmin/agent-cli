//! The operator's credential read from the optokens profile a tool names,
//! the project's when it is not the tool's own name. A test binary of its
//! own: it puts a stand-in `optokens` ahead on `PATH`, which no other test
//! may see change.

#![cfg(unix)]

use std::{os::unix::fs::PermissionsExt, path::PathBuf};

use agent_cli_runtime::operator::{TOKEN_HEADER, headers, headers_from};

/// A stand-in `optokens` that answers `get shop-project --field
/// SHOP_OPERATOR_TOKEN` and `get till --field TILL_OPERATOR_TOKEN` each with
/// a token, and fails every other call, as the real one does for a profile
/// or field it lacks.
fn stand_in() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("agent-cli-optokens-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("optokens");
    std::fs::write(
        &script,
        "#!/bin/sh\n\
         case \"$*\" in\n\
         'get shop-project --field SHOP_OPERATOR_TOKEN') printf op_from_project ;;\n\
         'get till --field TILL_OPERATOR_TOKEN') printf op_from_till ;;\n\
         *) exit 1 ;;\n\
         esac\n",
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    dir
}

#[test]
fn the_credential_is_read_from_the_profile_the_tool_names() {
    let dir = stand_in();
    let path = std::env::var("PATH").unwrap_or_default();
    // SAFETY: this binary's one test, so no other thread reads the
    // environment while it changes.
    unsafe {
        std::env::set_var("PATH", format!("{}:{path}", dir.display()));
        for said in ["OPERATOR_TOKEN", "AI_SESSION", "AI_MODEL"] {
            std::env::remove_var(format!("SHOP_{said}"));
            std::env::remove_var(format!("TILL_{said}"));
        }
    }
    let token = |headers: Vec<(&'static str, String)>| {
        headers
            .into_iter()
            .find(|(name, _)| *name == TOKEN_HEADER)
            .map(|(_, value)| value)
    };
    // The project's profile, named: its field of the tool's variable.
    assert_eq!(
        token(headers_from("shop", "shop-project")).as_deref(),
        Some("op_from_project")
    );
    // Unnamed, the profile is the tool's name.
    assert_eq!(token(headers("till")).as_deref(), Some("op_from_till"));
    // A tool with no such profile: with no credential anywhere, and no AI
    // session or model, no header is sent.
    assert_eq!(headers("shop"), []);
    // The variable, when set, comes before any profile.
    unsafe { std::env::set_var("SHOP_OPERATOR_TOKEN", "op_from_env") };
    assert_eq!(
        token(headers_from("shop", "shop-project")).as_deref(),
        Some("op_from_env")
    );
    std::fs::remove_dir_all(dir).unwrap();
}
