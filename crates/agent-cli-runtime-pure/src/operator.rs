//! What a tool's operators decide (`agent-cli help operators`): whether an
//! operator's role admits a command, whether a credential still admits its
//! operator, whether a plan may be confirmed, and how much of an answer the
//! audit keeps.

use crate::Refusal;

/// The roles of a tool with operators unless it gives its own, least first:
/// each role admits every command the roles before it admit.
pub const ROLES: [&str; 3] = ["reader", "support", "admin"];

/// How long a plan may be confirmed unless the tool says, in milliseconds:
/// 5 minutes, so what it was planned on has had little time to change.
pub const PLAN_MS: i64 = 5 * 60 * 1000;

/// How long an operator's credential admits unless its issue says, in
/// milliseconds: 30 days.
pub const OPERATOR_MS: i64 = 30 * 24 * 60 * 60 * 1000;

/// The most bytes of a command's answer its audit row keeps.
pub const SUMMARY_MAX: usize = 1024;

/// What a command of a tool with operators is, which it declares beside the
/// role it needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// It changes nothing: it is not audited.
    Read,
    /// It changes the world: each call is a row of the audit.
    Write,
    /// It changes the world for good: called without `--confirm` it answers
    /// its plan, and runs only confirmed; each call is a row of the audit.
    Irreversible,
}

/// What a command needs of its caller: the least role that may call it, and
/// its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Needs {
    /// The least role, one of the tool's roles.
    pub role: &'static str,
    /// Whether it reads, writes, or writes for good.
    pub kind: Kind,
}

impl Needs {
    /// A read that `role` and every role above it may call.
    pub fn read(role: &'static str) -> Needs {
        Needs {
            role,
            kind: Kind::Read,
        }
    }

    /// A write that `role` and every role above it may call.
    pub fn write(role: &'static str) -> Needs {
        Needs {
            role,
            kind: Kind::Write,
        }
    }

    /// An irreversible write that `role` and every role above it may call.
    pub fn irreversible(role: &'static str) -> Needs {
        Needs {
            role,
            kind: Kind::Irreversible,
        }
    }

    /// Whether a call of it is a row of the audit: a write's.
    pub fn audited(self) -> bool {
        self.kind != Kind::Read
    }
}

/// Whether `role` is one of `roles`: `unknown_role` naming them when not.
pub fn known_role(roles: &[&str], role: &str) -> Result<(), Refusal> {
    if roles.contains(&role) {
        return Ok(());
    }
    Err(Refusal::UnknownRole {
        role: role.to_owned(),
        roles: roles.join(", "),
    })
}

/// Whether an operator of role `has` may call a command that needs role
/// `needs`, `roles` the tool's, least first: `has` is `needs` or after it.
/// Refused `role_needed`, naming the role it needs; a role the list lacks
/// admits nothing.
pub fn permits(roles: &[&str], has: &str, needs: &str) -> Result<(), Refusal> {
    let rank = |role: &str| roles.iter().position(|known| *known == role);
    match (rank(has), rank(needs)) {
        (Some(has), Some(needs)) if has >= needs => Ok(()),
        _ => Err(Refusal::RoleNeeded {
            needs: needs.to_owned(),
            has: has.to_owned(),
        }),
    }
}

/// What the store holds of an operator's credential, found by its hash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Credential {
    /// When it stops admitting, in milliseconds since the epoch.
    pub expires: i64,
    /// Whether it was revoked.
    pub revoked: bool,
}

/// Whether a credential held as `held` admits its operator at `now`: not
/// once revoked (`bad_credential`) nor expired (`credential_expired`).
pub fn admits_operator(held: Credential, now: i64) -> Result<(), Refusal> {
    if held.revoked {
        return Err(Refusal::BadCredential {
            message: String::from("the operator's credential was revoked"),
        });
    }
    if now >= held.expires {
        return Err(Refusal::CredentialExpired {
            message: format!(
                "the operator's credential expired at {} ms; now is {now} ms",
                held.expires
            ),
        });
    }
    Ok(())
}

/// A plan as the store holds it, or as a confirm gives it again: who asked,
/// for which command, the request's hash and the plan's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The operator it was planned for.
    pub operator: String,
    /// The command's path.
    pub command: String,
    /// The SHA-256 of the request's JSON, its `--confirm` left out.
    pub request: String,
    /// The SHA-256 of the plan's JSON.
    pub plan: String,
}

/// What the store holds of a plan, found by its id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldPlan {
    /// What was planned.
    pub planned: Plan,
    /// When it stops being confirmable, in milliseconds since the epoch.
    pub expires: i64,
    /// Whether a confirm already ran it.
    pub used: bool,
}

/// Whether the plan `id`, held as `held`, may be confirmed at `now` by the
/// call that gives it as `given`: one no row has is `no_plan`, one run
/// before `plan_used`, one past its time `plan_expired`, and one whose
/// operator, command, request or plan is not the same `plan_changed`.
pub fn confirms(id: &str, held: Option<&HeldPlan>, given: &Plan, now: i64) -> Result<(), Refusal> {
    let Some(held) = held else {
        return Err(Refusal::NoPlan {
            plan: id.to_owned(),
        });
    };
    if held.used {
        return Err(Refusal::PlanUsed {
            plan: id.to_owned(),
        });
    }
    if now >= held.expires {
        return Err(Refusal::PlanExpired {
            plan: id.to_owned(),
        });
    }
    let planned = &held.planned;
    let changed = if planned.operator != given.operator {
        "it was planned for another operator"
    } else if planned.command != given.command {
        "it was planned for another command"
    } else if planned.request != given.request {
        "the request is not the one planned"
    } else if planned.plan != given.plan {
        "what the command would do is not what was planned"
    } else {
        return Ok(());
    };
    Err(Refusal::PlanChanged {
        plan: id.to_owned(),
        what: changed.to_owned(),
    })
}

/// How many bytes of `answer` its audit row keeps: all of it up to
/// [`SUMMARY_MAX`], else the longest run of whole characters within it.
pub fn summary_len(answer: &str) -> usize {
    let mut kept = 0;
    for (at, character) in answer.char_indices() {
        let end = at.saturating_add(character.len_utf8());
        if end > SUMMARY_MAX {
            break;
        }
        kept = end;
    }
    kept
}
