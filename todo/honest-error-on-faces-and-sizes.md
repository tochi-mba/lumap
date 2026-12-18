---
id: honest-error-on-faces-and-sizes
title: Every face, depth and size says how far off it may be
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/correspondence.rs, crates/lumap-vision/src/doubt.rs, crates/lumap-session/src/scan/data.rs]
depends: [honest-error-on-every-reading, depth-from-one-scan]
added: 2026-12-15
---

Step 1 (the error of one reading) is honest-error-on-every-reading; start at step 2.

The plan: An error on every number.

What: One way to say how wrong a reading, a face, a direction, a depth and a size may be, kept
with the scan.
Why: The faults listed at the end. Snapping, squaring, the close-up pass and the marks on unsure
things all need to know how hard to pull. Today they use fixed limits.
How:
1. Reading: `sigma_p^2 = (band / 3.5)^2 / n + 0.2^2`, `n` the pixels that share the local fit
   **and differ in value**. A wide stripe's middle repeated 500 times is one reading, not 500.
   Scale by the scatter found round it if that is larger.
2. Face: `C_m = (sum w X X^T)^-1` times the misfit if over 1. Depth at `X`: `sigma_Z / Z = Z s
   sqrt(X^T (C_m + C_inf) X)`, `s` the scale. The second part is shared by the whole room, so keep
   the two apart: *between two things* it mostly cancels.
3. The short form for one reading, good enough for maps: `sigma_Z = Z^2 sigma_p / (f_p b)`. At 3
   m, with the camera 15 cm from the projector: 6 mm for a local average, 54 mm for one raw
   reading.
4. From the polish: invert its matrix, as `stereo_fit.rs` `unsure` does.
5. **Check that it is honest**: in test rooms the truth must lie within one error 60 to 75 % of
   the time. If not, multiply by the factor that makes it so.
6. Store: a half-resolution grey picture of `sigma_p`, and in `scan.toml` the matrices.
Files: new `crates/lumap-vision/src/calib/sure.rs`; `correspondence.rs` (weight per reading, in
one place); `doubt.rs`; `scan/data.rs` or `scan/calib.rs`.
Needs: `depth-from-one-scan`. Gives: weights to stages four, five, seven and eight.
`planes-with-three-numbers` is the same sum for corners: share it.
Risk and fallback: too small errors are worse than none; step 5 guards.
Done when: step 5 holds over 200 rooms for readings, faces, angles and depths. On the wall: the
unsure marks sit on gloss, dark things and far corners, not on plain wall.
Size: small. Value: 4. Sure: 5.

The faults:

- **No error on anything.** A wall from 12 coarse readings looks as certain as one from 20,000.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
  - `docs/reference/troubleshooting.md` -- add symptoms, diagnostic hints, and recovery steps for new failure/fallback states.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-honest-error-on-faces-and-sizes.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
