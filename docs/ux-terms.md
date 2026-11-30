# UX terms

Status: Active

The canonical names for what users see, and the matching names in code. Use them in UI text, accessible names, docs and code. Behavior is defined in [UX GUI](ux-gui.md), and the window layout in [UX information architecture](ux-information-architecture.md).

## Using these terms

- Use the visible term exactly, including in accessible names and tooltips. Ordinary action verbs such as Save, Generate, Export, Accept and Reject are fine for commands.
- **Code name** is the concept's name in code. Use the casing the language needs: `candidateReview`, `CandidateReview`, `candidate_review` or `candidate-review`. A dash means the term is only a label, so code does not need a name for it.
- Named regions, features, Settings categories and toolbar actions use Title Case, such as Tabbed Editor and Paragraph Review. Other parts, controls and cards use sentence case, such as Editor tab and Candidate review. Keep the capitals of any named feature within them, as in Paragraph Review profile.
- Don't say just "tab". Say **Explorer tab** (Date, Snippet, Draft, Entry or Illustrated) or **Editor tab**. Don't say just "review" where it could mean either Paragraph Review or Candidate review.
- Saved names, such as action IDs and settings keys, can differ from the terms. Code can also keep the technical names [below](#technical-names).

## Diary content

| Visible term      | Code name     | Meaning                                                                                                                                                        |
| ----------------- | ------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Authentic         | `authentic`   | The one saved diary file for a date. Use "Authentic diary" when a sentence needs a noun.                                                                       |
| Draft, Entry      | -             | Names for Explorer tabs and editor views of the same Authentic diary. They are not separate files, so don't use either as the name of the saved file.          |
| Candidate         | `candidate`   | A temporary AI suggestion for a whole diary, shown in a read-only Editor tab                                                                                   |
| Style label       | -             | A few words naming the writing style requested for a Candidate, such as concise or chronological                                                               |
| Style description | -             | A short explanation of how the prompt asks the AI Agent to write in that style                                                                                 |
| Illustrated diary | `illustrated` | A separate version of a date's diary with rewritten text and generated photos. Once published, its content is read-only and is replaced or deleted as a whole. |
| Photo candidate   | -             | One generated photo for a slot in an Illustrated diary. This is not the same as a Candidate.                                                                   |
| Snippet           | `source`      | A source recording or note used as diary material. Code calls it a source because it belongs to the app that made it.                                          |
| Create Empty      | `createEmpty` | Action that creates an empty Authentic diary for a date that has none                                                                                          |

### Candidate style terms

Style label and Style description describe the requested style, not the Candidate's subject or a summary of it. Don't call them a title, tagline or request summary. For example: (**reflective**, **dwell on feelings and thoughts the facts imply, without adding events.**)

## Reviews

These are separate features. Their names, code and saved results are separate too.

| Visible term     | Code name         | Meaning                                                                                                                            |
| ---------------- | ----------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| Paragraph Review | `paragraphReview` | AI suggestion for the paragraph at the caret, shown below it. An accepted suggestion is a normal, undoable edit that is autosaved. |
| Candidate review | `candidateReview` | Reviews a Candidate against the saved Authentic diary, one paragraph or Markdown block at a time. Each accepted change is saved.   |
| Review candidate | -                 | Button that starts Candidate review                                                                                                |
| Review controls  | `reviewControls`  | Candidate review status and the End review button. Each change has its own Accept and Reject buttons in the editor.                |

"Review ready" on the Status line means that Paragraph Review is available.

## Windows and regions

| Visible term        | Code name          | Meaning                                                                                                                       |
| ------------------- | ------------------ | ----------------------------------------------------------------------------------------------------------------------------- |
| Standard Layout     | `standardLayout`   | The arrangement of the main window                                                                                            |
| Main Toolbar Strip  | `mainToolbarStrip` | The app title and icon buttons across the top of the main window                                                              |
| Main Content        | `mainContent`      | The area below the Main Toolbar Strip: Icon Bar, Explorer, editor column and AI column                                        |
| Icon Bar            | `iconBar`          | Strip of icon buttons on the left, including Settings                                                                         |
| Explorer            | `explorer`         | Left pane with the five Explorer tabs                                                                                         |
| Date tab            | -                  | Explorer tab for choosing the date                                                                                            |
| Snippet tab         | -                  | Explorer tab for snippets and choosing which to include in generation                                                         |
| Draft tab           | -                  | Explorer tab with the selected date's Authentic diary and Candidates                                                          |
| Entry tab           | -                  | Explorer tab listing the dates with a saved Authentic diary                                                                   |
| Illustrated tab     | -                  | Explorer tab listing published Illustrated diaries and open sets of photo candidates                                          |
| Tabbed Editor       | `tabbedEditor`     | Pane with the Editor tabs                                                                                                     |
| Editor tab          | -                  | One open snippet, Authentic diary, Candidate or Illustrated diary                                                             |
| Global Messages     | `globalMessages`   | Pane below the Tabbed Editor with notices for the user. Each message is info, warning or error.                               |
| Pane separator      | `paneSeparator`    | Boundary between panes that can be moved by pointer or keyboard                                                               |
| AI Chat             | `aiChat`           | Conversation in the AI column                                                                                                 |
| AI Chat context     | -                  | Box in the AI Chat composer naming the document sent with the next message, or No document                                    |
| Command palette     | `commandPalette`   | Search overlay for running commands                                                                                           |
| Activities          | `activities`       | Window listing background jobs and their results. If it cannot open its own window, it appears as a panel in the main window. |
| Task details        | -                  | Modal overlay in Activities with the full text of a job row. For a finished job, it is called Completed task details.         |
| Trash Recovery      | `trashRecovery`    | Modal dialog for checking and finishing moves to Trash                                                                        |
| Confirmation dialog | -                  | Modal dialog that asks before a risky action, such as a move to Trash or a deletion                                           |
| Export preview      | `exportPreview`    | Preview shown before an export replaces a copy that was changed elsewhere                                                     |
| Status line         | `statusLine`       | Footer with background activity, unread results and optional readiness labels                                                 |
| Settings            | `settings`         | Page that replaces Main Content and shows the [Settings categories](#settings-categories-and-cards)                           |

## Status and controls

| Visible term       | Code name | Meaning                                                                                           |
| ------------------ | --------- | ------------------------------------------------------------------------------------------------- |
| Save status        | -         | Whether edits are unsaved, saving, saved, failed or in conflict                                   |
| Metadata warning   | -         | Warning on a snippet about its format, availability or timestamp                                  |
| Snippet checkbox   | -         | Chooses whether a snippet is included in generation. It is separate from which snippet has focus. |
| Completion message | -         | Message in Global Messages saying that a job has finished                                         |
| Results badge      | -         | Marks results that have not been seen yet                                                         |
| Queued             | -         | Waiting for its turn in a lane                                                                    |
| Pick               | -         | Chooses one photo candidate for a slot                                                            |
| Re-roll            | -         | Adds more photo candidates to a slot                                                              |

Illustrated diary actions are **Create Illustrated Diary**, **Publish Illustrated diary**, **Discard candidates**, **Delete Illustrated diary** and **Upload Illustrated Diary to Notion**.

## AI terminology

Use **AI Agents** for all configured AI providers and for their Settings category, and **AI Agent** for one of them. Don't call them "assistants" or "AI assistants" in the app. In AI Chat, replies are labelled **AI Agent**, or **AI Agent (provisional)** while they are still arriving.

Activities was once called AI Activities. Don't use the old name outside dated records.

## Trash Recovery controls

Use these exact names. Their behavior is defined in the [Trash Recovery contract](ux-gui.md#trash-recovery).

| Visible term            | Meaning                                                                          |
| ----------------------- | -------------------------------------------------------------------------------- |
| Current situation       | Section showing the connection, the check for unfinished moves and what it found |
| Move to Trash           | List of saved moves within Current situation                                     |
| Check unfinished moves  | Looks for unfinished moves without moving any files                              |
| Next unfinished moves   | Loads the next page of unfinished moves                                          |
| Inspect                 | Opens the result for each file in a saved move                                   |
| Check again             | Tries a failed check of a saved result again                                     |
| Check saved result      | Refreshes the move shown in the result dialog                                    |
| Preview remaining files | Gets a new preview before the user confirms moving the remaining files           |
| Dismiss                 | Removes a completed move from the list. It does not restore any files.           |
| Close Trash Recovery    | Accessible name and tooltip of the Close button at the top right                 |

"No unfinished moves." is a message shown when the list is empty, not an action.

## Settings categories and cards

The **Settings sidebar** lists these categories in this order. **Go back** returns to the main view. Each category contains its own controls, usually in **Settings cards**.

| Category           | Contents                                                                                           |
| ------------------ | -------------------------------------------------------------------------------------------------- |
| Server             | Connection status, Connect, and the Server card with configuration status and Reload configuration |
| Status             | Advanced card. This is the first page shown when Settings opens.                                   |
| Sources            | Sources card, and the Server configuration card with Reveal configuration folder in Finder         |
| AI Agents          | Chat profile, Generation profile, Paragraph Review profile, Agent profiles and Image engines cards |
| Writing Language   | Language used for AI writing                                                                       |
| Generation         | Candidates per generation                                                                          |
| Status Line        | Which readiness labels appear on the Status line: Generate ready, Review ready and Chat ready      |
| Keyboard Shortcuts | Table for viewing and editing shortcuts                                                            |

"Status Line" is the Settings category; "Status line" is the footer it controls.

| Visible term             | Code name      | Meaning                                                                                                            |
| ------------------------ | -------------- | ------------------------------------------------------------------------------------------------------------------ |
| Connection status        | -              | Whether the app is connected to its local server                                                                   |
| Advanced                 | -              | Card listing what currently blocks AI Chat, Generate or saving                                                     |
| Profile selector         | -              | Control in a profile card for choosing the profile to use                                                          |
| Chat profile             | -              | Profile used by AI Chat                                                                                            |
| Generation profile       | -              | Profile used by Generate and Create Illustrated Diary. The Generation category sets how many Candidates to create. |
| Paragraph Review profile | -              | Profile used by Paragraph Review                                                                                   |
| Agent profiles           | -              | Card with the Profile table                                                                                        |
| Profile table            | `profileTable` | Configured profiles, their status and a Check button for each                                                      |
| Image engines            | `imageEngines` | Image engines, their readiness and Check                                                                           |

## Technical names

These names in code and APIs are correct even though they differ from the visible terms.

| Technical name           | Meaning                                                              | Visible term                    |
| ------------------------ | -------------------------------------------------------------------- | ------------------------------- |
| `agent` lane             | Queue for AI Chat, Paragraph Review, generation and Illustrated text | AI tag in Activities            |
| `image` lane             | Queue for generating photos                                          | Image tag in Activities         |
| `assistant`              | Role of a reply in the chat data                                     | AI Agent                        |
| `locale`                 | Language code sent with an AI request                                | Writing Language                |
| `profile`, `alias`       | A configured AI Agent and its configured name                        | Profile cards and Profile table |
| `source`                 | The file and app a snippet comes from                                | Snippet                         |
| `activities.open`        | Saved ID of the action that opens Activities                         | Open Activities                 |
| `paragraph_review_ready` | Saved setting for showing the Review ready label                     | Review ready                    |
