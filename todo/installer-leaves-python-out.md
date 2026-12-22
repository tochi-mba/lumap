---
id: installer-leaves-python-out
title: The installer no longer carries a Python that nothing runs
status: open
priority: 2
area: installer
files: [installer/build.ps1, installer/fetch-python.ps1, installer/smoke-test.ps1, NOTICE.md, docs/platforms.json]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `installer/build.ps1` fetches a Python runtime (`fetch-python.ps1`) and packs `python/lumap-assistant` beside the app. Nothing in lumap starts it.

**What a person meets.** A bigger download, and a second program on their disk that has no use and still needs security updates.

**Done looks like.** Neither is in the setup or the portable zip; an update from an older version removes what it left. `installer/smoke-test.ps1` checks that they are not there, and that the assistant and the companion still work without them. `python/lumap-assistant` and what tests it (`.github/workflows/ci.yml`, `xtask/src/scripts.rs`) go too, unless somebody still uses it from source: look first.

**UI/UX.** No UI: nothing on screen changes. CHANGELOG in the person's words: "The download is smaller: it no longer carries a Python nothing used." Say the measured size.

**Owner decision.** D14: decided, they leave the installer. The Python licence item of `bundled-tools-provenance` falls away with this.

## Docs & ADRs to update

- `docs/platforms.json` (then `cargo xtask platforms`), `docs/reference/requirements.md`, `NOTICE.md`.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
