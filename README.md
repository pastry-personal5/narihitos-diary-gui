# narihitos-diary-gui

> Three minutes for today. A diary for years.

<p align="center">
  <img src="src-tauri/icons/icon.png" alt="Narihito's Diary app icon" width="128" height="128">
</p>

Set aside three minutes for your day. Bring a recording or a few notes, let AI help with a draft, and make it yours. Narihito's Diary is your calm Mac workspace for turning everyday moments into something worth keeping.

## Start small. Keep your story.

The funny thing someone said. A small win. An ordinary afternoon you might otherwise forget. You already have something to write about.

![Hand-drawn diary ritual: bring a recording or note, find the words in a draft, then make it yours by editing a diary page. A looping arrow reads: A little today. More tomorrow.](docs/images/start-small-keep-your-story.png)

1. **Bring a moment.** Import a recording or a written snippet.
2. **Find the words.** Let AI help turn your material into a draft.
3. **Make it yours.** Review, edit and keep the words that feel right.

A few lines are enough. Come back tomorrow.

Your diary stays local-first, with export to iCloud or Notion when configured. AI offers suggestions; you choose what stays and where your writing goes.

## Main features

- Edit durable diary entries with autosave and recovery safeguards.
- Import recordings and text snippets, then draft from the material you select.
- Browse a weekday-aligned calendar, diary date trees with numbered months, and source material in a resizable Explorer that opens 440 px wide.
- Use configurable AI Agents for chat, draft generation and paragraph-level suggestions; accept or reject every proposed change.
- Follow every background job in **Activities** (Shift+Command+A): AI work, Illustrated photos, exports and imports, with queue positions, Cancel, Open and results. Each list scrolls independently, and Finished opens at the newest completion. Activities opens at the top-left of the usable area of the display showing the main window.
- Organize work by date, recover interrupted source moves, and export finished entries to iCloud or Notion when configured. Upload a published Illustrated diary to its own Notion day page with text and resized JPEG photos.

- [User guide](docs/user-guide.md): installation, workflows, recovery and current limits
- [Setup and development](docs/contribution-guide.md#setup-and-development)
- [Roadmap](docs/roadmap.md) and [all docs](docs/README.md)

Opening this version updates existing settings to schema version 2 and keeps a private backup. Older app versions use defaults with the new file. See the [settings update and restore instructions](docs/user-guide.md#settings-format-update).

## License

Apache-2.0. See [LICENSE](LICENSE) and the [third-party notices](docs/third-party-notices.md).

## Contributing

See [AGENTS.md](AGENTS.md) and the [contribution guide](docs/contribution-guide.md).

The server can create an **Illustrated diary** from a saved Authentic entry: AI Agent theme analysis and rewritten text plus one photo per resulting theme group, combining related groups to the configured cap (default four). The AI Agent is instructed to include every configured image prompt directive in each photo prompt. Complete versions are stored as Markdown and a photo directory, separately from Authentic. Text is written once, then three image candidates per slot render in an independent queue. Scroll through the larger photo previews, pick one image per slot, then use Publish at the top. Re-roll above each slot uses the stored prompt. Finished candidates survive restart; queued renders are dropped. Publication silently replaces the prior version; deletion requires confirmation. Use **Create Illustrated Diary** from the toolbar or Command palette, follow progress in Activities, and read the result in its own rendered, read-only tab. Failed viewer refreshes retain readable text and suspend photos until recovery; tabs can close during pending reads. The dedicated Illustrated Explorer tab lists saved versions; Settings > AI Agents checks image engine readiness automatically in the background and reports problems in Global Messages; Check retries a probe. Server shutdown also stops active image engines. The Krea 2 factory image size is 624 × 832 pixels (3:4 portrait), with no upscaling. See the [user guide](docs/user-guide.md#illustrated-diaries) and isolated [smoke procedure](docs/smoke-tests.md).

AI profiles run through the vendored `alt-ai` 2.0.0 package. Codex needs `codex-cli` **0.172.0 or newer**. Generate candidate and Illustrated are qualified only on 0.172.0 with the `gpt-5.6-luna` pin. Codex Chat uses `gpt-6.1-terra`. Claude Code Chat runs on the installed CLI. Generate candidate, Illustrated and any prompt containing `@`, such as an email address, need Claude Code **2.1.334** exactly, so set the profile's `executable` to that build. Qwen Code needs the qualified literal-input build `0.28.4-alt-ai-literal.1`, selected through the profile's `executable`. A stock Qwen CLI reports an unsupported version. See [AI profile guidance](docs/user-guide.md).
