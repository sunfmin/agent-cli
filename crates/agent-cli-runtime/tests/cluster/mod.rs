//! The runtime's throwaway cluster, of the Postgres this repo's
//! `tests/postgres.sh` names.

use std::path::Path;

pub use agent_cli_runtime::cluster::Cluster;

/// Starts one, `name` saying whose it is.
pub fn start(name: &str) -> Cluster {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/postgres.sh");
    Cluster::start(&script, name)
}
