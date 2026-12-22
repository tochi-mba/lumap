---
id: errors-say-the-next-step
title: Every refusal says why, and the exact request that puts it right
status: open
priority: 2
area: lab
files: [crates/lumap-control/src/lab/mod.rs, crates/lumap-control/src/lab/server.rs, crates/lumap-control/src/mcp_tools.rs, crates/lumap-session/src/state/command_bus.rs, docs/developers/lab.md]
depends: []
added: 2026-12-15
---

The plan: Errors that say the next step.

What: every refusal from the lab, MCP and the phone is one sentence of what, one of why, and the
request that puts it right. Why the user would notice: their assistant fixes things by itself
instead of asking them. How: `Reply::Error` gets `{"error", "code", "because", "fix",
"retry_after_ms"}`; `fix` is a ready action or route. Start with the twenty refusals an agent
meets most (window not open -> `open_window`; camera asleep -> "wake the phone", ask a person;
scan waits for advice -> `scan_control accept`; a show runs -> wait until `run` ends; unknown
surface -> the three nearest names). Unknown names list the nearest. A test fails when a listed
code has no `fix`. Lab answers for surfaces use the names people see, and `/lab/state?brief=1`
gives one screen instead of the whole show. Files: `crates/lumap-control/src/lab/{mod,server}.rs`,
`lab/*.rs`, `mcp_tools.rs`, `state/command_bus.rs`, `docs/developers/lab.md`. Needs:
`lab-never-locks-itself-out` (not on the list: done or renamed). Risk and fallback: none worth naming; old clients still read
`error`. Done when: for each of the twenty, a test provokes the refusal, sends the `fix` and the
first request then works. Size: medium. Value 4. Sure 5.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.

Added 2026-12-22 (to-do review).

Checked: `Reply` is an enum in `crates/lumap-control/src/lab/mod.rs` (`Reply::Error(code,
text)`); `lab-never-locks-itself-out`, named under Needs, is not on the list any more.

UI/UX: the first reader is an assistant, the second is the person watching it. Each refusal
is three short parts in plain words: what was refused, why, and the one request that puts it
right, written so a person could do it by hand too ("The projector window is not open. Open
it: POST /lab/open_window, or press F10 in lumap."). Where only a person can help, `fix`
says who and what ("Ask the person to wake the phone") and never names a route. The phone
remote shows the same `error` and `because` as a sentence, never the code
(`crates/lumap-control/assets/remote.js`). Old clients still read `error`.

Done looks like, added: the twenty are a table in `docs/developers/lab.md` made from the
code or checked against it by a test; the MCP tools (`mcp_tools.rs`) pass `fix` through.

Split when taken, if twenty is too many for one change: the reply's new fields and the first
ten refusals with their tests; then the other ten, `/lab/state?brief=1` and the names people
see.

## Docs & ADRs to update

- User documentation pages:
  - `docs/developers/lab.md` -- local HTTP /lab routes and automation contracts.
  - `docs/developers/mcp.md` -- MCP tool signatures and descriptions.
  - `docs/reference/troubleshooting.md` -- add symptoms, diagnostic hints, and recovery steps for new failure/fallback states.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-errors-say-the-next-step.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
