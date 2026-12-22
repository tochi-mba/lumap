---
id: remote-phones-stay-awake-and-talk
title: Check on real phones that the remote keeps the screen on and Hold to talk works over https
status: open
priority: 2
area: remote
files: [crates/lumap-control/assets/remote.js, crates/lumap-control/assets/remote-ask.js, docs/interactive/phone-remote.md]
depends: []
added: 2026-12-14
---

Needs the rig's phones; it cannot be done on the fake DOM. On a real Android phone (Chrome) and a real iPhone (Safari): (1) over plain http, open the QR link, tap once, leave the phone longer than its screen timeout: the silent clip in keepAwake (remote.js) must keep the screen on, let it sleep once the page is switched away from, and keep it on again when the page is back. If a phone sleeps anyway, try the clip without muted and with an audible but silent track, then a clip visible on the page. (2) Over https (the secure door, after tapping through the certificate warning once): check window.isSecureContext is true on such a page, that Hold to talk appears on the Ask tab and hears speech, and that the Wake Lock is held (the top bar says Screen stays on). If a browser withholds these from a page whose certificate warning was tapped through, say so in the manual and the task list: the remaining way is a certificate the phone trusts (a profile on the iPhone, a user CA on Android). Fix the manual's Phone remote paragraph to say what is true.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/phone-remote.md` -- phone remote controls, guest permissions, and offline/HTTPS behavior.
  - `docs/reference/troubleshooting.md` -- add symptoms, diagnostic hints, and recovery steps for new failure/fallback states.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
