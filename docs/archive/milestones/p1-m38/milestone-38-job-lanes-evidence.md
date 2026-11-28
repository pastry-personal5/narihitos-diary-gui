# P1-M38 job lanes and candidate evidence

Status: Archived

Evidence for the [overview/checklist](milestone-38-job-lanes-overview.md). Automated fake adapters use isolated fixtures; no new dependency, real AI call or real export destination is required.

## Automated coverage

- Application lane tests cover interactive priority/FIFO, one running job, queued cancellation, worker acknowledgement, 64 waiting images outside the optional-job cap, retry identity, depth limits and close/reload state.
- API tests cover one starter execution per admission/terminal path, same-conversation refusal, zero-inference stale generation/paragraph promotion, all-page reload checks, lease cleanup and close of a never-started render.
- Candidate filesystem tests cover pick/publish/re-roll, idempotent re-roll, private permissions, symlink refusal, orphan/temp cleanup, restart retention, publication before receipt, round-robin slots, slot caps and old-lease completion rejection.
- Frontend tests cover picker selection/Publish guards, action identities, late response rejection, candidate DTO bounds, queue-compatible guards and server/bridge/client kind/lane drift.
- `scripts/smoke/illustrated.py` covers K=2/two-slot generation, re-roll replay, per-slot picks, publication/discard, failure/cancellation preservation, lease end/restart and an image backlog above 64 with automatic top-up. It verifies that one running render ends as Cancelled and the remaining 71 of 72 candidates finish.

## Execution record (2026-11-16)

- `scripts/gate.sh`: exit 0; all seven commands PASS (Rust formatting, Clippy, Cargo tests, Prettier, ESLint, Vitest and TypeScript).
- `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --features scaffold-smoke -- -D warnings`: exit 0.
- `cargo test --manifest-path src-tauri/Cargo.toml --features scaffold-smoke`: exit 0, including API/application/infrastructure and integration/doc tests. Two opt-in tests remain ignored.
- `scripts/smoke/illustrated.py`: exit 0, `PASS illustrated synthetic`; covers chat completing while image rendering is blocked, pending-render-independent published deletion, restart/lease retention and the >64 backlog with automatic top-up.
- `scripts/smoke/agent.py`, `review.py`, `export.py`, `illustrated-notion.py`: passed against isolated synthetic fixtures.
- macOS file coordination and loopback validation ran with the required sandbox escalation. A denial was not treated as success.
- Gate log directory: `/var/folders/g8/85jt_6h55k18d0yypsf09kdh0000gn/T/narihito-gate/run.SMCOUZ`.
- Expanded Illustrated smoke evidence: `/private/var/folders/g8/85jt_6h55k18d0yypsf09kdh0000gn/T/diary-illustrated-g0artjcc`.


The optional real-engine lane was not run. No new packaged native GUI observation or refreshed M32 release artifact acceptance is claimed.
