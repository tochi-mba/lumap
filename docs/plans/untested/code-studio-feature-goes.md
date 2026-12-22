# code-studio-feature-goes

Written 2026-12-22. Not built, no Rust test run.

## Files changed

- `crates/lumap-vision/Cargo.toml`: the empty `studio` feature and its comment are gone.

Read before removing it: no `cfg` in any crate names it, no other manifest forwards or enables it, no
`required-features` asks for it, and no workflow, xtask, installer script or guide passes it. The module
`lumap_vision::studio` (the made-up camera the tests use) is `pub mod studio;` with no `cfg`, so it stays
built as before. The other uses of the word are a mode, an MCP profile or a file name.

No `CHANGELOG.md` line: nobody using lumap would notice. `Cargo.lock` is not touched: it does not list
a workspace crate's features.

## Tests written

None: there is no behaviour to test. These prove that nothing needed it:

- `cargo check --workspace --all-targets --locked`
- `cargo check --workspace --all-targets --all-features --locked`
- `cargo nextest run -p lumap-vision --all-features`
- `cargo nextest run -p lumap-session --all-features -E 'test(/scan::/)'` (its tests use `lumap_vision::studio`)

## To check by hand in the app

Nothing: nothing on screen changes.

## To check on the real rig

Nothing.

## Least sure of

- A script or build outside this repository that passes `--features lumap-vision/studio` would now fail.

## Left on the to-do

`cargo xtask ci` passing. Then the to-do is done.

## Second reading

Read 2026-12-22 by an agent that did not write it. Nothing was built or run. Searched afresh:

- Every `Cargo.toml` (the root, seven crates, `xtask`): the only features of `lumap-vision` that anything
  forwards or asks for are `hands`; the workspace dependency on it names none; `required-features` are
  `hands` and `test-sandbox`.
- Every `cfg`, `cfg!` and `cfg(any(...))` on a feature in Rust: only `spout`, `hands` and `test-sandbox`.
  `lib.rs` has `pub mod studio;` with no `cfg`, so the module is built as before.
- `.github/workflows`, `installer/`, `xtask/`, `scripts/`, `.cargo/`, `.config/`, `deny.toml`,
  `.claude/skills` and `docs/`: cargo is given `--all-features` or `spout,hands`, never `studio`. The
  word is there only as a mode of the app, a docs tag, a test's name or a company's.
- On `claude/lumap-todos-1f7576` as fetched today (c7650de) only the line removed here names it.

Fixed nothing. No doubts. Not of the never-written-first kind.

Verdict: **ready to build**.
