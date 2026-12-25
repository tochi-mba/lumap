---
id: missed-pictures-crosscheck
title: Check the missed-pictures count against PresentMon on the rig
status: open
priority: 3
area: perf
files: [crates/lumap-session/src/missed.rs]
depends: []
added: 2026-12-20
---
The count of missed pictures is worked out from lumap's own frame gaps and the monitor's refresh rate. Compare it once on the real projector with what PresentMon reports for the projector window, light and heavy show, and write the difference into docs/developers/logs.md. A rig check: add a tryout card.

## Added 2026-12-22 (todo review: what to do, in full; read from the code, not run)

Where it lives. The count is the ledger in `crates/lumap-session/src/missed.rs`
(`missed = round(gap / refresh) - 1`, per projector: the last minute, the whole show, the
longest gap). Its own header says PresentMon on the rig is the measure to check it against.

This is a check on the owner's Windows rig with the real projector. An agent cannot run it
and must not operate the projector; it can write the card and the page. The card,
`tryout/missed-pictures-against-presentmon.md`: 1. start PresentMon on the projector
window's process; 2. run a light show (one surface, one look) for two minutes, then a heavy
one (many looks, a film) for two minutes; 3. note lumap's count for each (where the app shows
it, and in the log) and PresentMon's dropped frames for the same two minutes; 4. write both
pairs down.

No UI: nothing a person sees changes unless the two counts disagree. If they do by more than
a few pictures a minute, do not change the code here: add a to-do that says by how much and
in which case.

Done looks like: the card exists and is filled in by the owner; `docs/developers/logs.md` has
the two pairs of numbers and one sentence on how far lumap's count can be trusted;
`docs/adr/0014-flight-recorder.md` is touched only if the count's meaning changes. Nothing
for CI to test.

## Docs & ADRs to update

- docs/developers/logs.md and docs/adr/0014-flight-recorder.md; CHANGELOG.md if a person would notice.
