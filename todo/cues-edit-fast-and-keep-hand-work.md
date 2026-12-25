---
id: cues-edit-fast-and-keep-hand-work
title: Cues: Save what is on now keeps hand-written addresses; keys for Back and Stop; several at once
status: open
priority: 2
area: ui
files: [crates/lumap-session/src/state/cue_edits.rs, crates/lumap-app/src/editor/panels/steps/show.rs, crates/lumap-app/src/editor/panels/steps/bus.rs, crates/lumap-app/src/editor/shortcuts.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (the show programmer and developer), read from the code, not run. 'Save what is on now into this cue' deletes every address a person wrote into the cue by hand (cue_edits.rs 154). The cue list has one key (Space); Back and Stop all are mouse only; one cue is selected at a time; no copy and paste for cues. lumap show after an unclean exit comes up live behind the recovery question and Escape cannot dismiss it (editor/mod.rs 161, shortcuts.rs 299). A panic outside the graphics library ends a live show with no restart (recover.rs 189, Cargo.toml 119 panic = abort; see show-stop-save-and-crash). Done: saving merges and says what changed; keys for Back, Stop all, next and previous cue, listed in the key sheet; Shift and Ctrl select several cues, Ctrl+C/V/D and Delete work on them, one undo each; the recovery question is asked before going live and Escape answers 'not now'.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked): in `crates/lumap-session/src/state/cue_edits.rs` about line 154,
"Update cue" does `c.values.retain(|address, _| is_moment(address))` and then extends with
what is on now, so every hand-written address that is not a moment is dropped; the button
*Save what is on now into ...* is in `crates/lumap-app/src/editor/panels/steps/show.rs`
(about line 692); *GO*, *Back* and *Stop all* are in `panels/steps/bus.rs`; keys are in
`crates/lumap-app/src/editor/shortcuts.rs` and listed in `docs/reference/shortcuts.md`
(Show mode: `Space` only); the question is "Recover autosave?" in `panels/dialogs.rs`,
offered from `first_show` in `editor/mod.rs`; `panic = "abort"` is in `Cargo.toml` (line
119). OSC already has `/cue/go`, `/cue/back` and `/cue/stop` (`docs/reference/osc.md`).
`show-stop-save-and-crash` is on the list and owns the crash and restart part: leave that
there.

Done looks like, added (UI tests in `ui_tests/show_tests.rs` and `shortcut_tests.rs`,
pressing real keys and buttons by name):
- A cue with a hand-written address (one the capture does not produce) keeps it after
  *Save what is on now into this cue*; an address the capture does produce is updated; the
  line under the button says what changed.
- Keys for Back, Stop all, next cue and previous cue work in show mode and are in the key
  sheet (`?` / `F1`) and in `docs/reference/shortcuts.md`; a test over both lists fails
  when they differ.
- Shift-click and Ctrl-click select several cues; Ctrl+C, Ctrl+V, Ctrl+D and Delete act on
  all of them; each is one undo; pasting into another show works.
- `lumap show` after an unclean exit asks before the wall lights (the wall holds black; decided, D6, owned by
  show-stop-save-and-crash: 'Carry on from here?', one key says yes); Escape means "not now"
  and the show then starts from the saved file.

UI/UX:
- Keys: choose ones that are free and safe on a dark stage. Proposed (check
  `shortcuts.rs` for clashes first): `Backspace` for Back in show mode, `Shift+Escape` for
  Stop all (Escape twice already leaves show mode, so Stop all must not be Escape alone),
  `Down` and `Up` to move the selection in the cue list without firing. Held keys must not
  repeat (see `blackout-always-works`).
- After saving into a cue: "Updated 12 values. Kept 3 you wrote by hand." with *Undo*.
  For an expert, a fold lists the addresses.
- Delete on several cues asks once ("Delete 4 cues?") only when more than one is
  selected, and is one undo either way. In show mode Delete does nothing.
- Selected cues are marked by more than colour (a tick or a bar at the row's start), and
  the list says "4 cues selected" for a screen reader.
- The recovery question before a show: on the laptop only, the projector stays black
  behind it; plain words: "lumap closed unexpectedly last time. Use the safety copy from
  21:40, or the show as it was saved?" with *Use the safety copy*, *Use the saved show*.
  Escape or 30 s without an answer uses the saved show and says so in the status line, so
  a show started by a timer is not stuck.
- Phone remote: Back and Stop all are there for the Show and Full links already or not:
  check `roles.rs` and say which in the pull request; do not widen what a guest may do.
- Docs: `docs/perform/cues.md`, `docs/reference/shortcuts.md`,
  `docs/perform/when-something-fails.md`; CHANGELOG.

Split when taken: 1. saving into a cue keeps hand-written addresses (a data-loss fault:
first, alone); 2. keys for Back, Stop all, next and previous; 3. several cues selected,
copy, paste, duplicate, delete; 4. the recovery question before going live. A reviewer
reads 1 and 4.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D6 decided and agrees with this to-do: the wall is black behind the recovery question, one key says yes, Escape is 'not now'. show-stop-save-and-crash owns the rule and the bullet about recover.rs 189 (audit U13).
