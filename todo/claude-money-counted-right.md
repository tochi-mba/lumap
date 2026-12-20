---
id: claude-money-counted-right
title: Stop really stops a Claude request, and the day limit is checked before spending
status: open
priority: 1
area: ai
files: [crates/lumap-session/src/assistant_native.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20. Stop does not kill the request and that turn's cost is never counted (assistant_native.rs 186-192, assistant_anthropic.rs 199-239). The budget is checked after spending and a paid-for answer is replaced by limit reached (assistant_loop.rs 664-690, assistant_companion.rs 352-353); the day resets at UTC midnight and hand-over runs check no day limit. A streamed answer floods the 48-note private inbox, one note a frame (app copilot.rs 193-203, state/companion.rs 826-832).

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
