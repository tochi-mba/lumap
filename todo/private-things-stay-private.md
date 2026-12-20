---
id: private-things-stay-private
title: Personal notifications, the companion's camera picture and a shared screen do not leak
status: open
priority: 1
area: ai
files: [crates/lumap-core/src/focus.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20. Keep personal on phone is bypassed by everyday words like security code or urgent (focus.rs 259-287; session state/notify.rs 282-294): decide safety by origin. The companion's last camera picture stays served after permission is withdrawn or another show opens (state/companion_view.rs 569-578: the clear hangs on a value never set). /lab/projector/<id>.png returns raw shared-screen pixels when the media tick is on and /lab/ui.png always (app editor/lab/mod.rs 444-449, against docs/design/screens.md 21); the test named for it never takes this route. A Home Assistant token is plain text in the show file and sent over http, and a received show can call webhooks unasked (smart_home.rs 31-33, webhook.rs 425-435, state/rules.rs 870-874).

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
