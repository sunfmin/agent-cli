//! What a personal field shows of itself unrevealed, who may reveal it, and
//! which AI models may drive a client.

use agent_cli_runtime_pure::{REDACTED, ROLES, Refusal, mask, model_allowed, models, reveals};

#[test]
fn each_kind_masks_its_own_way_and_any_other_is_replaced_whole() {
    assert_eq!(mask("phone", "13812345678"), "*******5678");
    assert_eq!(mask("phone", "+86 138-1234-5678"), "+** ***-****-5678");
    assert_eq!(mask("phone", "123"), "***");
    assert_eq!(mask("email", "zhang.san@example.com"), "z***@example.com");
    assert_eq!(mask("email", "not an email"), REDACTED);
    assert_eq!(mask("name", "张三丰"), "张**");
    assert_eq!(mask("name", "Ada Lovelace"), "A***********");
    assert_eq!(mask("name", ""), "");
    assert_eq!(mask("text", "called about the refund"), REDACTED);
    assert_eq!(mask("address", "1 Main St"), REDACTED);
    // A masked value masks to itself.
    for kind in ["phone", "email", "name", "text"] {
        let once = mask(kind, "zhang.san@example.com");
        assert_eq!(mask(kind, &once), once, "{kind}");
    }
}

#[test]
fn a_role_below_the_one_that_reveals_is_refused_reveal_forbidden() {
    assert_eq!(reveals(&ROLES, "admin", "support"), Ok(()));
    let refused = reveals(&ROLES, "reader", "support").unwrap_err();
    assert_eq!(
        refused,
        Refusal::RevealForbidden {
            needs: "support".to_owned(),
            has: "reader".to_owned()
        }
    );
    assert_eq!(refused.code(), "reveal_forbidden");
    assert_eq!(refused.http_status(), 403);
}

#[test]
fn a_client_whose_model_is_not_listed_is_refused_and_no_list_admits_any() {
    let listed = models(Some(" deepseek-v3 , qwen-max,,"));
    assert_eq!(listed, ["deepseek-v3", "qwen-max"]);
    assert!(models(None).is_empty());
    assert!(models(Some(" ")).is_empty());
    assert_eq!(model_allowed(&listed, Some("qwen-max")), Ok(()));
    assert_eq!(model_allowed(&[], None), Ok(()));
    let refused = model_allowed(&listed, Some("claude-opus-5-5")).unwrap_err();
    assert_eq!(refused.code(), "model_not_allowed");
    assert_eq!(refused.http_status(), 403);
    assert!(
        refused.message().contains("claude-opus-5-5"),
        "{}",
        refused.message()
    );
    assert!(refused.message().contains("deepseek-v3, qwen-max"));
    let undeclared = model_allowed(&listed, None).unwrap_err();
    assert_eq!(undeclared.code(), "model_not_allowed");
    assert!(undeclared.message().contains("declares no model"));
}
