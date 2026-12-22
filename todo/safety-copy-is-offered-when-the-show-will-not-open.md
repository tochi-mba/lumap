---
id: safety-copy-is-offered-when-the-show-will-not-open
title: Start-up: a show whose folder is away says that a safety copy exists, and offers to open it as a copy
status: open
priority: 1
area: app
files: [crates/lumap-app/src/editor/mod.rs, crates/lumap-session/src/autosave.rs]
depends: [autosave-failing-does-not-retry-every-frame, a-show-that-will-not-open-says-so]
added: 2026-12-22
---
Found by reading, 2026-12-22 (decided by the lead). When a show's folder cannot be written its work is kept in `safety-copies` in lumap's settings folder. When that folder is still away at the next start (a share not yet connected, a stick not plugged in), `Editor::open` fails before `autosave::recoverable` is asked, in `first_show` and in `Pending::Open` (`crates/lumap-app/src/editor/mod.rs`), so nobody hears that the work is on this computer. `lumap show` without a file goes to the next recent show that exists instead (`Settings::existing_recent`), which says nothing either.

Do: the card of `a-show-that-will-not-open-says-so` also says that a safety copy of the show is on this computer and when it was kept, and offers to open it as a copy (a show without a file, saved with Save As). The copy is found by `autosave::fallback_path`, which needs only the show's path. It stays until the person has saved or discarded it.

Done looks like: a test keeps a safety copy, takes the show's folder away, starts lumap on that show, and finds the offer with its time; opening it brings the work back; with no safety copy the card does not mention one.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
