---
id: offline-intents-through-the-bus
title: What the companion does from an offline phrase goes through the command bus
status: open
priority: 3
area: companion
files: [crates/lumap-session/src/state/companion_tell.rs]
depends: []
added: 2026-12-20
---
Offline phrases pass the same rights gate but change the room through their own helpers, so they miss the audit log and live policy. Map the room-changing intents to bus commands sent as Actor::Companion. Also: sync_companion_tonight stores history.top_mark(), which can belong to an older step, so undoing one line can mark another undone: store the mark made for that step.

## Added 2026-12-22 (todo review: where it lives, UI/UX, done; read from the code, not run)

Where it lives. Offline phrases are handled in
`crates/lumap-session/src/state/companion_tell.rs` and `companion_tell_actions.rs`; the
command bus is `crates/lumap-session/src/state/command_bus.rs` (`Actor`, `LivePolicy`), with
"Undo what it did tonight" in `command_bus_tonight.rs`. `Actor::Companion` is already used by
the phone's path (`crates/lumap-app/src/editor/panels/steps/companion_tell_ui.rs`).
`sync_companion_tonight` and `top_mark` are not found by grep on 2026-12-22: the second
fault may have been fixed or renamed, so find where tonight's undo marks are stored before
changing it.

UI/UX. Mostly internal, but a person can notice three things, so check each:
- What the companion did from an offline phrase now appears in the same list as everything
  else it did ("Undo what it did tonight"), with the same words.
- During a show, a phrase that would change the room is refused the way any other command
  is, and the companion says so in a sentence ("I cannot change that while the show is
  running."), instead of doing it through the side door.
- Undoing one line undoes that line and no other.
Nothing new to press, no new words beyond the refusal, nothing on the projector.

This changes what the companion may do, so it gets a reviewer who did not write it.

Done looks like: a test says an offline phrase that changes the room through the real way in
(the tell route or the editor's tell call) and finds a bus command by `Actor::Companion` in
the audit log; the same phrase during a show is refused with its sentence; a test makes two
companion changes, undoes the first from the list, and the second is still marked done.
Words to update: `docs/interactive/companion.md`, `docs/developers/companion.md`,
`CHANGELOG.md`.

## Docs & ADRs to update

- The page that explains it (docs/rig/scan-details.md, docs/interactive/companion.md or docs/interactive/phone-remote.md); CHANGELOG.md.
