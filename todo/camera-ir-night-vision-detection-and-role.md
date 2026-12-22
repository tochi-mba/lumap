---
id: camera-ir-night-vision-detection-and-role
title: "Night vision: prove the badge, then a choice saved with the camera, the scan's hint and dark-room jobs"
status: open
priority: 1
area: camera
files: [crates/lumap-core/src/project/camera_slot.rs, crates/lumap-sources/src/camera_hub/night_vision.rs, crates/lumap-app/src/editor/panels/steps/camera_slots.rs, crates/lumap-app/src/editor/panels/steps/camera_light.rs, crates/lumap-session/src/scan/session_tick.rs, crates/lumap-session/src/scan/rematch.rs]
depends: [night-a-restart-does-not-wake-the-room]
added: 2026-12-18
---
Many Wi-Fi body cameras (`ZC_M11_*`) and network cameras light a dark room with infrared and send
a black and white picture. People and movement show well in it; colours are not real.

## Written, not proved (2026-12-22)

- The detector and its hold: `crates/lumap-sources/src/camera_hub/night_vision.rs`, asked through
  `CameraHub::night_vision(device)`, which answers `No`, `NotSure` or `Yes`.
- The badge on the Camera card and on every extra camera's row: `camera_light::night_pill`.
- Borrow a Colour refuses at `Yes` and adds a note at `NotSure`; Place by light says it cannot see
  its patches at either.

What it does, and how to check it: `docs/plans/untested/camera-ir-night-vision-detection-and-role.md`.

## Which job is on which side (found by reading)

| Job | Goes by | In night vision |
|---|---|---|
| Presence, zones, movement (`lumap-vision/src/motion.rs`) | brightness | goes on |
| Shadows (`shadow.rs`) | brightness against what the scan expects | goes on, fainter: the lamps fill them in |
| Beam dimming (`lumap-session/src/beam.rs`) | brightness against the scan's own photos | **keeps the projector dark** after a switch, part 4 |
| Torch and laser spots (`spots.rs`) | brightness | goes on |
| Finding a controller's lamp (`spots::locate_beacon`) | how much brighter, not the colour | goes on |
| Hands (`hands.rs`) | a trained model fed the picture; no skin colour rule | goes on, not tried |
| Scan stripes, lag, drift checks | brightness | goes on |
| Borrow a Colour | colour | refuses (written) |
| Place by light (`scan/placement.rs`, `signal_share`) | colour | says so (written) |
| The scan's colour photo: faces found, wand, room picture | colour differences | open, part 3 |
| Matching a new scan to the old one (`scan/rematch.rs`) | 15 to 25 % colour | open, part 3 |

## Left, one change each

First of all: **a camera already in night vision when lumap opens it, the usual case at night, gets only
*Night vision?***, and the hub forgets a *Night vision* it knew once nothing uses the camera. Part 2 is
the cure. Until then Borrow a Colour adds its note, does not take a grey thing by itself, and takes one
only when a person presses *Take it as it is*. Remembering the verdict in the hub was weighed and left
out: it would make a wrong *Night vision* outlast the camera (second reading, in the untested file).

### Part 2: a choice saved with the camera (the show file: built, tested and reviewed, never written first)

Why it matters: the detector cannot tell a camera that was in night vision before lumap opened it
from a grey room. That is the usual case at night, and it stays *Night vision?* until somebody
can say so.

- `CameraSlot` in `crates/lumap-core/src/project/camera_slot.rs` gets
  `#[serde(default, skip_serializing_if = "NightVisionMode::is_auto")] pub night_vision:
  NightVisionMode` with `Auto`, `On`, `Off`.
- Migration rule (CLAUDE.md): an optional field with a serde default needs no `SCHEMA_VERSION` bump
  and no `migrate_N_to_N+1`. Prove it: a literal old file opens and saves the same, byte for byte,
  and `Auto` is never written. Every `CameraSlot { .. }` literal in the workspace, tests included,
  needs the new field.
- The show's main camera often has no slot (only `camera.device`): decide where its choice is kept.
- `CameraHub` is told each camera's choice every frame, as `show_view` is told the turn; `On` and
  `Off` win over the detector in `night_vision()`.
- Selector on the row, labelled *Night vision*: *Find out by itself*, *On*, *Off*. Accessible name
  `Night vision of <id>`. A UI test finds the three choices by name.
- Edits go through `editor.edit`, so Undo works.

### Part 3: the scan (files held by other crews; nothing was edited there)

- `crates/lumap-session/src/scan/session_tick.rs`, in the `pattern == PatternFrame::White && !aux_wb`
  block, at `self.white_color = Some((*photo).clone());` (fourth crew). `rest()` keeps what the hub
  knew when the scan began, so `hub.night_vision(&self.camera)` answers there. Where it is not `No`,
  remember it on the session; do not stop the scan.
- `crates/lumap-session/src/scan/session.rs`, beside `white_color: Option<Rgba>` (fourth crew): the
  flag that remembers it, cleared where `white_color` is.
- `crates/lumap-session/src/scan/dimming.rs`, at `self.white_color = Some(colour);`: the retaken white
  photo replaces the first one, so the flag has to be set again there.
- `crates/lumap-session/src/scan/workers.rs`, `dispatch`, where `white_color` is taken (second crew):
  carry the flag into the scan's result, so its story can say "The camera saw in black and white, so
  this scan's photo has no colour."
- `crates/lumap-session/src/scan/data.rs`, `find::from_camera(color, ..)` (second crew): faces that
  differ only in colour run together. Say it with the result; no other check is needed.
- `crates/lumap-session/src/scan/rematch.rs`, `pair_cost`, `let color = rgb_distance(..)` (nobody
  holds it; left because it moves a person's surfaces): when every face of one scan has equal
  channels and the other scan's do not, leave the colour term out and share its weight among the
  rest. `has_twin` uses `rgb_distance` too, inside one scan: leave it.
- The hint before a scan, only when stripes really wash out: "The camera's night light is on and may
  wash out the stripes. If the scan fails, turn night vision off on the camera for the scan." Shown
  once, with *Got it*. The badge beside `camera_pill` in
  `crates/lumap-app/src/editor/panels/scan/preflight.rs` belongs to this part.

### Part 4: dark-room jobs

- **Beam dimming after a switch.** `Judge::look` calls a pixel somebody when it is 18 levels
  (`ShadowSettings::margin`) brighter or darker than the scan's photos explain. Infrared lamps that lift
  the wall by 18 or more make all of it somebody, and the projector goes dark. A dark projector leaves
  the room dark, so the camera stays in night vision and the light may never come back by itself. It
  errs on the safe side, except where the lamps burn out wall and person alike (both near 255): there
  nobody is seen. The card should say why, from `hub.night_vision`. No light is let through where lumap
  cannot tell (decided, D1: see the note at the end).

- Where a camera's job is chosen: "Good for seeing people in the dark".
- Prefer a night-vision camera for presence and beam dimming. This changes when the wall lights or
  dims, so it is never written first. The path light fires only when *Movement wakes the room at
  night* is on; a camera's night vision must not turn it on or make it fire more often.
- Tuning motion and hands for infrared is `vision-ir-dark-room-presence-and-hands`.

### Small things

- *Choose another camera* as a button on the Borrow a Colour card.
- Tinted night pictures (pink or green) count as colour today, and so does one whose colour channels are
  noisy. One hue all over does not tell a tint from a room lit by one warm lamp or a blue projector: the
  three measured the same. Needs pictures from real cameras.
- A dark room lit only by the projector, going from a coloured show to a black and white one, is called
  *Night vision* wrongly. The app knows what the projector shows; the hub does not.
- Switching a camera's infrared lamps over the network (ONVIF): needs a real camera; add a task if
  it is wanted.
- Not wanted here: more light from the projector to help a camera see.

## Docs & ADRs to update

- `docs/rig/camera.md` ("When a camera sees in the dark"): the selector, once it exists.
- `docs/ambient/presence.md`: a pitch-black room with an infrared camera (part 4).
- `docs/reference/troubleshooting.md`: stripes washed out by the camera's own lamps (part 3).
- `docs/terms.json` has "night vision". `docs/ordinary-names.txt`: the selector's choices (part 2).
- `docs/adr/`: how night vision is told from a grey room, and why the choice needs no schema bump
  (part 2).
- `CHANGELOG.md`, and the What's new page of the release it lands in.
- `tryout/wifi-camera-bodycam-zc-m11.md`: the steps under "To check on the real rig" in the untested
  file.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: the feature is 'Beam dimming', never 'Eye-safe' (D1; somebody-is-in-the-light owns the name: it is a comfort, not a safety device). And (audit C21) the 2 AM bedside path light fires only when 'Movement wakes the room at night' is on, which night-a-restart-does-not-wake-the-room makes off by default; added to depends.

Note (2026-12-22, worktree-agent-af52bc13df8491e24): Written 2026-12-22, not built or run: see docs/plans/untested/camera-ir-night-vision-detection-and-role.md

Note (2026-12-22, worktree-agent-af52bc13df8491e24): Lead 2026-12-22, decided and not written yet: (1) when the camera Beam dimming relies on switches to night vision, the projector stays dark where it cannot tell, and lumap says why (D1: light stays off people; dark is the safe side). (2) The app tells the camera hub what the projector shows, which stops the false 'Night vision' after a coloured show goes to black and white. (3) Tinted or noisy infrared waits for real pictures from the owner's camera; no threshold moves before that.

Note (2026-12-22, worktree-agent-af52bc13df8491e24): Last reading: holding a coloured thing over half of the picture for ten seconds in a grey room, as the hover line suggests, and taking it away again turns 'Night vision?' into a wrong 'Night vision' (Night::take, BROAD). The hover line and the guide do not say to hold it for ten seconds either.
