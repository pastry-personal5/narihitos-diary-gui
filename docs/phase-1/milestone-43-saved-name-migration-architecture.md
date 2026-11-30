# P1-M43: Saved-name migration work plan

Status: Active

How to build the [M43 checklist](milestone-43-saved-name-migration-overview.md#completion-checklist). It extends the existing settings store, backup and file replacement. It adds no dependencies, commands or migration framework. The plan is approved (A01), and the owner gave the go-ahead on 2026-11-30.

## Approaches

| Approach                                 | Trade-off                                                                             | Result          |
| ---------------------------------------- | ------------------------------------------------------------------------------------- | --------------- |
| Move to schema 2 at startup              | One clear format, and older apps refuse ordinary saves, but they ignore every setting | Chosen (Q1, Q6) |
| Keep schema 1 and rename at startup      | Older apps keep most settings, but can write old names again                          | Not chosen (Q6) |
| Move to schema 2 only for old names      | Older apps can still use some files, but the new app must write both versions         | Not chosen (Q7) |
| Convert on the next save or on a request | Opening the app changes nothing, but old names could stay, or need UI used only once  | Rejected (Q1)   |

## Settings store

In `src-tauri/src/user_settings.rs`:

1. **Read:** `parse` accepts versions 1 and 2 and treats version 3 and later as newer. For a valid version 1 file, one private function renames the two names in memory using the rules in the overview. `Observed` records that the file is version 1, even if no name changes. Version 2 files skip this function. `revision` stays the digest of the bytes on disk. Because the conversion runs before `snapshot_of` and `update` use the sections, `keybindings::effective` and `keybindings::apply` need no alias code. Don't use a serde alias for Status Line: it would accept the old name in version 2 (Q8).
2. **Write:** move the code in `update` that builds and size-checks the file into a helper shared with the migration. It always writes version 2. If the file on disk is version 1, do this in order: build and size-check the new bytes, call `backup()`, read the file again and check that its revision is unchanged, then call `publish()`. If the revision changed, return `Conflict`. Every save that writes uses these steps, so none can convert a version 1 file without a backup. Ordinary saves to missing or version 2 files make no backup. Recover keeps its own backup and doesn't make a second one. The existing limit still applies: another program could change the file between the last check and the replacement.
3. **Startup:** add `Store::migrate()`. It holds the store's lock, does nothing unless the file is valid version 1, and otherwise writes it as in step 2. In `src-tauri/src/main.rs`, call it after choosing the settings folder (including the smoke-test override) and before `build_main_window`. A failure must not stop the app from opening. Log it with the existing `SettingsSaved` and `SettingsFailed` events, without settings values or paths. If there is nothing to convert, log nothing.
4. **Result:** keep the latest result in `Inner` and add it to `Snapshot` as optional `migration: { id, outcome }`. `outcome` is `updated`, `failed` or `uncertain`. Increase `id` for each startup result, and for each later save that converts the file or ends as uncertain while converting it. Other save errors keep their existing handling. Keep the result when settings are reloaded, so a discarded first load doesn't lose the message. If the automatic Writing Language save replaces a failed result before the app shows it, showing only the latest result is fine. `snapshot()` still clears the uncertain state, because it is the required reload. Don't save the result to disk.

The version 1 reader and conversion stay until the owner approves removing them (Q3).

## Names and message

1. **Action ID:** change it in `registry.json`, `app-actions.ts` and the `hint` call in `App.tsx`, and in the Rust and TypeScript registry tests. Keep the action's position, scope, label and default shortcut.
2. **Status Line key:** change it in the Rust `StatusLine` struct, `bridge.ts`, the three-key check in `validation.ts`, `App.tsx`, `SettingsView.tsx` and their tests. The app and its Rust bridge ship together, so responses and updates use only the new name.
3. **Settings response:** add optional `migration` to `UserSettings` and check it in `userSettingsDto`: a positive safe-integer `id` and one of the three outcomes. Accept a missing or null value, and reject anything else that is invalid. Update the fixtures that need it.
4. **Message:** in `App.tsx`, which already has both `settings` and `messages`, add an effect that shows the Q12 text when `migration.id` is new. Remember the last ID in a ref so StrictMode, reloads and later saves don't repeat the message. Don't rely only on the message store's `deduplicate` option: it compares only the latest message, and could hide a second conversion.

## Order

1. After the owner's go-ahead, work on a branch. Record the starting commit and run the affected tests.
2. In `user_settings/tests.rs`, change tests that use version 2 as a newer schema to use version 3. Expect version 2 from new saves and Recover. Use version 2 for tests that aren't about migration, and keep version 1 for the migration tests.
3. Write failing migration tests using `fx()` and `Fault`. Then build the settings store changes and rename both names in Rust. `registry.json` is shared, so rename the action in TypeScript in the same change.
4. Finish the TypeScript changes. Add tests for the response check and the message to the existing adapter and settings UI tests, and run the affected tests.
5. Search with `git grep -n -E 'ai\.activity\.open|review_ready' -- ':!docs/archive'` and check each result against A08. `paragraph_review_ready` also matches and is expected. Also check current docs and tests for statements that the settings schema is fixed at version 1.
6. Update the docs in A10:
   - **User settings contract:** describe version 2, the conversion from version 1, and the required backup and message. Replace "version 1 is fixed". Version 3 and later stay read-only. Other migrations still need their own decision and a backup.
   - **Keyboard shortcuts contract:** unknown action IDs are still kept until their section is explicitly replaced, with one exception. When a version 1 file is converted, `ai.activity.open` is renamed, or removed if `activities.open` is also saved (Q4). Other unknown IDs stay, including the old ID in a version 2 file.
7. Run the A09 app check, then the full gate. Record the evidence and ask for the owner's review.

## Risks

| Risk                                                         | Protection                                                                                                                                                                                            |
| ------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A development or smoke launch converts the real file         | Keep the smoke tests' separate settings folders, and run every other new build with a temporary HOME, until the owner chooses to open it normally. Check the real file's digest before and after A09. |
| A crash leaves the update unfinished                         | The backup is synced first, and replacing the file is atomic. The next start finds either the version 1 file, which it converts, or version 2.                                                        |
| Recover in an older app replaces the settings with defaults  | That app makes a backup first. The user guide warns against this and explains how to restore the version 2 backup.                                                                                    |
| The wrong backup is used to undo                             | Recover and repeated conversions can create several backups, and a failed copy can be incomplete. The user guide explains how to choose and check one.                                                |
| An older app behaves differently from what the code suggests | Accepted in Q5. No older app is run, and the evidence must list this as a gap.                                                                                                                        |
