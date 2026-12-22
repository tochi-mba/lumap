---
id: mcp-companion-example-has-its-key
title: The example of lumap mcp-companion works when it is copied: it shows where the key goes
status: open
priority: 2
area: companion
files: [crates/lumap-app/src/cli_help.rs, crates/lumap-app/src/main.rs, docs/reference/cli.md]
depends: []
added: 2026-12-22
---
Found by a second reading on 2026-12-22; read in the code, nothing was run.

**What is wrong.** The example, at the end of `lumap mcp-companion --help` and in `docs/reference/cli.md` (line 355), is `lumap mcp-companion --remote 127.0.0.1:8080 --profile show` (`crates/lumap-app/src/cli_help.rs` line 83). The phone remote answers no MCP call without a key (`crates/lumap-control/src/web/mcp_route.rs`, `choose_profile`), so it works only when `LUMAP_REMOTE_TOKEN` happens to be set. The option's help calls the key "Optional bearer token" (`main.rs` line 245) and does not say where to get one: Companion studio, Connect AI. `docs/developers/mcp.md` does show the key.

**What a person meets.** They copy the example into their AI app and every call is refused.

**Done looks like.** The example shows the key's place, and the line under it says where the key is copied from and that the variable `LUMAP_REMOTE_TOKEN` is better than `--token`, which other programs on the computer can read. The option's help says that a key is needed and the three ways to give it. No real key stands in any of them. The page is made from the code (`docs_reference.rs`), so it is never edited by hand.

**How it is proved.** The test in `docs_reference.rs` that reads every example with the real command line passes. A test starts a `RemoteServer`, puts its key in the example's place, runs the bridge as the command does and gets the list of tools.

## Docs & ADRs to update

- `docs/reference/cli.md`, made again with `cargo xtask reference`, then `site/` with `cargo xtask docs`.
- ADR: none expected.
