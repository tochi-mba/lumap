---
id: nan-motion-threshold-does-not-crash
title: A show with motion_threshold = nan opens instead of crashing
status: open
priority: 2
area: core
files: [crates/lumap-core/src/project/validate.rs]
depends: []
added: 2026-12-21
---
Found by the review behind try-then-go-live-keeps-the-show and left when that task was split: a show file whose motion_threshold is nan panics lumap at start. Verify, then make every not-a-number or infinite value in a show file a validation issue with a safe value used instead of a panic, and test with a literal show file through the real open path.

## Docs & ADRs to update
docs/reference/troubleshooting.md if a new message is shown.
