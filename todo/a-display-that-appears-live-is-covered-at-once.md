---
id: a-display-that-appears-live-is-covered-at-once
title: A display that appears in a live show is covered in black at once
status: open
priority: 2
area: rig
files: [crates/lumap-app/src/editor/displays.rs, crates/lumap-app/src/editor/outputs.rs, crates/lumap-session/src/displays.rs, crates/lumap-session/src/displays/book.rs, crates/lumap-session/src/displays/settle.rs, crates/lumap-sources/src/live_input/display_id.rs, docs/rig/projectors.md, docs/perform/when-something-fails.md]
depends: []
added: 2026-12-22
---
Found 2026-12-22 by the readers of right-projector-after-a-restart, by reading, not run.

**What a person sees today.** In a live show the projector's cable comes out and goes back in. Until lumap knows which display it is, lumap has no window there, so the audience sees the Windows desktop: up to 2 s until lumap looks at the displays, then 2 to 3 s of reading (12 s at most). With no answer, or when it is another projector, the desktop stays until somebody presses **Put ... on ...**.

**What they should see.** Black, from the first look at the displays until the picture is back or a person has answered. D6 (show-stop-save-and-crash, item 3) asks the same after a lost projector: black, never the desktop. The lead accepts today's behaviour until this is done.

**Where it lives.** The look every 2 s: `LOOK_EVERY` in `crates/lumap-session/src/displays.rs`, used by `look_for_displays` in `crates/lumap-app/src/editor/displays.rs`. The read: `ask` in `crates/lumap-sources/src/live_input/display_id.rs`, on a thread, and `State::Looking` with `PATIENCE` in `crates/lumap-session/src/displays/book.rs`. No window while in doubt: `waiting_for_monitor` in `crates/lumap-app/src/editor/outputs.rs`. `DisplayBook::came` already names the displays that came during the show.

**To decide when taken.** Never cover the display the editor is on, nor one a program made. A desk monitor plugged in during a show would be black too: say when that window goes. The 2 s before the look stay unless the system can tell lumap at once. A window going full screen in a show can disturb the others: see the notes on DirectX in `outputs.rs`.

**What a test would prove.** Live, a display is added with `take_displays` and no answer has come: a black window is on it, with nothing of the show in it. The answer says it is the projector's own: the picture is there and the black window is gone. The answer says it is another: it stays black and the live bar asks. The editor's own display never gets one. Outside a show none opens. On the rig: pull the cable and put it back, and film the wall.

CHANGELOG: one line under Fixed. The sentence about the Windows desktop in `docs/rig/projectors.md` changes with it.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
