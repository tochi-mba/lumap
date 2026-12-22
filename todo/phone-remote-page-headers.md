---
id: phone-remote-page-headers
title: Phone remote: the page sends its safety headers, https cookies are Secure, and only the picked network is served
status: open
priority: 2
area: security
files: [crates/lumap-control/src/web/mod.rs, crates/lumap-control/src/web/auth.rs, crates/lumap-control/src/web/intake.rs]
depends: []
added: 2026-12-22
---
Split from osc-on-the-network-asks-who (audit 2026-12-22), checked by reading, not run. The page sends no Content-Security-Policy, frame or Referrer-Policy header (send_static in web/mod.rs; the token is in the address, so a referrer can carry it). The session cookie has no Secure, also over https (session_cookie_for in web/auth.rs). Both doors listen on 0.0.0.0 whichever network is picked (web/intake.rs, web/tls/mod.rs). Done: the headers on every page, Secure on the https door only (the plain link must go on working), and the picked network's address used to listen, falling back as remote_link_addr does when it is gone. The phone page is tried on a real phone.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice, and the page that describes it.
