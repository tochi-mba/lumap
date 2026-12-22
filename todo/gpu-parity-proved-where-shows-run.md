---
id: gpu-parity-proved-where-shows-run
title: GPU against oracle is required on Windows, and the goldens cover what they miss
status: open
priority: 2
area: render
files: [crates/lumap-render/tests/golden.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (render). Parity is required only on lavapipe (ci.yml 179-186; golden.rs 64-73 skips silently): set LUMAP_REQUIRE_GPU=1 on the Windows job if it finds an adapter. tests/proptest_robustness.rs 17-60 uses only axis-aligned rectangles, passes when the scene fails to build and never runs the GPU: four free corners, GPU comparison, assert on failed warps. Thresholds::GPU lets 1 percent of pixels be arbitrarily wrong and every golden is 256x144 (compare.rs 58-70): bound contiguous over-tolerance pixels and add one 1920x1080 case. No GPU-vs-oracle case for sharpen without linear light, mirrored meshes, night filter and sliver, sketch overlays.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**What is wanted, in full:** lumap draws each frame twice in tests: with the graphics card and with a slow, exact renderer (the oracle), and compares. That comparison is only forced on Linux's software driver. Shows run on Windows cards, where a missing adapter makes the test pass without running. And the comparison has holes. Close them.

**Where it lives:** `LUMAP_REQUIRE_GPU` is set in .github/workflows/ci.yml (lines 188 and 248) and read in crates/lumap-render/tests/golden.rs (line 21 on); `Thresholds::GPU` is in crates/lumap-render/src/compare.rs (line 66); crates/lumap-render/tests/proptest_robustness.rs; goldens in tests/golden/ at 256x144.

**No UI:** nothing a person sees changes. It is tests and CI. The person's gain is that a picture wrong on a Windows card is caught before a release.

**Done looks like:**
- The Windows CI job sets `LUMAP_REQUIRE_GPU=1` when it has an adapter, and says in its log which adapter ran; if GitHub's Windows runner has none, the job says "no adapter: parity not proved here" in words, never a silent pass.
- The property test uses four free corners, compares GPU with oracle, and fails when a warp cannot be built instead of passing.
- `Thresholds::GPU` bounds how many wrong pixels may touch each other, and one 1920x1080 golden exists.
- New GPU-against-oracle cases: sharpen without linear light, mirrored meshes, the night filter with a sliver, sketch overlays.
- `gpu_matches_software_oracle` stays green. A reviewer who did not write it reads the tests (rendering).

**Split when taken:** 1. CI on Windows. 2. The property test. 3. The threshold and the big golden. 4. The four missing cases.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
