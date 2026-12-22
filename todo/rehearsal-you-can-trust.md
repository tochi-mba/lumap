---
id: rehearsal-you-can-trust
title: Go live rehearses the heaviest moment first, and ticks only what it has seen
status: open
priority: 2
area: ui
files: [crates/lumap-session/src/state/readiness.rs, crates/lumap-app/src/editor/panels/golive.rs, crates/lumap-app/src/editor/displays.rs, crates/lumap-session/src/state/live_checks.rs, crates/lumap-session/src/state/objects_layout.rs, docs/perform/go-live.md]
depends: []
added: 2026-12-15
---

What is wrong: **The Go live check ticks things nobody checked, and calls a finished show
unready.** **Evidence (seen in code, `readiness.rs` `preflight` and `golive.rs` `sheet`).**

- "1 projector on its display" is read from the saved placement. Whether the window fills the
  display is known (`windows_not_fullscreen`) but not used.
- "Every surface has content" counts anything that is not a test pattern, also content that failed
  to open.
- "Video can play: ffmpeg found" opens no film.
- "The computer is busy" appears only under 20 a second, so 21 passes.
- "No cues: GO has nothing to fade to" is a red ring even for a wall that only runs an ambient
  scene. Such a show never reads "Ready to go live". The owner learns to press **Go live anyway**,
  and then the check protects nobody.
- Its **Place** button takes the first display for the editor's (`golive.rs:198`
  `place_on_free_displays`). The top bar's button uses the display the editor is really on
  (`editor/displays.rs:106-110`). With the editor on display 2 the two disagree.

**Fix.** this task.

The plan: A rehearsal you can trust.

**What.** **Go live** plays the show's heaviest moment for three seconds, looks at the wall
through the camera if there is one, and ticks only what it has seen.

**Why the user would notice.** Green means it will work. Red says what to do.

**How.** Three groups:

- *Must work*: projector window open, full screen, right size; every content opened and gave a
  picture; each film decoded for two seconds; songs open.
- *Worth a look*: the wall check, unsaved changes, power, missed pictures, cameras.
- *Not used*: cues when an ambient scene or a single look carries the show; MIDI and OSC when
  nothing is mapped. Grey, never counted.

"Ready" depends on the first group only. The checks run on a thread, files with a 2 s limit, and
each line turns from a dot to a tick. The heavy moment: for each cue, add up the last known
`source_ms` of what it lights, then play the heaviest for 3 s at master 0.3 and read the ledger.
The camera: photograph black, then a mid grey for half a second, and compare inside the scan's
outline. Light seen means the lamp is on, the input is right and nothing is in the way. Without a
camera: "Not checked: no camera". Give `Check` a `state: Seen | Assumed | Failed | NotUsed`. Use
the editor's real display in `free_displays` and `place_on_free_displays`.

**Files.** `crates/lumap-session/src/state/{readiness,live_checks,objects_layout}.rs`,
`crates/lumap-app/src/editor/panels/golive.rs`, new `editor/rehearse.rs`, `docs/perform/go-live.md`.

**Needs.** `missed-pictures-counted`. The camera part needs a scan.

**Risk and fallback.** The wall lights up for 3 s. The sheet says so, and **Skip** goes live at
once. `F10` twice stays.

**Done when.** UI tests: an ambient-only show reads "Ready"; a film that will not decode is red
with its name; a window that does not fill its display is red; the sheet never touches the disk on
the frame loop.

**Size:** medium. **Value:** 5. **Sure:** 4.

The ideal screen.

Today **Go live** is easy to find: top right, the one full green button. Two clicks to live, which
is right. But the sheet is a list of up to 18 lines of equal weight, most of them fine, one often
red for no reason. The marks are painted without a name, so a screen reader hears the sentence but
not whether it passed: name each line "Ready: ..." or "Needs you: ...". In a narrow window the
buttons keep 170 points and the text breaks often: put the button under its line below 420 points.

```
  Ready to go live
  Played your busiest moment for 3 seconds.

  v  Projector   on, fills the wall, 1920 x 1080
  v  Picture     smooth, 0 of 180 missed
  v  Wall        the camera sees the light
  v  Content     6 pieces opened, 2 films play
  v  Music       4 songs, 18 min

  Worth a look
  o  The laptop is on battery, 40 % left

  Not used tonight: cues, MIDI, OSC

  [ Go live now ]   [ Not yet ]
```

Ticks and **Go live now** in the signal colour. "Not used tonight" in the muted one. When
something must be mended, the heading is "One thing first". That line is on top in the live colour
with one button, and the rest folds to "5 others are fine". While it works, each line shows a dot
and says "Trying your films...". With an empty show: "Nothing to show yet", and one button, **Pick
something for the wall**.

Live, the same words stay as pills in the health strip, so the check and the show speak alike:
`Projector: on`, `Smooth`, `Music: 2 of 4`, `Camera: on`, `Power: plugged in`. Numbers on hover.
"Projector: unplugged" instead of "DISCONNECTED", "Open the projector window again" instead of
"NOT FULL SCREEN".

Read from the code on 2026-12-15, not run on the rig: line numbers may have moved. 'Tried' means
ffmpeg and ffprobe were run on small made-up films.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): the checks are the `preflight_*` functions in
`crates/lumap-session/src/state/live_checks.rs` (levels 79, files 104, ambient sound 154, OSC
197, MIDI 215, power 227) and `readiness.rs` (`free_displays` 411, `free_displays_excluding`
386); `place_on_free_displays_excluding` is in `state/objects_layout.rs` (148); the sheet is
`crates/lumap-app/src/editor/panels/golive.rs` ("Ready to go live" 108, "Go live anyway" 208);
UI tests `ui_tests/golive_tests.rs` and `preflight_tests.rs`. `editor/rehearse.rs` is new.

The plan and "The ideal screen" above already give the words and the layout. Four things to
add so nothing is left to guess:
- Keyboard: the sheet opens with focus on "Go live now" (or on the one thing to mend), Enter
  goes live, Esc is "Not yet", and `F10` twice still goes live at once, skipping the rehearsal.
- The rehearsal lights the wall for 3 s at master 0.3. The sheet says so before it does it:
  "The wall will light up for 3 seconds." If the wall is in blackout, or quiet hours are on,
  the rehearsal does not light it: those lines read "Not checked: the wall is blacked out".
  Blackout pressed during the rehearsal ends it at once.
- Marks are a tick, a ring and a dash as well as a colour, and each line's accessible name
  starts with "Ready:", "Needs you:", "Worth a look:" or "Not used:".
- The phone remote's Go live uses the same three groups and the same words (it must not say
  "ready" when the sheet would not).
- Guide: `docs/perform/go-live.md`; screenshots; CHANGELOG line.

Split when taken (the plan is a medium, but it is five separable things):
1. `Check` gets `state: Seen | Assumed | Failed | NotUsed`; cues, MIDI and OSC become "Not
   used"; an ambient-only show reads "Ready" (stops the false red today).
2. Place uses the editor's real display in both places; a window that does not fill its
   display is red.
3. Content really opened: each film decoded for two seconds on a thread, songs opened.
4. The heaviest moment played for 3 s and the ledger read (`missed-pictures-counted` is no
   longer on the list: the ledger should exist, see `crates/lumap-session/src/missed.rs`).
5. The camera's look at the wall, and the ideal screen's layout and health-strip words.

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/go-live.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/projectors.md` -- projector setup and display assignment.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-rehearsal-you-can-trust.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
