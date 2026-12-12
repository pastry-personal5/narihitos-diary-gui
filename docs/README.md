# Documentation index

Status: Active

Current documents, grouped by purpose. Read only the one you need. The [phase plan](phase-1/phase-1.md) links to finished milestones. The rules for writing docs are in the [development process](development-process.md#documentation-rules).

## Product and UX

- [Product behavior](product-behavior.md): what the app does and deliberately does not do.
- [User guide](user-guide.md): how to use the app.
- [UX terms](ux-terms.md): the names used in the app and, where needed, in code.
- [UX information architecture](ux-information-architecture.md): where things are and how to reach them.
- [UX GUI](ux-gui.md): interaction, states, focus, messages and visual rules.

## Architecture

- [Software architecture](architecture.md): dependency rule, processes, modules and data flow.
- [API and processes](architecture/api-and-processes.md): launch, sign-in between app and server, commands, routes, events and errors.
- [Domain and persistence](architecture/domain-and-persistence.md): types, files, SQLite, autosave, locks and recovery.
- [Sources and dates](architecture/sources-and-dates.md): source reading, saving and Trash, timestamps and dates.
- [Editing and agents](architecture/editing-and-agents.md): editor state, Candidate review, AI Chat, AI Agents and prompt loading.
- [Paragraph Review module boundaries](architecture/paragraph-review.md): modules, ports and lifecycle.
- [Background AI job experience](architecture/ai-job-experience.md): queues, progress, cancellation and completion.
- [Image engines](architecture/image-engines.md): local command contract, configuration and discovery.
- [Configuration and exports](architecture/configuration-and-exports.md): private config, iCloud and Notion exports, and versions.
- [User settings](architecture/user-settings.md): settings saved by the app, separate from the private config.
- [Keyboard shortcuts](architecture/keyboard-shortcuts.md): actions, default shortcuts and their Settings table.
- [Logging](architecture/logging.md): log locations, rotation, retention and redaction.
- [Prompt assets](../assets/prompts/README.md): layout, format and current prompts.
- [Example global config](global_config_example.yaml): placeholder values only; checked by a test.

## Process and decisions

- [Development process](development-process.md): phases, milestones, statuses, definition of done and documentation rules.
- [Contribution guide](contribution-guide.md): setup, required checks, code conventions and commit messages.
- [Smoke tests](smoke-tests.md): smoke scripts and the log trace command.
- [Decisions](decisions.md): owner decisions and open questions.

## Plans

- [Roadmap](roadmap.md): the active phase and milestone order.
- [Phase 1](phase-1/phase-1.md): goal, exit criteria and every milestone.
- [Phase 1 changelog](phase-1/changelog.md): decisions and plan changes.
- P1-M41 consistency cleanup: [overview](phase-1/milestone-41-consistency-cleanup-overview.md), [work plan](phase-1/milestone-41-consistency-cleanup-architecture.md), [evidence](phase-1/milestone-41-consistency-cleanup-evidence.md) and [owner review](phase-1/milestone-41-consistency-cleanup-review.md).
- P1-M43 Saved-name migration: [overview](phase-1/milestone-43-saved-name-migration-overview.md) and [work plan](phase-1/milestone-43-saved-name-migration-architecture.md).
- P1-M44 Activities window scrolling: [overview](phase-1/milestone-44-activities-scrolling-overview.md) and [work plan](phase-1/milestone-44-activities-scrolling-architecture.md).
- P1-M48 Owner-requested GUI enhancements: [overview](phase-1/milestone-48-gui-enhancements-overview.md) and [work plan](phase-1/milestone-48-gui-enhancements-architecture.md).
- P1-M49 alt-ai connector cutover: [overview](archive/milestones/p1-m49/milestone-49-alt-ai-cutover-overview.md) and [work plan](archive/milestones/p1-m49/milestone-49-alt-ai-cutover-architecture.md).
- P1-M50 GUI Polish: [overview](phase-1/milestone-50-gui-polish-overview.md) and [work plan](phase-1/milestone-50-gui-polish-architecture.md).
- [Phase 2 ideas](phase-2-ideas.md): not scheduled or approved.

## Release (P1-M64)

- Release qualification: [overview](phase-1/milestone-64-personal-release-overview.md), [work plan](phase-1/milestone-64-personal-release-architecture.md) and [evidence](phase-1/milestone-64-release-evidence.md).
- [By-human tests](phase-1/milestone-64-by-human-tests.md): optional manual checks and what was observed.
- Draft candidate table: [overview](phase-1/milestone-64-draft-candidate-table-overview.md) and [work plan](phase-1/milestone-64-draft-candidate-table-architecture.md).
- Paragraph Review: [overview](phase-1/milestone-64-paragraph-review-overview.md) and [work plan](phase-1/milestone-64-paragraph-review-architecture.md).
- [Settings and status line](phase-1/milestone-64-status-line-overview.md).
- [Version 1.0.0 release note](release-notes-v1.0.0.md).
- [Third-party notices](third-party-notices.md).

## Research

Findings and proposals, not decisions.

- [AI Agents for drafting and chat](research/agent-assisted-diary-composition.md)
- [Atomic Editor](research/atomic-editor.md)
- [Date and time](research/date-and-time.md)
- [Export, configuration and versions](research/export-config-and-versioning.md)
- [Frontend and licensing](research/frontend-and-licensing.md)
- [Source formats and prior art](research/source-formats-and-prior-art.md)
- [Storage and asset lifecycle](research/storage-and-asset-lifecycle.md)
- [Tauri, macOS and validation](research/tauri-macos-and-validation.md)
- [Trust boundaries and source changes](research/trust-boundaries-and-source-mutations.md)

## Records

- P1-M45 CLI agent connector extraction: [overview](archive/milestones/p1-m45/milestone-45-agent-connectors-overview.md) and [work plan](archive/milestones/p1-m45/milestone-45-agent-connectors-architecture.md).
- P1-M2: [owner decisions](phase-1/milestone-02-owner-decisions.md) and [architecture review](phase-1/milestone-02-architecture-review.md).
- [Phase 1 implementation handoff](phase-1/implementation-handoff.md): how the P1-M2 decisions map to milestones.
- [Story doodle prompt](images/start-small-keep-your-story.prompt.md): how the README image was made.
- Archived, and not linked from the phase plan: [M25 export review](archive/milestones/p1-m25/milestone-25-export-review-overview.md), [M31 text-only snippets work plan](archive/milestones/p1-m31/milestone-31-text-only-snippets-architecture.md), Notion plans for [heading days](archive/superpowers/plans/2026-11-07-notion-heading-days.md) and [automatic reorder](archive/superpowers/plans/2026-11-07-notion-reorder-days.md), and [old prompt templates](archive/prompts/README.md).
