//! What support decides: how much feedback takes, what a ticket becomes,
//! and who may read which inbox.

use agent_cli_runtime_pure::{
    Attaching, LIMITS, Refusal, State, Who, admits_files, inbox_of, operator_only, status_of,
    text_of, user_of,
};

const PNG: Attaching = Attaching {
    name: "a.png",
    content_type: "image/png",
    bytes: 10,
};

#[test]
fn a_tool_lowers_a_limit_and_never_raises_one() {
    let lowered = LIMITS.lowered(100, 9, 1024);
    assert_eq!(
        (lowered.text, lowered.screenshots, lowered.file),
        (100, LIMITS.screenshots, 1024)
    );
}

#[test]
fn text_is_trimmed_and_held_to_its_limit_in_characters() {
    assert_eq!(
        text_of(LIMITS, "feedback", "  it broke \n"),
        Ok("it broke".to_owned())
    );
    let limits = LIMITS.lowered(3, 5, 1);
    assert_eq!(text_of(limits, "reply", "坏了吗"), Ok("坏了吗".to_owned()));
    let long = Refusal::TextTooLong {
        what: "reply".to_owned(),
        limit: 3,
    };
    assert_eq!(text_of(limits, "reply", "坏了吗?"), Err(long));
    let empty = Refusal::EmptyText {
        what: "feedback".to_owned(),
    };
    assert_eq!(text_of(LIMITS, "feedback", " \n "), Err(empty));
}

#[test]
fn feedback_takes_its_screenshots_as_images_and_each_file_to_its_limit() {
    let log = Attaching {
        name: "log.txt",
        content_type: "text/plain",
        bytes: 10,
    };
    assert_eq!(admits_files(LIMITS, &[PNG, PNG], Some(log)), Ok(()));
    let six = [PNG; 6];
    let many = Refusal::TooManyScreenshots { given: 6, limit: 5 };
    assert_eq!(admits_files(LIMITS, &six, None), Err(many));
    let not_image = Refusal::NotAnImage {
        name: "log.txt".to_owned(),
        content_type: "text/plain".to_owned(),
    };
    assert_eq!(admits_files(LIMITS, &[log], None), Err(not_image));
    let small = LIMITS.lowered(10, 5, 9);
    let large = Refusal::TooLarge {
        what: "the file log.txt".to_owned(),
        limit: 9,
    };
    assert_eq!(admits_files(small, &[], Some(log)), Err(large));
}

#[test]
fn feedback_takes_five_screenshots_and_files_of_eight_mib_and_no_more() {
    const MIB_8: u64 = 8 * 1024 * 1024;
    let at = |bytes| Attaching { bytes, ..PNG };
    assert_eq!(admits_files(LIMITS, &[at(MIB_8); 5], None), Ok(()));
    let large = Refusal::TooLarge {
        what: "the file a.png".to_owned(),
        limit: MIB_8,
    };
    assert_eq!(admits_files(LIMITS, &[at(MIB_8 + 1)], None), Err(large));
}

#[test]
fn a_reply_answers_a_ticket_and_leaves_a_closed_one_closed() {
    for state in [State::Open, State::Answered, State::Closed] {
        assert_eq!(State::named(state.name()), Some(state));
    }
    assert_eq!(State::Open.replied(), State::Answered);
    assert_eq!(State::Closed.replied(), State::Closed);
    assert_eq!(State::named("pending"), None);
}

#[test]
fn a_user_reads_only_their_own_inbox_and_an_operator_names_one() {
    let ada = Who::User("ada".to_owned());
    assert_eq!(inbox_of(&ada, None), Ok("ada".to_owned()));
    assert_eq!(inbox_of(&ada, Some("ada")), Ok("ada".to_owned()));
    let refused = inbox_of(&ada, Some("bob")).unwrap_err();
    assert_eq!(refused.code(), "forbidden");
    assert_eq!(inbox_of(&Who::Operator, Some("bob")), Ok("bob".to_owned()));
    assert_eq!(inbox_of(&Who::Operator, None), Err(Refusal::NoUser));
    assert_eq!(
        inbox_of(&Who::Anyone, None).unwrap_err().code(),
        "forbidden"
    );
}

#[test]
fn feedback_is_a_user_s_and_tickets_an_operator_s() {
    let ada = Who::User("ada".to_owned());
    assert_eq!(user_of(&ada, "feedback"), Ok("ada"));
    assert_eq!(
        user_of(&Who::Operator, "feedback").unwrap_err().code(),
        "forbidden"
    );
    assert_eq!(operator_only(&Who::Operator), Ok(()));
    assert_eq!(operator_only(&ada).unwrap_err().code(), "forbidden");
}

#[test]
fn support_s_refusals_have_their_statuses() {
    let codes = [
        ("empty_text", 400),
        ("text_too_long", 400),
        ("too_many_screenshots", 400),
        ("not_an_image", 400),
        ("no_user", 400),
        ("no_ticket", 404),
        ("no_message", 404),
        ("no_attachment", 404),
    ];
    for (code, status) in codes {
        assert_eq!(status_of(code), status, "{code}");
    }
}
