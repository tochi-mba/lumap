# Lumap AI Companion (`lumap.companion.v1`)

Plug any external AI agent (local LLM, Python script, Node bot, OpenClaw/MCP client, or OSC controller) directly into **lumap** as a room-aware character that floats cleanly over mapped walls, displays a custom face or expressive avatar, speaks with legible bubbles (and optional TTS), shows structured info cards, reacts to the room camera, and automatically avoids blurry, shadowed, unmapped, or user-defined dead zones.

---

## Architecture overview

1. **`lumap-core::companion`** (`mod.rs`, `safe_map.rs`, `sdk.rs`):
   - Standardized config (`[companion]` in `.lumap.toml`): `enabled`, `name`, `projector`, `avatar_path`, `avatar_style`, `accent`, `screen_size`, `home`, `move_speed`, `auto_avoid_blur`, `max_blur_px`, `auto_avoid_shadows`, `min_light`, `auto_avoid_clutter`, `stay_on_mapped_surfaces`, `pause_during_show`, `idle_sleep_seconds`, `adaptive_text_scale`, `follow_camera`, `speak_audio`, `dead_zones`, `allowed_surfaces`, `blocked_surfaces`, `allow_camera_view`, `allow_ai_vision_override`, `allow_ambient_edits`, and granular `vision` (`CompanionVisionConfig`: `mode`, `simulate_blur`, `simulate_shadows`, `simulate_washout`, `mask_blurry_zones`, `mask_shadow_zones`, `mask_user_dead_zones`, `mask_unmapped_areas`, `mask_fill`, `include_self`, `annotate_*`, resolution).
   - **`SafeMap`** (`48 × 27` spatial legibility solver): combines scan focus blur (`room_optics`), scan cast-shadow/light transmission, scanned high-clutter keep-dark regions (`AutoClutter`), mapped surface rectangles, per-surface allow/block policies, and user `DeadZone`s so every `move` command automatically clamps out of blurry, dark, cluttered, or keep-out regions to the nearest sharp, bright spot (`PlacementResult { position, clamped, blocked_by, legibility, surface }`), and exposes per-surface `surface_stats` plus merged `excluded_rects`.
   - **`SafeSpot` hints**: computes up to 6 legible anchor positions across mapped surfaces so agents know immediately where text is crispest.

2. **`lumap-sources::companion`**:
   - Renders `640 × 640` RGBA tiles over transparent margins (`alpha = 0` outside the avatar/bubble/card) so no opaque rectangle ever blocks the projected room.
   - Supports uploaded portrait faces (`PNG`/`JPEG`) masked inside a glowing circle, four procedural styles (`face`, `orb`, `minimal`, `retro`), seven moods (`neutral`, `happy`, `thinking`, `listening`, `speaking`, `alert`, `sleepy`), adaptive speech-bubble text scaling on softer walls (`adaptive_text_scale`), wrapped speech bubbles with pointer tail, and structured progress/bullet cards.

3. **`lumap-app` Runtime & Step 4 Show UI**:
   - In **Step 4, Show → AI Companion**, users can toggle Companion Mode, pick/clear a portrait image, test moods and speech bubbles, toggle *Show dead zones on canvas* (amber blur heat, violet shadow zones, orange clutter zones, red manual dead zones, green `Best AI spot` markers), pause automatically during running shows (*Pause during running shows*), configure inactivity sleep timeout (*Idle sleep (s)*), toggle *Auto-avoid cluttered areas* and *Adaptive text size on soft walls*, block any selected surface with one click, choose camera awareness (*Manual*, *Stay beside user*, *Follow user*), configure **What your AI sees (Simulated view & masking)** (Simulated Wall with independent focus blur / shadow / room washout toggles, Clean Projector, Live Camera gated by privacy permission, or Split Compare; leave out blurry, shadowed, cluttered, user-blocked, or unmapped areas as pure black, transparent PNG cutout, or dimmed hatch; per-surface allow/block chips; and a live collapsible **Preview what your AI sees** thumbnail), and export the drop-in SDK bundle.
   - When the room camera is active (`follow_camera != Off`), tracked hands/motion are mapped through the scan correspondence into projector space so the companion gazes toward the user or repositions onto the cleanest surface beside them. Room presence transitions, clamped placements, finished speech, notifications, and vision updates are recorded in a reactive ring buffer readable from `/api/companion/events` and `/lab/companion/events.json`.

---

## Standardized APIs

### Phone Remote / Local HTTP API (`lumap.companion.v1`)

Enable the Phone Remote server in Step 4, Show (`http://<host>:<port>`):

| Method & Path | Payload | Purpose |
|---|---|---|
| `GET /api/companion` | — | Returns live `position`, `target`, `mood`, `placement`, `camera_person`, `surfaces`, `vision`, `surface_policy`, `permissions`, `dead_zones`, and `safe_spots`. |
| `GET /api/companion/view.png` | — | Returns the rendered PNG frame of what lumap exposes to the AI (simulated wall, clean projector, split compare, or masked cutout). |
| `GET /api/companion/zones` | — | Returns per-surface legibility stats (`SurfaceZoneStats`), blurry/shadow/clutter/unmapped rect clusters, scanned `room_features`, and active policies. |
| `GET /api/companion/events` | `?since=<seq>` | Returns incremental room/companion events (`person_entered`, `person_left`, `placement_clamped`, `notification`, `speech_finished`, `vision_changed`, `ambient_changed`, `user_message`). |
| `POST /api/companion/vision` | `{"mode"?: "simulated_wall", "mask_blurry_zones"?: true, "mask_fill"?: "transparent", ...}` | Updates granular vision simulation, zone masking, annotations, and resolution. |
| `POST /api/companion/surfaces` | `{"allow"?: ["wall"], "block"?: ["lamp"], "clear"?: false}` | Sets allow/block surface policy for the AI companion. |
| `POST /api/companion/move` | `{"x": 0.4, "y": 0.5, "surface"?: "...", "size"?: [0.24, 0.24], "instant"?: false}` | Move safely (automatically clamped out of blurry/shadowed/user dead zones). |
| `POST /api/companion/say` | `{"text": "Hello!", "mood"?: "happy", "duration"?: 6.0, "speak"?: true}` | Show a speech bubble and optionally speak aloud via OS TTS. |
| `POST /api/companion/card` | `{"title": "Build", "body": "...", "bullets": [...], "progress": 0.8, "clear"?: false}` | Display or clear a structured card beneath the avatar. |
| `POST /api/companion/mood` | `{"mood": "thinking"}` | Change expression (`neutral`, `happy`, `thinking`, `listening`, `speaking`, `alert`, `sleepy`). |
| `POST /api/companion/avatar` | `{"path": "C:/path/to/face.png"}` | Load a custom face portrait (empty restores procedural face). |
| `POST /api/companion/dead_zones` | `{"label": "Window", "rect": [0, 0, 0.25, 0.3], "reason": "window"}` | Add, `{"remove": "<id>"}`, or `{"clear": true}` user dead zones. |
| `GET /api/companion/ambient` | — | The ambient scene in plain words: `pieces` (id, surface, `shows` such as `"clock"` or `"globe"`, zone, visible, `drawn_now`), the room's `surfaces` (id, name, `nicknames`, scanned `features`, `number`, `projector`, `center`, `size`, `area`, `across`), `can_put` (widgets, looks, 3D illusions, soundscapes), and `may_change` / `why_not`. |
| `POST /api/companion/ambient` | `{"op": "remove", "shows": "the clock"}` | Change the ambient scene by name (see below). `200 {"ok": true, "will": "..."}`; `409 {"error", "candidates"}` when a place or piece is unclear; `403` while a show has the room or when the person has not allowed it; `503` while the companion is off. |
| `GET /api/companion/events` (`ambient_changed`) | — | Each ambient change (or a refusal when it was applied) is told back as an `ambient_changed` event. |
| `GET /api/companion/events` (`user_message`) | — | What the person typed in *Tell the companion* (see below): `data.text`, `data.answered_by`. |

### Being told things from lumap (`user_message`)

The companion card has a **Tell the companion** box. What the person types there is published on the event feed (`/api/companion/events`, `/lab/companion/events.json`, the MCP `companion_events` tool) as a `user_message` event: `{"kind": "user_message", "message": "The person says: ...", "data": {"text": "...", "from": "lumap", "answered_by": "outside_ai" | "copilot" | "nobody"}}`.

- **One answer, never two.** lumap counts an outside AI as connected while something has read the event feed (over any of the three) in the last 30 seconds, and marks the message `outside_ai`; an outside AI answers only those (`messages()` in the SDK clients). Otherwise, when the Co-Pilot is turned on in Settings, the message is marked `copilot` and lumap's own Co-Pilot answers it. The card says which of the two will answer before anything is sent; `nobody` means neither is there yet.
- **The Co-Pilot's answer** is an ordinary Co-Pilot run on the message with the ambient commands. An ambient-only change (`ambient_add_piece` ... `ambient_set_piece`) is made without an approval card only while *Let the AI change the ambient scene* is on and no show has the room; anything else it proposes asks in the Co-Pilot panel as usual. When the run ends, the companion says what it did (or why it could not) in a speech bubble; a step waiting for the person's OK is said once too.
- **Privacy**: a message goes to the event feed and, when the Co-Pilot answers, to the Anthropic API under the key set up for the Co-Pilot, the same as the Co-Pilot's own box. Messages are kept in memory only, never written to disk, and are separate from `notification` events, which never carry a notification's words.
- Microphone transcripts (the optional `LUMAP_STT_CMD` helper) stay `user_speech` events.

### Changing the ambient scene by name (no camera needed)

The companion's AI can customise what the room shows between shows the way a person asks for it: "I don't like the clock", "put a globe on the wall in front", "put the globe on surface 2", "on the shelf". Read `GET /api/companion/ambient` first: it names every piece and every surface. Then post one request:

| `op` | Fields | Example |
|---|---|---|
| `put` | `what`, `place`, `zone?` | `{"op": "put", "what": {"illusion": "globe"}, "place": "surface 2"}` |
| `remove` | `piece` or `shows` or `place`, `all?` | `{"op": "remove", "shows": "the clock"}` |
| `replace` | `piece` / `shows` / `place`, `what` | `{"op": "replace", "shows": "clock", "what": {"look": "Starfield"}}` |
| `move` | `piece` / `shows` / `place`, `to`, `zone?` | `{"op": "move", "shows": "globe", "to": "the shelf"}` |
| `set` | `piece` / `shows` / `place`, `visible?`, `day_parts?` | `{"op": "set", "shows": "globe", "day_parts": ["evening"]}` |
| `show` / `hide` | — | `{"op": "hide"}` |

- **`what`** is one of `{"widget": "clock"}` (also `hands clock`, `now playing`, `devices`, `timer pomodoro`, `countdown`, `moon sun`, `photo frame`, `quote of day`, `todo list`, `message board`, `weather local`), `{"look": "Candlelight"}`, `{"illusion": "globe"}` (also `box hole`, `sprite`), `{"soundscape": "rain"}` (given to the piece already on that place), or `{"name": "..."}` for any of them.
- **A place** is a surface's id, its name in words (`wall-left` is "the left wall"), one of its **nicknames** (set in the surface inspector, or with the `set_surface_nicknames` command), `"surface N"` (the `number` the listing gives), a **scanned feature** on it (with a scan, the ledges, lips and corners it found, by name such as `ledge 2`; the listing gives each surface's `features`; a feature on more than one surface comes back with the candidates), or a position worked out from where the surfaces sit on the projectors: `left`, `right`, `top`, `bottom`, `middle`, `smallest`, and `in front` / `main` / `biggest` (the largest, most central). Words that are not positions narrow the choice ("the wall in front" looks among surfaces with "wall" in their name or nicknames). No camera or scan is needed: without a scan there are simply no features.
- **`zone`** is `whole`, `middle`, `top`, `bottom`, `left`, `right` or a corner (`top left`); without one a widget finds a free, sharp spot by itself and anything else takes the whole surface.
- **Unclear is never guessed**: "surface 2" when one surface is numbered 2 and another is called `surface-2`, two clocks for "the clock" (say `"all": true` to take both), or an unknown place, come back as `409` with the `candidates` so the AI can ask the person which.
- **One undo step each**, named `Companion: ...` in the editor's undo list, kept in the room's ambient file like any ambient edit. Nothing changes while a show has the room (a running cue list, music, a fade).
- **Permission**: *Let the AI change the ambient scene* in the companion card (beside *Allow AI to access live camera*), on by default; `allow_ambient_edits` in `[companion]`.

The same requests are MCP tools in the `companion` profile (`companion_ambient`, `companion_ambient_change` with the request as its arguments), `/lab/act` (`{"do": "companion", "ambient": {...}}`), and command-bus commands that the Co-Pilot and the MCP `show` / `studio` profiles get (`ambient_add_piece`, `ambient_remove_piece`, `ambient_replace_piece`, `ambient_move_piece`, `ambient_set_piece`, `set_surface_nicknames`, and the `ambient` query).

### Lab API (`POST /lab/act` & `GET /lab/*`)

`/lab/state` exposes the same `companion` snapshot under `.companion`.
`GET /lab/companion/view.png` renders the view on demand with optional query overrides (`mode`, `blur`, `shadows`, `washout`, `mask_blur`, `mask_shadow`, `mask_dead`, `mask_unmapped`, `mask_fill`, `self`, `surfaces`, `dead`, `spots`, `w`, `h`), `GET /lab/companion/zones.json` returns spatial legibility analytics and scanned `room_features`, and `GET /lab/companion/events.json?since=<seq>` returns buffered reactive companion events.
`POST /lab/act` accepts `{"do": "companion", ...}` (works offline and while live):
`enabled`, `name`, `avatar`, `x`, `y`, `surface`, `size`, `say`, `mood`, `card_title`, `card_body`, `clear_card`, `speak`, `follow_camera`, `add_dead_zone`, `remove_dead_zone`, `max_blur_px`, `auto_avoid_blur`, `auto_avoid_shadows`, `auto_avoid_clutter`, `pause_during_show`, `idle_sleep_seconds`, `adaptive_text_scale`, `vision`, `allow_surfaces`, `block_surfaces`, `clear_surface_filters`, `allow_camera_view`, `allow_ai_vision_override`, `allow_ambient_edits`, `ambient` (an ambient request as above), `export_sdk`.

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
