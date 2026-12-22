---
id: a-refused-card-clock-keeps-the-device
title: A graphics card that refuses its clock still draws
status: open
priority: 3
area: perf
files: [crates/lumap-render/src/gpu_timing.rs, crates/lumap-render/src/gpu_context.rs]
depends: [gpu-time-in-heartbeat]
added: 2026-12-22
---
Found by reading, not seen. lumap asks for the card's clock (wgpu TIMESTAMP_QUERY) wherever the adapter reports it, and PassTimer::new makes a query set. If the driver refuses that for a reason other than full memory, wgpu-core 30.0.1 loses the whole device (Device::create_query_set, handle_hal_error) and tells no error scope, so nothing is drawn; it happens before Flight::take_off sets the device-lost callback, so lumap does not start itself again. Metal has two such paths (no timestamp counter set, a refused counter sample buffer); on DirectX 12 it is not expected. Wanted: such a card draws as it did before, with gpu_ms unknown. One way: try the query set on a throwaway device of the same adapter before asking for the feature (measure what that adds to the start); another: do not ask for the feature on Metal until it was seen to work there. Done when a test shows that a refused clock leaves the renderer drawing, and before the Mac is released.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
