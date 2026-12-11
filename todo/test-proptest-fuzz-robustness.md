---
id: test-proptest-fuzz-robustness
title: Add proptest and fuzz robustness suites for TOML, OSC, HTTP/Lab JSON, Warp, SafeMap, and RuleEngine
status: open
priority: 2
area: core
files: [crates/lumap-core/src/companion/safe_map.rs, crates/lumap-core/src/mapping.rs, crates/lumap-control/src/lib.rs, crates/lumap-vision/src/focus.rs]
depends: []
added: 2026-12-10
---
Add property-based and fuzz tests across lumap-core, lumap-control, lumap-vision, and lumap-render covering malformed TOML projects/mappings, untrusted UDP OSC packets, arbitrary Lab/Remote HTTP JSON payloads, extreme or NaN Homography/BezierMesh/SafeMap inputs, all RuleEngine trigger/condition combinations, and release frame-budget checks. Done when property tests and fuzz inputs hold invariants cleanly without panics or NaN propagation.
