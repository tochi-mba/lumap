---
id: remote-links-that-do-not-bite
title: Phone remote: a guest code never demotes the owner, one-tap links do not fire on reload, the laptop's code is plain http
status: open
priority: 1
area: remote
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. GET /?token= always sets the cookie (lumap-control web/mod.rs 428), so scanning the wall code turns a Full phone into Guest and replaces a paired phone's 180-day cookie; invites guard against this, QR links do not. /go/<id> fires on any GET (soundboard.rs 692), so a reload or a restored tab toggles Blackout back or advances a cue, and the page says 'Shortcut triggered' before anything ran. The editor's QR for a Guest uses the self-signed https link (controllers.rs 548), so guests meet a certificate warning; the wall code already uses http (new_show/party.rs 281). Past 20 non-owner streams a phone gets a 503 it cannot read and shows 'Reconnecting...' for ever (stream.rs 25, 449; remote.js 374, 326); a Room link counts as a guest. Show, Room and Full tokens never rotate (roles.rs 307). Any Guest or Game phone can Cover every screen in one tap and only a Full phone can undo it (roles.rs 176, remote-trackpad.js 451, 586). A tap on the Master or show-position track acts at once while Stop needs a hold (remote.js 808, remote-show.js 237). Done: a lower role never replaces a higher cookie; /go shows a button and acts on POST; guest QR is http; 'The room is full' page; 'End this link' per role; cover needs Full or is undone by whoever did it; sliders need a drag. Checked clean: no innerHTML, CSRF closed, tokens off the address bar and logs. Also CLAUDE.md says the page tests are under crates/lumap-control; they are in tests/remote/.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): `/go/<id>` is handled in
`crates/lumap-control/src/web/soundboard.rs` (649; "Shortcut triggered" at 568; tests in
`soundboard_tests.rs`); the editor's code for a phone is `qr_code` in
`crates/lumap-app/src/editor/panels/steps/controllers.rs` (679); "Reconnecting..." is in
`crates/lumap-control/assets/remote.html` (18) and `remote.js` (324, 374); roles are in
`web/roles.rs`; the stream limit in `web/stream.rs`; page tests in `tests/remote/`
(`link.test.mjs`, `shortcuts.test.mjs`, `invite.test.mjs`). The front matter's `files:` is
empty: add these when claiming. Line numbers are from the audit, read not run.

UI/UX, finding by finding:
1. A lower role never replaces a higher one. A Full phone that scans the wall's guest code
   stays Full and reads "You already have full control of this room." A guest who scans an
   owner's link is raised as today.
2. One-tap links: opening `/go/<id>` shows the shortcut's name and one button, "Do it"
   (POST). A reload or a restored tab does nothing. After the tap the page says "Done:
   Blackout is on" only once lumap has answered; if it failed, "That did not work: <why>. Try
   again".
3. The editor's code for a Guest is plain http, so nobody meets a certificate warning. The
   owner's Full link stays as it is.
4. Past the limit a phone reads a page it can understand: "The room is full. Ask the host, or
   try again in a minute." with "Try again". A Room link is not counted as a guest.
5. "End this link" beside each role's link in Interactive, "Phone remote": it makes that
   role's old links stop working at once, after "Phones using this link will be signed out."
6. "Cover every screen": only a Full phone can do it, or whoever did it can undo it. A guest
   never can.
7. Master and the show-position track act on a drag, not a tap, so a thumb landing on the
   track does not jump the show. Stop keeps its hold.

Live show: 2, 6 and 7 are about not hurting a running show by accident; Blackout from a Full
phone stays one tap. Each new button has an `aria-label`; states are words.
Guide: `docs/interactive/phone-remote.md`; CHANGELOG lines; and correct CLAUDE.md, which says
the page tests are under `crates/lumap-control` (they are in `tests/remote/`).

Done looks like, by the real way in: one HTTP test per finding in
`crates/lumap-control/src/web/` (a Full cookie survives `GET /?token=<guest>`; `GET /go/<id>`
changes nothing and `POST` does; the 21st stream gets the readable page; an ended link is
refused; a Guest's cover is refused), page tests for 2, 4 and 7, and a UI test that the Guest
code's link starts with `http://`.

Split when taken: A. items 1, 2 and 3 (links); B. items 4 and 5 (full room, ending links); C.
items 6 and 7 (what a tap may do). Each touches what a phone may do: reviewed by someone who
did not write it.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
