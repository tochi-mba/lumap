---
id: sketch-and-votes-end-with-the-party
title: A guest's sketch stroke or vote sent just before Party's over is dropped
status: open
priority: 2
area: remote
files: [crates/lumap-control/src/web/types.rs]
depends: []
added: 2026-12-21
---
Left from queued-join-after-partys-over (2026-12-21), which stamped GameJoin and GameInput with the Party's over count. RemoteCommand::Sketch from a Guest link has no count: a stroke queued before Party's over is still drawn and a kept stroke stays on the wall. Crowd votes and cheers (crowd.rs, state/crowd.rs about 277) still count once if the round is open: stamp them or end the open round at Party's over. The host-only restart check in apply_phone_seat_input is a third copy of roles::may_change_round. Also from delete-clears-cues-maps-and-rules: a rule forget_id drops can leave a hold in extra.rules_held naming it, saved atmospheres keep follower pins of a dropped slot, and validate() matches a rule's cue trigger by name while forget_id matches the id only. From the consents work: ConsentBook::load_saying should run under a lock the caller holds so gate decides on the read it writes.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
