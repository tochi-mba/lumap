---
id: a-safety-alert-is-heard-in-quiet-hours
title: Quiet hours: what a safety alert's rule says is heard at any hour
status: open
priority: 1
area: ambient
files: [crates/lumap-session/src/state/spoken.rs, crates/lumap-sources/src/voice.rs, crates/lumap-session/src/state/quiet.rs, crates/lumap-session/src/state/quiet_tests.rs, crates/lumap-session/src/state/companion_runtime.rs, crates/lumap-session/src/state/rules.rs, crates/lumap-core/src/quiet.rs, crates/lumap-core/src/focus.rs, docs/ambient/automations.md, docs/adr/0015-one-place-decides-what-may-light-or-sound.md]
depends: []
added: 2026-12-22
---
Decided by the lead, 2026-12-22: a safety alert is heard at any hour. Found by the second reading of `keys-that-act-in-a-live-show`, from the code, not run: in quiet hours and in a sleeping room the companion does not say what a safety alert's rule tells it to say. The alert's light comes at full strength; its words are cut off.

Where: `Editor::is_silent` in `crates/lumap-session/src/state/quiet.rs` asks `room_allows(kind, &self.room_moment(false))`, and that `false` says that nothing is let through, whatever fired. `companion_voice_silenced` in `companion_runtime.rs` asks it every frame for `RoomKind::Voice`, and the companion's tick stops the voice when it says yes. `room_allows` in lumap-core already gives 1.0 to what is let through, so it needs no change.

The test for what is a safety alert is the one the live show's `M` already uses: by the marked source, `focus_config().is_safety_source`, noted in `note_what_comes` and read through `safety_alert_acts` (its rules are running). Each line for the companion's voice carries that mark from the moment it is asked for: `Editor::speak_line` in `crates/lumap-session/src/state/spoken.rs` sets it, the player keeps it with the line (`SpokenLine::alert` in `crates/lumap-sources/src/voice.rs`), and `keep_only_alerts` drops every other line. Use the sentence's own mark, never whether the voice is speaking (that let any program be heard behind an alert) and never the words of a message, and make no second test. So in the quiet, `speak_line` refuses what is not an alert's, and the companion's tick calls `keep_only_alerts` where it now calls `stop`.

Look at in the same change: the same function has other reasons for silence (Focus, the hush, *Never speaks*, a hidden companion). Focus is one the owner set safety sources for. Say in the change which of them an alert passes and why. Sounds a rule plays go by `rule_comes_through`, which lets an alert through already; `play_surface_clip` asks `is_silent` too. A blackout is not this task: see `blackout-is-light-and-m-is-sound`.

UI/UX:
- The alert is said in full, at the companion's own level. Anything else the companion wants to say in the night stays silent, also right after the alert.
- The pill beside the hush says "No voice: quiet until 7:00" and still does; the page and the Quiet hours card say in one sentence that a safety alert is heard.
- What came is noted as today, and does not say that it was kept silent when it was not.
- An ordinary source that writes "smoke alarm" in its text stays silent.

Done: tests in `quiet_tests.rs`, in quiet hours and asleep: a marked source's rule is spoken to its end over many frames; an unmarked one with the same words is not; a chat line after the alert is not; the one thing let through is as the change decides.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
