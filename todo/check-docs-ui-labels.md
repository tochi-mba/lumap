---
id: check-docs-ui-labels
title: check-docs: every UI label a document names exists in the code
status: open
priority: 3
area: ci
files: [xtask/src/docs.rs, docs/manual.md]
depends: []
added: 2026-12-14
---
cargo xtask check-docs (xtask/src/docs.rs) checks counts, defaults, the CLI list and toml snippets, but most drift found in the 2.0 docs sync was UI labels that no longer exist ('Shade what stands off the wall', 'Projector check', 'Optical Beacon Scan', 'Room spots & backups', 'View -> Handles on output windows'). Do: read *italic* and **bold** phrases in docs/*.md and site/docs.html that look like labels (Capitalised, under 60 chars, no backticks), and report those that appear in no string literal under crates/ (allow-list of prose emphasis, kept short, beside the check). Pure functions with unit tests. Done: check-docs reports a renamed button with file and line.
