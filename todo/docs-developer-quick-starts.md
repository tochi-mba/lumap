---
id: docs-developer-quick-starts
title: Four quick starts for developers, each followed from a clean folder
status: open
priority: 3
area: docs
files: [docs/developers/build-on-lumap.md, docs/developers/unity.md, docs/developers/companion-clients.md, docs/developers/lab.md, docs/nav.json]
depends: [companion-sdk-clients-send-the-token, docs-snippets-are-checked-in-ci]
added: 2026-12-22
---
Split from `docs-developers-area` on 2026-12-22.

The front page `docs/developers/build-on-lumap.md` says which page to open. What is missing are four short starts, each under ten steps and each ending with something to see on the wall or on the practice wall:
1. Make a game for the room: play Room Breaker, export the kit, open the Unity starter, see your game on the wall.
2. Put a companion on the wall: the Python client and the Node client, move it, make it speak.
3. Drive lumap from another program: one OSC message, one web request, one notification.
4. Script the rig: the lab, a screenshot, a camera photo.

Each says what you need before step one, what you should see after it, and what to do when you do not. Put each at the top of the page it belongs to, and link it from the front page.

Done looks like: each start was followed once, as written, from a clean folder on a real computer (the hand-back says which, and by whom). An agent in a container can do 3 and 4 only as far as the headless parts go, and says so.

## Docs & ADRs to update

- User documentation pages: `docs/developers/build-on-lumap.md`, `unity.md`, `companion-clients.md`, `lab.md`.
- UI copy, glossary & validation: `docs/terms.json` when a word needs explaining, then `cargo xtask docs`, `check-site-docs` and `check-docs`. Never add a line to `docs/ordinary-names.txt` to excuse a label.
- Architecture Decision Record (ADR / Plans): none expected.
- Release notes: one line in `CHANGELOG.md` under Unreleased; `docs/reference/whats-new/0-16.md` only if a user sees it.
