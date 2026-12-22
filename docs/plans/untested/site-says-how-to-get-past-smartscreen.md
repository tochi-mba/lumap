# site-says-how-to-get-past-smartscreen: the site and the guide show what to click in Windows' blue box, why it comes, and how to check the download

## Files changed

- `site/index.html`: one line added under the first download button (`hero-warning`); in
  `#install` the one-line `install-note` became the `windows-warning` block and a shorter note.
- `site/styles.css`: rules added after `.unsupported.shown` (hero line) and after `.install-note`
  (the block). Nothing moved or changed.
- `docs/get-started/first-light.md`: "Install lumap" says the same, with two sub-headings.
- `docs/images/` and `site/images/`: `windows-warning-more-info.png` and
  `windows-warning-run-anyway.png`, drawn by us from HTML in lumap's own colours (680 x 600 pixels,
  shown at half that), the same bytes in both folders.
- `tests/site/test_landing.py`: `WindowsWarningTests`. `CHANGELOG.md`: one line.
- `site/app.js` and `scripts/check_site.py` were not touched.

## Tests written (name, and the exact command that runs them)

These really ran, on 2026-12-22, on Linux:

- `python3 scripts/check_site.py`: `site checks passed`
- `python3 -m pytest -q tests/site`: `29 passed, 72 subtests passed`
- `node --test tests/site/*.test.mjs`: `tests 58, pass 58, fail 0`

New, all in `WindowsWarningTests`. Against the page before this change all six fail, because the
block they read is not there:

- `test_the_way_past_the_box_stands_under_the_first_download_button`
- `test_the_words_on_the_box_are_told_in_the_order_they_come` (page and guide)
- `test_the_reason_is_told_plainly_and_the_same_in_the_guide`
- `test_each_picture_says_what_to_click_and_is_the_one_in_the_guide`
- `test_the_command_shown_is_the_one_copied_and_the_one_in_the_guide`
- `test_the_fingerprint_file_is_named_as_the_installer_script_names_it`

Looked at in Chromium at 1280, 390 and 320 pixels wide: no sideways scrolling, nothing clipped. With
the page served over http: the keyboard reaches the link, both questions and the copy button; the
button copies the command; the line under the download button is hidden for a Mac and an iPhone.

Not run, for the proving lane:

- `cargo xtask docs`, then commit what it makes: `site/docs/get-started/first-light.html` and
  `site/docs/search.json` are stale until then, so `cargo xtask check-site-docs` fails.
- `cargo xtask check-docs` and `cargo xtask check-site-docs`.

## To check by hand in the app

Nothing in the app changed.

## To check on the real rig

On a Windows 10 and a Windows 11 PC that never ran lumap, download the installer from the site:

1. Do the blue box's words match the drawings, before and after "More info"?
2. Does the browser stop the download first, and with what words? The site does not mention that.
3. Paste the command in PowerShell: is the whole fingerprint shown, and does it match the
   `.exe.sha256` file of the release?

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

- The box's words come from web sources and general knowledge, not from a Windows PC here. Other
  Windows versions and languages word it differently.
- "If it stops lumap" about Smart App Control: Microsoft says no single program can be let past it;
  that its box has no "Run anyway" is from another site. lumap was not tried with it on.
- The command was not run on Windows. It expects the Downloads folder in its usual place, and prints
  one line for each installer found there.
- `:has()` hides the line where lumap cannot be downloaded. An older browser shows it, which is harmless.
- The guide's pictures are 680 pixels wide in a 62-character column: look at the made page.

## Left on the to-do

- Making the docs pages (above) and the look on a real Windows PC.
- The check that the site names only buttons the app has belongs to
  `docs-dead-labels-and-the-list-that-excuses-them`; it was not built here. By reading, "Light up my
  wall", "I have no projector here" and "Start from the demo" are all in the app's source.
