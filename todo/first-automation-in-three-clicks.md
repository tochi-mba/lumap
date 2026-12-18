---
id: first-automation-in-three-clicks
title: A first automation in three clicks: plain sentences, tried before they are kept
status: open
priority: 2
area: ambient
files: [crates/lumap-app/src/editor/panels/steps/rules_ui.rs, crates/lumap-app/src/editor/panels/steps/rules_lanes.rs, crates/lumap-core/src/rules/presets.rs, crates/lumap-session/src/state/rules.rs]
depends: []
added: 2026-12-15
---

The plan: A first automation in three clicks.

**What:** Plain sentences to choose from, tried before they are kept.
**Why the user would notice:** "When the sun sets, put up the evening scene." Try it. Keep it.
**How:** Replace the buttons with at most four cards, each a sentence with one or two blanks to
pick from. Choose the four by what this room can do now: no camera, no "when someone comes in"; no
battery, no battery card. The rest sit under *More ideas*, each saying what it lacks. *Try it*
runs the actions for ten seconds and puts everything back. *Keep it* turns it on, and lumap says
back what will happen and when next. If the action lasts (blackout, hide, lamp), ask "And when
does it end?" with an answer already chosen. The WHEN / AND IF / THEN DO editor stays behind
*Change*. Move the test bar and the web address to *Connect other things*.
**Files:** `app/editor/panels/steps/{rules_ui,rules_lanes}.rs`; `core/rules/presets.rs`
(sentences, what each needs); new `core/rules/suggest.rs`; `session/state/rules.rs` (try and put
back).
**Needs:** `automations-that-end-and-catch-up` for the ending; works without it by pairing
recipes.
**Risk and fallback:** *Try it* during a show is refused, with a sentence. If putting back fails
it is one undo step.
**Done when:** A UI test makes the sunset automation in three clicks from an empty card, and *Try
it* leaves the project byte for byte as it was. Visible: no arrows, no "topic", no "*".
**Size:** medium. **Value:** 5. **Sure:** 4.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on;
`state/` is crates/lumap-session/src/state/. Read from the code on 2026-12-15, not run: line
numbers may have moved.

Note (2026-12-15, every-control): From the audit of every control: 'Try it' (rules_ui.rs:300), 'Try this rule now' (rule_menu.rs:9) and 'Test fire this zone' run the real actions (black, next cue, lamps), test_rule (state/rules.rs:242) does not look whether a show is running, and nothing puts the values back. The refusal in show mode and 'Put it back' are in controls-hands-and-lamps (state/rules.rs); this task should give the buttons one name that says it is for real. Also '+ Set param' and the address picker (rules_actions.rs:94) are words nobody at home knows.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/automations.md` -- triggers, rules, and smart-home actions.
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-first-automation-in-three-clicks.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
