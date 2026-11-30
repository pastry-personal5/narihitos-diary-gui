# User settings storage

Status: Active

This contract defines persistent, GUI-editable user settings. They are stored apart from the private server config (`config/global_config.yaml`), which stays read-only from the GUI and holds paths, sources, agents and credentials.

## Separation from config

|           | Server config                                               | User settings                                                                                                                                                                              |
| --------- | ----------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| File      | `--config PATH`, conventionally `config/global_config.yaml` | `user_settings.json`                                                                                                                                                                       |
| Location  | Chosen by the owner at server launch                        | Tauri app config directory for the app identifier (`~/Library/Application Support/<identifier>/`), never inside `entries_root`, `runtime_root`, sources, exports or the config's directory |
| Owner     | Server, loaded at launch, explicit `reload_settings`        | Tauri client bridge                                                                                                                                                                        |
| Edited by | Owner in a text editor                                      | The user in Settings                                                                                                                                                                       |
| Content   | Paths, sources, profiles, credentials                       | User preferences: key bindings, AI writing language, generation count, status-line visibility and per-profile progress display                                                             |

User settings never hold credentials, tokens, paths, source or agent profiles, or diary content, and the server neither reads nor writes their file. The chosen writing locale is sent as validated request data for each AI run. Because settings are per-user and per-machine, they are not part of the workspace and are not exported or synced.

## File format and lifecycle

Strict JSON, at most 256 KiB, duplicate and unknown top-level keys rejected:

```json
{
  "schema_version": 2,
  "keybindings": { "palette.open": ["Shift+Command+P"] },
  "writing": { "locale": "en-US" },
  "generation": { "count": 3 },
  "status_line": {
    "generate_ready": true,
    "paragraph_review_ready": true,
    "chat_ready": true
  },
  "agent_progress": { "personal": true }
}
```

Each feature owns one top-level section with its own validation. Key bindings store only deviations from built-in defaults, so new defaults reach existing users. `keybindings` is defined in [keyboard shortcuts](keyboard-shortcuts.md#storage-and-api). `writing.locale` is a validated, canonical BCP-47 language tag chosen in Settings and persisted across sessions; `en-US` above is an example, not a fixed default. If no writing preference exists in a valid/missing settings file, initialize it from the Mac's preferred language and persist it with the same guarded section-write protocol before the first AI run. If the language cannot be resolved or settings cannot safely be initialized, show the actual error and require a valid saved choice; never overwrite an invalid/newer file to install a default. A valid saved choice is not inferred again from diary text, timezone or future system-language changes. Logging retention is fixed and is not a user setting.

- **Startup:** the bridge loads once. A missing file means defaults. Malformed JSON, duplicate keys, unknown top-level keys or excess size makes the whole file invalid; defaults apply with a visible message. With a valid envelope, an invalid section degrades only that section and retains its raw data for preservation. A newer schema (version 3 or later) is read-only for the session: defaults and a message apply, and every update is rejected without touching it.
- **Write:** take one section plus `expected_settings_revision` (digest or the explicit missing-file revision), merge against the latest stored snapshot, validate and serialize in Rust. A changed file or stale section edit returns conflict rather than overwriting another window/process's preferences. Preserve untouched valid sections and invalid section payloads; replacing an invalid whole file requires a visible explicit recovery/reset action that preserves the original in a private backup first. Ordinary edits never silently erase unknown/newer data. Open without symlink traversal; write a temporary file in the same directory (0600), sync, atomically rename and sync the directory; the directory is created 0700. In-memory settings change only after confirmed publication. Failure before publication preserves the previous file. A post-rename sync failure is an uncertain write: read back/report it and reload before another save, rather than claiming the previous file necessarily survived. Coordinate participating client writers; uncoordinated external writes have the same race limitation as [managed files](domain-and-persistence.md#startup-and-external-changes).
- **Schema:** the current version is 2, and every save writes it. Version 1 is still read and is converted as described in [conversion from version 1](#conversion-from-version-1). Version 3 and later are read-only. Any other migration needs its own decision, and a backup copy first.
- **Logs:** log that a load or save happened and any error code, never section contents.

`generation.count` is an integer 1–5, default 3 when absent or invalid. Invalid section contents remain on disk when another section changes; only an explicit generation section update replaces them. The bridge snapshot exposes `generation_count`; Settings → Generation saves it through the guarded section update, and new Generate requests use that saved value. An admitted request retains its original count.

## Conversion from version 1

At startup, before the main window opens, the bridge converts every valid version 1 file to version 2, even if no name changes. It does the same each time a version 1 file returns. It never creates a missing file, and leaves invalid, oversized, unsafe and version 3 or later files as they are. The version 1 reader and conversion stay until the owner approves removing them.

- **Names:** In a valid `keybindings` section, `ai.activity.open` becomes `activities.open`, with its value kept exactly as saved. If both are saved, `activities.open` wins, even if its value is invalid, and the old entry stays only in the backup. `status_line` → `review_ready` becomes `paragraph_review_ready`, but only if the section has exactly the three version 1 keys with true/false values. Any other Status Line and all invalid sections stay unchanged and keep their warnings. Old names in a version 2 file are not converted.
- **Size limit:** Settings writes use compact JSON if indentation would put the file over 256 KiB. If the converted settings exceed 256 KiB even in compact JSON, the migration fails before creating a backup and the original file stays in place.
- **Order:** build and size-check the new file, then back up the exact bytes read for conversion. Stage and sync the replacement, check the revision again, then rename. A changed revision returns `conflict` and preserves the other program's version. The backup is private (0600) and uses the same `user_settings.json.bak-<seconds>-<n>` name as Recover. Backups are kept indefinitely, and a failed attempt can leave an extra or incomplete one. Every save to a version 1 file follows these steps. Ordinary saves to a missing or version 2 file skip the backup. Recover makes its own backup.
- **Writer coordination:** migration, ordinary saves and Recover share an advisory lock on the private `user_settings.json.lock` file. The lock covers revision checks, staging, replacement and readback. A contending writer returns `conflict`. The app stages into `user_settings.json.v2.tmp` to keep its replacement separate from older apps' staged files. A concurrent editor or older app that ignores the lock can still race with the final rename. After a conflict or uncertain result, the WebView reloads the settings before subsequent edits, including after Recover.
- **Failure:** if the startup conversion fails, the session uses the converted settings. The next save, including the automatic Writing Language save, tries the backup and conversion again together with its change. If the backup fails, nothing is saved. An uncertain result needs a reload before another save. A failure never stops the app from opening.
- **Result:** the snapshot's optional `migration` is `{id, outcome}`, where `outcome` is `updated`, `failed` or `uncertain`. Each startup result gets a higher `id`, and so does each later save that converts the file or is uncertain while converting it. Other save errors keep their usual handling. The latest result lasts for the session, including reloads, and is never saved to disk. The app shows each result it receives once in Global Messages:

| Outcome     | Severity | Message                                                                                                                                      |
| ----------- | -------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| `updated`   | info     | Settings were updated to a new format. Older app versions can't use them. A private backup was kept.                                         |
| `failed`    | warning  | Settings could not be updated to the new format. Your settings still work. The app will try again when you save a setting or reopen the app. |
| `uncertain` | warning  | The settings update may not have completed. A private backup was kept.                                                                       |

Startup conversion uses the existing settings saved/failed log events, without paths or settings values. Nothing is logged if there is nothing to convert. To undo the conversion, see the [user guide](../user-guide.md#settings-format-update).

## Commands

Client-only Tauri commands, not forwarded to the server: `get_user_settings` returns the validated effective snapshot, settings revision, read-only status and load warnings; `update_user_settings` takes one section and its expected revision and returns the new snapshot/revision. The WebView never receives the file path or filesystem access. These are distinct from `get_settings`/`reload_settings`, which concern the redacted server config. The command manifest and capability grants cover exactly these commands. Recovery/reset is an explicit mode of the typed update, never an arbitrary file operation.

Typed update contract: `update_user_settings(section, value, expected_revision, recover)` with sections `writing` (a tag), `writing_init` (the system's preferred tags; fills only an absent choice) `keybindings`, `generation` (`{count}`), `status_line` (the three visibility booleans below), and `agent_progress` (the alias-to-boolean map below); `recover: true` backs the original up (0600, `user_settings.json.bak-<seconds>-<n>`) and installs defaults. Error codes: `conflict`, `read_only`, `file_invalid`, `invalid_input`, `language_unresolved`, `uncertain`, `unavailable`. A settings directory that exists with another mode is `location_unsafe` and read-only. `reload_settings` also reports `restart_required`, `rejected` and `busy` outcomes with coarse area/code issues.

## Required evidence

Synthetic tests with a temporary directory: missing, corrupt, oversized, duplicate-key and newer-schema files fall back with a message and no implicit overwrite; newer-schema updates are rejected; bad sections preserve other data; explicit recovery retains the original backup; version 1 files are converted only after an exact backup, and a failed, conflicting or uncertain conversion keeps the settings and reports its result; interrupted writes before/after rename report the correct outcome; concurrent/stale edits conflict; symlink swaps and modes 0600/0700; location is outside the config and workspace roots; no token or path appears in the snapshot sent to the WebView. Restart persistence of an edited binding and writing language is checked in the packaged app.

## Status line indicators

Settings → Status Line precedes Keyboard Shortcuts (last); Server is first. The
client-owned `status_line` section has exactly three boolean keys:
`generate_ready`, `paragraph_review_ready`, `chat_ready`, each defaulting to true when the
section is absent or invalid. Each controls its ready label in the footer; labels
appear only when the corresponding action is eligible. Review means
Paragraph Review. Operational AI activity remains visible.
The snapshot exposes `status_line`; guarded updates use section `status_line` and
the same three-key object. Invalid sections warn and remain preserved until an
explicit update of that section.

Status line styling uses foreground colors only: green Generate readiness, violet
Review readiness and cyan Chat readiness. AI activity text is amber while active,
cyan for unread results, rose when unavailable and slate when idle. Labels continue to communicate state independently of color.

Status line items align from the left, retain a 16px gap and wrap on narrow windows.

## AI Agent progress messages

Settings → AI Agents provides **Show progress using Global Messages** for each
profile. The client-owned `agent_progress` section maps profile aliases to
booleans (at most 512 entries; aliases use the configured 1–64 ASCII alphanumeric,
underscore or hyphen grammar). Missing aliases default to true, including new
profiles. This section stores display preferences only, not profile configuration.
The snapshot exposes `agent_progress`; the guarded `agent_progress` update
replaces this section and preserves other sections. Invalid sections fall back to
an empty map with a warning and remain untouched by unrelated edits.

Preferences survive restart and apply independently of Chat/Generation profile
selection. Editing is disabled until settings load, during a preference save and
when settings are read-only or need recovery. Failed/conflicting writes use the
existing settings error and reload behavior. Progress waits for settings to load
so a saved disabled profile cannot emit messages during startup.
