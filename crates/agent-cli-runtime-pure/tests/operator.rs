//! What an operator's role, credential and plan decide.

use agent_cli_runtime_pure::{
    Credential, HeldPlan, Needs, Plan, ROLES, Refusal, SUMMARY_MAX, admits_operator, confirms,
    known_role, permits, summary_len,
};

#[test]
fn a_role_admits_what_it_needs_and_every_role_below_it_needs() {
    assert_eq!(permits(&ROLES, "admin", "reader"), Ok(()));
    assert_eq!(permits(&ROLES, "support", "support"), Ok(()));
    let refused = permits(&ROLES, "reader", "support").unwrap_err();
    assert_eq!(
        refused,
        Refusal::RoleNeeded {
            needs: "support".to_owned(),
            has: "reader".to_owned()
        }
    );
    assert_eq!(refused.code(), "role_needed");
    assert_eq!(refused.http_status(), 403);
    // A tool's own ladder; a role it lacks admits nothing.
    let roles = ["viewer", "refunds", "admin"];
    assert_eq!(permits(&roles, "refunds", "viewer"), Ok(()));
    assert!(permits(&roles, "support", "viewer").is_err());
    assert!(permits(&roles, "admin", "nobody").is_err());
    assert_eq!(known_role(&roles, "refunds"), Ok(()));
    assert_eq!(
        known_role(&roles, "root").unwrap_err().message(),
        "root is not one of the tool's roles: viewer, refunds, admin"
    );
}

#[test]
fn only_a_write_is_audited() {
    assert!(!Needs::read("reader").audited());
    assert!(Needs::write("support").audited());
    assert!(Needs::irreversible("admin").audited());
}

#[test]
fn a_credential_admits_until_it_expires_or_is_revoked() {
    let held = |revoked| Credential {
        expires: 200,
        revoked,
    };
    assert_eq!(admits_operator(held(false), 199), Ok(()));
    assert_eq!(
        admits_operator(held(false), 200).unwrap_err().code(),
        "credential_expired"
    );
    assert_eq!(
        admits_operator(held(true), 100).unwrap_err().code(),
        "bad_credential"
    );
}

#[test]
fn a_plan_is_confirmed_once_in_its_time_for_the_same_call() {
    let plan = |operator: &str, command: &str, request: &str, planned: &str| Plan {
        operator: operator.to_owned(),
        command: command.to_owned(),
        request: request.to_owned(),
        plan: planned.to_owned(),
    };
    let given = plan("ada", "/refund", "r1", "p1");
    let held = |used| HeldPlan {
        planned: given.clone(),
        expires: 200,
        used,
    };
    assert_eq!(confirms("x", Some(&held(false)), &given, 199), Ok(()));
    let code = |held: Option<&HeldPlan>, given: &Plan, now| {
        confirms("x", held, given, now).unwrap_err().code()
    };
    assert_eq!(code(None, &given, 0), "no_plan");
    assert_eq!(code(Some(&held(true)), &given, 0), "plan_used");
    assert_eq!(code(Some(&held(false)), &given, 200), "plan_expired");
    for other in [
        plan("bob", "/refund", "r1", "p1"),
        plan("ada", "/close", "r1", "p1"),
        plan("ada", "/refund", "r2", "p1"),
        plan("ada", "/refund", "r1", "p2"),
    ] {
        assert_eq!(code(Some(&held(false)), &other, 0), "plan_changed");
    }
    assert_eq!(
        confirms(
            "x",
            Some(&held(false)),
            &plan("ada", "/refund", "r2", "p1"),
            0
        )
        .unwrap_err()
        .message(),
        "the plan x does not hold: the request is not the one planned"
    );
}

#[test]
fn an_answer_s_summary_keeps_whole_characters_up_to_its_bound() {
    assert_eq!(summary_len("{}"), 2);
    let long = "é".repeat(SUMMARY_MAX);
    let kept = summary_len(&long);
    assert_eq!(kept, SUMMARY_MAX);
    assert!(long.is_char_boundary(kept));
    let odd = format!("a{long}");
    assert_eq!(summary_len(&odd), SUMMARY_MAX - 1);
}
