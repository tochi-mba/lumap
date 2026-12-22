---
id: fit-one-moved-surface-from-two-photos
title: When only one object moved, Fit it again refits just that surface from the put-back's two photos
status: open
priority: 3
area: scan
files: [crates/lumap-app/src/editor/put_back.rs]
depends: []
added: 2026-12-22
---
Split from looks-wrong-realign-two-photos on 2026-12-22. When the two-photo put-back finds that only
one object moved (`RealignVerdict::ObjectMoved` in `finish_put_back`,
`crates/lumap-app/src/editor/put_back.rs`), it names the face and changes nothing.

Offer one button beside that verdict, "Fit it again", which refits just that surface from the same
two photos. If the refit is unsure, say so and change nothing. It is one undo step that says what it
moved. The button has a spoken name; the verdict is text, not a colour. It never runs under Blackout
or while a show runs (the put-back's own rules), and nothing but the two photos' pictures reaches
the projector.

It moves a person's surface and adds an undo step, so build it, test it and have it reviewed before
it lands (docs/plans/untested/README.md).

Done looks like: a test moves one object in the made-up room and "Fit it again" moves that surface
and no other; a test where the refit is unsure sees nothing change. The rig check is
`tryout/bump-the-projector-and-put-it-back.md`.

## Docs & ADRs to update

- docs/rig/alignment.md (the "One object" line), docs/adr/0009-bumped-put-it-back.md,
  docs/reference/troubleshooting.md, CHANGELOG.md.
