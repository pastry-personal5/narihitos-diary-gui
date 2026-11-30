# Agent connectors

Run one-shot checks and inference with Codex, Claude Code and Qwen Code from Rust on macOS. Provide a captured launch directory and PATH, a private runtime directory with one owner, explicit budgets, and a configured CLI home. The Rust library builds without Swift or the Diary workspace.

Use `Connector::check` for local preflight and applicable login checks. Use `Connector::run` to pass a prompt over stdin and request text or provide a JSON Schema. The caller validates the final bytes and owns job admission, cancellation policy and any startup sweep. Callbacks deliver provisional text and lifecycle events synchronously. Each call waits for supervised process cleanup and removes its own scratch directory before returning. A ready Qwen check establishes local preflight.

Run `cargo test` from the package directory to build the stand-in CLI and run the offline suites.
