---
id: log-lines-take-paths-as-paths
title: A log line is given its paths as paths, so only real paths are shortened
status: open
priority: 2
area: app
files: [crates/lumap-app/src/logging/mod.rs]
depends: [log-paths-in-errors]
added: 2026-12-22
---
Found 2026-12-22 by the second reader of log-paths-in-errors (written, read, not landed). That change shortens paths in one place, Logger::log, by looking for path-shaped text in the finished line. Text cannot tell a path from an address: by the reader's own model of the rule over sixty made-up lines from real call sites, after their fixes 5 lines still leak a folder that can be a person's or a client's name (file:///D:/Clients/Jane/x.png, file:D:\\Clients\\Jane\\film.mp4, /srv/clients/jane/x.mp4, /data/jane/..., file:///home/adam/...) and 6 lines are damaged: 'recording to /home/zoe/Videos/take.mp4 at 1920/1080' becomes 'recording to 1080'; '.../x.toml, seen at /show/blackout' becomes 'saved blackout'; an outside OSC address '/media/play' becomes 'play'. The cure is structure, not a cleverer guess: the logger's entry takes paths as values of a small type (a wrapper around a Path whose Display writes the file's name, or its path from the open show's folder), every call site that logs a path passes one, and the text of a line is never searched again. Done looks like: the path-shaped search is gone from Logger::log and from the saved report; a path of any root, drive, share or file: URL is shortened because of its type; OSC addresses, web routes, sizes like 1920/1080, dates and fractions are untouched because they are not that type; one test per line of the reader's sixty (their list is in docs/plans/untested/log-paths-in-errors.md, Second reading) passes with no leak and no damage; a clippy-free way to forbid formatting a Path straight into a log line (a test that greps the logging call sites for .display() is enough). The screen still shows whole paths. No UI change.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
