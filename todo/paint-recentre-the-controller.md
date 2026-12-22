---
id: paint-recentre-the-controller
title: While painting with a controller, one press puts the aim back in the middle
status: open
priority: 3
area: rig
files: [crates/lumap-app/src/editor/panels/steps/pads_ui.rs, crates/lumap-session/src/state/lamp_placing.rs, docs/rig/controllers.md]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** *Recentre* exists only while a lamp is placed with a controller (`steps/pads_ui.rs`, `state/lamp_placing.rs`). `docs/rig/controllers.md` promises *Reset center* and *Center aim* while painting, and a *Soft brush* or *Crisp pen*. `docs-dead-labels-and-the-list-that-excuses-them` takes dead words out of the guide; it does not build them.

**What a person meets.** The gyro drifts, the brush is a hand's width off the aim, and nothing brings it back but putting the controller down.

**Done looks like.** A button on the paint panel and one on the controller put the aim in the middle of the wall while painting, without drawing a line there. A test drives painting with a fake pad, drifts it, presses the button and sees the next stroke start in the middle. Soft brush and crisp pen are built as two brushes or their words go.

**UI/UX.** *Recentre*, the same word as for lamps, with that accessible name, beside the choice *Controller*; the hint says which button does it ("or press <button>"). The wall shows the pointer in the middle for a moment and no words. The phone does not change. Signal and live are the only colours (D8); say trouble with words and an icon.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- `docs/rig/controllers.md`, `docs/terms.json`, the card controller-gyro-radial-menu-and-grab.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
