//! What a session decides.

use agent_cli_runtime_pure::{
    Held, Refresh, Refusal, admits, expiry, is_key_id, not_before, refresh, session_keys, status_of,
};

#[test]
fn an_access_token_admits_until_it_expires_or_its_user_is_revoked_after_it() {
    assert_eq!(admits(100, 200, 150, None), Ok(()));
    assert!(matches!(
        admits(100, 200, 200, None),
        Err(Refusal::CredentialExpired { .. })
    ));
    // Revoked at 120, so not before 121: issued before is refused, after is not.
    assert!(matches!(
        admits(100, 200, 150, Some(not_before(120))),
        Err(Refusal::BadCredential { .. })
    ));
    assert!(matches!(
        admits(120, 200, 150, Some(not_before(120))),
        Err(Refusal::BadCredential { .. })
    ));
    assert_eq!(admits(121, 200, 150, Some(not_before(120))), Ok(()));
    assert_eq!(expiry(i64::MAX, 5), i64::MAX);
}

#[test]
fn a_refresh_rotates_a_fresh_token_and_ends_the_chain_of_a_used_one() {
    let held = |used, revoked| {
        Held {
            expires: 200,
            used,
            revoked,
        }
    };
    assert_eq!(refresh(held(false, false), 100), Ok(Refresh::Rotate));
    // A replay ends the chain even after the token expired.
    assert_eq!(refresh(held(true, false), 100), Ok(Refresh::EndChain));
    assert_eq!(refresh(held(true, false), 300), Ok(Refresh::EndChain));
    assert!(matches!(
        refresh(held(false, false), 200),
        Err(Refusal::CredentialExpired { .. })
    ));
    assert!(matches!(
        refresh(held(true, true), 100),
        Err(Refusal::BadCredential { .. })
    ));
    assert_eq!(status_of("refresh_reused"), 401);
}

#[test]
fn the_signing_keys_are_ids_and_keys_the_first_signing() {
    let env = "NOTES_SESSION_KEYS";
    assert_eq!(
        session_keys(env, Some("b=KEYB, a=KEYA")),
        Ok(vec![("b", "KEYB"), ("a", "KEYA")])
    );
    assert_eq!(
        session_keys(env, None),
        Err(Refusal::NoSessionKeys {
            env: env.to_owned()
        })
    );
    assert_eq!(
        session_keys(env, Some(" ")),
        Err(Refusal::NoSessionKeys {
            env: env.to_owned()
        })
    );
    for bad in ["nokey", "a.b=KEY", "=KEY", "a=K,a=L"] {
        assert!(
            matches!(
                session_keys(env, Some(bad)),
                Err(Refusal::BadSessionKeys { .. })
            ),
            "{bad}"
        );
    }
    assert!(is_key_id("k-2026_12"));
    assert!(!is_key_id(""));
}
