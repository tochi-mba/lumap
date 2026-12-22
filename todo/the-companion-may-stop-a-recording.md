---
id: the-companion-may-stop-a-recording
title: The companion can stop a recording, whoever asks it
status: open
priority: 2
area: security
files: [crates/lumap-core/src/companion/rights.rs, crates/lumap-app/src/editor/ui_tests/recording_askers_tests.rs]
depends: []
added: 2026-12-22
---
Found by reading, nothing run. The rule is that nobody is refused a stop of a recording, but set_param_right in crates/lumap-core/src/companion/rights.rs answers Never for everything under /record, so the companion refuses /record/stop and /record/active off too. Older than every-recording-start-says-who-asked. Wanted: a stop (lumap_core::recording::ends_a_recording) is let through before the list of addresses that are never the companion's, and a start stays refused. Decide first whether a guest who asks the companion may stop the owner's film: the group DoesIt lets a guest do it, AsksFirst does not. Done: the companion stops a recording, starts none, a test drives both through the app, and docs/perform/recording.md no longer names the companion as the exception.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-a50d67e53d311bdd2): Decided by the lead, 2026-12-22: a guest MAY stop the owner's film through the companion. Stopping is never refused, and whoever is in the room may not want to be filmed. The laptop then says who stopped it and how to start it again (Record now or R). A start stays refused.
