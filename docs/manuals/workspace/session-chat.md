# Session Chat (`#chat-card`)

The **Session Chat** pane sits at the top of the center column and handles public roleplay, out-of-character table talk, private targeted whispers, mixed IC/OOC prompts, rich Markdown/LaTeX/Mermaid output, slash commands, and transcript exports.

![Session Chat with Mixed IC and OOC Callout & Dice Roll](../../assets/manuals/05_session_chat_mixed_ic_ooc.png)

---

## 1. Header Controls

| Button | ID | Action |
| :--- | :--- | :--- |
| **Export `.md`** | `#btn-export-chat-md` | Downloads the visibility-filtered chat & mechanics log as a Markdown file. |
| **Export `.json`** | `#btn-export-chat-json` | Downloads the visibility-filtered chat & mechanics log as structured JSON. |
| **Float** | `#btn-toggle-chat-float` | Detaches Session Chat into a draggable floating window (or docks it back). Drag the header bar (`#chat-drag-header`) or use keyboard arrows when focused. |
| **Collapse ▸** | `#btn-toggle-chat-drawer` | Collapses Session Chat to a vertical tab on the right edge (`#chat-drawer-rail`). |

*(Filter which message categories appear in `#chat-log` via [Settings → Chat](../settings-and-menu.md#32-chat-btn-menu-toggle-chat-settings).)*

---

## 2. Targeted Recipient Selector Bar

Above the chat log (`#recipient-checkboxes`):
- **`BROADCAST (All Participants)`** (`#recipient-cb-broadcast`): Checked by default so messages go publicly to everyone in the session.
- **Private Whispers**: Uncheck `BROADCAST` and check one or more specific participant(s) to send an encrypted/visibility-gated private whisper visible only to you and the selected recipients.

---

## 3. Markdown Composer & Channel Context (`#chat-input`)

- **Keyboard shortcuts**:
  - `Enter` — Send message
  - `Shift+Enter` — Insert a newline
  - `Up` / `Down` arrows — Cycle through your sent command/message history
- **Supported Markdown**: `**bold**`, `*italic*`, `` `inline code` ``, fenced code blocks, `- ` bullet lists, `> ` blockquotes, Markdown tables, `$...$` / `$$...$$` LaTeX math, and `mermaid` diagrams.

### Channel Context Toggles (`IN_CHARACTER`, `OUT_OF_CHARACTER`, `GM_NARRATION`)

Beside `#chat-input` are the channel toggle buttons:
- **In Character (`#btn-ctx-ic`)**: Roleplay actions and spoken character dialogue. Advances story turns and Scenario Director pacing in AI GM modes.
- **Out of Character (`#btn-ctx-ooc`)**: Table talk, rules questions, and meta-requests. Does **not** advance story time or Scenario Director beats.
- **GM Narration (`#btn-ctx-gm`)**: Shown for `GM` and `SOLO_GM` roles for formal scene narration.

### Mixing In-Character and Out-of-Character in One Prompt

You can combine IC and OOC inside a single message using Markdown callouts or fenced blocks:

- **Embed OOC inside an `IN_CHARACTER` message** (`> [!OOC]`, `> [!OUT_OF_CHARACTER]`, ```` ```ooc ````, or ```` ```out_of_character ````):
  ```markdown
  I slide behind the concrete pillar and check the stairwell lock.

  > [!OOC] Does hard cover give me a defensive bonus here?
  ```
- **Embed IC inside an `OUT_OF_CHARACTER` message** (`> [!IC]`, `> [!IN_CHARACTER]`, ```` ```ic ````, or ```` ```in_character ````; add a space after the fence tag for a custom header subtitle):
  ````markdown
  Burning 1 Tempo to close the gap first.

  ```ic Comms
  "Hold fire — two tangos behind the forklift."
  ```
  ````
- **Pure-override shortcut**: Sending *only* a `> [!OOC]` block (no outer text) while toggled to `IN_CHARACTER` routes as a pure OOC turn (and vice versa for an IC-only block sent while toggled to `OUT_OF_CHARACTER`).
- **Observer restriction**: `OBSERVER` participants may only send public OOC chat and cannot embed `> [!IC]` or ```` ```ic ```` blocks.

---

## 4. Slash Commands

Type any slash command directly into `#chat-input`:

| Command | Aliases | Syntax & Behavior |
| :--- | :--- | :--- |
| `/msg` | `/w`, `/whisper` | `/msg @recipient1 [@recipient2 ...] <message>` sends a private message; `/msg @broadcast <message>` broadcasts publicly to everyone. |
| `/roll` | `/r` | `/roll <count>d<sides>[e[(<thresh>)]][\|>stage...]` rolls dice through a pipe DSL:<br>• `/roll 2d10`, `/r d20`, or `/roll 2d10\|>sum` (sum dice)<br>• `/roll 4d10\|>hi(3)` or `/roll 5d20\|>3` (keep 3 highest)<br>• `/roll 6d6\|>lo(3)` (keep 3 lowest)<br>• `/roll 4d10\|>gte(8)` / `\|>lte(3)` (filter dice `>= 8` or `<= 3`)<br>• `/roll 3d6\|>sum\|>gte(11)` (pass/fail check on scalar sum)<br>• `/roll 4d10e\|>gte(8)` (explode on max face) or `/roll 4d10e(9)` (explode on `>= 9`) |
| `/help` | — | `/help`, `/help msg`, or `/help roll` prints inline command & mixed IC/OOC help locally. |
