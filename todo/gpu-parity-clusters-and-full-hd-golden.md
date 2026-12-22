---
id: gpu-parity-clusters-and-full-hd-golden
title: Wrong pixels that touch each other are bounded, and one golden is 1920x1080
status: open
priority: 2
area: render
files: [crates/lumap-render/src/compare.rs, crates/lumap-render/tests/golden.rs]
depends: []
added: 2026-12-22
---
Split from gpu-parity-proved-where-shows-run (2026-12-22), whose CI part and missing cases are done.

Thresholds::GPU in crates/lumap-render/src/compare.rs lets 1 percent of pixels be arbitrarily wrong wherever they are, and every golden in tests/golden/ is 256x144, so a wrong patch passes.

Done looks like: Diff says how many over-tolerance pixels are in the biggest group that touches, Thresholds::GPU bounds it (measure what lavapipe and the Windows runner's WARP give today and say in a comment where the number came from), and one case is drawn at 1920x1080 with its golden and compared on the GPU. No existing tolerance is loosened and no existing golden is made again. No UI.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
