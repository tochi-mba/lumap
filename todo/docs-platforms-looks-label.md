---
id: docs-platforms-looks-label
title: The platforms table still says forty-five looks
status: open
priority: 3
area: site
files: [docs/platforms.json, docs/platforms.md, xtask/src/docs.rs]
depends: []
added: 2026-12-14
---
docs/platforms.json has a row whose capability reads 'Forty-five built-in looks and live widgets ready from the Content Library'; the code has 57 looks (lumap_core::looks::LOOKS) and the Content Library is now Design's Library. docs/platforms.md is generated from it, so the README's platform table shows the stale count. cargo xtask check-docs skips docs/platforms.md (it is generated) and so does not catch this. Do: reword the row without a count ('Built-in looks and live widgets from Design's Library'), run cargo xtask platforms, and make check-docs read docs/platforms.json's capability strings with the same count rules. Done: check-platforms and check-docs pass and no count in the platforms table disagrees with the code.
