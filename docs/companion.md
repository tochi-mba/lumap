# Lumap AI Companion (`lumap.companion.v1`)

Plug any external AI agent (local LLM, Python script, Node bot, OpenClaw/MCP client, or OSC controller) directly into **lumap** as a room-aware character that floats cleanly over mapped walls, displays a custom face or expressive avatar, speaks with legible bubbles (and optional TTS), shows structured info cards, reacts to the room camera, and automatically avoids blurry, shadowed, unmapped, or user-defined dead zones.

---

## Architecture overview

1. **`lumap-core::companion`**:
   - Standardized config (`[companion]` in `.lumap.toml`): `enabled`, `name`, `projector`, `avatar_path`, `avatar_style`, `accent`, `screen_size`, `home`, `move_speed`, `auto_avoid_blur`, `max_blur_px`, `auto_avoid_shadows`, `min_light`, `stay_on_mapped_surfaces`, `follow_camera`, `speak_audio`, and `dead_zones`.
   - **`SafeMap`** (`48 × 27` spatial legibility solver): combines scan focus blur (`room_optics`), scan cast-shadow/light transmission, mapped surface rectangles, and user `DeadZone`s so every `move` command automatically clamps out of blurry, dark, or keep-out regions to the nearest sharp, bright spot (`PlacementResult { position, clamped, blocked_by, legibility, surface }`).
   - **`SafeSpot` hints**: computes up to 6 legible anchor positions across mapped surfaces so agents know immediately where text is crispest.

2. **`lumap-sources::companion`**:
   - Renders `640 × 640` RGBA tiles over transparent margins (`alpha = 0` outside the avatar/bubble/card) so no opaque rectangle ever blocks the projected room.
   - Supports uploaded portrait faces (`PNG`/`JPEG`) masked inside a glowing circle, four procedural styles (`face`, `orb`, `minimal`, `retro`), seven moods (`neutral`, `happy`, `thinking`, `listening`, `speaking`, `alert`, `sleepy`), wrapped speech bubbles with pointer tail, and structured progress/bullet cards.

3. **`lumap-app` Runtime & Step 4 Show UI**:
   - In **Step 4, Show → AI Companion**, users can toggle Companion Mode, pick/clear a portrait image, test moods and speech bubbles, toggle *Show dead zones on canvas* (amber blur heat, violet shadow zones, red manual dead zones, green `Best AI spot` markers), block any selected surface with one click, choose camera awareness (*Manual*, *Stay beside user*, *Follow user*), and export the drop-in SDK bundle.
   - When the room camera is active (`follow_camera != Off`), tracked hands/motion are mapped through the scan correspondence into projector space so the companion gazes toward the user or repositions onto the cleanest surface beside them.

---

## Standardized APIs

### Phone Remote / Local HTTP API (`lumap.companion.v1`)

Enable the Phone Remote server in Step 4, Show (`http://<host>:<port>`):

| Method & Path | Payload | Purpose |
|---|---|---|
| `GET /api/companion` | — | Returns live `position`, `target`, `mood`, `placement`, `camera_person`, `surfaces`, `dead_zones`, and `safe_spots`. |
| `POST /api/companion/move` | `{"x": 0.4, "y": 0.5, "surface"?: "...", "size"?: [0.24, 0.24], "instant"?: false}` | Move safely (automatically clamped out of blurry/shadowed/user dead zones). |
| `POST /api/companion/say` | `{"text": "Hello!", "mood"?: "happy", "duration"?: 6.0, "speak"?: true}` | Show a speech bubble and optionally speak aloud via OS TTS. |
| `POST /api/companion/card` | `{"title": "Build", "body": "...", "bullets": [...], "progress": 0.8, "clear"?: false}` | Display or clear a structured card beneath the avatar. |
| `POST /api/companion/mood` | `{"mood": "thinking"}` | Change expression (`neutral`, `happy`, `thinking`, `listening`, `speaking`, `alert`, `sleepy`). |
| `POST /api/companion/avatar` | `{"path": "C:/path/to/face.png"}` | Load a custom face portrait (empty restores procedural face). |
| `POST /api/companion/dead_zones` | `{"label": "Window", "rect": [0, 0, 0.25, 0.3], "reason": "window"}` | Add, `{"remove": "<id>"}`, or `{"clear": true}` user dead zones. |

### Lab API (`POST /lab/act` & `GET /lab/state`)

`/lab/state` exposes the same `companion` snapshot under `.companion`.
`POST /lab/act` accepts `{"do": "companion", ...}` (works offline and while live):
`enabled`, `name`, `avatar`, `x`, `y`, `surface`, `size`, `say`, `mood`, `card_title`, `card_body`, `clear_card`, `speak`, `follow_camera`, `add_dead_zone`, `remove_dead_zone`, `max_blur_px`, `auto_avoid_blur`, `auto_avoid_shadows`, `export_sdk`.

### OSC (`UDP`)

- `/companion/enabled` (`0` or `1`)
- `/companion/x` (`0.0..1.0`)
- `/companion/y` (`0.0..1.0`)
- `/companion/surface` (surface id string)
- `/companion/say` (text string)
- `/companion/mood` (mood string)

---

## Drop-in SDK Export

Click **Export Companion SDK…** in Step 4, Show (or `{"do": "companion", "export_sdk": "<dir>"}`) to write:
- `companion_protocol.json` (schema + current room `safe_spots` + `dead_zones`)
- `lumap_companion.py` (zero-dependency `CompanionClient`)
- `lumap_companion.mjs` (zero-dependency ES module `CompanionClient`)
- `README.md`
