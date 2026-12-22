---
id: teach-it-counts-false-alarms
title: Teach it: ten seconds of something else, counting false alarms
status: open
priority: 2
area: ui
files: [crates/lumap-core/src/camlearn.rs, crates/lumap-app/src/editor/panels/steps/camera_learn.rs]
depends: []
added: 2026-12-22
---
Step 3 of *Teach it*, split from things-that-answer-people on 2026-12-22. Steps 1 and 2 (get ready, three times, 'Is that it?') are written, see docs/plans/untested/things-that-answer-people.md: wait until they are proved.

After the yes, the card says 'Now do something else for ten seconds' and counts how often the same sign or zone is seen anyway. 0: 'Not once. Good.' and it is over. 1 or more: 'I saw it 2 times while you did something else', with *Keep it*, *Do it again* and, once a hold can be set (signs-are-held-and-say-why-not), *Hold it for a second*. *Skip* ends it at once. Nothing in the show answers meanwhile.

Done: `CamLearn` counts in pure tests (another sign or zone is no false alarm; the ten seconds are the camera's pictures); a UI test goes through 0 and through 2 false alarms by mouse and by keyboard.

## Docs & ADRs to update

- `docs/interactive/zones-and-gestures.md`; `docs/ordinary-names.txt` for new button names; `CHANGELOG.md`.
- ADR: none expected.
