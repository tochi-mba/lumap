---
id: mcp-profile-comes-from-its-token
title: What the AI may do is a limit, not a request
status: open
priority: 1
area: remote
files: [crates/lumap-control/src/web/batch7_routes.rs]
depends: []
added: 2026-12-20
---
The MCP profile is read from the caller's ?profile= (batch7_routes.rs 347-358) and the copied set-up carries the full phone-remote token (lumap-app editor/panels/steps/companion_connect.rs 42-45, 116-145), so any AI can pick the widest profile. Give each profile its own token and take the profile from the token.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
