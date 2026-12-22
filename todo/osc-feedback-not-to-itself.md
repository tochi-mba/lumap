---
id: osc-feedback-not-to-itself
title: OSC feedback aimed at lumap's own port is refused
status: open
priority: 3
area: control
files: [crates/lumap-session/src/state/control.rs]
depends: []
added: 2026-12-20
---
Plausible: feedback sent to this machine on the OSC port loops (control.rs 126-146). Refuse that target and say so. Also review 2026-12-20: /api/hook/<id> skips the token and an empty hook secret matches anything (lumap-control web/mod.rs 337, smart_home.rs 177-180): refuse an empty secret. That is a security fault and is done at priority 1 in secrets-leave-the-show-file-and-the-rules-panel, with the other hook secrets; only the feedback loop is this to-do's.

## Added 2026-12-22 (todo review: where it lives, UI/UX, done; read from the code, not run)

Where it lives. `set_feedback` in `crates/lumap-session/src/state/control.rs` takes
`host:port` and opens it with no check. The hook: `POST /api/hook/<id>` in
`crates/lumap-control/src/web/mod.rs` (`hook_secret_from`), matched against the rule's
secret in `crates/lumap-core/src/smart_home.rs`. Both faults are "plausible", read from the
code: write the test that shows each before fixing it.

UI/UX.
- Where: Perform > Control, the card "Control from other apps (OSC)", the field for where
  feedback goes. Typing this computer and lumap's own OSC port is refused as it is typed,
  with a line under the field: "That is lumap's own port, so it would talk to itself.
  Choose the port your other app listens on." The old value stays in force.
- This computer on another port is fine (another app on the same machine) and is not
  refused.
- A hook with no secret: the place where a hook is made
  (`crates/lumap-app/src/editor/panels/steps/controllers_smart_home.rs`) does not save an
  empty secret; it offers "Make one" and says why ("Without a secret, anyone on your network
  could trigger this"). A show file that already has an empty secret opens, the hook is off,
  and its row says "Add a secret to turn this on".
- The refusal lines are text beside the field, with a spoken name; nothing on the projector.
- Words to update: `docs/perform/control.md`, `docs/ambient/automations.md` or the page that
  describes hooks, `CHANGELOG.md`.

The hook is a way in from the network, so its change gets a reviewer who did not write it.

Done looks like: a test sets feedback to `127.0.0.1:<the OSC port>` and to this machine's
own address and gets the refusal, and to another port and gets it accepted; an HTTP test
posts to `/api/hook/<id>` of a rule with an empty secret and is refused, with and without a
`secret` in the request; a UI test types the bad target and reads the line.

Split when taken: the two faults are unrelated; two small changes.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 5: the empty hook secret is a security fault and moved to secrets-leave-the-show-file-and-the-rules-panel (p1); this p3 keeps the feedback loop. The UI and test lines about the hook below describe what that to-do should do.

Note (2026-12-22, osc-feedback-and-midi): Written 2026-12-22, not built or run: see docs/plans/untested/osc-feedback-not-to-itself.md
