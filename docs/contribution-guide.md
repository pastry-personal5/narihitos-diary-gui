# Contribution Guide

Status: Active

How to set up `narihitos-diary-gui`, validate a change, write commit messages, and open a pull request.

## Setup and development

Use Apple Silicon/macOS 26.7.1 for the recorded scaffold acceptance environment, Xcode/Command Line Tools, Rust 1.98.0 with rustfmt/Clippy, and Node 26.13.0 LTS/npm 11.20.0. Exact dependency pins are in the manifests/lockfiles; approval and evidence are in the [setup inventory](archive/milestones/p1-m3/milestone-03-setup.md). Other platform versions are not qualified by this scaffold.

```sh
npm ci --ignore-scripts
npm run build
```

The server and client launch separately. The client never supervises the server:

```sh
cargo run --manifest-path src-tauri/Cargo.toml -p diary-server -- --config /absolute/private/config.yaml --development-origin http://localhost:1420
npm run tauri dev -- -- --connect /absolute/private/runtime/WORKSPACE_KEY/discovery.json
```

The client opens every component of the `--connect` path without following symlinks. A symlinked component (for example `~/work` pointing at a volume) fails with `discovery_unavailable`; pass the `realpath`. `scripts/run-gui.sh` and `make gui` do this. `scripts/run-gui.sh` isolates its development process group and cleans up npm, Tauri, Cargo and Vite after the client exits; TERM is followed by KILL after a two-second grace period if needed. Closing the main window preserves save/session acknowledgement before exiting the app. The independently launched server is unaffected. Launcher INT/TERM/HUP also clean up its owned group; forced interruption can lose client-only edits.

The server prints only the discovery path. Do not print or copy discovery contents: they contain a credential. The [configuration contract](architecture/configuration-and-exports.md#configuration-schema-and-validation) defines private permissions and roots. On start the server initializes an empty `paths.entries_root` (private `.diary` with the lock, `state.sqlite3` and `workspace.json`) and reopens an initialized one. A folder that has files but no `.diary`, or unexpected files in `.diary`, is refused or reported `inspection_required` without modification; a lost or damaged database starts in read-only `recovery` mode (`storage_ready` false). Never point `entries_root` at a folder you have not inspected, and never delete `.diary` files to "fix" recovery. Sources, durable saves, agents and exports remain unavailable; the editor is disposable scratch text.

From the repository root, start the server with `./1` or
`./scripts/run-server.sh`, then start the GUI with `./4` or
`./scripts/run-gui.sh`.

Build/run commands:

```sh
npm run typecheck
npm run build
cargo build --manifest-path src-tauri/Cargo.toml -p diary-server
npm run tauri build -- --debug --bundles app
src-tauri/target/debug/diary-server --config /absolute/private/config.yaml
"src-tauri/target/debug/bundle/macos/Narihito's Diary.app/Contents/MacOS/diary-client" --connect /absolute/private/runtime/WORKSPACE_KEY/discovery.json
```

For the isolated ordinary server smoke, run `python3 scripts/smoke/server.py` after building the server. The [native evidence](archive/milestones/p1-m3/milestone-03-native-evidence.md) records fixture build commands, outcomes and remaining native checks. `scaffold-smoke` is opt-in and changes no command permission; do not use it with real config/source roots. After rebuilding ordinary artifacts, `node scripts/check-fixture-exclusion.mjs` checks fixture-marker exclusion. App packaging requires the frontend build/type check via its configured before-build command.

For the Authentic persistence smoke, run `python3 scripts/smoke/authentic.py`; it builds a separate `fault-injection` binary under `src-tauri/target/fault` (the `DIARY_FAULT` environment variable is read only in that build), creates, saves, restarts and reloads files, and `SIGKILL`s a save between publication and receipt to check recovery.

`python3 scripts/collect-notices.py` refreshes exact resolved dependency notice assets using the local Cargo/npm installation. The [third-party notice record](third-party-notices.md) identifies current review gaps. Keep upstream legal text byte-for-byte and retain source provenance; do not infer license clearance from package metadata alone.

## Debugging with the redacted trace

Logs live under `<runtime_root>/<workspace-key>/logs/{server,client}` (0700/0600, kept 72 hours) and hold codes, IDs and sizes only: never diary text, credentials, prompts or paths. To debug a failure, from a person or an AI agent:

1. Find a trace ID: the `X-Diary-Trace-Id` response header of the failing request, or `cargo run --manifest-path src-tauri/Cargo.toml -p diary-server -- trace --config PATH --select recent:20` for the last warn/error records.
2. Follow it: `… trace --config PATH --select trace:<32 hex>` (other selectors: `op:<id>`, `job:<id>`, `res:<kind>:<id>`). The output merges server and client records by time, then ends with a summary line that lists the distinct resources and a legend.
3. Read `res`: `rev`, `bytes`, `lines`, `state` and `path` describe the resource; `fp` is a keyed fingerprint, so equal `fp` at two events of one process run means identical content without revealing it. Fingerprints mean nothing after a restart.

The trace command is read-only, bounded to 200 records (`--limit` up to 500) and 256 KiB, and drops any line that fails strict validation, so it is safe to hand to an agent. If a client has no log file (another client holds it, or discovery was never validated), its records are on its stderr only.

For Generate failures, launch the client with `DIARY_LOG=debug` (`make gui` already sets it), reproduce once, then use `diary-server trace --config PATH --select debug:50` for preparation stages or `--select recent:20` for failure warnings. Client `ui.generation_*` stages distinguish a dirty-source choice, Entry settling and submission; server `generation.capture` warnings explain rejected profile/source capture. See the [logging contract](architecture/logging.md#generation-records).

For Illustrated failures, no debug opt-in is needed. Run
`diary-server trace --config PATH --select recent:20`, find the failed
`illustrated.finished` text job or `job.finished` image job, then use
`--select job:<job-id>` to follow its records. Text-ready counts describe planned slots;
image candidates have their own job IDs and terminal engine/render/storage codes. The
`agent.validation` rule and optional one-based `agent.group_index` identify output
rejections without exposing generated text. `--select trace:<trace-id>` follows
the originating creation request. Rebuild and restart the server before
reproducing to load these diagnostics; older failures have no retained response
to inspect. See [Illustrated records](architecture/logging.md#illustrated-generation-records).

## Required validation

Before opening a pull request, run the full checks below from the repository root, except for the owner-approved docs-only P1-M1/P1-M2 exemption. See [development-process.md](development-process.md#definition-of-done) for that exemption and the required documentation review.

```sh
cargo fmt --manifest-path src-tauri/Cargo.toml --all --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
npx prettier --check .
npx eslint --config .eslint.config.js . --max-warnings 0
npx vitest run
```

## Standalone agent connector

Only `diary-infrastructure` depends directly on
[`agent-connectors`](../src-tauri/crates/agent-connectors/README.md). Its
macOS Rust manifest pins existing dependencies and follows the app's release
version. The connector ships its own Apache-2.0 license and offline fixtures.

From the repository root, list and archive the package with:

```sh
cargo package --manifest-path src-tauri/crates/agent-connectors/Cargo.toml --list
cargo package --manifest-path src-tauri/crates/agent-connectors/Cargo.toml --no-verify
```

Use `--allow-dirty` for an uncommitted implementation. Unpack the resulting
`src-tauri/target/package/agent-connectors-<version>.crate` in a directory
outside the checkout and any parent Cargo workspace. From the unpacked crate, run:

```sh
cargo tree --target all -e normal,build,dev
cargo fmt --all --check
cargo build --locked
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The graph should contain no Diary or Tauri packages. The public-API test in
`tests/consumer.rs` can also run under a separate Cargo package that depends
on the unpacked connector by path. Add `tempfile` and `serde_json` to that
test package and set `CONNECTOR_FAKE_CLI` to the connector's built
`target/debug/examples/connector_fake_cli` using its absolute path. The Diary
smokes continue to build the `diary-infrastructure` example named `fake_cli`.

## Code and test conventions

Do not hard-code milestone or phase numbers (such as `P1-M3`) in source code or test code: not in identifiers, strings, comments, test names, or fixture names. Name things by behavior. Milestone and phase references belong in `docs/`.

### Where to make changes

| Change                        | Policy and implementation locations                                                                                                                                               | Verification                                                                                 |
| ----------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| Editor behavior               | Application buffer contract in `src/application/editor/buffers.ts`; CodeMirror state/view in `src/editor`; inject the collection in `useAppControllers`                           | Fake-buffer resource policy and real-editor undo/IME/payload/save regressions                |
| Source save or Trash recovery | `SourceMutations` owns save/retry/reservations on the existing resource; `ResourceCoordinator` owns identity and transitions; `TrashCoordinator` owns durable operation discovery | Source-save/resource/Trash tests and affected producer/native recovery smokes                |
| Action or availability rule   | Registry and `src/application/actions/app-actions.ts`; UI supplies dialog/focus callbacks and uses the same handlers across surfaces                                              | Action guards, shortcut/palette and affected UI tests                                        |
| Generation/chat workflow      | Application `generation/workflow.rs` or `chat/workflow.rs`; API owns auth/DTO mapping and runtime scheduling                                                                      | Direct application admission/race tests plus route/bridge and synthetic server coverage      |
| Source format                 | Application source/import/writer/Trash ports and infrastructure format adapter; keep producer verification at mutation boundaries                                                 | Existing source/producer conformance; enabling a new producer requires its approved contract |
| Agent or export adapter       | Existing AgentRunner/ProfileDirectory/PromptResolver or ExportAdapter ports, infrastructure implementation and server composition                                                 | Common fake-provider/destination conformance, prompt capture/rendering and recovery tests    |

Give each mutable field one owner. New collaborators operate on that state or
consume a snapshot; do not mirror queues, reservations or resource maps.
Application TypeScript imports stay inside `src/application` and use no React,
CodeMirror, Tauri implementation or DOM types/globals. Inject outer adapters at
composition. Feature views can compose controls from other features, but do not
import their presentation hooks as policy or derive public props from another
feature's hook return type. Use explicit application contracts or shared
subscription plumbing. Components, editor code and adapters follow the layers in
`scripts/frontend-boundaries.mjs`; only `src/main.tsx` and `src/composition.ts`
may connect them all. No files or feature folders may form import loops, even
through type-only imports. Each application feature may import only the features
listed for it in `APPLICATION_FEATURES`; keep that list exact. Shared types and
helpers, such as `jobs.ts` and `session-budget.ts`, sit directly in
`src/application`. `tests/frontend-boundaries.test.js` resolves import paths
and enforces these rules as part of Vitest; existing Cargo direction and Tauri
permission checks remain required.

## Commit messages

Use [Conventional Commits](https://www.conventionalcommits.org):
`<type>[(scope)]: <imperative summary>`. Keep the lowercase title at most 50
characters with no period. Every commit must include a short body explaining why
the change was made. Separate the title and body with a blank line.

Do not include milestone numbers or IDs in commit titles (including scopes) or
in commit bodies. Use the affected component or behavior for the scope.

Keep each commit focused. Example:

    feat(parser): add support for nested lists

    Nested list items were flattened into a single level. Keep the nesting
    so the parsed document matches the source.

## Pull requests

TBD

## Environment

- macOS with Xcode Command Line Tools.
- Rust stable toolchain (rustup), with rustfmt and clippy.
- Node.js (current LTS) and npm.
- Tauri 2 prerequisites; see the Tauri docs for macOS setup.

## Commands

```sh
npm run tauri dev                                                                                                # run the app in development
npm run tauri build                                                                                              # build the app bundle
cargo test --manifest-path src-tauri/Cargo.toml                                                                  # run Rust tests
npx vitest run                                                                                                   # run UI tests
cargo fmt --manifest-path src-tauri/Cargo.toml --all && npx prettier --write .                                   # format
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings && npx eslint --config .eslint.config.js . --max-warnings 0  # lint
scripts/gate.sh                                                                                                  # full gate + tsc typecheck: parallel lanes, quiet, PASS/FAIL per command
```

Smoke tests and the log trace tool: [docs/smoke-tests.md](smoke-tests.md).

## Agent and code conventions

- Main Toolbar Strip actions must use `ToolbarButton` with a distinct custom PNG per action, an accessible name and a tooltip. Preserve shortcut hints, pending labels and disabled reasons. Regenerate app-owned toolbar, pane control and calendar navigation masks with `python3 scripts/draw-toolbar-icons.py` (standard library only); do not substitute native symbols or reuse another action’s icon.

- Format with `cargo fmt` and `prettier`; do not hand-format.
- Keep `cargo clippy -D warnings` and `make lint` clean.
- Expose backend features to the UI only through explicit Tauri commands, and grant the minimum Tauri 2 capabilities/permissions each needs.
- Write UI in TypeScript with React function components; keep CodeMirror 6 editor setup in dedicated modules.
- Before adding or changing agent behavior, inspect `assets/prompts/` and reuse or update the relevant files under `assets/prompts/<agent-type>/` (`codex`, `claude`, `qwen`, `apple-foundation-models`). Store all app-authored system/session instructions, task prompts and retry/repair prompts there; never hard-code prompt text or fallback prompts in source code. Source code may load assets, validate schemas and substitute request data. Missing or invalid assets disable the affected action with a visible error. See the [format and existing inventory](../assets/prompts/README.md).

Synthetic server smokes select an unused loopback port in their temporary
configuration (`scripts/smoke/isolation.py`), with no fallback into the ordinary
app's ports. They authenticate only through their own process's discovery file;
if the short port release/bind race is lost, readiness fails. They never stop an
unrelated server. Loopback permission is required for both these smokes and the
bridge tests; a sandbox denial is not a passing result.

## Release automation lanes

`make package` builds the ordinary release `.app`; `make release-server` checks
version consistency and builds the standalone release server. `make release`
builds both. These phony targets wrap the existing release commands without
publishing or installing artifacts. `make bundle` remains the debug `.app` build.

Use an absolute `CARGO_TARGET_DIR` for a custom build directory. The Makefile's
smoke and exclusion paths follow it; for a Cargo-configured target directory,
set `TARGET_DIR` to the matching absolute directory when invoking Make.
`make smoke` rebuilds both the fixture app and fixture server and uses an isolated
loopback port. `make exclusion` rebuilds ordinary debug artifacts before scanning
them, including rejection of fault-injection markers. Avoid running fixture and
ordinary builds against the same output directory concurrently.

Each `scripts/gate.sh` invocation keeps its logs in a separate `run.*` directory
under `GATE_LOG_DIR` (default: the temporary directory's `narihito-gate`). The
script prints that directory and preserves logs from other runs.

Offline validation uses `scripts/gate.sh` plus
`python3 -m unittest discover -s scripts/tests -p 'test_*.py'`.
No default test uses a real AI account or export destination.

After the ordinary release builds in the [M64 work plan](phase-1/milestone-64-personal-release-architecture.md#build-procedure),
run the artifact lane with absolute paths (respect `CARGO_TARGET_DIR`):

```sh
node scripts/check-fixture-exclusion.mjs --server /absolute/release/diary-server --client /absolute/release/diary-client --app "/absolute/release/bundle/macos/Narihito's Diary.app" --notices /absolute/checkout/docs/third-party-notices.md
python3 scripts/smoke/release.py --server /absolute/release/diary-server
python3 scripts/smoke/agent.py --server /absolute/release/diary-server --fake-cli /absolute/debug/examples/fake_cli
```

Explicit artifact mode never builds or substitutes debug binaries. The external
fake CLI is test tooling and must not ship. Artifact verification prints SHA-256
provenance, checks arm64, bundled version, matching client bytes, notices/licenses,
server prompt markers and fixture exclusion. Marker scans do not replace runtime
contract tests or establish live Apple integration. The copied-server lane runs
outside the checkout in private paths containing spaces; its HTTP lease client
covers authentication, session exclusion, release, restart and independent server
and sentinel survival. Readiness and cleanup have bounded deadlines. Missing
artifacts and failed assertions exit nonzero. Neither command proves native GUI
close, TCC, IME or File Provider behavior. GUI observations use the separate
[manual/automation evidence policy](phase-1/milestone-64-by-human-tests.md).
