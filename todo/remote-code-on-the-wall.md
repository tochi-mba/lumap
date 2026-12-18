---
id: remote-code-on-the-wall
title: The invitation code on the wall itself, on the best surface the scan knows
status: open
priority: 3
area: remote
files: [crates/lumap-control/src/web/mod.rs, crates/lumap-session/src/state/notify.rs, crates/lumap-sources/src/overlay.rs, crates/lumap-app/src/editor/panels/steps/controllers.rs, crates/lumap-app/src/editor/panels/show_mode.rs]
depends: []
added: 2026-12-15
---

The plan: The code on the wall.

What: **Invite** puts the code on the wall itself, on the flattest, palest, sharpest surface, big
enough for the sofa, with one line: "Scan to join". A second code beside it joins the Wi-Fi when
the owner has typed it in once. Why the user would notice: nobody crowds the laptop, and nobody
asks for the Wi-Fi password. How: choose the surface with what the scan already knows:
`usable_area`, sharpness, brightness, and not `shallow`. Size so that one square is 3 camera
pixels or more and at least 12 projector pixels. Draw it square in the room with the surface's own
straightening, white on dark kept below the glare cap, with the quiet border codes need. Always
the Guest role. It leaves after two minutes, at a press, or when a show starts. If lumap's camera
is on, compare the photo with what was meant and go one size up when squares melt together. The
Wi-Fi code is `WIFI:T:WPA;S:...;P:...;;` with the escaping rules; the password is typed by the
owner, kept only in the local settings, and shown on the wall only after "This shows your Wi-Fi
password to everyone who scans it". Files: `web/mod.rs:qr_modules`, a new notice kind in
`state/notify.rs` or an overlay in `crates/lumap-sources/src/overlay.rs`,
`panels/steps/controllers.rs`, `panels/show_mode.rs`. Needs: `remote-knows-each-phone` for guest
invitations; a scan, or else the largest surface. Risk and fallback: a wall that is not flat or
not pale: offer the code on the computer screen. Done when: a golden render of the code on a
tilted surface reads as a code after the surface is straightened, and on the rig a phone on the
sofa opens it. Size: medium. Value 5. Sure 4.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/phone-remote.md` -- phone remote controls, guest permissions, and offline/HTTPS behavior.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-remote-code-on-the-wall.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
