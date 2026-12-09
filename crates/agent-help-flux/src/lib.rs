//! A pure crate as a tool writes one, checked by Flux: it derives `Help` and
//! `Topic`, so `cargo flux` on it checks the code those derives generate in a
//! crate other than agent-help's, beside a decision of its own refined as a
//! tool refines one. The derives' tests are agent-help's: this crate has to
//! pass Flux with nothing trusted or ignored.

use agent_help::{Help, Topic};

agent_help::binary!("tool");

/// Why `tool` refused a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Help)]
pub enum Refusal {
    /// The name is taken by another plan.
    NameTaken,
    /// The plan is over its limit.
    OverLimit { by: u32 },
    /// The server did not answer.
    #[help = "The server did not answer in time: run the command again."]
    Timeout(u64),
}

/// How to sign in.
#[derive(Topic)]
#[topic(name = "sign-in")]
pub struct SignIn;

/// The most plans `tool` keeps.
pub const MAX_PLANS: u32 = 10;

/// How many plans there are once one more is added to `plans`: refused
/// over [`MAX_PLANS`], by how many. Flux holds the count to the limit, so the
/// tool's own refinement is checked beside the code the derives generate.
#[flux_rs::sig(fn(plans: u32) -> Result<u32{v: v == plans + 1 && v <= MAX_PLANS}, Refusal>)]
pub fn add_plan(plans: u32) -> Result<u32, Refusal> {
    if plans < MAX_PLANS {
        Ok(plans + 1)
    } else {
        Err(Refusal::OverLimit {
            by: plans - MAX_PLANS + 1,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_PLANS, Refusal, add_plan};

    #[test]
    fn a_plan_is_added_up_to_the_limit_and_refused_past_it() {
        assert_eq!(add_plan(0), Ok(1));
        assert_eq!(add_plan(MAX_PLANS - 1), Ok(MAX_PLANS));
        assert_eq!(add_plan(MAX_PLANS), Err(Refusal::OverLimit { by: 1 }));
    }
}
