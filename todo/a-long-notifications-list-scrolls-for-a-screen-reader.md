---
id: a-long-notifications-list-scrolls-for-a-screen-reader
title: A screen reader can bring any app in a long Notifications list into view
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/panels/steps/ambient/notices.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 while fixing a UI test. The Ambient workspace's Notifications list sits in its own scroll area inside the page's; egui 0.37's inner area takes a 'scroll to me' for itself and never passes it on, so the page stayed put and the row stayed out of view. Fixed for eight apps or fewer (they are drawn straight on the page). With nine or more apps showing (with the 'Find an app' field in use, that is while more than eight apps match), the inner area is back and a screen reader's 'scroll into view' (and a UI test's click) still cannot bring a row on screen; typing in the filter across the eight/nine line also changes the rows' ids. Done looks like: any row of a list of sixty apps can be brought into view from the accessibility tree (the test sixty_apps_are_found_by_name clicks the sixtieth without filtering); row ids do not depend on how many rows are shown. UI/UX: no visible change for a sighted person; the list still does not push the page's other cards off the screen.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-a884df41fc1db082d): Written 2026-12-22, not built or run: see docs/plans/untested/a-long-notifications-list-scrolls-for-a-screen-reader.md
