---
id: test-ci-gates-and-coverage
title: Tighten CI feature-flag gates, per-crate coverage floors, SDK syntax checks, and check-platforms
status: open
priority: 2
area: app
files: [.github/workflows/ci.yml, xtask/src/coverage.rs, xtask/src/main.rs, docs/platforms.json]
depends: []
added: 2026-12-10
---
Add build-macos to publish.needs, a default-features lint/test CI job, LUMAP_REQUIRE_FFMPEG=1 in the coverage job, per-crate minimum coverage floors in xtask/src/coverage.rs, installer/build.ps1 hands feature alignment, unit tests for scripts/lab/lab.py and generated lumap_companion.py/mjs SDK clients, and #[test] verification in xtask check-platforms. Done when CI tests all feature configurations, SDK scripts, and platform coverage checks without silent skips.
