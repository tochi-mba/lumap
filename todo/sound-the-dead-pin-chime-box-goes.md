---
id: sound-the-dead-pin-chime-box-goes
title: The tick box *Memory-pin countdown chime*, which changes nothing, is gone
status: open
priority: 3
area: ambient
files: [crates/lumap-app/src/editor/panels/steps/ambient/piece_audio.rs, crates/lumap-session/src/state/room_audio.rs, crates/lumap-core/src/piece_audio.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** A pin's timer does ring: `collect_due_pin_clips` in `state/room_audio.rs` plays a bowl when it is due. But it builds its own settings and sets `memory_pin_countdown_chime` to true, so the tick box *Memory-pin countdown chime* (`steps/ambient/piece_audio.rs`) changes nothing. The other code that reads it, `step_memory_pin_countdown` in `piece_audio.rs`, is called by tests only.

**What a person meets.** They untick the chime and the pin still rings. (The older note that pins have no chime at all was wrong.)

**Done looks like.** Remove now. No to-do asks for it back, so nothing replaces it. The tick box and `step_memory_pin_countdown` with its tests go; a pin that is due still rings through `collect_due_pin_clips`. A kittest opens *Piece audio & chimes* and finds no *Memory-pin countdown chime* in the accessibility tree and *Work / break completion chime* still there; a session test lets a pin come due and hears one bowl from the fake sound. A file that still holds the old value opens with no error and no warning, and the value is ignored.

**UI/UX.** The tick box is gone, nothing else moves, and a pin rings as before. No guide page names the box, so none changes; its line in `docs/ordinary-names.txt` goes. The phone and the wall do not change.

**Owner decision.** none of D1 to D14 binds it. The lead decided on 2026-12-22: a control that does nothing is a lie on screen, so it goes now. D3 still holds for the ring itself: M mutes it with everything else.

## Docs & ADRs to update

- `docs/ordinary-names.txt`; the cards bedside-dock-winddown-focus-and-pins and spatial-audio-clocks-soundboard-and-gyro.
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.

Note (2026-12-22, worktree-agent-add010ccde36c685f): Written 2026-12-22, not built or run: see docs/plans/untested/sound-the-dead-pin-chime-box-goes.md. The box and step_memory_pin_countdown are gone. Left: the stored field memory_pin_countdown_chime (taking it out makes parts_lost report it as lost in shows saved with the box off, so it is a show-file change, not written first), its line in docs/ordinary-names.txt (another crew holds the file), and the two try-out cards. The due sound is three rising notes in the code, not a bowl.
