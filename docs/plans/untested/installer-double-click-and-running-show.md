# installer-double-click-and-running-show

The installer is of the dangerous kind (see [README](README.md)). It was written on Linux, where
Inno Setup and Windows cannot be run, so everything under `installer/` and both workflow edits are
**written, not run**. The Rust parts are ordinary tests and are not on this page.

## Files written, not run

- `installer/lumap.iss`: the options page's words; `.toml` given to lumap when nothing else opens
  it; the question before closing lumap, the refusal during a show; the uninstaller's question.
  Never compiled. The calls were checked against Inno Setup's own reference and source.
- `installer/prepare-upgrade.ps1`: asks lumap to close and never ends a lumap window by force.
  Parsed by PowerShell 7.4 on Linux, where only its talk with a stand-in for lumap's hand-over
  port and its "nothing installed" answers were run. Windows PowerShell 5.1 has not seen it.
- `installer/smoke-test.ps1`: parsed only.
- `.github/workflows/ci.yml` (publish) and `release.yml`: `lumap-Setup.exe.sha256`.

## Run on Windows

```powershell
./installer/build.ps1 -Version 0.0.1
./installer/smoke-test.ps1 -Installer (Get-Item dist/lumap-Setup-*.exe).FullName
./installer/update-test.ps1 -Installer (Get-Item dist/lumap-Setup-*.exe).FullName
```

The double-click, the live show and the deleting run only with `GITHUB_ACTIONS=true`, as they
delete the settings of whoever runs them. CI's Windows job runs all three commands.

## Check by hand (the dialogs, which no script presses)

1. The options page reads as plain sentences, and Tab and Space work on it.
2. lumap open with unsaved work, run the installer, press **Install**: "lumap is running. Close it
   and go on?". Enter is **Cancel**, and the page stays. **Close lumap and install**: lumap asks
   about the unsaved work; after 15 seconds the installer says lumap is still open. Answer lumap,
   press **Install** again: it installs.
3. A show live on the projector: "A show is live on the projector. Stop the show first, then
   install.", and the wall does not flicker. The same with only a projector window open.
4. Over a version from before this change: the question adds "If a show is on the projector, choose
   Cancel and stop the show first.".
5. Uninstall by hand: **Keep** is what Enter presses and both folders stay. **Delete them** takes
   both, and a show saved in Documents is still there.
6. On a computer where an editor already opens `.toml` files, it still does.
7. The portable copy with a newer release out: *Get the new zip* opens the releases page.

## Least sure of

- That the runner in CI keeps `lumap show` live on its one display. If it does not, the
  smoke test's "live" step fails there without the installer being wrong.
- That lumap closes within the 60 seconds a quiet install gives it. The old script ended lumap
  after 5 seconds, which may have hidden a window that does not answer. Such an install now stops
  and replaces nothing.
- That Windows opens a show by the `.toml` default without first asking which app to use, when an
  editor has joined "Open with" for `.toml` but was never chosen.
