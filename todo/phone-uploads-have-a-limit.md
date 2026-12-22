---
id: phone-uploads-have-a-limit
title: Phone uploads: a total limit, and guests' films and photos go when the party ends
status: open
priority: 2
area: security
files: [crates/lumap-control/src/web/cast.rs, crates/lumap-session/src/state/cast.rs]
depends: []
added: 2026-12-22
---
Split from osc-on-the-network-asks-who (audit 2026-12-22), checked by reading, not run. A cast that arrived is kept for ever in the temp folder lumap-cast-uploads (stream_upload_file and cast_upload_dir in web/cast.rs: only a failed one is removed), up to 250 MB a film, with no total: a Room link can fill the disk and guests' photos outlive the party. The other door (web/photo_upload.rs, lumap-photo-uploads) keeps 32 at most and clears them when lumap closes; only a crash leaves them. Done: a total limit with a plain refusal on the phone, 'Guests' photos: 1.2 GB, Clear' in Perform, cleared at Party's over (never a file a saved show uses), leftovers of a crash wiped at the next start, each with a test.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice, and the page that describes it.
