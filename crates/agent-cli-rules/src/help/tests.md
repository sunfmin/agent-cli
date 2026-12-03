A tool is tested by running its real binary against stand-ins for the CLIs it runs.

- Run the real binary; assert its JSON and exit code.
- Stand in for each external CLI with a cargo example placed first on `PATH`. Its state is one JSON file; it records calls and injects failures.
- Stand-ins and real code share the same constants.
