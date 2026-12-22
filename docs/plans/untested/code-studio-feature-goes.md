# code-studio-feature-goes: the feature that switched nothing is gone

Written 2026-12-22 by reading. Not compiled, not run.

The to-do's claim holds. A search of every tracked file finds no `cfg`, `cfg!` or `cfg_attr` on a
feature named `studio`, no dependency line or feature that forwards to `lumap-vision/studio`, and no
`--features studio` in the workflows, `xtask/`, `scripts/`, `installer/` or `docs/`. The other uses
of the word are the editor's Studio mode, the Calibration Studio and a tool profile.

## Files changed

- `crates/lumap-vision/Cargo.toml`: the line `studio = []` and its comment.
- The to-do's note. `Cargo.lock` does not list features, so it does not change.

## Tests written

None: nothing behaves differently, so no test could fail without the change. What proves it:

- `cargo check --workspace --all-features --all-targets --locked` (`--locked` also shows that
  `Cargo.lock` need not change; a line that still named the feature would stop cargo at once).
- `cargo clippy -p lumap-vision --all-features --all-targets -- -D warnings`

## To check by hand in the app

- Nothing.

## To check on the real rig

- Nothing.

## Least sure of

- A script or a build outside this repository that passes `--features studio` would now fail. None
  is known.

## Left on the to-do

Nothing, once the workspace compiles: `python3 scripts/todo.py done code-studio-feature-goes`.
