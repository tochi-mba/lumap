# docs-rewrite-rig-pages: written, not built or run

Written 2026-12-22 as Markdown only. No cargo command was run. Every label was looked up in the
source by reading, and by a small script outside the repository that copies the rules of the docs
gates (labels, unexplained names, links, headings). That script is not the gates.

## Files changed

- All 19 pages in `docs/rig/`. `docs/nav.json` is unchanged: no page was added, moved or renamed.
- `todo/docs-rewrite-rig-pages.md` (a note, and what is left).
- This file.

## Tests written

None: words only. The lead runs, in this order:

1. Remove the lines `Crisp pen`, `Fill monitor ...` and `Play the reveal on the wall` from
   `docs/ordinary-names.txt`. No page and no screen has them any more, so `check-site-docs` is
   expected to fail until they are gone.
2. In `docs/terms.json`: "Film only" says nothing uses it (any extra camera can film a take);
   "Hand to lab" says it copies a note (it only closes the sheet and sets the status line);
   "Re-fit" is no longer a button (it is "Put it back"), and "Redesign" is "Choose new places".
3. `cargo xtask docs`, and commit `site/docs.html`, `site/docs/` and `site/sitemap.xml`.
4. `cargo xtask check-site-docs`
5. `cargo xtask check-docs`
6. `cargo xtask check-em-dashes`
7. `cargo xtask check-platforms`
8. `cargo xtask check-secrets`
9. `cargo xtask site`

## To check by hand in the app

- Follow the numbered steps of each page once in Rig, and of "Paint with a controller" and "Move
  things between walls" in Design and Ambient.
- The right-click table in `projectors.md` against each menu.
- The table in `camera.md`, "What the camera card says", with a camera unplugged, lent and off.
- On the website: every "How it works" fold opens, and the tables fit on a phone.

## To check on the real rig

- "Use every display" leaves out the display lumap is on.
- The times for one projector: about a minute with a webcam, a minute and a half with a phone.
- "Aim it" with a real camera, and "Put it back" after a real knock.
- The controller steps with a DualSense, a DualShock 4 and an Xbox controller.

## Least sure of

Statements kept from the old pages, or put in by the writer, that were not confirmed in the source:

- `phone-camera.md`: the timings in "How it works", the ten minutes on a hot phone, and what a
  padlock, a spinner and a crossed-out phone look like. The eight and thirty seconds and the 60
  second limit are constants in the code.
- `controllers.md`: which trigger draws with "Paint with a controller" (the page says "the trigger");
  that Xbox controllers have no motion; Windows' four places; that a controller's triggers pulse the
  room effects; the DS4Windows settings, which belong to another program.
- `scan.md`: the numbers for the camera's settings, pure white (15 %, three tries), far off (30 %
  and 70 %) and one look (95 %, 2 %, 1 pixel); the waits of 20 and 45 seconds; what locked, hidden
  and deleted surfaces do in the review.
- `scan-details.md`: the text in the folds is the old text, split into shorter paragraphs. It was
  not checked against the source, apart from the names of buttons.
- `scan-daylight.md`: 1.8 s, seven pictures, three levels, 32 pixels.
- `alignment.md`: every three minutes in the ambient scene; two dozen dots; when a photo cannot tell.
- `calibration-studio.md`: "never below 10 %" for the dim button.
- `several-cameras.md`: 0.5 s behind never steers; a backup camera takes over hand tracking.
- `camera.md`: the folds about permissions and addresses are the old text, not checked again.
- `camera-check.md`: the squares swap for 7 to 10 seconds (the button's hover says about 7).
- `edge-blending.md`: "a tenth of the picture or more is easiest", and `colour.md`: ten minutes to
  warm up. These are advice from the writer, not from the app.
- `action-camera.md`: only two long paragraphs were split. Nothing else was checked.

## Left on the to-do

- Pictures, which wait for `docs-screenshots-five-workspaces`, and the steps followed in the app.
- `camera.md`, `scan.md`, `scan-details.md`, `controllers.md` and `action-camera.md` are still over
  1,200 words with the folds shut. Splitting them adds pages.
- The makers' list in `controllers.md` is folded, not moved: `docs/controllers.md` links to its
  heading, and `docs/developers/` belongs to another writer.
- The code still has Starter and Studio, so the pages say "Studio only". Say "with technical details
  on" when `quiet-screen-until-you-ask` lands.
- `docs/ambient/room-switch.md` still tells people to press Re-fit, Redesign or Ignore.
- `docs/reference/whats-new/` and `CHANGELOG.md` have no line for this.
- App finding, no code changed: the glare line in the Calibration Studio starts with a technical kind of
  spot (`glare_hotspot`), so `calibration-studio.md` still has to explain it away.

## Second reading

Read on 2026-12-22 by somebody who did not write the pages: old and new text side by side, against the
source. No cargo command, no gate and no app was run. A script that copies the rules of the docs gates,
`scripts/check_site.py` and `scripts/todo.py check` were run on the result.

Checked: every bold label and quoted text; the right-click table in `projectors.md` item by item; the
camera card's words against `Reason` in `camera_hub/health.rs`; the files of a scan against the code that
writes them; the checks in `calibration-studio.md`; the bar after a projector moved against
`follow_wizard.rs` and `follow.rs`; warnings and cautions, old against new; links and anchors into these
pages, also from `docs/controllers.md`, the help topics and What's new. `beam-dimming.md` differs from the
old page only in the date and in bold for italics on labels.

Fixed (line numbers after the fix):

- `alignment.md` 106, 121: the check in the ambient scene is off until somebody ticks it, comes about every ten
  minutes and lights the whole wall white. The page said every three minutes, by itself (so did the old
  one). The "Hand to lab" button does no more than close the sheet and set the status line.
- `scan.md` 49, 175, 196, 226, 261, 265: what one look is enough goes by (the 2 % was not in the
  code); restored what the rewrite had dropped: advice for bounced light, a network camera that is not
  opened, the keys during a show, Undo after reading a scan again, a full or slow disk.
- `controllers.md` 53, 151: either trigger draws, and Identify buzzes with vibration off.
- `phone-camera.md` 38, 45: the picture can take up to a minute to come back; it is lumap that needs no restart.
- `action-camera.md` 74, 75: two cautions about its one picture restored.
- `calibration-studio.md`: "Did it move?" says when something stands in the light. `stage-view.md`: the
  badge reads "(Editor)". `edge-blending.md` and `colour.md`: the writer's advice is marked as a rule of thumb.
- `docs/terms.json`: the four entries named above say what the code does now, so step 2 above is done.
- `CHANGELOG.md`: one line under Changed. The line about `terms.json` is off the to-do.

Settled from the source: 1.8 s and seven pictures, three levels, 32 pixels, 15 % and three tries, 30 % and 70 %,
20 and 45 seconds, six close-ups in about four minutes, never below 10 %, no motion from Xbox controllers.
No screen offers a Kinect: the code for one is started by nothing but tests, so "planned" is right.

Could not decide by reading:

- What a padlock, a spinner and a crossed-out phone look like, ten minutes on a hot phone, and the DS4Windows
  settings: these need the real things.
- The squares in `camera-check.md`: 7 to 10 seconds, where the button's hover says about 7.
- The long folds in `scan-details.md` and `camera.md` were compared with the old text, not with the source.

For the lead: `cargo xtask docs` also has to rewrite `docs/reference/glossary.md`, which is made from
`docs/terms.json`. `docs/ordinary-names.txt` still has to lose line 496 `Crisp pen`, line 714
`Fill monitor ...` and line 1477 `Play the reveal on the wall`. `docs/ambient/room-switch.md` line 90 still names
the old buttons; if it is mended, the terms "Re-fit" and "Redesign" lose their last page.

Tests: none were written, words only, so there is none that could fail without the change.

Verdict: ready for the lane
