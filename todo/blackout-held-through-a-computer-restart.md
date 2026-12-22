---
id: blackout-held-through-a-computer-restart
title: A Blackout held when the computer restarts is still held when lumap comes back
status: open
priority: 1
area: app
files: [crates/lumap-session/src/watchdog.rs, crates/lumap-app/src/main.rs, crates/lumap-session/src/state/session.rs]
depends: [show-stop-save-and-crash]
added: 2026-12-22
---
Found 2026-12-22 by the second reader of night-a-restart-does-not-wake-the-room, by reading, not run. Blackout pressed in a live show is written in no file; only the watchdog hands it over to the lumap it starts after a crash. A restart of the computer (lumap started with the computer, the start_up path) does not, so a room put to bed with Blackout comes back lit. Decision D6 (owner-decisions-2026-12-22) says the wall holds black after a crash or a lost projector; this is the same promise for a restart, and belongs with show-stop-save-and-crash (held by the second crew): whoever takes that one decides whether this is a part of it or lands after it. The night change keeps a SLEEPING room dark through every kind of start (the kept 'asleep until' in this computer's settings, state/night_kept.rs, not landed yet); a held Blackout needs the same kind of kept mark, in this computer's settings and never in the show file. Done looks like: Blackout on, the computer restarts, lumap starts with the computer: the wall stays black and the laptop says 'Blackout is on. Press B to bring the light back', with one key to lift it; the mark is cleared when a person lifts Blackout and when the show is closed by hand; a test starts the app the way start_up does with the mark kept and sees a dark wall; a mark older than a day is not trusted silently: lumap asks. UI/UX: plain words, the same words as the live Blackout line; nothing on the projector but black.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-a0b354132bdf401eb): Written 2026-12-22, not built or run: see docs/plans/untested/blackout-held-through-a-computer-restart.md

Note (2026-12-22, second reading): FOR THE OWNER: should a room that was only live (not in Blackout) come back by itself after a power cut? Now it stays black until somebody presses B at the computer, for days if nobody looks. To hold for Blackout only: return `None` for `show_mode` in `black_after_a_stop` (state/held_black.rs) and drop the `r.show` arm in `Held::at_start` (held_black.rs). Still owed: a build, a run and the rig checks in the plan.

Note (2026-12-22, last reading): STOP before landing (last reading, by reading, not run): a press of B waits for the disk before the wall goes dark. editor/frame.rs calls mark_the_black (a flushed write with no time limit) before outputs::show_output_windows. A wall going dark must go dark first and be marked after; the mark comes first only for a wall about to be lit. In a live show the 'show' mark is on the disk already, so nothing is lost by waiting. The tables are in the plan, 'Last reading 2026-12-22'.

Note (2026-12-22, last reading): Sound over a held black (last reading): the wall loops can be heard outside a live show during the second half of a cue's fade, when the cue carries Blackout off (older or hand-written files) and a rule or OSC sends it. Cure: effective_audio_env in state/room_audio.rs asks wall_held_black() too. Give the companion's and the games' gates the same before sound may play under Blackout (live keys). Heard only when a person asks: a phone's speaker knock, bell walk and test chime, and lumap's own previews. After a crash (not a power cut) a web page's browser plays on, and perhaps an ffplay of its own for a song.

Note (2026-12-22, last reading): Decided by the lead, 2026-12-22: closing with X twice leaves the next start black, and that is accepted (the status line and the question now say so). The words 'Press B to bring the light back' stay for a held Blackout: D6's question 'Carry on from here?' belongs to a show that was live and not in Blackout, which is another to-do. STILL OPEN FOR THE OWNER: whether a room that was only live, not in Blackout, comes back by itself after a power cut.
