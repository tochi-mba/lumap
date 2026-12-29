---
updated: 2026-12-22
related: [companion-clients.md, mcp.md, ../interactive/companion.md]
---
# The companion API

Put your own AI character on the wall over HTTP, OSC or MCP.

Plug any external AI agent (a local **LLM**, which is an AI that reads and writes text, Python script, Node bot, OpenClaw/MCP client, or OSC controller) directly into **lumap** as a room-aware character that floats cleanly over mapped walls, displays a custom face or expressive avatar, speaks with legible bubbles (and optional TTS), shows structured info cards, reacts to the room camera, and automatically avoids blurry, shadowed, unmapped, or user-defined dead zones.

---

## Architecture overview

1. **`lumap-core::companion`** (`mod.rs`, `attention.rs`, `mood.rs`, `safe_map.rs`, `sdk.rs`):
   - Standardized config (`[companion]` in `.lumap.toml`): `enabled`, `name`, `projector`, `avatar_path`, `avatar_rig`, `avatar_style`, `accent`, `screen_size`, `home`, `move_speed`, `auto_avoid_blur`, `max_blur_px`, `auto_avoid_shadows`, `min_light`, `auto_avoid_clutter`, `stay_on_mapped_surfaces`, `pause_during_show`, `idle_sleep_seconds`, `adaptive_text_scale`, `far_away`, `follow_camera`, `speak_audio`, `spatial_voice`, `dead_zones`, `allowed_surfaces`, `blocked_surfaces`, `allow_camera_view`, `allow_ai_vision_override`, `allow_ambient_edits`, `mic` (`enabled`, `wake_word`, `push_to_talk`, `muted`), and granular `vision` (`CompanionVisionConfig`: `mode`, `simulate_blur`, `simulate_shadows`, `simulate_washout`, `mask_blurry_zones`, `mask_shadow_zones`, `mask_user_dead_zones`, `mask_unmapped_areas`, `mask_fill`, `include_self`, `annotate_*`, resolution).
   - **Shared room attention & mood (`attention.rs`, `mood.rs`):** Pure, hardware-free `AttentionState`, `BlinkClock`, `PieceWatcher`, `MoodState`, and `CreatureLife`, used by the Companion and kept free of the editor so other room creatures can share them. `MoodState` also offers `suggested_pet_mood` / `suggested_pet_pose` for Mote, but Mote does not read them yet: its mood and pose are still set by hand. Scores speakers, hands, changed pieces/pins (`< 0.5 s` interrupt), game balls, room viewers, own words, and an **out-into-room** gaze when nobody is visible; holds locks `1..=6 s` with saccade jumps and `< 4 s` max stare; varies blink gaps unevenly; feeds slow `energy` and `cheer` from `PresenceState`, room hour, audio loudness/beat certainty, conversation, and hushes; wakes with a stretch on `Greeting` or speech and restores mood cleanly after `Say`; caps non-talking vertical motion `< 2%` of picture height, halves movement in *Calm* (Focus / Night / quiet), and freezes idle flicker during film playback (`project_film_playing`).
   - **`SafeMap`** (`48 × 27` spatial legibility solver): combines scan focus blur (`room_optics`), scan cast-shadow/light transmission, scanned high-clutter keep-dark regions (`AutoClutter`), mapped surface outlines (a quad's corners or a Bezier mesh's edge, not its bounding box, so the bare wall round a tilted or curved surface stays unmapped), per-surface allow/block policies, and user `DeadZone`s so every `move` command automatically clamps out of blurry, dark, cluttered, or keep-out regions to the nearest sharp, bright spot (`PlacementResult { position, clamped, blocked_by, legibility, surface }`), and exposes per-surface `surface_stats` plus merged `excluded_rects`.
   - **`SafeSpot` hints**: computes up to 6 legible anchor positions across mapped surfaces so agents know immediately where text is crispest.

2. **`lumap-sources::companion`**:
   - Renders `640 × 640` RGBA tiles over transparent margins (`alpha = 0` outside the avatar/bubble/card) so no opaque rectangle ever blocks the projected room.
   - Supports uploaded portrait faces (`PNG`/`JPEG`) masked inside a glowing circle, four procedural styles (`face`, `orb`, `minimal`, `retro`), seven moods (`neutral`, `happy`, `thinking`, `listening`, `speaking`, `alert`, `sleepy`), uneven blink overrides (`blink`), slow mood `warmth` tinting, subtle `motion_offset` / `beat_nod` / stretch `posture`, `calm` halving, `film_playing` flicker suppression, adaptive speech-bubble text scaling on softer walls (`adaptive_text_scale`), wrapped speech bubbles with pointer tail, and structured progress/bullet cards.

3. **`lumap-app`: Interactive -> Wall Residents**:
   - The Interactive workspace's right rail is **Wall Residents**: the room's characters in one place, unaffected by what is selected on the canvas. The **Creatures** card adds a Mote pet (*Add Mote Pet*) or a 3D illusion (*Add 3D illusion*), puts it on a surface (*Show creature on*), and holds its full settings (pose, mood, path, scale, colour, waypoints, patrol speed, *Snap path to scanned ledge*, and *Roam every ledge*: one patrol over every ledge the scan found, left to right and back, leaping in an arc across the gaps between them). Picking a Mote selects it and draws its path on the canvas, each waypoint a handle to drag (*Mote waypoint N*); when the companion is on, the card warns if Mote's path crosses the companion's keep-out zones.
   - The **AI Companion** card opens with the talk box ("Talk to" and the companion's name), its question when one waits, and buttons for what is asked most (*Quiet for an hour* or *Wake up*, *Hide* or *Show room* for the ambient pieces, and *Undo what it did tonight* once there is something to undo). Under *More* is the Companion Studio, four tabs that go a step further each:
     - **Appearance & Rig**: name, target projector, face image, style, accent, mood and screen size, and **Animated face** (*Face animation*: *Still face*, *Sprite sheet* with its image, columns, rows, or *Layered parts* with head, eyes open/shut and mouth shut/open layers; blink interval, talk frames per second and head bob). *Browse* picks each image.
     - **Presence & Boundaries**: where it is now, *Move to clearest spot*, *Return home*, camera awareness, *Where it goes* and *What it avoids*, the blur and light thresholds as *Simple thresholds* (one *Strictness* slider, relaxed to strict: 24 px of blur and 15 % light up to 6 px and 60 %) or *Studio thresholds* (*Maximum blur threshold*, *Min light*), the dead zones, and the per-surface allow/block chips.
     - **Voice & Senses**: *Voice and text* (TTS, adaptive text size, idle sleep), **Privacy** (*Private*: no microphone, camera or wall view; *Ask first*: simulated wall without camera sharing; *Open room*: full room camera view; *Custom* when mixed by hand), and **What your AI sees**. `allow_camera_view` and `mic.enabled` in a show file are on only when this computer also agreed to them for that show (`lumap_session::consents`, kept in `consents.toml` beside the settings); a show someone sent opens with them off and says so. Only a tick box (`Editor::by_consent_control`) turns one on in a saved show: the lab and any other way in cannot turn the camera on for it, and a yes that arrives any other way is put back off before the live sources are handed it. A weather widget's internet fetch is held to the same rule, and `consent_review_tests.rs` proves it by counting: `lumap_sources::widget::weather::stand_in` puts a counting fetcher in place of `curl` for one place, and no request is made for it until the internet is ticked.
     - **Connect AI (MCP & SDK)**, under *Developers*: *Run the companion API and MCP server* (the phone remote's server, switched on in place), what the AI may do (*Companion only*, *Companion and show*, *Everything*: the MCP profiles), *Copy MCP endpoint*, *Copy Claude Desktop set-up* and *Copy Cursor set-up* (the `mcpServers` text with the key of the profile chosen), the list of MCP tools, and the SDK export.
   - When the room camera is active (`follow_camera != Off`), tracked hands/motion are mapped through the scan correspondence into projector space so the companion gazes toward the user or repositions onto the cleanest surface beside them. Room presence transitions, clamped placements, finished speech, notifications, and vision updates are recorded in a reactive ring buffer readable from `/api/companion/events` and `/lab/companion/events.json`.

---

## Standardized APIs

### Phone Remote / Local HTTP API (`lumap.companion.v1`)

Start the phone remote with *Start remote* on the **Phone remote** card (Perform, **Control** tab) (`http://<host>:<port>`).

**Who a request is from.** A request with the full or room token from a phone that was paired
(an invite link or a PIN, so it carries its own phone token) is an owner or room phone. A request
with the full or room token and no paired phone, which is what a script, an SDK client or an AI
sends, is an **outside AI**: it gets the companion's first group, its asks-first requests wait for
the owner's yes, and its own "yes" on `/api/companion/tell` counts for nothing. The question that
waits is `question` in `GET /api/companion` (`{"id", "text"}`, or `null`). A page that shows it
sends that id back beside its words (`{"text": "yes", "question": 7}`, `0` when it shows none), and
a yes or no then answers that question only. The companion's
own settings stay with the owner in lumap, so over HTTP `vision` and `surfaces` are refused, and
`avatar`, `avatar_rig` and deleting keep-out places wait for the owner's yes.

**Every request needs a token**, sent as `Authorization: Bearer <token>` or `X-Lumap-Token: <token>`: the
one in the room link, which is enough for every route here, or in the full link, which opens the whole
remote ([where to find it](companion-clients.md#before-you-start)). `?token=<token>` works too, but an address
is kept in logs and histories, so use a header. Without a token, or with an MCP key, the answer is `401`.
The token of a show, guest or game link gets `403`, except that a guest's may send simple requests to
`tell`. Treat a token like a password. A `POST` needs `Content-Type: application/json`.
Its `200 {"ok": true}` says the request was understood and handed to the editor, not that the
companion did it: a refusal or a question comes afterwards, said by the companion.

| Method & Path | Payload | Purpose |
|---|---|---|
| `GET /api/companion` | - | Returns live `position`, `target`, `mood`, `placement`, `camera_person`, `surfaces`, `vision`, `surface_policy`, `permissions`, `dead_zones`, and `safe_spots`. |
| `GET /api/companion/view.png` | - | Returns the rendered PNG frame of what lumap exposes to the AI (simulated wall, clean projector, split compare, or masked cutout). In `live_camera` mode there is a picture only for 30 s after a person's message went to an outside AI (`user_message` with `answered_by: outside_ai`, sent by voice, in lumap or from a paired phone); before and after that it answers `503` (canonical reason: `"no one has asked in the last 30 s"`), and polling does not change it. Wait for the event, then ask, and ask again after a moment: the first answer may come before the picture is drawn. |
| `GET /api/companion/zones` | - | Returns per-surface legibility stats (`SurfaceZoneStats`), blurry/shadow/clutter/unmapped rect clusters, scanned `room_features`, and active policies. |
| `GET /api/companion/events` | `?since=<seq>` | Returns what happened after event `<seq>`: `protocol`, `latest_seq` and `events`, each with `seq`, `kind`, `at_s`, `message`, and `position` and `data` when it has them. |
| `POST /api/companion/vision` | `{"mode"?: "simulated_wall", "mask_blurry_zones"?: true, "mask_fill"?: "transparent", ...}` | Refused to an outside AI ("... The owner changes this in lumap, on the AI Companion card."): the owner sets what the AI sees in lumap. |
| `POST /api/companion/surfaces` | `{"allow"?: ["wall"], "block"?: ["lamp"], "clear"?: false}` | Refused to an outside AI, like `vision`: the owner sets which surfaces it may use in lumap. |
| `POST /api/companion/move` | `{"x": 0.4, "y": 0.5, "surface"?: "...", "size"?: [0.24, 0.24], "instant"?: false}` | Move safely (automatically clamped out of blurry/shadowed/user dead zones). |
| `POST /api/companion/say` | `{"text": "Hello!", "mood"?: "happy", "duration"?: 6.0, "speak"?: true}` | Show a speech bubble and optionally speak aloud via OS TTS. |
| `POST /api/companion/card` | `{"title": "Build", "body": "...", "bullets": [...], "progress": 0.8, "clear"?: false}` | Display or clear a structured card beneath the avatar. |
| `POST /api/companion/mood` | `{"mood": "thinking"}` | Change expression (`neutral`, `happy`, `thinking`, `listening`, `speaking`, `alert`, `sleepy`). |
| `POST /api/companion/avatar` | `{"path": "C:/path/to/face.png"}` | Load a custom face portrait (empty restores procedural face). Asks first: waits for the owner's yes. |
| `POST /api/companion/avatar_rig` | `{"rig": {"kind": "sprite_sheet", "path": "...", "cols": 4, "rows": 7}}` or `{"clear": true}` | Animate the face with a sprite sheet or layered parts. Asks first: waits for the owner's yes. |
| `POST /api/companion/dead_zones` | `{"label": "Window", "rect": [0, 0, 0.25, 0.3], "reason": "window"}` | Add, `{"remove": "<id>"}`, or `{"clear": true}` user dead zones (adding just runs; removing and clearing wait for the owner's yes). A zone added here is a rectangle; one made by *Block surface* also carries the surface's `outline` (points round its edge inside `rect`), and only the outline is kept out, so the bare wall round a tilted or curved surface stays usable. |
| `POST /api/companion/tell` | `{"text": "put a globe on the shelf", "question"?: 7}` | What a person types to the companion (up to 2000 characters), or their yes or no to a question. From an outside AI a yes counts for nothing. |
| `POST /api/companion/hush` | - | Stops it speaking now. |
| `GET /api/companion/ambient` | - | The ambient scene in plain words: `pieces` (id, surface, `shows` such as `"clock"` or `"globe"`, zone, visible, `drawn_now`), the room's `surfaces` (id, name, `nicknames`, scanned `features`, `number`, `projector`, `center`, `size`, `area`, `across`), `can_put` (widgets, looks, 3D illusions, soundscapes), and `may_change` / `why_not`. |
| `POST /api/companion/ambient` | `{"op": "remove", "shows": "the clock"}` | Change the ambient scene by name (see below). `200 {"ok": true, "will": "..."}`; `409 {"error", "candidates"}` when a place or piece is unclear; `403` while a show has the room or when the person has not allowed it; `503` while the companion is off. |

The events: `person_entered`, `person_left`, `placement_clamped` (a move was put somewhere else),
`notification`, `speech_finished`, `vision_changed`, `ambient_changed` (an ambient change, or its
refusal), `user_message` (what the person typed, below) and `user_speech` (what they said aloud).

### Being told things from lumap (`user_message`)

The companion card has a talk box, "Talk to" and the companion's name. lumap answers everyday requests by itself, on this computer; what it does not understand goes to an AI. Either way the words are published on the event feed (`/api/companion/events`, `/lab/companion/events.json`, the MCP `companion_events` tool) as a `user_message` event: `{"kind": "user_message", "message": "The person says: ...", "data": {"text": "...", "from": "lumap" | "speech" | "phone", "answered_by": "local" | "outside_ai" | "copilot" | "nobody"}}`. `local` means lumap has answered it already.

- **One answer, never two.** lumap counts an outside AI as connected while something has read the event feed (over any of the three) in the last 30 seconds, and marks the message `outside_ai`; an outside AI answers only those (`messages()` in the SDK clients), within 15 seconds: after that lumap answers in its place. Otherwise, when the Co-Pilot is turned on in Settings, the message is marked `copilot` and lumap's own Co-Pilot answers it. The card says which of the two will answer before anything is sent; `nobody` means neither is there yet.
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
| `show` / `hide` | - | `{"op": "hide"}` |

- **`what`** is one of `{"widget": "clock"}` (also `hands clock`, `now playing`, `devices`, `timer pomodoro`, `countdown`, `moon sun`, `photo frame`, `quote of day`, `todo list`, `message board`, `weather local`), `{"look": "Candlelight"}`, `{"illusion": "globe"}` (also `box hole`, `sprite`), `{"soundscape": "rain"}` (given to the piece already on that place), or `{"name": "..."}` for any of them.
- **A place** is a surface's id, its name in words (`wall-left` is "the left wall"), one of its **nicknames** (set in the surface inspector, or with the `set_surface_nicknames` command), `"surface N"` (the `number` the listing gives), a **scanned feature** on it (with a scan, the edges and corners it found, by name such as `long ledge, upper left`; the listing gives each surface's `features`; a feature on more than one surface comes back with the candidates), or a position worked out from where the surfaces sit on the projectors: `left`, `right`, `top`, `bottom`, `middle`, `smallest`, and `in front` / `main` / `biggest` (the largest, most central). Words that are not positions narrow the choice ("the wall in front" looks among surfaces with "wall" in their name or nicknames). No camera or scan is needed: without a scan there are simply no features.
- **`zone`** is `whole`, `middle`, `top`, `bottom`, `left`, `right` or a corner (`top left`); without one a widget finds a free, sharp spot by itself and anything else takes the whole surface.
- Ambiguous instructions such as "surface 2" when one surface is numbered 2 and another is called `surface-2`, two clocks for "the clock" (say `"all": true` to take both), or an unknown place, come back as `409` with the `candidates` so the AI can ask the person which.
- **One undo step each**, named `Companion: ...` in the editor's undo list, kept in the room's ambient file like any ambient edit. Nothing changes while a show has the room (a running cue list, music, a fade).
- **Permission**: *Let the AI change the ambient scene* in the studio's Voice & Senses tab (beside *Allow AI to access live camera*), on by default; `allow_ambient_edits` in `[companion]`.

The same requests are MCP tools in the `companion` profile (`companion_ambient`, `companion_ambient_change` with the request as its arguments), `/lab/act` (`{"do": "companion", "ambient": {...}}`), and command-bus commands that the Co-Pilot and the MCP `show` / `studio` profiles get (`ambient_add_piece`, `ambient_remove_piece`, `ambient_replace_piece`, `ambient_move_piece`, `ambient_set_piece`, `set_surface_nicknames`, and the `ambient` query).

### MCP

`POST /api/companion/mcp` (Streamable HTTP, `Authorization: Bearer <key>`; `?token=` works too, but ends up in logs) and `lumap mcp-companion --remote <host:port> --token <key> [--profile companion|show|studio]` (stdio) serve the same tools. The key is the one Connect AI copies for a profile, and it decides the tools: `--profile` may only ask for fewer (see [MCP](mcp.md)). The `companion` profile has:

- reading: `companion_state`, `companion_zones`, `companion_view` (PNG; the live camera only for 30 s after a person's message to you, as `view.png` above), `companion_events`, `companion_ambient`;
- acting: `companion_move`, `companion_say`, `companion_card`, `companion_mood`, `companion_ambient_change`;
- setting up (the same bodies as the `POST /api/companion/*` routes): `companion_avatar`, `companion_avatar_rig`, `companion_vision`, `companion_surfaces`, `companion_dead_zones`. The same rules hold as over HTTP: `companion_vision` and `companion_surfaces` are the owner's and are refused, a new face and deleting a keep-out place wait for the owner's yes.

`show` and `studio` add tools generated from the command bus: `lumap_<command>` for each command the profile allows (run straight away), `lumap_query_state`, `lumap_query_cues`, `lumap_query_command_schema`, and `lumap_preview`. `lumap_preview` takes `{"command": {"cmd": "set_param", "address": "/surface/logo/opacity", "value": 0.25}}` (the same fields as the command's own tool) and answers what it would do without doing it, worked out by the editor: `ok` (or `refused` with why, from the bus's dry run as the MCP actor), `diff` (`path`, `before`, `after` lines, as on the Co-Pilot's approval card) and `ghost` (each touched surface's outline in normalised output space, `added`, `changed` or `removed`). The show, its undo history and its unsaved flag are left alone; if the editor does not answer within 2 seconds the call returns an error. The studio's Connect AI tab copies the set-up for Claude Desktop (`claude_desktop_config.json`: runs `lumap mcp-companion`) and Cursor (`.cursor/mcp.json`: the HTTP endpoint).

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

## Rights and Undo tonight

`lumap-core::companion::rights` is one table that sorts every bus command into one of three
groups, `CompanionRight::DoesIt`, `AsksFirst` and `Never`. `command_right` matches every
`Command` variant with no wildcard arm, so a new command does not compile until it has a group, and
the test `every_command_is_in_exactly_one_right_group` checks the table.

| Group | Commands and parameters |
| --- | --- |
| `DoesIt` | the ambient pieces and scene (`ambient_add_piece` ... `ambient_set_piece`, `apply_atmosphere`, showing or hiding the ambient scene), the companion itself (`companion_move`, `companion_mood`, `companion_look_at`, `companion_quiet`, `companion_card`, and `set_param` on `/companion/x`, `/y`, `/surface`, `/mood`, `/say`, `/card`, `/quiet`, `/look`, `/page`), ambient brightness, style and night, the controller light bar, timers and pins, and a sound level that goes down or stays where it is, judged against the value that address holds now (`/music/volume` against the music's volume, `/ambient/sound_level` against the ambient sound) |
| `AsksFirst` | cues, storing a cue, stopping a show, blackout, games, adding and renaming surfaces, mapping the room, and surfaces' nicknames, looks, calibration overlays, opening and closing one projector window, any sound level higher than its address holds now (or one it cannot read), any `set_param` that names a person or a spotlight, and every parameter not listed in the other two groups |
| `Never` | `scan_all`, `align_check`, `rescan_displays`, `go_live`, `leave_live`, `undo`, `redo`, `save`, `toggle_projectors`, `apply_room_effect`, `select_surface`, and `set_param` under `/camera`, `/scan`, `/record`, `/network`, `/remote`, `/share`, `/web`, `/tls`, `/auth`, `/key`, `/file`, `/rights`, any `/companion/allow_*`, the companion's vision and its allowed and blocked surfaces |

`RightContext` can move a `DoesIt` command up to `AsksFirst`: `target_is_person`, or an
`estimated_cost_cents` over `COST_ASK_ABOVE_CENTS` (1; `spend_right` and `cents_rounded_up`).
`Actor::Companion(CompanionAsker)` records who asked (`owner`, `phone`, `guest_phone`, `voice`,
`outside_ai`, `co_pilot`). `companion_command_right` sorts the HTTP companion commands and
`local_intent_right` the offline phrases into the same groups: moving, speaking, a card, a mood
and a keep-out place it just does; turning it on or off, its face and deleting keep-out places it
asks first; its vision and its surface policy it never does. Undo is the only offline phrase that
asks first.

**One gate.** `Editor::companion_verdict` (`state/companion_rights.rs`) is the only place the
groups become a decision, and every road calls it: it refuses `Never` with "The companion is never
allowed to ...", refuses every action and sound from a guest's phone (guests may only ask
read-only questions and read written answers, limited to 6 a minute per phone and 20 a minute per
guest link across re-joins via `GuestQuestionLimiter`), and holds `AsksFirst` for a yes. A bus dispatch as `Actor::Companion` goes through it
(`check_companion_dispatch_rights`; `dispatch_approved` is the yes, and the guest's phone id rides
in `batch_id`). Nothing waits: a refusal or a question is said at once.

**A yes that works.** Many `AsksFirst` commands are lumap's own controls (`AuthScope::LocalUi`),
which `Actor::allows_scope` never grants the companion. `Editor::scope_allows`
(`command_bus_tonight.rs`) lets such a command through for one dispatch only when the table
says `AsksFirst` and either the owner's yes for that command, given at the computer, is
waiting (`dispatch_approved(env, now, YesFrom::Computer)`, taken once) or it is only tried (a
dry run, so its card can be shown); a guest's phone never passes, and the live rules still apply
after the yes. `YesFrom` (`state/copilot_card.rs`) says where a yes was given: `Computer` is the
Co-Pilot panel's **Approve** buttons, the companion card's Yes button and a yes typed in lumap's
own box (`CompanionAsker::Owner`); a phone or a voice is `Away`. A phone's yes on a card for one
of lumap's own controls (`needs_yes_at_computer`) is refused by
`AssistantState::decide_approval_from` with `NEEDS_YES_AT_COMPUTER`, and the card stays up for
the computer; an `AsksFirst` command of any other scope still runs on a paired phone's yes. Going live, leaving show mode, undo and
redo are `Never`: show mode is the owner's alone, and undo would take back the owner's own
work (*Undo what it did tonight* takes back the companion's). Saving writes the show's file,
and showing or hiding the projector windows and a room effect are done by lumap's own window,
so a yes would run nothing; they are `Never` too, as is selecting a surface (the editor's
selection is the owner's, and the companion has no use for it). When any of the six shell-only
commands (`save`, `toggle_projectors`, `rescan_displays`, `scan_all`, `align_check`,
`apply_room_effect`) is sent directly on the headless command bus, it returns an error with a
plain sentence telling the person what to do instead (never `deferred-to-shell` or fake success). The test
`every_asks_first_command_runs_after_a_yes_and_every_never_is_refused` walks
`command_examples` and fails when the table promises a yes that the bus refuses.

| Road | Who asked | How it reaches the gate |
| --- | --- | --- |
| Offline phrase (`tell_companion_as`) | typed in lumap: `owner`; spoken: `voice`; a phone: from its link | `local_intent_right`; a guest may only ask read-only questions (`WhatTimeIsIt`, `WhatCanYouDo`) for a written reply (no sound, no room change, no ending quiet or focus), and anything else is refused with a plain sentence; guest messages are marked `"A guest says: ..."` in the event feed and never reach Claude or an outside AI |
| Claude answering the companion | whoever sent the message (`CompanionRun::asker`) | every tool call is tried and run on the bus as `Actor::Companion(asker)`; `Never` is refused before any card, and a step skips its card only when the table, weighed with `companion_right_context` (a light on a person, the sound level), says `DoesIt`; only a step whose card the owner approved runs with `dispatch_approved`, any other meets the gate as it is |
| Paired owner or room phone, guest phone (`/api/companion/*`, `/api/companion/tell`, `/api/companion/ambient`) | `RemoteRole::asked` wraps the request in `RemoteCommand::Asked` with `companion_asker_for` and the remembered phone's id (never a seat code) | move, mood, card and on or off go through the bus; the rest, ambient changes included, through the gate with `companion_command_right` |
| Outside AI: MCP, or the HTTP companion API with the full or room token and no paired phone | `outside_ai` (`Asked` with `outside_ai`, or a bare companion request) | the same gate as a phone, but it may never say yes (nor answer a Co-Pilot card, `POST /remote/assistant/approve`), and a refused companion setting says the owner changes it in lumap; `/api/companion/ambient` changes are `DoesIt` and kept for tonight |
| Start of a Claude run | whoever sent the message (never a guest: `companion_may_spend` refuses a guest at any price) | `AssistantState::companion_run_estimate_cents` prices the run with `price_per_million` over its prompt, tools, history and output for every turn, capped at its budget; `Editor::companion_may_spend` asks first over a cent |

A bus command costs nothing (it runs on this computer), so the bus passes 0 cents; only a Claude
run spends money. `CompanionAsk` holds the one request waiting for a yes; "yes" or "no" typed or
spoken, **Yes, do it** under the talk box, or `Editor::approve_companion_ask` answers it, and
`may_say_yes(answerer, raiser)` lets `owner` and `phone` approve any ask, while `voice` may
approve only asks raised by `owner` or `voice` (others reply with `SPOKEN_YES_NEEDS_TAP` and keep
the waiting ask open). A question lapses after
`ASK_LAPSES_AFTER_SECS` (60 s) and the companion says nothing was done; a late yes runs nothing.
While one waits, a new question from an outside AI or the Co-Pilot is refused with a sentence, and
one from the owner, a phone or a voice replaces it by saying which question now waits. Each
question has an `id`: **Yes, do it** and **No, leave it** answer the question they were drawn for
(`approve_companion_ask_for`, `decline_companion_ask_for`). Starting or stopping show mode drops a
waiting question, and a new or opened show starts with none. A phone message that does not say who
sent it is a guest's, and a Co-Pilot queue that lost track of its senders treats each message as a
guest's. The owner's own clicks, keys, OSC, MIDI and the show and studio MCP profiles are not the
companion and do not pass the gate.

A guest phone may only ask read-only questions and read written answers; every command that
changes the room, ends quiet or focus, or makes sound is refused at the companion gate with a
plain reason (`Err(why)`, never `done`).

**Live camera view and helper clocks.** For `GET /api/companion/view.png` in `live_camera` mode,
a wake-word utterance from an ear helper (`LUMAP_STT_CMD` or `lumap-ears`) opens the 30-second
camera window only when the current helper sent an `open` event with a finite `at_s`, the `final`
event carries a finite `start_s`, and the mapped span lies within `[opened_at, now]`. Anything
else is treated as untimed and cannot open the camera view. The push-to-talk button still works as
before. A program's alert (`mood: "alert"`) never opens the 6-second microphone follow-up window.
Point `LUMAP_STT_CMD` directly to the recogniser binary rather than a wrapper shell or `.cmd`
script so muting stops it cleanly.

**Undo tonight.** Each companion change, from a Claude run or an offline phrase, is kept in
`bus.tonight` with its evening (`lumap_core::undo::evening_key`, which rolls over at 06:00 local
time), the time, who asked and a sentence. `Editor::undo_what_companion_did_tonight` reverses the
ticked ones, newest first, by making the opposite change: a three-way merge of the project before
and after each step, so a value the owner changed since is kept and named in
`TonightUndoReport::kept`, never rolled back. The list holds one evening: `push_tonight` drops
other evenings' lines, lets an undone line or one older than the newest `TONIGHT_UNDOABLE` (200)
go of its two copies of the show (`TonightRevert::LetGo`: listed as too old to undo, never ticked,
never reversed, counted in `TonightUndoReport::too_old`), and keeps at most `TONIGHT_LINES`
(1,000). Each step's reversal is its own three-way merge, so a let-go older step never makes undo
touch the wrong value: the show is undone back to just after it.

## Drop-in SDK Export

Click **Export Companion SDK…** in the studio's Connect AI tab, under *Developers*, (or `{"do": "companion", "export_sdk": "<dir>"}`) to write:
- `companion_protocol.json` (schema + current room `safe_spots` + `dead_zones`)
- `lumap_companion.py` (zero-dependency `CompanionClient`; sends `Authorization: Bearer` from `token` or `LUMAP_TOKEN`)
- `lumap_companion.mjs` (zero-dependency ES module `CompanionClient`; sends `Authorization: Bearer` from `token` or `LUMAP_TOKEN` and throws on non-OK HTTP status)
- `README.md`
- `mcp_tools.json` (each MCP tool of the `companion` profile with its input schema, and the endpoint)
- `avatar_rig_examples.json` (a sprite-sheet and a layered rig to post to `avatar_rig`)
- `claude_desktop_config.json` and `cursor_mcp.json` (client set-up with `PASTE_YOUR_LUMAP_TOKEN` in place of the token, since the folder may be shared)
