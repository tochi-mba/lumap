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
`panels/steps/controllers.rs`, `panels/show_mode.rs`. Needs: `remote-knows-each-phone` (done) for guest
invitations; a scan, or else the largest surface. Risk and fallback: a wall that is not flat or
not pale: offer the code on the computer screen. Done when: a golden render of the code on a
tilted surface reads as a code after the surface is straightened, and on the rig a phone on the
sofa opens it. Size: medium. Value 5. Sure 4.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): `qr_modules` is in
`crates/lumap-control/src/web/mod.rs` (983); the editor's own code is drawn by `qr_code` in
`crates/lumap-app/src/editor/panels/steps/controllers.rs` (679), in the section "Phone
remote" (178), with the invite controls in `panels/steps/invite_links.rs` ("Make an invite
link", "Copy invite link", "Close this link"). A wall code already exists for parties: the
audit in `remote-links-that-do-not-bite` names `new_show/party.rs` 281; read it first and reuse
it, do not build a second one.

UI/UX:
- Where: Interactive, the "Phone remote" section, one button beside the code on screen: "Show
  the code on the wall". While it is up the button reads "Take the code off the wall" and a
  line says "On the wall for 1:40 more".
- On the wall: the code, and under it "Scan to join". Nothing else. White on dark, under the
  glare cap, never full white, on the surface the scan says is flattest and palest. It is a
  still picture: no flashing.
- Always the Guest role, whatever the owner's own link is. Say so under the button: "Guests can
  see the wall and send lights. They cannot change your show."
- It leaves after two minutes, at a second press, at Blackout, and when a show starts. It never
  appears by itself, and never during a live show unless the owner presses it in show mode.
- The Wi-Fi code is a second, separate button, "Also show a code that joins the Wi-Fi". First
  use asks for the network's name and password, and warns in full: "This shows your Wi-Fi
  password to everyone who scans it." with "Show it" and "Cancel". The password is kept only in
  this computer's settings, never in the show file, and can be forgotten with "Forget the Wi-Fi
  password".
- Failures: no flat pale surface ("This wall is too uneven for a code. Use the code on this
  screen instead."); the camera sees the squares melt together (go one size up once, then say
  the same sentence).
- Accessible names on every button and field; the countdown is text.
- From the phone: a Full phone gets the same button on its Show tab.
- Guide: `docs/interactive/phone-remote.md`; CHANGELOG line.

Done looks like, by the real way in: the golden render in the task (the code on a tilted
surface reads as a code once straightened: decode it in the test, do not just compare
pictures), a UI test that presses the button and finds the countdown and that starting a show
takes the code off, a test that the link in the code is a Guest link over plain http, and a
test that the Wi-Fi text escapes `;`, `,`, `:` and `\`.

Split when taken: 1. the join code on the best surface, with the timer; 2. the Wi-Fi code and
its consent; 3. the camera check that goes one size up.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/phone-remote.md` -- phone remote controls, guest permissions, and offline/HTTPS behavior.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-remote-code-on-the-wall.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U9: a code on the wall exists already (new_show/party.rs; remote-links-that-do-not-bite fixes its faults). What is new here is the placement on the best surface the scan knows and the Wi-Fi code. Its Needs line names remote-knows-each-phone, which is done.
