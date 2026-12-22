---
id: looks-wrong-realign-two-photos
title: Realign from the scan panel and from It looks wrong tries the two-photo put-back first
status: open
priority: 3
area: scan
files: [crates/lumap-app/src/editor/put_back.rs]
depends: []
added: 2026-12-20
---
The moved-projector bar, the go-live check, the live screen and the phone now put a bumped projector back from two photos. Kind::Realign started from the scan panel and the It looks wrong path still run a full scan. Route them to the put-back first and fall back to the scan only on the verdict Scan again. Also: when only one object moved, the verdict names the face but changes nothing; offer a close-up refit of just that surface from the same photos.

## Added 2026-12-22 (todo review: where it lives, UI/UX, done; read from the code, not run)

Where it lives. The two-photo put-back is `crates/lumap-app/src/editor/put_back.rs`
(`ask_put_back`, `put_back_from_alert`, `start_put_back`, `tick_put_back`). The two ways in
that still start a full scan are in `crates/lumap-app/src/editor/panels/looks_wrong.rs`:
`LooksWrongFix::Realign` and `CameraFreeFix::Readiness(Fix::Realign)` both set
`actions.scan = Some((Kind::Realign, None))`; the scan panel's own Realign starts
`Kind::Realign` too (`crates/lumap-app/src/editor/panels/scan/mod.rs` shows it as
"Re-aligning"). Its tests are `put_back_tests.rs` and
`crates/lumap-app/src/editor/ui_tests/looks_wrong_tests.rs`.

UI/UX.
- Where: the "It looks wrong" window and the scan panel. The person presses the same buttons
  as today; what changes is that the answer comes in two photos (a few seconds) instead of a
  full scan (a minute or more of stripes).
- Words: use the put-back's own, so one thing has one name: "Put it back", and its verdicts.
  Only on the verdict "Scan again" does the full scan start, and it says why first ("Two
  photos were not enough: the projector moved too far. Scanning again.") with a button to
  stop.
- One object moved: the verdict names the face today and changes nothing. Add one button
  beside the verdict, "Fit it again" (or the put-back's wording for it), which refits just
  that surface from the same photos. If the refit is unsure, say so and change nothing.
- Undo: a put-back and a refit are each one undo step and say what they moved.
- During a show: the full scan never starts by itself; the put-back's own rules for a live
  show stay as they are (read `put_back.rs` before changing them). Nothing but the two
  photos' pictures reaches the projector.
- Every new button has a spoken name; the verdict is text, not a colour.
- Phone remote: the phone already puts a bumped projector back; nothing new.
- Words to update: `docs/rig/alignment.md`, `docs/adr/0009-bumped-put-it-back.md`,
  `docs/reference/troubleshooting.md` where it sends people to a scan, `CHANGELOG.md`.

Done looks like: a UI test presses the realign fix in "It looks wrong" with the fake camera
and sees a put-back run, not a scan; a test where the put-back says "Scan again" sees the scan
start with its sentence; a test moves one object in the made-up room and "Fit it again" moves
that surface and no other. The rig check is `tryout/bump-the-projector-and-put-it-back.md`.

Split when taken: the two routes first; the close-up refit of one surface as a second change.

## Docs & ADRs to update

- docs/rig/alignment.md and docs/adr/0009-bumped-put-it-back.md; CHANGELOG.md if a person would notice.
