use agent_help_derive::Help;

#[derive(Help)]
enum Refusal {
    #[help = "One."]
    #[help = "Two."]
    NameTaken,
}

fn main() {}
