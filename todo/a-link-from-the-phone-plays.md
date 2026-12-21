---
id: a-link-from-the-phone-plays
title: A link sent from the phone shows the page or the film, not its address in letters
status: open
priority: 2
area: remote
files: [crates/lumap-session/src/state/cast.rs]
depends: []
added: 2026-12-21
---
Casting a link (CastKind::Url in cast.rs) makes a Message Board that writes the web address on the wall. Somebody who pastes a YouTube link expects the film. Build: open the link in a browser window on the computer and share that window on the chosen surface, with the phone's controls from use-a-shared-window-from-the-phone. Think through: asking at the computer before a phone may open a page (Full links only, guests never, unless the owner says otherwise); http and https only, never an address on this network; sound from the computer; a page that wants a sign-in or a cookie answer; no browser; the projector's display; covering; live shows; taking it off closes the window lumap opened. No downloading of films. A picture link shows the picture. If it cannot, say so and offer the address as a QR code.

## Docs & ADRs to update

docs/interactive/phone-remote.md and docs/design/screens.md.
