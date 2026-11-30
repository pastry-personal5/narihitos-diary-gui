# P1-M43: Saved-name migration

Status: Done

Move `user_settings.json` to schema version 2 at startup and rename two saved names, with a private backup first and no loss of settings. The owner answered Q1 to Q12 on 2026-11-30. The owner approved this plan the same day, then asked for M43 to be completed, which was the go-ahead for implementation. See the [work plan](milestone-43-saved-name-migration-architecture.md).

## Goal

The owner chose these names in the [M41 review](milestone-41-consistency-cleanup-review.md#owner-approval-a07), so saved settings match the app's terms:

| Section       | Version 1 name     | Version 2 name           |
| ------------- | ------------------ | ------------------------ |
| `keybindings` | `ai.activity.open` | `activities.open`        |
| `status_line` | `review_ready`     | `paragraph_review_ready` |

## Interview decisions (2026-11-30)

- **Q1 - When:** at startup. Rejected: on the next save, and after a confirmation.
- **Q2 - Notice:** a Global Message. Rejected: a notice only in Settings, and no success notice.
- **Q3 - Returning files:** convert a version 1 file every time one returns, with a new backup and message. Removing this code later needs the owner's approval. Q8 limits the original answer, "convert old names every time", to version 1 files.
- **Q4 - Both shortcut names in a version 1 file:** the new name wins. The old entry stays only in the backup.
- **Q5 - Proof:** automated tests, the gate and a check of the new app. No older app is built, so older-app behavior and undo in a real older app are an accepted gap. The owner chose this before choosing schema 2 (Q6), and it has not changed.
- **Q6 - Schema:** move to version 2. An older app ignores every setting and makes the file read-only. The agent recommended staying on version 1.
- **Q7 - Which files:** convert every valid version 1 file, even if no name changes. A missing file is not created for the migration. New files are saved as version 2.
- **Q8 - Old names in a version 2 file:** don't convert them. An old shortcut name is kept but inactive, with the existing "not a known action" issue. Status Line with the old name is kept but ignored, with the existing warning, and all three labels show.
- **Q9 - Invalid sections:** convert the file, but leave an invalid section unchanged and keep its warning. Never convert a file that is invalid as a whole.
- **Q10 - After a failed startup update:** use the converted settings for the session. The next save tries the backup and update again, together with that change. If the backup fails, nothing is saved. An uncertain result still needs a reload before another save.
- **Q11 - Backups:** keep them all and never delete one automatically. A failed attempt can leave an extra or incomplete backup.
- **Q12 - Messages:**
  - Updated (info): "Settings were updated to a new format. Older app versions can't use them. A private backup was kept."
  - Failed (warning): "Settings could not be updated to the new format. Your settings still work. The app will try again when you save a setting or reopen the app."
  - Uncertain (warning): "The settings update may not have completed. A private backup was kept."

## Approved details

The agent proposed these details, and the owner approved them with the plan:

- In a version 1 file, rename the Status Line key only if the section has exactly the three old keys with true/false values. Leave any other Status Line unchanged, including one with both names. Version 2 then checks it as usual: it uses a section with exactly the three new keys, and treats one with both names as invalid.
- Rename the shortcut only if `keybindings` is a valid section. Keep its value exactly as saved, even if a shortcut is invalid. Q4 applies even if the new name's value is invalid.
- If the new app has no Writing Language to use, its existing automatic save at startup counts as the next save in Q10. If the update failed, this save can retry it immediately. The app may then show the updated message without showing the failed one first.
- Recover in the new app creates a version 2 file and keeps its own backup. It is not a migration and shows no migration message.

## Scope

In scope: schema version 2; the two names everywhere they are used in code, tests and current docs; the migration; its messages and log records.

Out of scope: all other saved names; changes to visible labels, the default Shift+Command+A shortcut or the Settings layout; a migration framework, an undo button or backup cleanup; changes to older apps; the diary files, database and server config; dated records and `docs/archive/`.

## Older apps and undo

These statements come from reading the current code, not from running an older app:

- An older app treats the version 2 file as newer. It uses defaults for every setting, shows its newer-version warning and refuses ordinary saves. It doesn't set a Writing Language automatically, so AI runs that need one may be blocked.
- **Don't use Recover in an older app to undo the update.** It backs up the version 2 file, then replaces it with version 1 defaults. The new app would later convert those defaults. Your settings would be only in the backup. To get them back, quit every copy of the app, keep a copy of the current file, and restore the version 2 backup for the new app.
- To undo: quit every copy of the app. Keep a copy of the current settings file. Choose a complete version 1 backup from before the migration. Copy it over `user_settings.json` with mode 0600, then open the older app. Settings saved after that backup are lost. Opening the new app converts the file again.

## Completion checklist

- [x] A01. The owner approved this plan, including the details above, on 2026-11-30, before any code or data changes. Starting implementation needs a separate go-ahead.
- [x] A02. Tests show that startup converts every valid version 1 file to version 2, with either name, both or neither. All values and other sections are kept. The backup matches the original file exactly, with mode 0600. A second start changes nothing and makes no new backup. A missing file is not created, and the first save of a new file uses version 2.
- [x] A03. Tests cover both shortcut names, including an invalid new value and an empty (unbound) list; both Status Line names; a version 1 Status Line that already has the new keys; and each kind of invalid section. Invalid sections and unknown shortcuts keep their data and their warnings or issues. Old names in a version 2 file are not converted.
- [x] A04. Tests show that files that are invalid, oversized, unsafe or version 3 and later stay byte for byte the same at startup and get no migration backup. Version 3 and later stay read-only. Recover in the new app still makes its backup first, then writes version 2, with no migration message.
- [x] A05. Tests cover a failed backup, a file changed after it was read, and failures before and after the file is replaced. If the backup or write fails before replacement, the file is unchanged and the session uses the converted settings. If another program changed the file, its changes are kept. After replacement, the result is reported as uncertain and the settings are reloaded before another save. A leftover temporary file or backup does not block the next start.
- [x] A06. Tests show that after a failed startup update, the next save, including the automatic Writing Language save, makes a backup before writing version 2 with its change. If the backup fails, nothing is saved. Ordinary saves to a version 2 file make no backup. A returning version 1 file is converted again with a new backup. Restoring a version 1 backup brings back the original bytes, and the next start converts them again.
- [x] A07. Tests show the exact Q12 text and severity. The app shows each result it receives exactly once, including with React StrictMode, settings reloads and later saves. A second conversion in the same session shows its own message. No message appears when there is nothing to convert. Messages, logs and settings responses contain no file path, and logs contain no settings values.
- [x] A08. Both names are changed in Rust, TypeScript, tests and current docs. Old names remain only in the migration, tests of old data, docs that explain the change, and dated records. The "Review ready" label and the default shortcut are unchanged.
- [x] A09. In the new app, with a temporary HOME and made-up version 1 settings, check the version 2 file, backup, message, Status Line choice and a custom Activities shortcut. Reopen the app and check that nothing else changes. Use a second temporary HOME with default shortcuts to check that Shift+Command+A opens Activities. Ask the owner before typing real keystrokes. Confirm that the real settings file is unchanged, without recording its contents.
- [x] A10. Update [user settings](../architecture/user-settings.md), [keyboard shortcuts](../architecture/keyboard-shortcuts.md), [UX terms](../ux-terms.md), the [GUI design](../ux-gui.md), the [user guide](../user-guide.md) (including undo and the Recover warning), the phase plan, roadmap and changelog. Record the evidence and the Q5 gap here, and list any affected M64 evidence as outstanding.
- [x] A11. All seven lanes of `scripts/gate.sh` passed, and the owner approved the result on 2026-11-30.

## Evidence (2026-11-30)

Work is on the local branch `m43-saved-name-migration`, from `677744c`. Nothing is committed yet.

- **Baseline:** 31 Rust settings tests and 58 tests in four Vitest files passed.
- **Tests first:** with stubs only, the Rust tests compiled and 27 failed as expected. Before the TypeScript changes, 10 Vitest tests failed as expected.
- **After the changes (A02, A03, A05 to A08):** 46 Rust settings tests and 89 tests in seven Vitest files passed, including the docs and boundary tests. TypeScript and ESLint reported nothing. The old-name search found only uses that A08 allows.
- **A04:** startup protection and Recover tests passed. Recover writes version 2 after making an exact private backup and returns no migration result.
- **Size limit:** tests passed for migrating and saving a file that fits in compact JSON. A conversion exceeding 256 KiB even in compact JSON leaves the original file in place and reports a failed update.
- **A09:** the ordinary debug app ran with two temporary HOMEs, made-up settings and a separate test server. The owner approved both keystrokes.
  - Both files became version 2. Each had one exact backup with mode 0600. Reopening changed no files and showed no message.
  - The updated message appeared once, as info. Review ready was off, and Generate ready and Chat ready were on. Open Activities was listed as "Shift+Command+Y Modified".
  - Shift+Command+Y (custom) and Shift+Command+A (default) each opened Activities. The first run proved the keys and files, but its UI reader failed. The messages, Status Line and shortcut list were checked in later runs without keys.
  - The real settings file had the same digest after each run.
- **A11:** all seven lanes of `scripts/gate.sh` passed on 2026-11-30, including 117 diary-client tests and 596 Vitest tests. The first sandboxed run could not open loopback sockets for the bridge fixtures. The full rerun with loopback permission passed. The owner approved the result on 2026-11-30.
- **Gap (Q5):** no older app was run. Older-app behavior and undo in a real older app are unproven.
- **M64:** the affected checks are outstanding. See the [M64 evidence](milestone-64-release-evidence.md#p1-m43-evidence-impact-2026-11-30).
