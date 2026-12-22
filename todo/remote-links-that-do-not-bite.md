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

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
