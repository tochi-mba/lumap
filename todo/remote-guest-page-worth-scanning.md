---
id: remote-guest-page-worth-scanning
title: A guest page worth scanning: see the wall and leave a light on it
status: open
priority: 2
area: remote
files: [crates/lumap-control/assets/remote.html, crates/lumap-control/src/web/wire.rs, crates/lumap-control/src/web/routes.rs, crates/lumap-control/src/web/roles.rs, docs/interactive/phone-remote.md]
depends: [remote-wall-in-your-hand]
added: 2026-12-15
---

The plan: A guest page worth scanning.

What: a guest lands on a page that says where they are and gives them one thing to do at once: a
small live picture of the wall, the song that plays, and *Leave a light on the wall*: pick a
colour, tap, and their spark flies across the room for three seconds. Why the user would notice:
people scan, see the wall answer them, and laugh. That is the moment guests remember. How:
`welcome` in the wire state for Guest: the room's name (typed by the owner, empty until then),
what is on, and what is allowed now. The spark is a short light drawn by lumap over the running
look, from the edge nearest the scanned code to the surface they tapped on the picture; one per
phone each 5 s, at most six at once, off in blackout, in a scan and when the owner unticks *Guests
may send lights*. Empty cards (no lamp, no game) are not shown. Later, behind the same switch:
vote for the next look from three pictures; write a name on the message board after the owner
allows it. Files: `assets/remote.html`, a new `assets/remote-guest.js`,
`web/{wire,routes,roles}.rs`, `state/`, the room effects in `crates/lumap-sources`,
`docs/interactive/phone-remote.md`. Needs: `remote-wall-in-your-hand` for the picture; without it the plain shapes
of the surfaces. Risk and fallback: rude or too many: no free text from guests by default; a limit
per phone; the owner's one switch. Done when: a page test shows no card without a thing behind it;
a test sends seven sparks and six are drawn; on the wall a tap shows within half a second. Size:
medium. Value 5. Sure 4.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/phone-remote.md` -- phone remote controls, guest permissions, and offline/HTTPS behavior.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-remote-guest-page-worth-scanning.md -- document permission/privacy tier boundaries, external helper / secret handling, and local-only/SSRF invariants.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
