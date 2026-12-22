---
id: companion-sdk-clients-send-the-token
title: The exported Python and Node companion clients send the token, so they work at all
status: open
priority: 1
area: companion
files: [crates/lumap-core/src/companion/sdk.rs, crates/lumap-session/src/state/companion_runtime.rs, crates/lumap-session/src/state/companion_runtime_kit.rs, docs/developers/companion-clients.md]
depends: []
added: 2026-12-22
---
Split from `docs-developers-area` on 2026-12-22.

The bug (read in the code on 2026-12-22, and shown with a small stand-in server, not with lumap): `build_companion_sdk` in `crates/lumap-core/src/companion/sdk.rs` writes clients that send no token: the Python one in `_req` (lines 75 to 80) and `view_png` (131), the Node one in `_req` (151 to 158) and `viewPng` (188). Every companion route answers `401` "authentication required" without one (`crates/lumap-control/src/web/mod.rs:343`; the token is read in `web/batch7_routes.rs:52` to `:81`). So each call of an exported client fails, and the Node client does not even raise: it hands back the error object.

Change: `CompanionClient(base_url, token=None)` in Python and `new CompanionClient(baseUrl, token)` in Node send `Authorization: Bearer <token>`, and read the variable `LUMAP_TOKEN` when none is given. `view_png` and `viewPng` make their own request and need it too. The token goes to the client's own address only: never through a setting that every request of the script gets, and never in the address (`?token=`). The token itself is never written into the exported folder. The Node client raises on an answer that is not a success, as the Python one does. `companion_protocol.json` says that the routes need a bearer token. The exported README says where the token is found, and no longer names the *Tell the companion* box, which is now "Talk to" and the companion's name (`sdk.rs:214`).

This is the dangerous kind (tokens): built, tested and reviewed by a second agent before it lands, never written first.

Done looks like: a test starts the real remote, runs both exported clients against it with and without the token, and sees `401` without. The workaround on `docs/developers/companion-clients.md` ("The clients do not send a token yet") is then removed. `companion-developer-kit-is-complete` item (f) asks for the same test: do it here and note it there.

## Docs & ADRs to update

- User documentation pages: `docs/developers/companion-clients.md` (drop the workaround) and `docs/developers/companion.md` (the SDK part).
- UI copy, glossary & validation: `docs/terms.json` when a word needs explaining, then `cargo xtask docs`, `check-site-docs` and `check-docs`. Never add a line to `docs/ordinary-names.txt` to excuse a label.
- Architecture Decision Record (ADR / Plans): none expected.
- Release notes: one line in `CHANGELOG.md` under Unreleased; `docs/reference/whats-new/0-16.md` only if a user sees it.
