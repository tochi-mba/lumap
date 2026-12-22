---
id: remote-links-that-do-not-bite
title: Phone remote: end a role's link, a guest cannot cover every screen for good, the laptop's guest code is plain http
status: open
priority: 1
area: remote
files: [crates/lumap-app/src/editor/panels/steps/controllers.rs, crates/lumap-control/src/web/roles.rs, crates/lumap-control/src/web/auth.rs, crates/lumap-control/assets/remote-trackpad.js, crates/lumap-control/src/web/soundboard.rs, crates/lumap-control/assets/remote-go.js]
depends: []
added: 2026-12-22
---
What is left of the audit of 2026-12-22 (read from the code, not run). Four of its seven
findings are done and tested (see "Done already" below); these are not.

1. **The editor's code for a Guest is plain http.** The editor's QR for a Guest uses the
   self-signed https link (`qr_code` and its caller in
   `crates/lumap-app/src/editor/panels/steps/controllers.rs`, about 548 and 679), so guests
   meet a certificate warning; the wall code already uses http (`new_show/party.rs`, about
   281). The owner's Full link stays as it is. Done: a UI test (egui_kittest) that the Guest
   code's link starts with `http://`.
2. **"End this link" per role.** Show, Room and Full tokens never rotate (`web/roles.rs`,
   `web/auth.rs`: only **Party's over** makes the Guest and Game tokens new). Beside each
   role's link in Interactive, "Phone remote": **End this link**, after "Phones using this link
   will be signed out.", makes that role's old links stop working at once (their streams get
   `bye`, as at Party's over). Done: an HTTP test that an ended link is refused and its stream
   ends, and a UI test of the button.
3. **Cover every screen.** Any Guest or Game phone can cover every screen in one tap and only
   a Full phone can undo it (`web/roles.rs` about 97 and 176, `assets/remote-trackpad.js`).
   Only a Full phone may do it, or whoever did it can undo it; a guest never can. Done: an
   HTTP test that a Guest's cover is refused.
4. **A one-tap page that says what the room did.** `/go/<id>` now shows a button and the page
   says "Done: lumap got ..." once `POST /api/shortcut/<id>` has answered. That answer means
   lumap took the request, not that the room changed: a shortcut held back by its cooldown or
   by LIVE LOCK is decided later, in `lumap-session` (`run_shortcut_command` in
   `state/control_room_ext.rs`), and the HTTP answer does not wait for it. Wanted: "Done:
   Blackout is on", or "That did not work: a show is running", from the editor's own answer.
5. **A guest link followed from another website.** The cookie is `SameSite=Strict`, so when the
   owner's phone follows a guest link from a page on another site (web mail, a web chat) its
   browser does not send the owner's cookie, and lumap, seeing none, hands out the guest's.
   A code scanned with the camera is not affected. Reasoned from the cookie's rules, not run.
   Done: a browser test that a cross-site tap leaves the owner's cookie alone.

UI/UX: each new button has an accessible name; states are words; nothing here may put editor
UI on the projector, and Blackout from a Full phone stays one tap. Guide:
`docs/interactive/phone-remote.md`; a CHANGELOG line each. Each part touches what a phone may
do: reviewed by someone who did not write it. One change can finish 1; 2 and 3 are a change
each; 4 needs the command's answer carried back to the request;
5 is a change of its own.

## Done already (2026-12-22, kept so nobody does it twice)

- A lesser link never replaces the cookie a phone has (`web/batch7_routes.rs` `link_cookie`,
  `RemoteRole::kept_over`): the owner's phone that scans the guest code is sent to
  `/?already=1` and reads "You are already connected as the owner."; a remembered phone keeps
  its 180-day cookie. Tests: `web/links_tests.rs`, `tests/remote/links-that-do-not-bite.test.mjs`.
- `GET /go/<id>` runs nothing and shows one button that POSTs (`assets/remote-go.js`).
- Past the stream limit a page gets a `full` event and says "The room is full - try again in a
  moment" with **Try again**; a Room link has places of its own (`web/stream.rs`).
- Master and the show's Position bar act on a drag, not a tap (`dragOnly` in
  `assets/remote.js`).
- The audit's note that CLAUDE.md puts the page tests under `crates/lumap-control` was wrong:
  it already says `tests/remote/`.

## Docs & ADRs to update

- User documentation pages: `docs/interactive/phone-remote.md`.
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): none expected.
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-a3cc318511fbac31a): Written 2026-12-22, page tests run, the Rust not built or run: see docs/plans/untested/remote-links-that-do-not-bite.md
