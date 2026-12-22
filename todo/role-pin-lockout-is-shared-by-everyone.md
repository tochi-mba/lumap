---
id: role-pin-lockout-is-shared-by-everyone
title: Five wrong role PINs lock PIN sign-in for every phone
status: open
priority: 2
area: remote
files: [crates/lumap-control/src/web/phones/pin_guard.rs, crates/lumap-control/assets/remote-link.js, crates/lumap-control/src/web/tls/mod.rs]
depends: []
added: 2026-12-21
---
The cure is written (2026-12-22), not built or run: see
docs/plans/untested/role-pin-lockout-is-shared-by-everyone.md. A wrong role PIN now makes only the
place it came from wait, a link of the house is counted apart from the guests at its address, and
30 wrong PINs a minute from everybody make each further one cost its own place a wait.

What is left:

- The phone counts the seconds down. `POST /api/pair` now answers 429 with `retry_after` (seconds)
  beside the words; the page shows the words but they stand still (`pairWith` and `submitPin` in
  `assets/remote-link.js`). The exact text is in the untested file. A page test in `tests/remote/`.
- The owner sees it in Interactive, "Phone remote": "Someone typed a wrong PIN 5 times."
- Of the 64 secure (https) connections (`MAX_CONNECTIONS` in `web/tls/mod.rs`) none is kept for the
  owner, so a crowd can keep the owner's own phone out of the https page. The plain door keeps some
  (`KEPT_CONNECTIONS` in `web/intake.rs`); a test that the owner's phone gets in when guests hold
  the rest.

Not wanted: changing a role PIN after some wrong guesses. It would let a guest take the owner's PIN
away by guessing.

## Docs & ADRs to update

docs/interactive/phone-remote.md and CHANGELOG.md if what a person sees changes.

Note (2026-12-22, worktree-agent-a45a4355f9ba15857): Written 2026-12-22, not built or run: see docs/plans/untested/role-pin-lockout-is-shared-by-everyone.md
