---
id: friends-are-here-cannot-be-ended-by-a-program
title: Owner decides: may a program with the Full or Room link end Friends are here
status: open
priority: 2
area: security
files: [crates/lumap-session/src/state/notify.rs]
depends: []
added: 2026-12-22
---
From the review of 2026-12-22. Any program holding the Full or Room link's token can POST /api/param with /ambient/friends 0 and end Friends are here, or send a notice with written true; lumap takes it for a person on a phone. Accepting only paired phones would break the button on the default one-tap link. Also open: Keep personal on phone still sends whole messages, codes included, to Full and Room links.

## Docs & ADRs to update

- docs/ambient/notifications.md
