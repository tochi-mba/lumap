---
id: voice-says-where-it-goes
title: Hold to talk says where the voice goes, and keeps it on the phone where the phone can
status: open
priority: 2
area: remote
files: [crates/lumap-control/assets/remote-ask.js, crates/lumap-control/assets/remote.html, tests/remote/remote-ask.test.mjs, docs/interactive/phone-remote.md]
depends: []
added: 2026-12-15
---
What is wrong: **"Hold to talk" does not say where the voice goes.** Page text seen in code; what
the browser does is from
[MDN](https://developer.mozilla.org/en-US/docs/Web/API/SpeechRecognition): some browsers send the
sound to a web service by default. lumap promises that nothing leaves unless the owner turned on
exactly that. *Fix*: ask the browser for on-device recognition (`processLocally`) where it has it,
else one sentence before the first use.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.

Checked against the code on 2026-12-22: most of this looks done. In
crates/lumap-control/assets/remote-ask.js, `bindVoice` sets `rec.processLocally = true` where the
browser has it (and says "Voice is not available locally on this browser. Type instead." when
that fails), and where the browser has no such switch it asks first, with a `confirm`: "This
browser may send your voice to its speech service. Allow that for this page?".
tests/remote/remote-ask.test.mjs has tests for both ("voice shows a toast when setting
processLocally fails" and the confirm). docs/interactive/phone-remote.md says it in its first
paragraphs. The button is `ask-voice` in crates/lumap-control/assets/remote.html.

Left to check before deleting this to-do (small):
1. The yes is kept in a variable (`voiceConsent`) and is asked again after every reload of the
   page. Decide: keep it for this visit only (today), or remember it on the phone. A remembered
   yes needs a way to take it back.
2. The question is the browser's plain `confirm` box. On a phone it shows the page's address and
   reads as a warning. A sentence in the page itself would read better.
3. The words do not say what is NOT sent when it stays on the phone. One quiet line under the
   button would: "Your voice stays on this phone."

UI/UX for what is left: where: the phone remote's Ask box, the **Hold to talk** button. Words:
when it stays on the phone, a small line "Your voice stays on this phone." When it may not: the
first press shows, in the page, "This browser sends what you say to its maker to turn it into
words. lumap never gets the sound." with **Use my voice** and **I will type**. *I will type*
hides the question for this visit and leaves the box ready. A no is never asked again in the
same visit. Both buttons have accessible names and work with a screen reader; the line is text,
not an icon. Nothing here touches the wall. If words change, update
docs/interactive/phone-remote.md and add a test beside the two in remote-ask.test.mjs.

Size: one small change, or none: the owner may simply close this.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/phone-remote.md` -- phone remote controls, guest permissions, and offline/HTTPS behavior.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, phone-page-writer): Written 2026-12-22, not built or run: see docs/plans/untested/voice-says-where-it-goes.md
