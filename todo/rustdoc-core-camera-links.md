---
id: rustdoc-core-camera-links
title: rustdoc fails on two links in lumap-core project/camera.rs
status: open
priority: 1
area: ci
files: [crates/lumap-core/src/project/camera.rs]
depends: []
added: 2026-12-14
---
cargo doc --workspace --no-deps --all-features with RUSTDOCFLAGS=-D warnings (the rustdoc step of cargo xtask ci) stops at lumap-core: crates/lumap-core/src/project/camera.rs line 89 links to lumap_sources::camera::backend and lumap_sources::camera::shared in square brackets, and lumap-core cannot see lumap-sources (unresolved link, twice). It came in with the ActionCam work (commit 6b09996). Wanted: plain backticks instead of links there. Done looks like: the doc command above finishes for the whole workspace.
