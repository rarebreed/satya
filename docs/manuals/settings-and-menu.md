# Header Bar, Hamburger Menu & All Settings

Every global status indicator, pane layout toggle, visual theme control, chat filter, AI GM/AI Player configuration, and advanced UI switch lives in the top bar (`HeaderBar`) and **Hamburger Menu** (`#btn-hamburger-menu`).

---

## 1. Top Navigation Header Bar

| Element | ID / Control | Purpose |
| :--- | :--- | :--- |
| **Auth Status Pill** | `#auth-status-pill` | Shows whether you are logged in and your active username. |
| **Session Status Pill** | `#session-status-pill` | Shows the current session title/ID; **click** it anytime to open or close the Campaigns & Sessions modal. |
| **Spoiler Shield** | `#btn-solo-spoiler-shield` | Visible in **Solo Co-GM (`TTRPG_SOLO_AI_GM`)** mode. Toggles **`Spoiler Shield: OFF` / `ON`** to hide GM-only NPC secrets, GM notes, hidden map tokens, and spoiler campaign lore while keeping table controls active. |
| **Campaigns** | `#btn-open-campaigns-modal` | Opens the Campaigns & Sessions modal (`#session-card`). |
| **Alerts Bell** | `#btn-notifications-bell` | Shows unread count (`#notifications-badge`) and opens the **Join Requests & Alerts** popover (`#notifications-popover`). |
| **Hamburger Menu** | `#btn-hamburger-menu` | Opens the dropdown containing User Details, Workspace Pane toggles, **Settings**, **User Manuals ↗**, and **Logout**. |

---

## 2. Hamburger Menu Actions

![Hamburger Menu with Appearance & AI GM BYOK Settings](../assets/manuals/04_settings_appearance_and_byok.png)

Inside `#hamburger-menu-dropdown`:
- **User Details** (`#menu-user-details`): Displays your active account, display name, and current role.
- **Pane Visibility Toggles**:
  - **Hide / Show Auth Pane** (`#btn-menu-toggle-auth-pane`)
  - **Campaigns & Sessions** (`#btn-menu-toggle-session-pane`)
  - **Hide / Show Session Chat** (`#btn-menu-toggle-chat-pane`)
  - **Hide / Show Task Roller** (`#btn-menu-toggle-ttrpg-pane`)
  - **Hide / Show Web Cams** (`#btn-menu-toggle-webcam-pane`)
- **Settings** (`#btn-menu-toggle-settings`): Expands the 5 collapsible Settings sections described below.
- **User Manuals ↗** (`#link-menu-user-manuals`): Opens `/manuals-book/index.html` in a new tab.
- **Logout** (`#btn-menu-logout`): Signs out, revokes tokens, and scrubs any sponsored BYOK API key from RAM.

---

## 3. Settings Panel (`#menu-settings-panel`)

### 3.1 Appearance & Theme (`#btn-menu-toggle-appearance-settings`)

All appearance preferences are applied immediately and persisted in `localStorage`:

1. **Theme Palette** (13 one-click color swatches in `#appearance-swatch-grid` + `#menu-theme-select`):
   - `Obsidian Default (Dark Slate & Cyan)` *(default)*
   - `Amber Terminal / Tactical HUD`
   - `Solarized / Parchment Light`
   - `Cyberpunk Neon / Midnight Synth`
   - `Forest / Ranger Green`
   - `Dusk Orange (Autumn & Purple)`
   - `Cosmic Nebula (Purple, Orange & Bronze)`
   - `US Navy (Deep Navy & Gold)`
   - `US Marine Corps (Forest Green & Maroon)`
   - `Star Trek: TNG (LCARS Okudagram)`
   - `MIL-SPEC C4ISR (Olive Drab, Stencil & NVG)`
   - `1930s Pulp Noir (Art Deco, Sepia & Crimson)`
   - `WW2 Wehrmacht (Feldgrau, Panzer Grey & Crimson)`
2. **Panel & Frame Style** (`#menu-style-select`):
   - `Theme Default Frame`, `MIL-SPEC C4ISR (Stencil, Grid & Bezel)`, `Starfleet LCARS (Sweep Elbows & Pills)`, `1930s Pulp Dossier (Art Deco Double-Rule)`, `Command Bunker (Stark Trim & Top-Bar)`.
3. **UI Density & Border Padding** (`#menu-density-select`):
   - `Default Spacing`, `Compact (Tighter Padding & Gaps)`, `Spacious (Generous Padding & Gaps)`.
4. **Corner Radius** (`#menu-corners-select`):
   - `Default Rounded (8–10px)`, `Sharp / Tactical (2px)`, `Soft / Pill-Edged (16px)`.
5. **Font Family** (`#menu-font-select`):
   - `Clean Sans-Serif (Inter / System)` *(default)*, `Tactical Monospace (Consolas / Fira)`, `Editorial Serif (Georgia / Garamond)`, `Starfleet Condensed (Antonio / LCARS)`, `Military Field HUD (Chakra Petch / Stencil)`, `Ordnance Stencil (Black Ops One)`, `1930s Pulp Typewriter (Courier Prime / Art Deco)`.
6. **Font Size** (`#menu-font-size-select`):
   - `Default (100% · 16px)`, `Small (90% · 14.4px)`, `Large (110% · 17.6px)`, `Extra Large (120% · 19.2px)`.
7. **Show Notebook Tab Icons** (`#menu-tab-icons-toggle`): Checked by default; uncheck to show compact text-only tab labels in the Notebook header.
8. **Reset Appearance Defaults** (`#btn-reset-appearance-defaults`): Restores Obsidian theme and default layout, spacing, corner, font, and icon settings.

### 3.2 Chat (`#btn-menu-toggle-chat-settings`)

Controls which message categories appear in the **Session Chat** log (`#chat-log`):
- **Public** (`#filter-msg-public`) — Public IC, OOC, and GM narration messages.
- **Private / Whisper** (`#filter-msg-private`) — Targeted private messages and AI GM whispers.
- **AI GM** (`#filter-msg-ai-gm`) — Messages authored by the AI Game Master.
- **Mechanics** (`#filter-msg-mechanics`) — `2d20xN` task roll cards and `/roll` results.
- **System (RUST/WASM)** (`#filter-msg-system`) — Connection notices, history replay banners, and local `/help` or command feedback.

### 3.3 AI GM (BYOK) (`#btn-menu-toggle-ai-gm-settings`)

Reconfigure the active session's AI Game Master at any time without losing conversation context:
- **LLM Provider** (`#menu-ai-gm-provider`): `Ollama (Local - Default)`, `Google Gemini (BYOK / Env)`, `OpenAI (BYOK / Env)`, or `Anthropic Claude (BYOK / Env)`.
- **Model ID** (`#menu-ai-gm-model`): Free-text model field with quick suggestions (`gemini-4-hydrogen`, `gemini-4-argon`, `gemini-4-neon`, `gemini-4-carbon`, `gemini-3.8-flash`, `gemini-3.5-flash-lite`, `gemma4:12b`, `gpt-4o`, `claude-3-7-sonnet-latest`).
- **Ephemeral BYOK API Key** (`#menu-ai-gm-key`): Stored **only in server RAM** for the active session and wiped on logout or server restart. Leave blank when changing models on the same provider to keep your existing key.
- **Clear Stored Session BYOK Key** (`#menu-ai-gm-clear-key`): Check and apply to scrub the current session's in-memory key immediately.
- **Apply Session AI GM Config** (`#btn-apply-ai-gm-config`): Saves the provider/model/key to the active session.
- **Test AI GM Connection** (`#btn-verify-ai-gm-config`): Pings the provider (`POST /api/sessions/:id/gm-config/verify`) at **zero token cost** to verify model reachability and credentials.
- **Check Turn & Session Spend** (`#btn-check-ai-gm-usage`): Displays last-turn and cumulative token/spend metrics in `#menu-ai-gm-usage-box`.
- **Open AI Studio Billing / Credits ↗** (`#link-ai-studio-billing`): External shortcut to `https://aistudio.google.com/usage`.
- **Start AI GM Opening Scene** (`#btn-start-ai-opening-scene`): Prompts the AI GM to generate an immediate opening scene narration (`POST /api/sessions/:id/ai-gm/opening-scene`).

### 3.4 AI Player (Test Bot) (`#btn-menu-toggle-ai-player-settings`)

Spawn and manage autonomous LangGraph AI party companions (handled by `satya_ml.ai_player`, port `8091`):
- **AI Player Name** (`#menu-ai-player-name`), **Provider** (`#menu-ai-player-provider`), and **Model ID** (`#menu-ai-player-model`).
- **Bound Character ID (Optional)** (`#menu-ai-player-character-id`): Link a `char_...` from the Character Vault so the bot plays a real sheet.
- **Playstyle / Persona** (`#menu-ai-player-persona`): Behavioral guidance (e.g. tactical recon scout, cautious medic).
- **Auto-Respond to Party Turn Gate** (`#menu-ai-player-auto`): When checked, the AI Player automatically declares turns when the Party Turn Gate waits for players.
- **Spawn / Update AI Player**, **Step AI Player Turn**, and **Remove AI Player**: Add/update the bot, manually trigger one turn, or remove it from the roster.
- **Autonomous Rally Controls**:
  - **Max Autonomous Rally Rounds (1–10)** (`#menu-ai-rally-max-rounds`): Bounds consecutive AI-to-AI rally turns.
  - **Pause / Resume Rally** (`#btn-toggle-ai-rally`) & **Apply Rally Settings** (`#btn-apply-ai-rally`).

### 3.5 Advanced (`#btn-menu-toggle-advanced-settings`)

Two opt-in toggles that stay **off by default** to keep the table interface clean:
1. **Show Advanced Task Roller Controls** (`#menu-advanced-roller-controls`): Reveals **Cascade Carry Mode** (`Markov Step` default), **Botch Severity Rule** (`Closest Miss` default), and **Triad Allocation Preset** (`Balanced` default) inside the [Task Roller](./workspace/task-roller.md).
2. **Show Apache Iggy, Topics & PyLance Tab** (`#menu-show-iggy-tab`): Unhides the 11th Notebook tab ([Apache Iggy, Topics & PyLance](./tabs/11-apache-iggy.md)) for Deployment Admins inspecting live Avro/Iggy telemetry and PyLance batch flushes. *(Not needed for players or GMs.)*
