---
id: remote-keyboard-cannot-press-yes-in-lumap
title: A program cannot press Yes in lumap's own window through the phone keyboard or trackpad
status: open
priority: 2
area: security
files: [crates/lumap-session/src/state/control_batch7.rs, crates/lumap-control/src/web/trackpad_keyboard.rs]
depends: []
added: 2026-12-22
---
Found in the second reading of keyboard-to-the-companion-says-who-typed, 2026-12-22 (decision D12: a program is not a person). `/api/keyboard` with `target_kind` `active_window` types into whatever window of the computer has the focus, and `/api/trackpad` moves and clicks its pointer. Both are off until the owner turns on *Allow remote keyboard* or *Let phones move the pointer*. While one is on, a program that holds the token (Full or Room for the keyboard, Full for the trackpad) can type "yes" letter by letter into the companion's box in lumap's own window, or click *Yes* there, and lumap takes that for the owner at the computer.

**Decided by the lead, 2026-12-22:** an approval never takes its yes from pointer or key events that came through the remote keyboard or trackpad. That holds for the companion's question, the Co-Pilot's card and **Allow** for a phone that waits to be let in. Each needs this computer's own keyboard or mouse, or the Yes button of a phone that joined (which phones may: companion-yes-needs-the-owner). The keyboard and trackpad go on working for everything else in lumap's window.

Done: with both switches on, a "yes" typed or a Yes, Approve or Allow clicked through the phone's keyboard or trackpad approves none of the three, whoever holds the link, and lumap says in plain words where to answer instead. The same key and click from the computer's own keyboard and mouse still approve. Tests prove it for each of the three, the remote half over the real socket, and the switches' words say that a phone cannot answer such a question through them.

## Docs & ADRs to update

- User documentation pages: `docs/interactive/phone-remote.md`; `CHANGELOG.md`.
- UI copy, glossary & validation: the two switches' words in lumap.
- Architecture Decision Record (ADR / Plans): none expected.

Note (2026-12-22, worktree-agent-a178f3c9f1e2b2ddc): Written 2026-12-22, not built or run: see docs/plans/untested/remote-keyboard-cannot-press-yes-in-lumap.md
