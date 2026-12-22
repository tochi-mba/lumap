---
id: scan-names-the-real-fault-before-it-starts
title: Before a scan, the advice names the real fault: an upright phone, a wall too bright
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/framing.rs, crates/lumap-session/src/scan/story.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `framing.rs` puts *Cut off* and *Blocked* first and adds the black bars of an upright phone (`Problem::Bars`) last. `pauses()` leaves bars out, and the guide in `scan/story.rs` takes the first problem that pauses. So the bars are never what the person is told. The audit adds that a burnt wall reads as *Cut off*; that half was not traced, so prove it with photos first.

**What a person meets.** The phone stands upright. lumap says something is in the light. They look for something that is not there.

**Done looks like.** When the picture has bars, that is said first, and gaps the bars explain are not called *Blocked*. When light burns the wall, that is said before *Cut off*. Tests feed `check` drawn photos: an upright phone, a burnt wall, a really blocked one and a really cut one, each with one right first sentence; a kittest sees that sentence on the scan sheet.

**UI/UX.** One fault at a time, and what to do: "The camera's picture is upright. Turn the phone on its side." with the button to scan anyway where there is one. The phone, when it is the camera, shows the same sentence. The projector shows no words. Signal and live are the only colours (D8); say trouble with words and an icon.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- `docs/rig/scan.md`, `docs/rig/phone-camera.md`.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
