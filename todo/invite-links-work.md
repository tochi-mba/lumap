---
id: invite-links-work
title: An invite link from Known phones lets the phone in
status: open
priority: 2
area: remote
files: [crates/lumap-control/assets/remote.js]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (remote). No page script sends the invite code (app batch7_sync.rs 99-108; web/phones/http.rs 45-64). Redeem ?invite= in remote.js with a page test. Also: the photo door stores photos nobody reads and the page has no button to send one (web/mod.rs 940; app panels/scan/next_look_ui.rs 172-218): hide With another phone until it exists.

## Docs & ADRs to update

- docs/interactive/phone-remote.md; CHANGELOG.md if a person would notice.
