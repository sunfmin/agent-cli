use agent_help_derive::Help;

#[derive(Help)]
enum Refusal {
    /// The name is taken.
    NameTaken,
    OverLimit,
    /// The plan is gone.
    PlanGone,
    Expired,
}

fn main() {}
