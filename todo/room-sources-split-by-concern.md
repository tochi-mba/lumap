---
id: room-sources-split-by-concern
title: The room effects' loop, hands and runtime are files of their own
status: open
priority: 3
area: session
files: [crates/lumap-session/src/room.rs]
depends: []
added: 2026-12-22
---
Split out of `lints-and-splits-mean-something` on 2026-12-22; counted by script over the tracked `.rs` files then, nothing was built or run.

**What is true today.** 70 `.rs` files are at 950 lines or more (51 on 2026-12-20), 26 of them at 990 or more and two at exactly 1000, the limit `cargo xtask file-lengths` holds. None is over it. No other kind of file is near. `crates/lumap-session/src/room.rs` (998 lines) is listed by 23 to-dos and named by 69.

**What to do.** Three groups are already apart in it: the source and its drawing thread (`RoomSource`, `State`, `render_loop`, `render`), turning what the camera saw into places on the wall (`to_source`, `mirrored`, `hand_on_source`, `pen_position`, `map_hand_to_projector`), and `Runtime`, which attaches a live source to each room source of the show (about lines 681 to 995). Move the second and the third into `room/`, where the effects already are. Moves only: public paths stay the same through `pub use`, so no caller changes.

**Done looks like.** `room.rs` is under 700 lines, each new file has one concern that its first line names, and no new file is over 700. What an effect draws is unchanged.

**How it is proved.** `cargo xtask file-lengths`; `cargo nextest run -p lumap-session --all-features` gives the same number of tests and the same results before and after; `git diff --color-moved` shows moved lines, `use` lines and visibility only.

**UI/UX.** No UI: nothing on screen, on the phone or on the wall changes.

**Gate work: no.** Build it before landing. Its tests in `room/tests.rs` compare pictures, so run them, not only a check.

## Docs & ADRs to update

- `CLAUDE.md`, Layout, `lumap-session`: the new file if it names the old one.
- `CHANGELOG.md`: no line, a person using lumap notices nothing.
- ADR: none expected.
