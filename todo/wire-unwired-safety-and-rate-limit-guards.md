---
id: wire-unwired-safety-and-rate-limit-guards
title: Wire existing PhotoRateLimiter and ResponseInfo fallback notice at live entry points
status: open
priority: 1
area: security
files: [crates/lumap-control/src/web/photo_upload.rs, crates/lumap-app/src/editor/panels/scan/done_facts.rs]
depends: []
added: 2026-12-29
---
Cross-cutting lesson from the 2026-12-29 audit: several safety, rate-limit, and honesty helpers existed as tested standalone code without being wired where requests or UI copy actually enter.

**What is wrong today.**
- `docs/interactive/phone-remote.md` states `/api/photo/upload` is rate-limited to 12 uploads per minute per sender, yet `photo_upload::handle_http` does not hold or call `PhotoRateLimiter`.
- `ResponseInfo::notice()` (`crates/lumap-session/src/scan/data.rs`) returns `FALLBACK_NOTICE` when fallback gamma 2.2 was used, yet the scan done sheet (`done_facts.rs`) does not display it.

**Done looks like.**
- `photo_upload::handle_http` enforces `PhotoRateLimiter` (HTTP `429` with a plain-English retry message after 12 uploads/min per sender), covered by a real `RemoteServer` HTTP test.
- `done_facts.rs` displays `scan.stats.response.as_ref().and_then(ResponseInfo::notice)` when present.

**Owner decision.** none.

## Docs & ADRs to update

- `docs/interactive/phone-remote.md` (already documents the 12/min rate limit).
- `docs/rig/scan-details.md` (note fallback response notice when gamma 2.2 is used).
- ADR: none.
