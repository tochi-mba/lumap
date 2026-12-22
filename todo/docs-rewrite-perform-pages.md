---
id: docs-rewrite-perform-pages
title: Pictures for the Perform pages, and the wrong labels their rewrite found
status: open
priority: 3
area: docs
files: [docs/perform/go-live.md, docs/perform/console.md, crates/lumap-app/src/editor/panels/steps/controllers.rs]
depends: [docs-screenshots-five-workspaces]
added: 2026-12-14
---
The words of every page in `docs/perform/` were written again on 2026-12-22 from what the code says, to
`docs/STYLE.md`. `docs/perform/go-live-check.md` is new: one table row for each line of the go-live check
(read from `readiness.rs`, `live_checks.rs`, `wall_check.rs`, `private_here.rs` and `golive.rs`). This is
what is left.

## The pictures

They wait for `docs-screenshots-five-workspaces`.
- Each Perform page gets at least one picture, with alt text that says what it shows.
- `go-live.md`, "The live console": the LIVE LOCK screen with numbered callouts, in the order of the list
  there: GO, Back, Stop all, the countdown, the fade bar, Blackout, Master, Music level, the meter, the
  projector monitors, the health pills and the last controller message.

## Wrong or uneven labels found in the app

No app text was changed. Each of these is a small change in the code, and then on the page that quotes it:
- The **Keyboard** card (`KEYS` in `controllers.rs`) leaves out `E`, Big moment now.
- The shortcut list says "Wall Sim" for `Ctrl+Shift+M` (`panels/widgets.rs`); the switch on the LIVE LOCK
  bar and its hover say "Practice wall".
- The Recording card says "Record every show by itself", Settings says "Record shows through the camera",
  and the Setlist card says "Record by itself, on the Recording card, is set to Never".
- The card is named "Setlist", but its buttons and hovers say "playlist" ("Stop playlist").
- The Storyboard's button says "Remix"; the cue menu says "Remix look".

## When the live keys change

`keys-that-act-in-a-live-show` changes `M`, `R`, Blackout and the music. The table "Keys that work while
live" in `docs/perform/go-live.md` says what they do today. It changes with that task, not before.

## Docs & ADRs to update

- `docs/perform/*.md`: the pictures, and any label above that changes. Then `cargo xtask docs`.
- `docs/images/`: the screenshots.
- `docs/ordinary-names.txt`: a changed label.
- ADR: none.

Done looks like: every Perform page has its picture, the live console picture has callouts, and each label
above is right in the app or has a to-do of its own.

Note (2026-12-22, docs-perform): Written 2026-12-22, not built or run: see docs/plans/untested/docs-rewrite-perform-pages.md
