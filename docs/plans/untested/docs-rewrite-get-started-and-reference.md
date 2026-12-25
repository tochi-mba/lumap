# docs-rewrite-get-started-and-reference

Written 2026-12-22. Not built or run. Markdown and `docs/nav.json` only.

## Files changed

- `docs/get-started/files.md`: plain first sentences, what a show file is, how to get an older one
  back, what ffmpeg is; the technical parts are shorter and stand last. The ffmpeg line is said to be in
  Settings > Video, not in the show inspector.
- `docs/get-started/top-bar.md`: the Menu, the output pill and holding the wall, with today's names
  (Turn the wall on, Practice wall, Studio tools, `NOT FULL SCREEN`).
- `docs/get-started/wall-sim.md`: every choice of the window, the touch simulator and the zoom too.
- `docs/reference/troubleshooting.md`: today's names, and the go-live lines that were missing.
- `docs/nav.json`: Platforms moved from Reference to Developers. Its address is the same, and
  `docs/reference/requirements.md` already links it.
- `docs/reference/osc.md` and `docs/reference/shortcuts.md` are not changed: they are made from the
  code. A script found all 133 OSC addresses and every shortcut the same as in the code.

## Tests written

None: no code changed. The lead must run, in this order:

1. Delete "Show on wall" and "Start with Windows" from `docs/ordinary-names.txt` (another writer had
   that file). `check-site-docs` fails until then.
2. `cargo xtask docs`, and commit `site/` and `docs/reference/glossary.md` (its "Used on" lists change).
3. `cargo xtask check-site-docs`, `cargo xtask check-docs`, `cargo xtask check-em-dashes`,
   `cargo xtask check-platforms`, `cargo xtask check-secrets`.
4. `cargo test -p lumap-app the_committed_pages_are_what_the_code_says` (osc.md and shortcuts.md).
5. `python3 scripts/check_site.py` and `node --test tests/site/*.mjs`. Both passed before the site was
   made again; run them again after.

## To check by hand in the app

- Follow top-bar.md with the app open: every line of Menu, every row of the output pill's table that can be
  made to show, every button under the pill, and the right-click on it.
- Follow wall-sim.md with a scanned show: both `Sim:` steps, zoom, *Min*, *Pop out*, the right-click menu.
- Press `F10` with something wrong and compare the lines with the go-live table.
- The live keys: today `M` turns the ambient sound on or off and `R` records. Decision D3 will make
  `M` mute all sound and `R` start a recording that says so on the laptop. The pages say what the code
  does today.

## To check on the real rig

- Hold the wall, change something, *Send to the wall*, *Let it follow again*: the wall does what the
  four steps in top-bar.md say.
- `NOT FULL SCREEN` goes when the wall is turned off and on again.

## Least sure of

Read as likely, not confirmed in the source:

- top-bar.md: `DISCONNECTED` also when a projector is only switched off (that depends on the cable and
  the projector).
- wall-sim.md: a built-in game played in the Practice wall also moves on the real wall. It is the same
  game, but nobody watched it.
- files.md: copying the films and pictures with the show is enough on another computer. If the paths
  differ they must be relinked.
- troubleshooting.md: the camera list is asked for when Rig opens (the page said "Setup", the old name
  of that workspace).
- troubleshooting.md: the steps about Windows' own settings, phones and browsers are advice about
  other programs. They were kept as they stood.

The names check was run as a rough copy in Python, not as the real one.

## Left on the to-do

The two lines in `docs/ordinary-names.txt`, four wrong wordings in the app's code, D3 when it is
built, and the length of files.md. The three links in `whats-new/0-14.md` were checked: room-switch.md,
music.md and recording.md now tell what it promises.

## Second reading

By somebody who did not write it, on 2026-12-22. By reading only: no cargo command was run. The label,
name, link, unused-term and word checks were ported to a Python script and run on this branch and on
2fb9f36, so what the change adds can be told from what was there. `scripts/todo.py check`,
`scripts/check_site.py` and `node --test tests/site/*.mjs` (59) were run and pass.

### For the lead: `docs/ordinary-names.txt`

The writer is right. Delete exactly these two lines, both under "says what it does where it stands":

- line 1897: `Show on wall`
- line 2018: `Start with Windows`

Why: `problems()` in `xtask/src/site_docs/names.rs` refuses a listed name that no page of
`docs/nav.json` and no screen has ("is on no page and no screen now: delete it here"). The old pages
were the last to have them. What is left is a comment in `displays.rs`, README.md (not read by this
check) and longer phrases, which are other names. Delete them in the same merge as these pages: without
the pages the names are still in use, and the check fails the other way.

### Fixed

- troubleshooting.md, "A projector was bumped", 7: *Camera moved 8 px since the scan* was broken over two
  lines. The checks read a line at a time, so the name was gone and line 305 of `ordinary-names.txt`
  would have failed too. It is on one line again.
- top-bar.md, "Command palette": *Select surface ...* and *Load room spot ...* are names that nothing
  explains, so `check-site-docs` would have refused both. Said in words now.
- top-bar.md, "Camera on": it shows while a camera is in use, not once one "has been used", and says
  *Camera off* after it is turned off (`camera_pill.rs`, `label`).
- top-bar.md, "Test picture": "It never changes your show" was wrong. The grid is an edit of the show
  (`set_overlay`) and is written to its file. Older than this change.
- top-bar.md, coach bar: it does not always have a button (none in Perform before a cue is stored).
- wall-sim.md: *Practice wall view* is only the name a screen reader says; *HELD* shows whenever the wall
  is held, whatever *Respect Hold the wall* says; *Clear every lamp's place* reads so only when more than
  one lamp has a place; "three more places" left out the command palette.
- files.md, "Updates": lumap does look for a version in a show when the room has only idled in its ambient
  scene (`Moment::allows_fetching`).
- troubleshooting.md: the cameras are listed the first time Rig opens, not each time (`CameraHub::devices`).
- This sheet, step 2: `docs/reference/glossary.md` is made again too.

### Checked and right

- Labels, keys and menu paths of the four pages; the pill's states; the eight times zoom; 20 copies and
  60 days; five wrong PINs, 30 seconds, then longer (`auth.rs`, `pair_pin`); the go-live lines and their
  buttons; the ffmpeg line and where lumap looks.
- After the fixes the ported checks find only the two lines above. No em dash, no dead link or anchor.
  The headings of troubleshooting.md are the same, so the app's help topics still land.
- Platforms: `docs/reference/platforms.md` did not move, and nothing in `xtask/`, `tests/site/` or
  `site/app.js` looks at the section it is in.
- Length: 1,200 words is advice in `docs/STYLE.md`, not a check. files.md (about 1,750) and top-bar.md
  (about 1,500) are over it. Point 4 of the to-do has files.md; top-bar.md could give "Command palette" a
  page of its own.

### Not decided by reading

- The four points under "Least sure of" about `DISCONNECTED`, a game on the real wall (the code sends the
  mouse to the same game), films on another computer, and the advice about other programs.
- The go-live table leaves out the line for a shared screen, *... uncovered, guests will see it*, with its
  **Cover** button (`live_checks.rs`). It was not there before either.

Tests: none were written, as no code changed.

Verdict: `ready for the lane`, with the two lines deleted in the same merge.
