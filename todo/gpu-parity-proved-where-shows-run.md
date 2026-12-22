---
id: gpu-parity-proved-where-shows-run
title: The Windows test job names its DirectX 12 adapter and passes the four new GPU cases
status: open
priority: 2
area: render
files: [.github/workflows/ci.yml, crates/lumap-render/tests/golden.rs]
depends: []
added: 2026-12-20
---
Written, not yet run on Windows. What is left is to see it pass there; there is no code to write unless it does not.

**Where it stands (2026-12-22):** the four new cases in `crates/lumap-render/tests/golden.rs` are landed
(proved on lavapipe). The change to `.github/workflows/ci.yml` is NOT landed: it is one commit of its own
on the third crew's backup branch (`claude/lumap-todos-1f7576-crew3`, the commit named "CI requires the
GPU to match the oracle on Windows, and says which adapter ran"). It lands by itself after the pull
request is green, because only the pull request's own Windows and macOS jobs can prove it, and so that it
can be taken back alone if the Windows runner has no adapter. The paragraph below describes that commit.

**Done already (2026-12-22):** .github/workflows/ci.yml sets LUMAP_REQUIRE_GPU=1 on the Windows test job, and the step "Say which graphics adapter the GPU tests ran on" puts the adapter in the log and the job summary. crates/lumap-render/tests/golden.rs has the four missing GPU-against-oracle cases, which pass on Linux's lavapipe. The property test and the threshold with the big golden are to-dos of their own: gpu-parity-property-test-four-corners and gpu-parity-clusters-and-full-hd-golden.

**Done looks like:** in a full run of the pull request, the job "Tests (windows-latest)":
- shows the line `GPU parity runs on: ...` naming a Dx12 adapter, in that step's log and in the job summary;
- passes these four in lumap-render::golden: a_mirrored_mesh_is_drawn_the_same_on_the_gpu_as_in_the_oracle, sharpening_without_linear_light_is_the_same_on_the_gpu_as_in_the_oracle, the_night_filter_and_its_sliver_are_the_same_on_the_gpu_as_in_the_oracle, a_sketch_on_a_surface_is_the_same_on_the_gpu_as_in_the_oracle.

Then delete this file. Other tests failing in that job do not matter here. If one of the four fails there, one of the two renderers is wrong: never loosen a tolerance. If the line says "no adapter: parity not proved here", the runner has lost its adapter: say so to whoever leads, and do not take the requirement away.

**No UI:** nothing a person sees changes.

## Docs & ADRs to update

- None: tests and CI only.
