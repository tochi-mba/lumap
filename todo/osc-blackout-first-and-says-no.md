---
id: osc-blackout-first-and-says-no
title: OSC: blackout is never stuck behind a fader flood, refusals are said, cue state is sent back
status: open
priority: 1
area: control
files: [crates/lumap-session/src/state/editor_ops.rs, crates/lumap-session/src/state/owner_only.rs, crates/lumap-app/src/editor/panels/steps/osc_addresses.rs, docs/reference/osc.md, crates/lumap-control/src/midi.rs, crates/lumap-control/src/web/auth.rs, crates/lumap-control/src/web/mod.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (the show programmer and developer), read from the code, not run. OSC runs 64 messages a frame in arrival order and drops the oldest past 4,096 (editor_ops.rs 13, 16), so a fader flood delays or loses /show/blackout. Refused or mistyped OSC is logged at debug only (owner_only.rs 47); no cue state is ever sent back. About 30 working addresses are missing from docs/reference/osc.md, among them /source/<id>/color/<r|g|b|a>, six /game/*, six /ambient/* and /screens/cover; none is documented but missing. MIDI is opened once at start and never reopened after an unplug (midi.rs 36, editor/mod.rs 544). Remote and MCP keys are made fresh at every start (web/mod.rs 717), so scripts and AI client set-ups break on each restart. Done: transport and blackout messages are taken first and never dropped; faders are coalesced per address; a refused message is counted in the status bar and answered on /lumap/error; /cue/active and /cue/next go out; osc.md is made from the code's address table and check-site-docs fails when one is missing; MIDI comes back when plugged in; keys are kept in this computer's settings with 'New key'.

## Added 2026-12-22 (todo review: where it lives, UI/UX, done, split; read from the code, not run)

Where it lives, found by grep on 2026-12-22 (now in the front matter): `OSC_PER_FRAME` (64)
and `OSC_WAITING_MAX` (4,096) in `crates/lumap-session/src/state/editor_ops.rs`; the refusal
logged at debug in `crates/lumap-session/src/state/owner_only.rs`; the OSC table the guide is
made from is `OSC_ADDRESSES` in `crates/lumap-app/src/editor/panels/steps/osc_addresses.rs`,
written to `docs/reference/osc.md` by `cargo xtask reference` (so the page is already made
from a table; the fault is that the table is written by hand and lacks about 30 addresses the
code answers); MIDI in `crates/lumap-control/src/midi.rs`; the remote's tokens in
`crates/lumap-control/src/web/auth.rs` (`fresh_token`) and `web/mod.rs`. `/cue/active`,
`/cue/next` and `/lumap/error` are not in the code.

Everything above is "read from the code, not run": write the test that shows each fault
first (a flood of 5,000 fader messages, then `/show/blackout`, and count the frames until
the wall is black).

UI/UX.
- Blackout is the safety control. From OSC it takes effect in the next frame whatever else
  is waiting, and is never dropped. The same for GO, Back and stop.
- A refused or mistyped message is not silent: the status bar shows a count with the last
  one in words ("3 OSC messages refused. Last: /surfce/door/opacity is not an address
  lumap knows"), clicking it opens the list, and the sender gets `/lumap/error` with the
  same sentence. During a show the count is on the live screen's status line, never on the
  projector.
- `/cue/active` and `/cue/next` go to the feedback address when the cue changes, so a
  control surface can show them.
- A controller unplugged and plugged in again works without restarting lumap; the
  controllers card says "Controller unplugged" and then "Controller back".
- Keys for the remote and for assistants stay the same after a restart. They are kept in
  this computer's settings, not in the show file, and "New key" (which cuts off every device
  using the old one) asks first and says so.
- The count and the two controller sentences are text with spoken names.
- Words to update: `docs/reference/osc.md` (through the table and `cargo xtask reference`),
  `docs/perform/control.md`, `docs/rig/controllers.md`, `docs/interactive/phone-remote.md`
  and `docs/developers/mcp.md` for the keys, `docs/reference/troubleshooting.md`,
  `CHANGELOG.md`.

Keys and what a phone or an AI may do are changes that need a reviewer who did not write
them. Keys are never written to the repository or a show file.

Done looks like: a UDP test sends the flood and then blackout to the real OSC port and
finds the wall black within one frame's worth of handling; a test that faders are coalesced
per address; a test that a bad address is counted, shown and answered on `/lumap/error`; a
test that the cue addresses go out on GO; a test (in lumap-app, where the table is) that
every address the code answers is in `OSC_ADDRESSES`; a fake MIDI device removed and
returned; the remote's key the same across two starts and new after "New key".

Split when taken.
1. Blackout and transport first, never dropped; faders coalesced.
2. Refusals counted, shown and answered; cue state sent back.
3. The address table checked against the code, and the 30 missing addresses added.
4. MIDI comes back when plugged in.
5. Keys kept across restarts, with "New key": done in secrets-leave-the-show-file-and-the-rules-panel (it owns where keys live), not here.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U2: 'keys kept across restarts' belongs to secrets-leave-the-show-file-and-the-rules-panel; item 5 points there.
