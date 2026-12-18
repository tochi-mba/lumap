---
id: companion-light-mind-for-small-talk
title: The companion remembers the last minutes, answers sooner and costs less
status: open
priority: 2
area: companion
files: [crates/lumap-session/src/assistant_loop.rs, crates/lumap-session/src/assistant_companion.rs, crates/lumap-session/src/assistant_bus.rs, crates/lumap-app/src/editor/copilot.rs, crates/lumap-session/src/assistant_anthropic.rs, crates/lumap-app/src/editor/panels/settings.rs]
depends: []
added: 2026-12-15
---

What is wrong: **It cannot hold a conversation.** Seen in code. Each message starts with a clean
page: `assistant_loop.rs:559` is `vec![TurnMessage::user(user_prompt)]` and `assistant.rs:start`
clears the rest. Yet its instructions tell it to "ask which one rather than guess"
(`assistant_companion.rs:51-52`). It asks "the left shelf or the right one?", the owner types "the
left one", and that arrives with no question attached. The query that should help returns the
companion's *settings*, not its events or zones (`assistant_bus.rs:417-419`), and so also sends
the path of the uploaded face, which can hold the Windows user name. *Fix:*
`companion-knows-the-rooms-words` and this task; make the two queries return what they are named
after, without the path.

What is wrong: **Messages can wait for ever, or be lost.** Seen in code. A message waits while
another run or an approval card is open, without a sign (`copilot.rs:57`). A question from the
phone's Ask tab during a run starts over it and drops the reply (`assistant.rs:376`). A message
given to an outside AI that read the feed 20 s ago and then closed is never answered by anyone.
*Fix:* a visible queue; after 15 s without an answer, fall back.

What is wrong: **The cost shown is too high.** Seen in code. Re-read input is counted at the full
price (`assistant_anthropic.rs:337`); the [price
list](https://platform.claude.com/docs/en/about-claude/pricing) charges a twentieth of that for
the model in use. So the owner sees a dearer helper than they have.

The plan: A light mind for small talk.

**What.** When Claude is needed, a run made for talking: small, quick, cheap, and it remembers the
last minutes.
**Why the user would notice.** The answer comes sooner and they can say "no, smaller".
**How.** `start_companion_run` stops borrowing the show-maker's run. Its own instructions, under
1,500 characters; the ambient and companion tools only; Haiku 5.5 at low effort; 4 turns; 400
tokens an answer. Send the last six exchanges if the newest is under ten minutes old. A tool
`hand_over(reason)` starts the full Co-Pilot for real show work, after saying so and asking.
Budgets: a cent a message, and a **day** limit the owner sees. As a guide, 5,000 tokens in and 200
out cost $0.0006 on Haiku 5.5 and $0.024 on today's model. Count cached input at its own price.
Never send the face's path. Settings gets *Claude key*: a hidden field the owner fills in, kept in
Windows' own password store through a thin module in `control/platform`, with *Test* and *Forget*.
The environment variable still works. `copilot_ready` means enabled **and** a key is there **and**
the last try reached the service. Failures become plain: "I can't reach the internet. I can still
do these things."
**Files.** `session/assistant_companion.rs`, `assistant_loop.rs`, `assistant_anthropic.rs`,
`assistant_bus.rs:417`, `app/editor/panels/settings.rs`, `control/platform`,
`app/editor/copilot.rs`.
**Needs.** `companion-knows-the-rooms-words`, so it is asked less often.
**Risk and fallback.** The small model chooses badly: the resolver still refuses the unclear,
everything is undoable, and the owner can pick the larger model.
**Done when.** Tests with a fake service: the second message carries the first; the request holds
no path and no show checklist; no key means no call; the day limit stops it with a plain sentence.
Visible: the price of today on the card. **Size** medium. **Value** 4. **Sure** 4.

Paths: `core`, `session`, `app`, `sources`, `control`, `vision` stand for crates/lumap-core/src
and so on; `mod.rs` alone is crates/lumap-core/src/companion/mod.rs. Read from the code on
2026-12-15, not run: line numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/companion.md` -- AI Companion behavior, privacy tiers, voice, and wall presence.
  - `docs/interactive/co-pilot.md` -- Co-Pilot permissions, actions, and approvals.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-companion-light-mind-for-small-talk.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
