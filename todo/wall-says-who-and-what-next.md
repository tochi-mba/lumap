---
id: wall-says-who-and-what-next
title: The line about the wall also says who did it, since when and what comes next
status: open
priority: 2
area: ui
files: [crates/lumap-session/src/state/wall_says.rs, crates/lumap-session/src/state/stage.rs, crates/lumap-session/src/state/command_bus.rs, crates/lumap-app/src/editor/panels/output_pill.rs, crates/lumap-app/src/editor/panels/shell_chrome.rs]
depends: []
added: 2026-12-15
---

Split off wall-says-what-and-why, whose sentence (state/wall_says.rs) is on the canvas bar, the live console and the phone. Left: say who set a blackout or put the ambient scene up (a person, the phone, a controller, or the rule by its name; the command bus has the actor but not the rule's name, and the B key and OSC go past it), since when, and what comes next (the next part of the day, the ambient scene in N seconds, the next cue that follows by itself). Keep the last 20 changes of the wall with their reasons (stage.rs ModeSwitch keeps one and nobody reads it) and show them in the Output menu, so 'what happened at three?' has an answer. Then let the projector button, the unplugged bar and the Output menu take their words from the same function. A wrong reason is worse than none: leave it out when it is not known. Done: a test that a blackout by a rule names the rule, and one that walks every owner and finds who, since and next, or nothing.

Where it lives, checked 2026-12-22: the sentence is made by `wall_says(editor, monitors)` in
crates/lumap-session/src/state/wall_says.rs (`WallSays`, `WallTone`, `WallFix`, `whole()`), set
once a frame in crates/lumap-app/src/editor/frame.rs; who owns the wall is `WallOwner` and
`ModeSwitch` in crates/lumap-session/src/state/stage.rs; the actor of a command is
`lumap_core::command::Actor` on the command bus (crates/lumap-session/src/state/command_bus.rs);
the B key is read in crates/lumap-app/src/editor/shortcuts.rs and in the projector's window
(outputs.rs), which is why it goes past the bus. `wall-says-what-and-why` is no longer on the
list.

UI/UX:
- Where: the same sentence on the canvas bar, the live console and the phone remote, as today.
  The history is a new item in the Output menu: **What the wall did**, the last 20 changes,
  newest first.
- Words, in this order, each part left out when not known: what, who, since when, what next.
  "Blackout, by the phone remote, since 21:14. Next: the ambient scene in 40 s."
  "Ambient scene, by the rule Evening, since 18:00. Next: Night at 23:00."
  "The show, cue 4 Chorus. Next: cue 5 by itself in 12 s."
- Who, in ordinary names: "you" (keyboard or mouse in lumap), "the phone remote", "a
  controller", "the rule <its name>", "the companion", "OSC". Never an id or an address in the
  sentence; the hover gives the expert the address or the rule's id.
- Times as the clock says them (21:14), and "just now" under a minute.
- A wrong reason is worse than none: when who is not known, the part is left out, not guessed.
- History rows: "21:14 Blackout, by the phone remote" and so on. Empty: "Nothing has changed
  since lumap started." It is read-only; nothing in it is clickable except *Copy* for the
  expert.
- A live show: the sentence and the menu are editor UI and never reach the projector. Blackout
  is unchanged by this task.
- Screen reader: the sentence is a live label that is read when it changes, at most every 5 s.
  Tone is in the words ("Trouble:"), not only in colour.
- Guide: docs/perform/when-something-fails.md and docs/get-started/top-bar.md; CHANGELOG under
  Changed.

Done looks like, added to the two tests above: a UI test presses B and reads "by you"; a test
sends blackout over OSC and from the phone route and reads each; a UI test opens the Output menu
and reads the history rows by name; a test that the projector button, the unplugged bar and the
Output menu all show the string `wall_says` made.

Split when taken: (1) who and since, with B and OSC brought through one road. (2) what comes
next. (3) the history of 20 in the Output menu. (4) the other places take their words from the
same function.

## Docs & ADRs to update

- User documentation pages:
  - `docs/developers/game-kit.md` -- stage.json / starter kit schemas and workflow.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-wall-says-who-and-what-next.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
