# User guide

Status: Active

Practical guidance for using Narihito's Diary, including setup, everyday
workflows, recovery and current limitations. The root [README](../README.md)
is a short product introduction.

The app runs a separately launched Rust server and Tauri client, with saved Authentic editing, Create Empty, autosave, Settings, a transient AI Chat, generated Candidates, Paragraph Review and Candidate review. iCloud export is available when an iCloud folder is configured; Notion export is available when a shared Notion token and a root for the required diary kind are configured. Setup and independent launch commands are in the [contribution guide](contribution-guide.md#setup-and-development). Feature delivery follows the [roadmap](roadmap.md).

Open **Settings → Server** to see the connection status or use **Connect**. Automatic connection and reconnection run in the background. Configuration reload is in **Settings → Server**, source diagnostics are in **Settings → Sources**, and profile diagnostics are in **Settings → AI Agents**.

The Explorer opens 440 px wide. Drag its right divider to resize it, or focus the divider and use the Left and Right arrow keys.

The Explorer tabs are in one row. In the Date tab, the Calendar shows each date under its weekday. Use the arrow keys to move between dates, then press Enter to select one. The Entry and Illustrated tabs group diaries by year and show months as `01` through `12`. On your first visit to each tab, it opens the current month if it has diaries. Expand another year or month to find a different day.

Read-only Ayumi/Narihito date imports and timestamp-resolution choices are available through the server and typed bridge commands. Imports search source trees within shared scan limits and warn about misplaced timestamped files, including files outside the expected date directories. Listing pages stay fixed across file changes and server restarts; import again to refresh sources or apply timestamp choices. Narihito mobile recording snippets (schema 1) and manual text-only snippets (schema 2) can be saved from their Editor tab (explicit Save only; the title is left unchanged; Ayumi sources stay read-only). Verified against the mobile app's own file format on this Mac, not against the phone app or iCloud. See the [P1-M10 acceptance record](archive/milestones/p1-m10/milestone-10-civil-date-imports-overview.md) and [snapshot hardening evidence](archive/milestones/p1-m10/milestone-10-import-hardening-overview.md).

AI profiles run through the vendored `alt-ai` 2.0.0 package. Codex requires `codex-cli` **0.172.0 or newer**. Generate candidate and Illustrated are qualified only on 0.172.0 with the `gpt-5.6-luna` pin, and other versions report them as unavailable. Codex Chat and its readiness check use `gpt-6.1-terra`, so that model must be available to the profile’s account. Codex and Claude Code (`claude-sonnet-4-6`) both run at medium effort. Claude Code Chat runs on the installed CLI. Generate candidate, Illustrated and any prompt containing `@`, such as an email address, need Claude Code **2.1.334** exactly. Set the profile's `executable` to that build, for example `~/.local/share/claude/versions/2.1.334`. Qwen Code needs the qualified literal-input build `0.28.4-alt-ai-literal.1`, selected through the profile's `executable`. A stock Qwen CLI shows an unsupported version. After updating a CLI, use Settings → AI Agents → Check for version and sign-in status, then try a chat or generation to verify inference.

Supported AI profiles are Codex, Claude Code, Qwen Code, and Apple's on-device Foundation Models. AI Chat is enabled: pick a ready Chat profile in Settings → AI Agents and send messages; each message carries the active source or Authentic buffer (including unsaved edits, shown as a context chip); while a Candidate tab is active, the Authentic buffer supplies context, the reply streams in as provisional text and Cancel stops it. The conversation is kept only in memory for the session. Settings → AI Agents shows provider-specific availability and supported-version or sign-in issues where detectable (Check runs no AI). To generate, include eligible snippets in the Explorer, select a Generation profile in Settings → AI Agents (readiness is checked in the background), then use Generate. Dirty selected sources require Save, Exclude or Cancel; pending Authentic edits are saved first. Settings → Generation saves the candidate count (1–5, default 3). Prompt templates live in [assets/prompts/](../assets/prompts/README.md).

**Activities** in the Main Toolbar Strip (or Shift+Command+A) opens a separate window, which you can move, resize,
minimize and maximize like the main window, showing every
background job across dates in three cards: Happening now, Queued and Finished. Each row is tagged
with its lane: AI (AI Chat, generation, Paragraph Review and Illustrated text), Image (Illustrated
photos), Export or Import. Queued jobs show
their place in line. Cancel stops a queued or running job; Open goes to its date, AI Chat or the
Export dialog (use it to confirm a paused export or resolve an unknown outcome). View results
navigates explicitly through the usual save guards; Dismiss removes a finished row and keeps its
results. Job outcomes, including export and import results, appear once in Global Messages.
Temporary connection loss marks activity stale. Reconnecting within the same live
lease discovers retained work without generating again; a server restart or expired
lease loses transient results. Packaged macOS recovery and responsiveness evidence
is still pending.

Writing language is selected in Settings, initially uses the Mac's preferred language, and is remembered across sessions. Generation requires selected snippets and continues for its original date when you navigate away. Candidate Editor tabs show provisional text until validation, stay read-only, and are kept only for the live session. The Draft tab lists their styles with Info and Open in Tabbed Editor actions. Cancel keeps completed candidates; Discard results frees their transient storage. Changing the saved Authentic diary marks older candidates stale, so you need to generate again before Candidate review. Use **Review candidate** on a finished candidate to start Candidate review against the saved Authentic diary, paragraph by paragraph: removed text is struck through in red, added text appears in green, and each change has Accept and Reject buttons. Accepting saves that paragraph at once; rejecting writes nothing; editing the Authentic diary is paused until you choose **End review** (changing the date or regenerating ends it). If the Authentic diary changes elsewhere, the remaining suggestions are dropped, accepted text stays, and you regenerate to review again. **Create Empty** saves an empty Authentic diary for the selected date, including without snippets.

Press Shift+Command+P (or use the toolbar) for the command palette; Command+S saves the active Authentic file or explicitly saves a supported Narihito source. Shortcuts are editable in Settings → Keyboard Shortcuts, and the palette lists commands with their availability. Type to search and order recommendations, use arrows and Enter to choose, or click a command. The toolbar button toggles the palette; Escape closes it and restores focus. Unavailable commands explain why they cannot run. To move a supported Narihito snippet and its owned audio to macOS Trash, use Trash in the Explorer or command palette, review the exact files and confirm. Use Trash Recovery in the Main Toolbar Strip to inspect saved results, check unfinished moves and review guidance for partial or uncertain outcomes. Inspect opens the file results and offers a fresh confirmation for safe partial retries; closing the result returns to Trash Recovery. The spacious dialog has a top-right Close button and supports Escape. Directories stay in place; the mobile producer can show an empty recovery row for a retained assets directory. Text-only manual snippets have no related audio and their Trash action remains unavailable. Ayumi source saves remain unavailable. Export in the toolbar saves pending Authentic edits first, then writes the acknowledged entry to `YYYY/MM/YYYY-MM-DD.md` under the configured iCloud folder, asks before replacing a file changed outside the app, and lets you resolve an export whose outcome is unknown. Retained exports can be resumed after reload; confirmation dialogs identify their original entry date. Toolbar and Explorer controls use app-owned bitmap icons with accessible names and tooltips; other controls use SF Symbols where supported.

The [background AI experience](architecture/ai-job-experience.md) keeps editing available with visible progress, cancellation and in-app completion feedback.

## Interface and feedback

The app connects to its separately launched server automatically; **Settings →
Server** shows connection status and offers **Connect** and **Reload
configuration**. Failed connections retry promptly, and returning to the app or
recovering network access prompts another attempt. **Settings → Sources** lists
configured sources and can reveal the active server configuration folder in
Finder.

The Main Toolbar Strip provides **Activities**, **Trash Recovery** and the
command palette. Activities lets you inspect or cancel work without stopping
it when the window closes; Trash Recovery explains and records interrupted
moves. The command palette shows shortcut hints and unavailable reasons; use
arrow keys and Enter, click a command, or press Escape to close it. Pane
dividers can be dragged or resized with arrow keys. Controls provide tooltips
and accessible names.

Global Messages show save, preparation, warning and recovery information. For a
profile with **Show progress using Global Messages** enabled (the default),
Generate, AI Chat and Paragraph Review also report ongoing request and response stages every
two seconds. Completion, warnings and errors remain visible when it is off.

In AI Chat, Enter sends, Shift+Enter inserts a line break, and `/clear` starts a
fresh in-memory conversation after the active response finishes or is cancelled.
Replies are labeled **AI Agent** while complete and **AI Agent (provisional)**
while streaming. Chat context is shown before sending and is not retained after
the session ends.

Settings → Server holds configuration status and Reload configuration. Settings → Sources lists configured sources and reveals the active server configuration folder in macOS Finder. Settings → AI Agents holds the Agent profiles table and separate Chat, Generation and Paragraph Review profile cards. Profile choices apply to new AI runs. Each profile has a **Show progress using Global Messages** checkbox, on by default and remembered after restart. Enabled profiles report ongoing job and request/response turn stages every two seconds. Turn it off to stop periodic progress; completion, warnings and errors still appear.

Activities opens at the top-left of the usable area of the display showing the main window. Happening now, Queued and Finished each scroll independently. Finished opens at the newest completion and follows new completions while you are at the bottom. Scroll up to browse history and return to the bottom to resume following. In a short window, scroll over a heading or between lists to reach the other groups. The top-right Close button stays visible, and Escape also closes the window. Closing Activities keeps work running, and the bottom status line shows what is running or waiting. Use Reconnect when observations are out of date. Profile choices remain in Settings → AI Agents.

Generate, AI Chat and Paragraph Review report their current request/response stage in Global Messages every two seconds when the running profile’s progress toggle is on, including preparation and unchanged waits. Interrupted observations report status unavailable until refreshed. Completion, warnings and errors remain visible when progress is off.

## Settings format update

This version of the app saves settings in a new format (schema version 2). When it opens an older settings file, it keeps a private backup, updates the file and says so in Global Messages. Your choices stay the same. If the update fails, your settings still work, and the app tries again when you save a setting or reopen the app. It also updates an older file that comes back later, and makes a new backup each time.

Settings and backups are in `~/Library/Application Support/com.narihito.diary.gui/`. Backups are named `user_settings.json.bak-<seconds>-<n>`, where `<seconds>` is when the backup was made (Unix time). The app never deletes them. A failed attempt can leave an extra or incomplete backup, and Recover makes backups too.

Older app versions ignore every setting in the new format, use defaults and can't save ordinary changes. AI runs that need a Writing Language may be blocked there.

**Don't use Recover in an older app to undo the update.** Recover replaces your settings with that version's defaults, so your settings are only in the backup it makes. The new app later converts those defaults. To get your settings back:

1. Quit every copy of the app.
2. Keep a copy of the current `user_settings.json`.
3. Choose the backup Recover made. Open it in a text editor and check that it is complete and has `"schema_version": 2`.
4. Copy it over `user_settings.json`, set its mode to 0600 (`chmod 600`), then open the new app.

To undo the update and use an older app:

1. Quit every copy of the app.
2. Keep a copy of the current `user_settings.json`.
3. Choose a backup from before the update. Open it in a text editor and check that it is complete, ends with its closing `}`, and has `"schema_version": 1`.
4. Copy it over `user_settings.json`, set its mode to 0600 (`chmod 600`), then open the older app.

Settings saved after that backup are lost. Opening the new app updates the file again.

## Personal release layout and independent launch

Keep the standalone `diary-server`, `Narihito's Diary.app`,
`docs/third-party-notices.md` and the accompanying `assets/third-party` license
files in the installation folder. Use ordinary release artifacts qualified by the
[release ledger](phase-1/milestone-64-release-evidence.md); development and
fault-injection builds are separate test tooling.

Start the server in one shell using absolute paths:

```sh
"/absolute/Diary Install/diary-server" --config "/absolute/private/config.yaml"
```

To write that configuration file, copy the [example configuration](global_config_example.yaml)
to a private location, replace every placeholder and set its mode to 0600.

Start the client from a second shell, using the discovery file published by
that server under its configured private runtime directory:

```sh
"/absolute/Diary Install/Narihito's Diary.app/Contents/MacOS/diary-client" --connect "/absolute/private/runtime/WORKSPACE_KEY/discovery.json"
```

Use real paths without symlink components. Keep configuration and runtime
credentials private; do not copy a discovery token between installations.
The client does not start or own the server. Closing the client waits for
save/session cleanup; stop the server separately with Ctrl+C after the client
has finished. Resolve failed or uncertain saves before closing; retry preserves
the operation identity so an acknowledged write is not repeated. On recovery,
use the displayed saved state and recovery controls rather than deleting the
workspace ledger. AI results and chat are session memory and do not survive a
server restart. Missing AI tools disable their actions while editing remains
available. Local export read-back does not establish remote iCloud upload;
text-only snippet Trash remains unavailable.

## Local image engine configuration

The optional private YAML `image_engines` map configures local PNG generators. See the [configuration and command contract](architecture/image-engines.md). Settings > AI Agents > Image engines shows configured engines and their effective Illustrated selection. Readiness is checked automatically in the background on connection and when opening AI Agents. Problems appear in Global Messages. Use Check to retry a prerequisite check; it does not generate a photo. Engine selection, prompts and the photo cap remain in private server configuration, and Illustrated configuration changes need a server restart. Stopping the server with SIGTERM or Ctrl+C also stops its active image engines and waits for cleanup.

## Illustrated diaries

1. Save an Authentic diary for the working date. In Settings > AI Agents, choose a ready Generation profile and wait for the automatic image engine check to finish. Choose a Writing Language if it is unresolved.
2. Choose **Create Illustrated Diary** in the toolbar or Command palette. Pending Authentic saves finish before capture. The action’s tooltip explains why creation is unavailable.
3. Follow queued/running text preparation in **Activities**. AI Chat and Paragraph Review go ahead of waiting long jobs. Ordinary editing and autosave keep working.
4. When text is ready, the Illustrated tab opens if you are still on that day. Scroll down through the slots and across each photo row to review the candidates as they render. Pick one per slot, then choose **Publish Illustrated diary** at the top. **Discard candidates** is beside it, and each slot has a **Re-roll** button above its photos. The Explorer lists both open sets and published dates.
5. **Re-roll** adds more images for one slot with the same stored prompt and keeps earlier candidates. **Discard candidates** removes the set and cancels its remaining renders. Publish cancels unneeded renders and removes unpicked images.

Publish silently replaces the previous version only after every slot has a pick. Finished candidates survive app/server restarts; queued work does not. Re-roll resumes a short slot. A set blocks another creation for the same date until published or discarded. Source changes show a notice; publishing remains allowed. Defaults are three candidates per slot and three more per re-roll (`illustrated.candidates: 1–12`, restart to change); each slot holds at most 24 finished/pending candidates.

The viewer shows text and generated photos in order. Photos load as needed; an unavailable photo shows its description and Retry. A failed refresh keeps the previous text and releases its photos; reconnect or retry the refresh before loading them again. The viewer is read-only: no save or Paragraph Review. Use the separate selected-date Upload Illustrated Diary to Notion action for a published entry. AI Chat uses the working day’s open Authentic buffer when an Illustrated tab is active; if that buffer is closed, it shows No document. Reading links can be selected/copied; the viewer does not open them automatically.

To delete, open an Illustrated tab and choose **Delete Illustrated diary**. The dialog starts on Cancel. Confirm to remove the displayed Markdown and its photo directory; Authentic is kept. If the version changed, refresh and confirm the current version again. Close an Illustrated tab to release its loaded photos without deleting the saved diary. Closing stays available while a refresh is waiting for the server.

If admission is uncertain, use **Retry Illustrated admission**. It checks the original request identity; starting a new request is held until that outcome or a new server session is reconciled. No live AI or GPU call is needed for the repository’s synthetic smoke tests.

## Upload an Illustrated diary to Notion

Select the published diary's date and use **Upload Illustrated Diary to Notion** in the toolbar or command palette. Any editor tab may be active. Upload needs a connection, writable storage and a configured Illustrated Notion root; it needs no saved Authentic diary, open viewer, AI profile or image engine.

Private configuration uses `notion.token` with `notion.pages`, a nonempty list of `type: normal` and/or `type: illustrated` entries, each with `root_page_id`. The roots must be distinct. `normal` retains Authentic exports. Legacy `notion.root_page_id` is rejected with a migration message naming `notion.pages`; edit the private config explicitly using the [example](global_config_example.yaml), then restart the server. Reload does not replace active Notion adapters.

The upload contains rendered text and photos, with no prompts, seeds or front matter. Notion pages are ordered as `YYYY / YYYY-MM / YYYY-MM-DD (WED)`. Upload copies are JPEGs, exactly 480 pixels high with proportional width, quality 85 and white transparency background. Original PNGs and Markdown remain unchanged. Preparation is limited to 99 photos, 5 MiB per JPEG and 64 MiB total; invalid or oversized preparation stops before remote writes.

An unchanged upload performs no writes or photo uploads. Changed local content replaces the same day page and keeps its URL. The app reads and hashes hosted image bytes to detect replacements even when Notion's edit timestamp does not change. Externally changed, deleted or unowned destinations require a fresh confirmation. Duplicate/disordered dated pages or unsupported foreign blocks require repair in Notion before retrying.

Global Messages identify the captured date and upload steps. You may navigate while it runs; completion does not change your date or open Notion. **Stop upload** stops before another admitted request; it does not roll back created pages, uploaded files or partial content. New content is verified before old body blocks move to Notion trash. Replacement is not atomic, and an edit racing a Notion request cannot be prevented completely. Unknown outcomes retain their reservation until resolved; recovery observes without replaying writes. Confirmed abandonment stops tracking and does not undo remote effects. Deleting a local Illustrated diary never deletes its Notion page.
