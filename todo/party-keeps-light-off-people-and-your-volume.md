---
id: party-keeps-light-off-people-and-your-volume
title: A party keeps beam dimming on, and starts at your brightness and music volume
status: open
priority: 1
area: app
files: [crates/lumap-session/src/party.rs, crates/lumap-session/src/state/new_show/party.rs, crates/lumap-app/src/editor/beams.rs, docs/perform/party.md]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**Why priority 1.** Safety: at a party the most people, children too, stand in full light with nothing dimming it (D1 binds it).

**What is true today.** A party is a show of its own. `room_of` in `party.rs` copies the room and `camera.view`, not `camera.views`; `beam_cameras` in `editor/beams.rs` needs a camera there with beam dimming on, so a party has none. `docs/perform/party.md` says it out loud: the party's show opens no camera. No code was found that carries over the show's Master or music volume; a new project starts both at full.

**What a person meets.** The evening with the most people, children too, in front of the projector is the one where the light does not go off them. And a room set to half brightness and quiet music jumps to full of both.

**Done looks like.** A room whose show has beam dimming keeps it in the party: the same camera, the same map, and the same behaviour when that camera is lost. The party starts at the open show's Master and music volume. Tests start a party through *Party now* from a show with a dimming camera, Master at 0.5 and volume at 0.3, and find all three; one drops the camera and sees 30 %. Then a check with a person in the beam (`beam-dimming-on-the-real-rig`). A reviewer who did not write it.

**UI/UX.** The question before the party says it in one line: "Beam dimming stays on, with <camera>." or, with none, "Nobody watches the beam: light can reach people's eyes." with an icon. The camera pill shows that a camera is open. The phone shows the same Master and volume as the computer. The feature is never called "Eye-safe". No words on the wall. Signal and live are the only colours (D8); say trouble with words and an icon.

**Owner decision.** D1: light stays off people; the name is "Beam dimming"; guard camera lost means 30 % with a card. D2: the open camera must not start a recording.

**Split when taken.** 1. Beam dimming (first, safety). 2. Master and music volume.

## Docs & ADRs to update

- `docs/perform/party.md` (the row that says the party does not dim), `docs/rig/beam-dimming.md`.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
