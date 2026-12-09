# Web Cams, P2P Audio & Session Roster (`#webrtc-card`)

The **Web Cams** pane in the right column manages peer-to-peer WebRTC video/audio streams, local Voice Activity Detection (`VAD`) prosody telemetry, and the live **Session Roster**.

![Web Cams Pane with Local Preview, VAD Readout & Session Roster](../../assets/manuals/07_webcams_and_roster.png)

---

## 1. Header Layout Controls

| Button | ID | Purpose |
| :--- | :--- | :--- |
| **2 Cols / 1 Col** | `#btn-toggle-webcam-cols` | Switches `#video-grid` between a single vertical stack (`1` column) and a compact `2`-column grid. |
| **Float** | `#btn-toggle-webcam-float` | Detaches Web Cams into a floating draggable window (drag `#webrtc-drag-header` or use keyboard arrows when focused). |
| **Collapse ▸** | `#btn-toggle-webcam-drawer` | Slides Web Cams into the right-edge drawer rail (`#webcam-drawer-rail`), displaying a live participant count badge (`#webcam-drawer-count-badge`). |

---

## 2. Media & Session Controls

| Button | ID | Behavior |
| :--- | :--- | :--- |
| **Enable Cam/Mic** | `window.satyaStartCamera()` | Requests browser camera and microphone permissions, starts the `#local-video` preview tile, and negotiates WebRTC peer streams with other session participants. |
| **Mute Mic** | `#btn-mute-audio` | Toggles your local microphone audio track on/off without tearing down the WebRTC connection. |
| **Mute Video** | `#btn-mute-video` | Toggles your local camera video track on/off while keeping audio active. |
| **Log VAD Turn** | `window.satyaEmitProsodySample()` | Emits a Voice Activity Detection / prosody telemetry sample from your microphone (`#vad-energy-readout` displays live `RMS: 0.00` energy). |
| **Disconnect** | `#btn-workspace-disconnect` | Leaves the current session (`leave_session`) and closes active WebRTC/WebSocket streams while keeping your account logged in. |

---

## 3. Video Grid & Session Roster

- **Video Grid (`#video-grid`)**: Shows your **Local Preview** tile (`#local-participant-label` + `#vad-energy-readout`) alongside remote peer tiles as players connect.
- **Session Roster (`#roster-list`)**: Live chips showing every connected participant, their session role (`GM`, `SOLO_GM`, `PLAYER`, `OBSERVER`, `AI_GM`, `AI_PLAYER`), and active presence.
