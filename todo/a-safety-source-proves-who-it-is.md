---
id: a-safety-source-proves-who-it-is
title: A safety source proves who it is before it may break through the mute, Focus and the quiet hours
status: open
priority: 1
area: security
files: [crates/lumap-session/src/state/notify.rs, crates/lumap-session/src/state/quiet.rs, crates/lumap-session/src/state/control.rs, crates/lumap-session/src/state/private_here.rs, crates/lumap-core/src/focus.rs, crates/lumap-core/src/smart_home.rs, crates/lumap-control/src/web/routes.rs, crates/lumap-control/src/mcp.rs, crates/lumap-app/src/editor/panels/steps/ambient/focus.rs, docs/ambient/notifications.md]
depends: []
added: 2026-12-22
---
Found by the last reading of `keys-that-act-in-a-live-show`, from the code, not run.

**What a person sees today.** They list `Smoke alarm` under *Safety alert sources*. lumap knows that source by its name alone, and the sender gives its own name: the `topic` of `/api/notify`, the last part of OSC `/notify/<name>`, an agent's notification. So any program that may send a notification and knows or guesses the name can set off the owner's alert rules, reach the wall through Focus and *Keep personal messages here*, light the room in the quiet hours, and have what those rules say heard while `M` has muted a live show. Nothing tells the owner that it was not the alarm.

**What they should see.** Beside each safety source, a key: lumap makes it, shows it once with how to put it into the sender, and can make a new one, which ends the old. A notification counts as a safety alert only with the right key. One that uses a listed name without it is an ordinary notification, held as any other, and the Focus card says once that something used the name without its key.

**To design.**
- One key per source, random, kept on this computer beside the list (`this-computer.toml`), never in a show, a log, a status line or a reply; only its hash if that is enough. Compared in constant time, for every listed source, so that the time says nothing about which (`constant_time_eq` in `crates/lumap-core/src/smart_home.rs`).
- Where each road carries it: a header for `/api/notify`; OSC has no place but an argument, sent in the clear, so say so or do not let OSC send safety alerts. An incoming webhook has its secret already (`dispatch_inbound_hook`): it can count as proof.
- The computer's own notifications carry the app's name from the system and can hold no key. Decide what they may do, and say it on the card.
- What happens to a list made before keys existed: it must not fall silent without a word. A smoke alarm that stops coming through is worse than what this mends, so the card and the go-live check say which sources have no key yet.
- The mark has to come from the proof and not from the name: `is_safety_source` is asked with a name in `quiet.rs` (`note_what_comes`, `is_let_through`) and in `notify.rs`. One answer, worked out once when the notification arrives, goes along with it.

Until then no page of the guide may call a safety source trusted, or say that lumap knows who sent an alert. `docs/ambient/notifications.md` says that lumap goes "by where it came from": that is the name the sender gives, and the page should say so.

**The tests that prove it.** Through `/api/notify` and through OSC: the listed name without a key, and with a wrong one, is not a safety alert (Focus holds it, `M` keeps its rule's words silent, the quiet hours hold its light); with the right key it is. The key of one source does not open another. The key is in no saved show, log line or reply.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-a127a24346a57aed6): Last reading of the mend of keys-that-act-in-a-live-show, from the code: the sender chooses WHEN the owner's rule speaks under M, not its WORDS. A rule's /companion/say carries the text typed into the rule (RuleAction::Param in state/rules.rs) and nothing puts the notification's text into it. Only a wall toast left blank takes the sender's words (toast_text), and it makes no sound. If a rule can ever say what a notification says, the sender would choose what is heard under M: that must wait for this task. Also: note_what_comes compares a notification's topic with the same list as a webhook's id, so a notification that calls itself by a listed webhook's id passes as that webhook without its secret.
