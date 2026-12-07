## In Rust

- A runner's threads are `std::thread`, never an async runtime; the runtime's `jobs::Jobs` runs them, `jobs::Jobs::postgres` on Postgres.
