# The `studio` feature that switches nothing is gone

## Files changed

- `crates/lumap-vision/Cargo.toml`: the empty feature `studio` and its comment are gone. The module `crates/lumap-vision/src/studio.rs` stays: it is always built and never depended on the feature.

## Tests written

None: no code changed, so there is nothing a test could fail on. What proves it is that everything still resolves and builds with all features on:

- `cargo check --workspace --all-features --locked`
- `cargo nextest run -p lumap-vision --all-features`

## To check by hand in the app

Nothing.

## To check on the real rig

Nothing.

## Least sure of

Nothing in the workspace names the feature: no `cfg`, no other crate's `Cargo.toml`, no workflow, installer script, xtask or guide (all searched). A build command someone keeps outside the repository with `--features studio` would now be refused.

## Left on the to-do

Nothing but the proving.

## Changelog line

None needed: nobody using lumap would notice. If one is wanted: "The `studio` build feature of `lumap-vision`, which switched nothing, is gone."
