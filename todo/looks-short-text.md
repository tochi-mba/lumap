---
id: looks-short-text
title: A look can carry one short text of its own
status: open
priority: 3
area: library
files: [crates/lumap-core/src/project/source_def.rs, crates/lumap-core/src/project/params.rs]
depends: []
added: 2026-12-20
---
Left out of looks-know-hour-beat-and-dial: two of the planned looks need a short text (a label, a message). Add an optional text to SourceKind::Generator with a serde default the way dial was added, /source/<id>/text for looks that have one (GeneratorKind says which and what it is called), and a field in the inspector under the look's own label. Done when one look draws its text and the address has tests.

## Added 2026-12-22 (todo review: where it lives, UI/UX, done; read from the code, not run)

Where it lives. `SourceKind::Generator` is in `crates/lumap-core/src/project/source_def.rs`;
`dial` there is the field to copy (optional, with a serde default, so no schema bump). The
address goes beside `/source/<id>/dial` in `crates/lumap-core/src/project/params.rs`
(`get_param` and `apply_patch`). Which looks have a text and what it is called belongs with
`GeneratorKind::dial` in `crates/lumap-core/src/project/generators.rs`. The inspector field
goes beside `look_dial` in `crates/lumap-app/src/editor/panels/source_settings.rs`.
`SourceKind::Room` already has a `text` (the Letters effect) to compare with.

UI/UX.
- Where: Design workspace, the look's inspector, under the look's own label, only for a look
  that has a text. The field carries the look's own word for it ("Name", "Words", "Label"),
  not "Text", and is labelled for a screen reader with `labelled_by`.
- Empty is always fine: the look says in its hint what it draws with no text.
- Typing is one undo step per edit, not per letter. The text is shown on the wall as it is
  typed.
- Too long: each look says its own limit in letters, and the field stops there with a line
  under it ("20 letters at most, so it stays readable"). Letters a look cannot draw are left
  out and named.
- During a show the field is locked like the other settings; the text can still be changed by
  a cue or over OSC (`/source/<id>/text`), which is the expert's way.
- What is typed is saved in the show file in plain text; a person who shares the file shares
  the words.
- Words to update: `docs/design/looks.md`, the address in `docs/reference/osc.md` (made by
  `cargo xtask reference`), `CHANGELOG.md`.

No cost of its own: it is a field. The look that uses it states its own.

Done looks like: a core test sets and reads `/source/<id>/text` and undoes it; an old show
file without the field opens unchanged; a UI test types into the field of the one look that
has it and finds the text in the project; the field is absent for a look without one.

## Docs & ADRs to update

- docs/design/library.md and docs/design/looks.md where a person would notice; CHANGELOG.md.
