---
id: smart-home-token-and-webhooks-in-a-sent-show
title: Home Assistant token and webhooks a received show can call
status: open
priority: 1
area: app
files: [crates/lumap-app/src/editor/panels/steps/controllers_smart_home.rs]
depends: []
added: 2026-12-21
---
Owner's design choice (left from private-things-stay-private, 2026-12-21). A Home Assistant access token is stored in plain text in the show file and sent over plain http (smart_home.rs about 31-33), so sharing a show shares the token. A rule in a show someone else sends can call outside webhooks without asking (webhook.rs about 425-435, rules.rs about 870-874). Decide whether the token moves to this computer's settings or a secret store, and whether webhook targets in a show from elsewhere need the owner's yes on this computer before they fire, as consents.rs keeps consents. Also: focus.safety_sources lives in the show file, so a sent show can pre-list an app such as Messages as a safety source; keep that list per computer too.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
