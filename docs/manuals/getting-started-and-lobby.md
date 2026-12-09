# Getting Started, Authentication & Campaign Lobby

Before entering the 3-column tabletop workspace, you sign in at the **User Authentication** card (`#auth-card`) and either create, resume, or request to join a session inside the **Campaigns & Sessions** modal (`#session-card`).

---

## 1. Starting the Local Servers

Run both services from the repository root in separate terminals:

```powershell
# Terminal 1: Web UI, WebRTC/WebSocket hub, Auth & SQLite Session Store (http://127.0.0.1:3000)
pixi run serve

# Terminal 2 (optional, for AI GM / AI Player): LangGraph FastAPI worker (http://127.0.0.1:8090)
pixi run serve-ai-gm
```

Open **`http://127.0.0.1:3000`** in your browser.

---

## 2. User Authentication (`#auth-card`)

![Satya User Authentication Card](../assets/manuals/01_auth_and_login.png)

| Control | Purpose |
| :--- | :--- |
| **Username** (`#auth-username`) | Unique account handle used across campaigns and directory searches (`@handle`). |
| **Password** (`#auth-password`) | Account password; click the eye icon (`#btn-toggle-auth-password`) to toggle visibility. |
| **Display / Character Name** (`#auth-display-name`) | Friendly name shown in chat, rosters, and Web Cam tiles. |
| **Email (Optional, Private)** (`#auth-email`) | Used privately for forgotten-credential recovery, GM directory lookup, and optional email notifications. |
| **Login** / **Register New Account** | Signs into an existing account or creates a new Argon2id-secured account in `data/auth/users.db`. |
| **Forgot Username / Password?** (`#btn-forgot-credentials`) | Opens the **Account Recovery** drawer (`#auth-recovery-panel`). Enter your registered email or username and click **Send Recovery Email** (`#btn-request-recovery`), then paste the single-use `satya_rst_...` reset token + new password (8+ chars) and click **Reset Password**. |
| **Link Google (`drive.file`)** (`#btn-google-auth`) | Authorizes non-sensitive single-file Google Drive Picker access so GMs can import specific Google Docs or Sheets into the `GM_ONLY` Vault (`#google-auth-status-pill` tracks link status). |
| **Logout** (`#btn-logout`) | Revokes your active bearer/join tokens, disconnects from active sessions, and scrubs any ephemeral BYOK AI key you sponsored. |

*(If the server is compiled with the `demo-accounts` feature, quick-fill chips such as `gm_sean`, `sara_valkyrie`, `marcus_recon`, and `host_elena` appear at the top of `#auth-card`.)*

---

## 3. Campaigns & Sessions Lobby (`#session-card`)

Once signed in, the **Campaigns & Sessions** modal opens automatically (reopen it anytime via **Campaigns** in the top bar, clicking the `#session-status-pill`, or **Hamburger Menu → Campaigns & Sessions**).

### Step 1: Choose a Campaign (`#lobby-step-1`)
- **My Campaigns** (`#btn-scope-my-campaigns`): Lists campaigns you own or belong to, plus **`+ Create New Campaign`**.
- **Find Another User** (`#btn-scope-search-campaigns`): Search discoverable GMs/campaigns by email or `@handle` (`#directory-gm-query`) to browse their public sessions and submit a join request.

### Step 2: Select or Create a Campaign (`#lobby-step-2`)
- Pick an existing campaign to see its saved sessions (with 1-click **Resume** / **Join** and **Export `.satyasession`** / **Delete** controls), or create a new campaign with:
  - **Campaign Title** (`#campaign-title-input`)
  - **Description (Optional)** (`#campaign-desc-input`)
  - **Discoverable** (`#campaign-discoverable-checkbox`): Allows other users to find this campaign when searching by your `@handle` or email.
  - Click **Create Campaign & Add Session →** (or **Create Empty Campaign**).

### Step 3: Create or Configure a Session (`#lobby-step-3`)

![Campaign Lobby Step 3 — Create Session & Advanced AI GM Setup](../assets/manuals/02_lobby_create_session.png)

Fill out the session details:
1. **Session Title** (`#session-title-input`) and **Session Password** (`#session-password-input`, with eye toggle).
2. **Mode** (`#session-mode-select`):
   - `TTRPG` — **TTRPG Mode (GM + Players)**: Traditional human-run table; no AI GM.
   - `TTRPG_GM_AI` — **TTRPG Mode (GM + AI + Players)**: Human GM leads; AI acts as a private Co-Pilot assistant.
   - `TTRPG_AI_GM` — **TTRPG Mode (AI GM + Players)**: Autonomous AI GM runs the table for 1+ human players.
   - `TTRPG_SOLO_AI_GM` — **TTRPG Mode (Solo Player / Co-GM + AI GM)**: Single human player (`SOLO_GM`) with autonomous AI GM, Co-GM authoring tools, and optional **Spoiler Shield**.
   - `MEETING` — **Meeting Mode (Host + 2+ Attendees)**: Pure WebRTC audio/video + chat room.
3. **Your Role** (`#session-role-select`): `Game Master (GM)`, `Solo Player (Co-GM)` (`SOLO_GM`), `Player`, or `Observer`.
4. **Advanced (Session ID, Visibility & AI GM)** (`#lobby-advanced-details`):
   - **Session ID (Optional)** (`#session-id-input`): Custom slug (auto-generated from title if left blank).
   - **Discoverable** (`#session-discoverable-checkbox`) & **Allow Requests** (`#session-allow-requests-checkbox`).
   - **AI GM Provider, Model ID & Ephemeral BYOK Key** (`#ai-gm-config-fields`, shown for AI-enabled modes): Choose `Ollama`, `Google Gemini`, `OpenAI`, or `Anthropic Claude`, set the model ID (e.g. `gemma4:12b`, `gemini-4-hydrogen`), and optionally enter an in-memory BYOK API key.

---

## 4. Join Requests, Alerts & Session Snapshots

- **Join Requests Tray (`#btn-toggle-requests-tray`) & Alerts Bell (`#btn-notifications-bell`)**: GMs see incoming join requests and can approve or decline them; requesting players see pending/approved requests with 1-click join using their bound approval token.
- **Portable `.satyasession` Backups**:
  - **Export Snapshot** (`#btn-export-session-snapshot`): Downloads a `.satyasession` JSON archive of your session metadata, chat/roll history, NPCs, maps, combat tracker, and persistent GM docs/memories (**excluding** BYOK API keys).
  - **Import Snapshot** (`#session-import-file-input` + `#btn-import-session-snapshot`): Restores an exported `.satyasession` file into your SQLite vault.
- **Disconnect (`#btn-leave-session`)**: Leaves the live session room without logging out of your account.
