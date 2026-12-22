---
id: a-lens-fit-that-explains-nothing-is-refused
title: A lens fit that hardly improves anything is refused, not kept
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/lens.rs]
depends: []
added: 2026-12-22
---
Found by the scan audits of 2026-12-22. On a saved scan a fit that brought the error from 31.7 to 29.7 pixels was accepted (lens.rs:774 asks for 0.12 px of gain). Refuse a fit whose error stays large against the reading's own error, and say the lens is unknown.

## Docs & ADRs to update
none
