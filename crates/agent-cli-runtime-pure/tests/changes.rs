//! What a store's changes decide: what a cursor names and admits, how long
//! changes are kept, and the cursor a read answers.

use agent_cli_runtime_pure::{
    CHANGES_LIMIT, DAY_MS, RETENTION_DAYS, Refusal, admitted, cursor_after, cursor_of, cursor_seq,
    prune_before, retention_ms, status_of,
};

#[test]
fn a_cursor_is_its_seq_as_text_and_reads_back_as_it() {
    assert_eq!(cursor_of(42), "42");
    assert_eq!(cursor_seq("42"), Ok(42));
    assert_eq!(cursor_seq("0"), Ok(0));
}

#[test]
fn a_cursor_no_read_answered_is_refused() {
    for given in ["", "-1", "x", "1.5", " 1"] {
        let refusal = cursor_seq(given).unwrap_err();
        assert_eq!(
            refusal,
            Refusal::BadCursor {
                cursor: given.to_owned()
            }
        );
        assert_eq!(refusal.code(), "bad_cursor");
        assert_eq!(status_of(refusal.code()), 400);
    }
}

#[test]
fn a_cursor_older_than_what_is_kept_is_expired_with_its_fix() {
    assert_eq!(admitted(5, 5), Ok(()));
    assert_eq!(admitted(6, 5), Ok(()));
    let refusal = admitted(4, 5).unwrap_err();
    assert_eq!(
        refusal,
        Refusal::CursorExpired {
            cursor: "4".to_owned(),
            kept: "5".to_owned()
        }
    );
    assert_eq!(refusal.code(), "cursor_expired");
    assert_eq!(status_of("cursor_expired"), 410);
    assert!(
        refusal.fix().contains("read the store whole again"),
        "{}",
        refusal.fix()
    );
}

#[test]
fn changes_are_kept_seven_days_unless_the_store_says_otherwise() {
    assert_eq!(RETENTION_DAYS, 7);
    assert_eq!(retention_ms(None), Ok(7 * DAY_MS));
    assert_eq!(retention_ms(Some("1")), Ok(DAY_MS));
    for given in ["0", "-1", "a week"] {
        let refusal = retention_ms(Some(given)).unwrap_err();
        assert_eq!(refusal.code(), "bad_retention");
        assert_eq!(status_of(refusal.code()), 400);
    }
    assert_eq!(
        retention_ms(Some(&u64::MAX.to_string()))
            .unwrap_err()
            .code(),
        "bad_retention"
    );
}

#[test]
fn changes_written_before_the_retention_are_pruned() {
    assert_eq!(prune_before(10 * DAY_MS, 7 * DAY_MS), 3 * DAY_MS);
    assert_eq!(prune_before(i64::MIN, DAY_MS), i64::MIN);
}

#[test]
fn a_read_answers_the_last_change_it_read_or_the_store_s_last() {
    // A page cut by its limit answers its last change: the rest come next.
    assert_eq!(cursor_after(3, Some(7), true, 9), 7);
    // A page that read all there is answers the store's last, which a
    // filter by kind may have read past.
    assert_eq!(cursor_after(3, Some(7), false, 9), 9);
    assert_eq!(cursor_after(3, None, false, 9), 9);
    // A cursor past the store's last stays where it is.
    assert_eq!(cursor_after(12, None, false, 9), 12);
    assert_eq!(CHANGES_LIMIT, 100);
}
