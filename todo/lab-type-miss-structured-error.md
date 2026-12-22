---
id: lab-type-miss-structured-error
title: The lab's 'no text field there' error carries a code and a fix
status: open
priority: 3
area: lab
files: [crates/lumap-control/src/lab/errors.rs]
depends: []
added: 2026-12-20
---
Typing at a label with no field answers a bare error: classify_error in crates/lumap-control/src/lab/errors.rs has no case for 'No editable text field', so an agent gets no fix such as reading /lab/ui/tree. Done when the answer has a code and a fix and a route test reads them.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**In plain words:** the lab is the HTTP way an agent drives the real app (`lumap --lab`). When the agent asks to type into a label that has no text field, the app answers "No editable text field labelled ... on screen." (crates/lumap-app/src/editor/lab/mod.rs line 764) as bare text. Other lab errors carry a code and a fix so the agent knows what to try next. This one does not.

**Where it lives:** `classify_error` in crates/lumap-control/src/lab/errors.rs (line 334) and the catalogue beside it (`catalog`, `RefusalSpec`); the route's guard test is crates/lumap-app/src/editor/ui_tests/lab_guard_tests.rs (line 255 reads the message); the lab's Python tests are tests/lab/.

**UI/UX (the reader is an agent, and a person reading its log):**
- The answer keeps its sentence and gains a code in the catalogue's style and a fix in plain words: "Read /lab/ui/tree to see the labels on screen; the field may be on another card or need a click to open."
- Where it can, it names the nearest labels that do have a field (`with_nearest` exists in errors.rs).
- No change to anything on the app's screen or the wall.

**Done looks like:** a route test (through the real lab route, as lab_guard_tests.rs does) types at a label with no field and reads the code, the fix and at least one nearest label from the JSON; the catalogue's own completeness test, if there is one, passes; the lab's reference page lists the new code (find it by grep for another code from the catalogue in docs/ and .claude/skills/lumap-show/).

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; docs/developers/lab.md where the lab is concerned.
