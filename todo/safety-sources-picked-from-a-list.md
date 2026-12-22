---
id: safety-sources-picked-from-a-list
title: Safety alert sources are picked from the apps that have spoken, not typed from memory
status: open
priority: 2
area: ambient
files: [crates/lumap-app/src/editor/panels/steps/ambient/focus.rs, crates/lumap-session/src/state/quiet.rs]
depends: []
added: 2026-12-22
---
Split out of night-defaults-dim-and-wind-down-ends on 2026-12-22; checked against the code at 8f95c5cd by reading, nothing was run.

**What is true today.** *Safety alert sources* on the Focus card (steps/ambient/focus.rs:131) is a text box: a person has to guess the exact name their smoke alarm's app sends under. One wrong letter and the alarm does not break through Focus.

**Wanted.** Tick boxes for the names lumap has already heard, with a line to type one it has not. Two lists are there to build on: `notice_apps` (state/private_here/apps.rs) and `quiet_exceptions` (state/quiet.rs), which the *Let through* choice uses.

**Cautions.** What counts as a safety alert is a person's to say: keep the refusal of the lab and the phone pointer that is there today (`refuse_all_but_a_person`). Nothing is ticked by itself. The list stays on this computer, never in a show. Built and tested, not written first: it decides what may light the wall at night.

**Done looks like.** A UI test lets an app speak, ticks it by its label, and sees its next notification break through Focus; a name typed by hand still works; the lab is still refused.

## Docs & ADRs to update

- `docs/ambient/notifications.md` and `docs/ambient/room-switch.md`, where the box is named.
- `docs/ordinary-names.txt` for any new words.
- `CHANGELOG.md`.
