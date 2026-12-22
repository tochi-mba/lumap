---
id: phone-shows-last-night-note
title: The phone shows what came back from last night, and takes Noted
status: open
priority: 3
area: remote
files: [crates/lumap-control/src/web/wire.rs]
depends: []
added: 2026-12-20
---
After 'Put last night's show back on the wall' the note about a waiting or moved projector shows only beside the wall line in the app. The phone's slim state should carry the line and a Noted action. Done when a remote test reads the line and sends Noted.

## Checked against the bar (2026-12-22)

What is wanted, in plain words: after the welcome page's "Put last night's show back on the
wall", lumap may be waiting for a projector or have found one moved. It says so in one line
beside the wall line, with a small button "Noted" that takes the line away. A person who did
this from the sofa sees nothing on the phone and wonders why the wall is dark.

Where it lives (seen by grep, 2026-12-22): the note is `LastNightNote` in
`crates/lumap-session/src/resume_note.rs` (`line()`, `needs_doing()`, the button's word
`LAST_NIGHT_DONE` = "Noted"); the app draws it in
`crates/lumap-app/src/editor/panels/shell_chrome.rs` (about 167-190) and
`crates/lumap-app/src/editor/last_night.rs`. The phone's slim state is
`crates/lumap-control/src/web/wire.rs`, which has no field for it today (grep for `last_night`
and `resume_note` there finds nothing); the page is `crates/lumap-control/assets/remote.html`
with `remote-home.js`.

UI/UX: on the phone the line shows at the top of the first tab, as a notice with the same words
as the app (no second wording), and one button "Noted". Tapping it removes the line on the phone
and in the app at once. When the note asks for something only a person at the computer can do
(a projector that is unplugged), the line ends with the next step in plain words, as the app's
does. Only roles that may change the show (Full, Show) get the button; Guest and Game never see
the line. The notice is `role=status`, the button has its name, and it is not marked by colour
alone. Nothing changes on the wall.

Done looks like: a Rust test that the wire state carries the line while `needs_doing()` and
drops it after Noted; a page test in `tests/remote/` (`home.test.mjs` is the model) that reads
the line and taps Noted and sees the POST; a role test that a Guest's state has no line. Guide:
`docs/interactive/phone-remote.md`; CHANGELOG line.

Size: one change.

## Docs & ADRs to update

- The page under docs/ that describes it, docs/terms.json for new names, CHANGELOG.md.

Note (2026-12-22, phone-page-writer): Written 2026-12-22, not built or run: see docs/plans/untested/phone-shows-last-night-note.md
