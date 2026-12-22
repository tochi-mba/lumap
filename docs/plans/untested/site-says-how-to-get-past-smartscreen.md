# site-says-how-to-get-past-smartscreen

Written 2026-12-22. Nothing here was tried on Windows. No cargo command was run.

## Files changed

- `docs/get-started/first-light.md`, "Install lumap": two new headings, "When Windows stops it" (why,
  the three steps, what to do when there is no "Run anyway") and "Check the download" (the published
  checksum and `Get-FileHash`).
- `site/index.html`, `install-note`: why the installer is not signed, the same words, and a link to the
  guide. Where the installer comes from is now a paragraph of its own.
- `tests/site/test_landing.py`: one test.
- `CHANGELOG.md`: one line.

`docs/ordinary-names.txt` is not changed. Windows' own buttons stand in quotes, not in bold, as in
`docs/rig/camera.md`, so neither names check reads them. In bold they would need a line in `PROSE`
in `xtask/src/docs_labels.rs` as well.

## Tests written

- `test_the_way_past_the_windows_warning_is_the_same_here_and_in_the_guide`: the four quoted phrases are
  on both pages in the same order, the site links to the guide, and the guide names the checksum file
  and the command. `python3 -m pytest -q tests/site`

The lead must run: `cargo xtask docs` (commit `site/docs`), then `cargo xtask check-site-docs`,
`cargo xtask check-docs`, `cargo xtask check-em-dashes` and `python3 scripts/check_site.py`.

## To check by hand in the app

Nothing in the app. On a Windows PC that has not run this installer before:

- Download it with a browser and run it. Compare each phrase, and the order, with the page: "Windows
  protected your PC", "Don't run", "More info", "Unknown publisher", "Run anyway".
- Paste the `Get-FileHash` line into PowerShell with the file from the site's button
  (`lumap-Setup-<version>.exe`) and with the one from the guide's link (`lumap-Setup.exe`). Both must
  give the code in the `.exe.sha256` file.
- Open the `.exe.sha256` file with Notepad: it is one line, the code and then the file's name.
- Read the paragraph on the site and the steps on the guide at a phone's width.

## To check on the real rig

Nothing.

## Least sure of

- The wording is Microsoft's and may change. It is written from general knowledge, not from a screen.
- The box may not show at all for a file many people have already run, and a browser may warn about the
  download before Windows does. The page says neither.
- "No Run anyway" also happens with Smart App Control on Windows 11. The page does not name it, because
  the only way past it is to turn it off, which the page must not advise.
- The zip most likely meets the same box when `lumap.exe` is run. The page does not say so.
- Whether the box appears for updates that lumap downloads by itself was not looked at.

Read and confirmed: no step in `installer/` or the two release workflows signs the Windows files;
`build.ps1` writes `lumap-Setup-<version>.exe.sha256`, and `ci.yml` and `release.yml` publish it;
`lumap-Setup.exe` is a copy of the same file with no `.sha256` of its own. GitHub lists release v0.15.0
with that checksum file and with the same SHA-256 for both installers.

## Left on the to-do

- The two pictures of the box, "More info" marked and then "Run anyway" marked. They need a real
  screen to be drawn from.
- The check for button names the app does not have. It belongs to
  `docs-dead-labels-and-the-list-that-excuses-them`, which names the guides and the README but not yet
  `site/index.html`. The front page writes button names as plain text, so a check needs them marked.
- `lumap-Setup.exe` has no `.sha256` of its own: already on `installer-double-click-and-running-show`.
