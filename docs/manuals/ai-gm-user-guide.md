# Satya AI Game Master — User Guide & Session Persistence Walkthrough

> **Developer Architecture Reference**: This guide walks players, Solo Co-GMs, and Human GMs through how the AI GM behaves in play and what happens to your chat history and world state when you log out or restart servers. For the internal LangGraph/MCP design, schemas, and module boundaries, see [`ai-gm-agent-design.md`](../technical/ai-gm-agent-design.md).

---

## 1. How the AI GM Works (The Big Picture)

When you play Satya with an AI Game Master, **Satya owns and stores your conversation history locally** — not OpenAI, Google, Anthropic, or Ollama. Model providers act as stateless turn processors: on every turn, Satya loads your saved conversation and world state from local SQLite databases, sends them to the configured model, runs any game tools (dice, rules lookup, NPCs, maps, GM memory), and writes the updated conversation back to disk.

```mermaid
flowchart LR
    Browser["Browser (satya-web)\nChat, Dice & Tactical Map"] -->|"WebSocket / HTTP"| Sig["satya-signaling (:3000)\nAuth, Room Hub & Session Store"]
    Sig -->|"Saves Chat, Maps, Combat,\nPersistent Docs/Memories & NPCs"| UsersDB[("data/auth/users.db\n(SQLite)")]
    Sig -->|"Turn Event +\nVolatile BYOK Key (RAM only)"| AiGm["satya_ml.ai_gm.server (:8090)\nLangGraph AI GM Service"]
    AiGm -->|"Loads & Saves Full\nConversation Thread"| CkptDB[("data/ai_gm_checkpoints.sqlite\n(LangGraph Checkpointer)")]
    AiGm -->|"Stateless Turn Replay\n(History + Prompt + Tools)"| LLM["Local Ollama OR\nBYOK API (Gemini / OpenAI / Claude)"]
    AiGm -->|"Publishes Markdown Reply,\nRolls, Maps & Memories"| Sig
```

Because conversation threads live in `data/ai_gm_checkpoints.sqlite` (keyed by `session_id`) and session records live in `data/auth/users.db`:
- **Your conversation is continuous across turns, logouts, and server restarts**, as long as you rejoin the **same `session_id`**.
- **You can switch models or providers mid-session** (for example, starting with local Ollama and switching to Gemini or Claude later) without losing your story history.

---

## 2. Choosing a Table Mode

When creating a session in the Lobby (`#session-mode-select`), choose the topology that fits your table:

| Mode Value | UI Label | Your Role | How the AI GM Behaves |
| :--- | :--- | :--- | :--- |
| `TTRPG_SOLO_AI_GM` | **TTRPG Mode (Solo Player / Co-GM + AI GM)** | `SOLO_GM` | Designed for **solo play**. The AI GM runs the world, NPCs, and Scenario Director while you have access to solo Co-GM table controls plus an optional **Spoiler Shield** (`Spoiler Shield: ON/OFF` in the header bar) that hides GM-only NPC secrets, GM notes, hidden map tokens, and spoiler campaign lore while keeping table controls active. |
| `TTRPG_AI_GM` | **TTRPG Mode (AI GM + Players)** | `PLAYER` (or `OBSERVER`) | **Autonomous AI GM** for a group of players (no human GM). With **2+ human `PLAYER`s**, the **Party Turn Queue** (`party_turn_gate_node`) waits until every active player declares an action or sends `pass` / `hold` / `!resolve` before invoking the AI GM. In Combat Action Mode, it only waits for players tied at the lowest `next_action_tick`. |
| `TTRPG_GM_AI` | **TTRPG Mode (GM + AI + Players)** | `GM`, `PLAYER`, or `OBSERVER` | **Co-Pilot Assistant Mode**. The Human GM runs the table. The AI stays quiet during normal player chat and only wakes up when directly addressed (`@satya_ai_gm` or `/msg @satya_ai_gm ...`) or sent a `GM_ONLY` / private instruction, defaulting to private replies to the Human GM. |
| `TTRPG` | **TTRPG Mode (GM + Players)** | `GM`, `PLAYER`, or `OBSERVER` | Traditional human-run tabletop session with no AI GM in the roster. |

---

## 3. Step-by-Step Walkthrough: Start, Play, Log Out, Resume

### Step 1: Start the Two Local Services

In two terminals from the repository root:

```powershell
# Terminal 1: Web UI, WebRTC/WebSocket hub, Auth & SQLite Session Store (http://127.0.0.1:3000)
pixi run serve

# Terminal 2: LangGraph AI GM & AI Player FastAPI worker (http://127.0.0.1:8090)
pixi run serve-ai-gm
```

> [!TIP]
> If you are running exclusively on a cloud BYOK provider (such as Gemini, OpenAI, or Claude) and do not want `serve-ai-gm` to manage a local `ollama serve` subprocess, pass `--no-manage-ollama` when launching `python -m satya_ml.ai_gm.server`.

### Step 2: Log In & Create Your Session

1. Open `http://127.0.0.1:3000` and register or sign in with your Satya account (see [Getting Started & Lobby](./getting-started-and-lobby.md)).
2. In the Lobby, pick your **Mode** (for example, `TTRPG Mode (Solo Player / Co-GM + AI GM)` with role `Solo Player (Co-GM)`), enter a **Session Title** and **Session Password**, and optionally open **Advanced (Session ID, Visibility & AI GM)** to set a memorable custom **Session ID** and choose your **AI GM Provider**, **Model ID**, and optional **BYOK API key**.
3. If you supply a BYOK key, you can verify reachability and credentials at zero token cost via **Test AI GM Connection** in [Settings → AI GM (BYOK)](./settings-and-menu.md#33-ai-gm-byok-btn-menu-toggle-ai-gm-settings).

### Step 3: Chatting In-Character, Out-of-Character, or Both in One Prompt

![Mixed IC and OOC Message in Session Chat](../assets/manuals/05_session_chat_mixed_ic_ooc.png)

Use the channel toggle buttons beside the chat box (`#chat-input`; press `Shift+Enter` for newlines, `Enter` to send — full details in [Session Chat](./workspace/session-chat.md)):

- **`IN_CHARACTER` (IC)**: Declares what your character says or does in the scene. In `TTRPG_AI_GM` and `TTRPG_SOLO_AI_GM`, this drives scene resolution, NPC reactions, and Scenario Director pacing.
- **`OUT_OF_CHARACTER` (OOC)**: Asks table, lore, or rules questions without advancing story time or incrementing the Scenario Director turn counter. The AI GM responds on `OUT_OF_CHARACTER` (`ChannelContext::OutOfCharacter`).
- **Mixing IC and OOC in the same prompt**: You do **not** have to send two separate messages to act in-character and ask a rules/table question at the same time. Embed an opposite-channel block using either a callout (`> [!OOC]` / `> [!IC]`) or a fenced block (```` ```ooc ```` / ```` ```ic ````):

  - **Inside an `IN_CHARACTER` message, embed OOC:**
    ```markdown
    I swipe the cloned keycard and listen at the stairwell door.

    > [!OOC] Does my Stealth specialization apply here, or is it a straight Perception check?
    ```
    *(Or use ```` ```ooc ... ``` ````; aliases `[!OUT_OF_CHARACTER]` and ```` ```out_of_character ```` also work, case-insensitively.)*

  - **Inside an `OUT_OF_CHARACTER` message, embed IC:**
    ````markdown
    Quick table note — I'll burn 1 Tempo to move faster.

    ```ic Comms
    "Stay low, camera sweep in three seconds."
    ```
    ````
    *(Optional text after a space on a fenced header becomes a subtitle, e.g. `IN CHARACTER · Comms`; `[!IC]`, `[!IN_CHARACTER]`, and ```` ```in_character ```` also work.)*

  - **Pure-override shortcut:** If your toggle is on `IN_CHARACTER` and your message contains *only* a `> [!OOC]` / ```` ```ooc ```` block (no outer text), it routes as a pure OOC turn (and vice versa for an IC-only block sent while toggled to `OUT_OF_CHARACTER`).
  - **Observer guardrail:** `OBSERVER` participants may only send public OOC chat and cannot embed `> [!IC]` or ```` ```ic ```` blocks.

### Step 4: Pause, Log Out, and Resume Later

1. **Before logging out**, if you or the AI GM created any session notes or GM documents you definitely want kept for future sessions, make sure important notes are saved as **persistent** (`is_persistent = true`, which `upsert_gm_memory` and `load_campaign_npc` default to `True`).
2. **Log out** (or leave the session / stop the servers).
3. **To resume later** (even after rebooting your machine and restarting `pixi run serve` and `pixi run serve-ai-gm`):
   - Log back into your account at `http://127.0.0.1:3000`.
   - Rejoin or resume the **same Session ID** from your saved sessions.
   - If you are using **local Ollama**, your AI GM is ready immediately.
   - If you are using a **BYOK cloud API** (and no fallback key is set in the server environment), open **Hamburger Menu → Settings → AI GM (BYOK)** and re-enter your BYOK API key—your provider, model ID, persona, chat history, map, combat state, and persistent vault items are already restored.

---

## 4. How Chat History & Session State Are Saved

Satya persists session state across **two complementary SQLite stores**:

1. **Signaling / Session Store (`data/auth/users.db`, configured in [`config/storage.toml`](../../config/storage.toml))**
   - Managed by `crates/satya-session-store`.
   - Persists `saved_sessions` metadata (mode, host/owner, campaign tag, `active_map_json`, and non-secret `ai_provider_json` without any API key), `session_event_history` (every chat message and `2d20` mechanics event), `gm_documents`, `gm_memories`, `session_npcs`, character bindings, and the combat tracker (`CombatTrackerState`).
   - On every AI GM turn, `sync_session_context` fetches the live context from `GET /api/gm/sessions/:session_id/context` so the AI GM always sees up-to-date roster, map, combat clock, character sheets, GM memories, and NPCs.

2. **AI GM LangGraph Checkpointer (`data/ai_gm_checkpoints.sqlite`, plus `data/ai_player_checkpoints.sqlite` for AI Players)**
   - Managed by `SqliteCheckpointSaver` in [`src/satya_ml/checkpoint_store.py`](../../src/satya_ml/checkpoint_store.py) (overridable via `SATYA_AI_GM_CHECKPOINT_DB` / `SATYA_LANGGRAPH_CHECKPOINT_DB`; only `pytest` runs or explicit `:memory:` settings avoid disk persistence).
   - Stores the full LangGraph `AiGmSessionState` keyed by `thread_id = session_id`: the `messages` conversation history, `current_scene`, `combat_active`, `combat_tick_clock`, `active_npcs`, `active_map`, `world_ledger`, `scenario_director` progress (`turns_since_last_beat`, `completed_beats`, `flow_mode`, `event_weights`), and `pending_round_actions`.

### How Long-Session Context Window Compaction Works

LLM context windows are finite, so `compact_messages_for_supervisor()` in [`src/satya_ml/ai_gm/graph.py`](../../src/satya_ml/ai_gm/graph.py) keeps long sessions fast and within budget without erasing your story:
- **Up to 32 messages:** Sent verbatim to the model.
- **Beyond 32 messages:** Keeps the **24 most recent messages** verbatim and condenses earlier turns into a `[Rolling Session Summary (... earlier messages compacted)]` system block (up to 12 snippets of 240 characters each).
- **Turn-payload decay:** Prior-turn tool outputs longer than 280 characters and ephemeral pre-turn lore Push-RAG blocks are trimmed from older messages so they do not bloat subsequent prompts.
- **Durable recall:** Long-term facts, NPC secrets, quest hooks, and scene summaries stored via `upsert_gm_memory` / `session_npcs` remain indexed in `[GM Vault & Session Index]` and searchable via `search_gm_memory_and_docs` on every turn, even after older chat turns are compacted.

---

## 5. What Survives Logout, Server Restarts, and Session Deletion?

| State / Data Item | Browser Refresh / Brief WS Drop | Explicit Logout or Last Human Leaves | Restart `ai_gm.server` (`:8090`) Only | Restart `satya-server` (`:3000`) | Delete Session (`DELETE /api/sessions/:id`) |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **Chat & Roll Transcript** (`session_event_history`) | Saved | **Saved** | **Saved** | **Saved** | Deleted |
| **AI GM Conversation Thread** (`ai_gm_checkpoints.sqlite`) | Saved | **Saved** | **Saved** | **Saved** | Cleared if session purged via checkpointer / unused |
| **Persistent GM Memories & Docs** (`is_persistent = true`) | Saved | **Saved** | **Saved** | **Saved** | **Preserved** (`is_persistent = 1` retained across sessions) |
| **Session-Only GM Memories & Docs** (`is_persistent = false`) | Saved | **Cleared** once 0 humans & 0 AI players remain | Saved in `satya-server` | Cleared from live room if non-persistent | Deleted |
| **Session NPCs, Map & Combat Tracker** | Saved | **Saved** | **Saved** | **Saved** | Non-persistent NPCs deleted; persistent NPCs preserved |
| **AI Provider, Model ID, Persona & Temperature** | Saved | **Saved** (`ai_provider_json`) | **Saved** | **Saved** | Deleted |
| **BYOK API Key** (`vault.api_key`) | Deferred scrub if AI players remain; scrubbed if sponsor stays absent | **Wiped immediately** from RAM | **Survived** in `satya-server` RAM (if still logged in) | **Wiped immediately** (RAM-only) | **Wiped immediately** |
| **Python-Only Runtime Caches** *(usage counters, transient spatial pins, in-memory psyche/composure/tech/Awakened sub-trackers)* | Saved | Saved while `ai_gm.server` runs | **Reset** (unless also written to `gm_memories` / checkpoints) | Saved while `ai_gm.server` runs | Reset / stale |

> [!IMPORTANT]
> If you are running a multi-session campaign and want specific notes, NPCs, or world facts to survive **both** logouts and server restarts, keep them marked **persistent** (`is_persistent = true`, the default when the AI GM calls `upsert_gm_memory` or `load_campaign_npc`) and ask the AI GM to record major story milestones in GM Memory.

---

## 6. Local Ollama vs. Hosted BYOK APIs

**Session context retention is identical** whether you use local Ollama or a hosted BYOK API (`Google Gemini`, `OpenAI`, or `Anthropic Claude`). Neither Ollama nor cloud providers store your Satya session history on their side—Satya manages the SQLite checkpoint and replays the thread on every turn.

| Aspect | Local Ollama (`ollama`) | Session BYOK (`google_genai`, `openai`, `anthropic`) | Server Environment Fallback (`GEMINI_API_KEY` / `OPENAI_API_KEY` / `ANTHROPIC_API_KEY`) |
| :--- | :--- | :--- | :--- |
| **Conversation History Saved?** | Yes (`data/ai_gm_checkpoints.sqlite`) | Yes (`data/ai_gm_checkpoints.sqlite`) | Yes (`data/ai_gm_checkpoints.sqlite`) |
| **Switch Providers Mid-Session?** | Yes, seamlessly on the same `session_id` | Yes, seamlessly on the same `session_id` | Yes |
| **Credentials Saved to Disk?** | None required | **Never** — strictly RAM-only in `satya-signaling` | Stored in host environment outside Satya |
| **After Logging Out & Back In** | Works immediately with no key entry | Must **re-enter your BYOK API key** when rejoining | Works immediately using server env var |
| **Visibility to Other Players** | Players see `provider/model_id` only | Players see `provider/model_id` only (`api_key` is never broadcast or logged) | Players see `provider/model_id` only |

---

## 7. Exporting Transcripts & Portable `.satyasession` Backups

Satya also provides manual export tools in the UI and API:
- **Chat Transcript Export** (`#btn-export-chat-md` / `#btn-export-chat-json`, or `GET /api/sessions/:session_id/transcript`): Downloads the visibility-filtered chat and roll history as Markdown or JSON.
- **Portable Session Snapshot** (`#btn-export-session-snapshot` / `#btn-import-session-snapshot`, or `GET /api/sessions/:session_id/export` and `POST /api/sessions/import`): Exports or restores a `.satyasession` JSON bundle containing session metadata, history, NPCs, maps, combat state, and persistent documents/memories (**excluding** BYOK API keys). Note that `.satyasession` files capture the signaling database state; raw LangGraph checkpoint threads live separately in `data/ai_gm_checkpoints.sqlite`.

---

## 8. Troubleshooting & Quick FAQ

- **Why did the AI GM stop working after I logged out and back in with Gemini/OpenAI/Claude?**
  Satya intentionally wipes your BYOK API key from RAM when you log out (`POST /api/auth/logout` or `leave_session`) or when `satya-server` restarts. Open **Hamburger Menu → Settings → AI GM (BYOK)**, paste your key again, and click **Test AI GM Connection** (`POST /api/sessions/:id/gm-config/verify`). Your saved model selection and chat history will still be there.
- **How can I confirm my AI GM checkpoints are saving to disk?**
  Check that `data/ai_gm_checkpoints.sqlite` exists while running `pixi run serve-ai-gm` and that `SATYA_AI_GM_CHECKPOINT_DB` / `SATYA_LANGGRAPH_CHECKPOINT_DB` is **not** set to `:memory:`.
- **Why did a temporary GM note disappear after everyone logged out?**
  Documents and memories created with `is_persistent = false` are session-ephemeral and are pruned from live session state once all humans and AI players leave. Toggle persistence on in [GM Docs](./tabs/10-gm-docs.md) (`POST /api/sessions/:id/docs/:doc_id/persist` or `POST /api/sessions/:id/memories/:memory_id/persist`) or store notes with `is_persistent = true`.
- **Why didn't the AI GM reply immediately in a 2+ player game?**
  In `TTRPG_AI_GM`, `party_turn_gate_node` waits until every active human `PLAYER` has declared an action (or sent `pass`, `hold`, or `!resolve`). Send an `OUT_OF_CHARACTER` message (or embed only `> [!OOC] ...`) if you want an immediate rules or table answer without waiting on the party queue.
- **Can I inspect token usage for my session?**
  Yes — click **Check Turn & Session Spend** in [Settings → AI GM (BYOK)](./settings-and-menu.md#33-ai-gm-byok-btn-menu-toggle-ai-gm-settings) (backed by `GET /api/sessions/:session_id/gm-config/usage`). Note that in-memory usage counters reset if `ai_gm.server` is restarted.
