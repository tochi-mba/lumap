---
id: remote-hands-open-no-other-door
title: A phone's trackpad cannot turn on what gives something away
status: open
priority: 1
area: security
files: []
depends: []
added: 2026-12-22
---
Found while writing remote-keyboard-cannot-press-yes-in-lumap, 2026-12-22, by reading; the second reading closed the first group. Controls that answer no question but give something away, for a click or key that came through the remote's trackpad (Full link) or keyboard (Full or Room link).

**Closed** (`refuse_all_but_a_person`, crates/lumap-app/src/editor/web_page_ui.rs): turning on **Let phones move the pointer** and **Allow remote keyboard**, **Make an invite link**, **Make 10-minute PIN**, **Hold to show PIN**; turning off *Eye-safe beam dimming* and **Quiet hours**, and **Lift it for tonight**.

**Open**, each with the worst it allows:
- **Until I close it** and the choice of remote beside it (panels/steps/controllers.rs): the owner's next link lasts longer, or is for more, than they meant.
- **Copy remote URL**, **Copy plain link** (controllers.rs) and **Copy invite link** (invite_links.rs): a link with a token on the computer's clipboard. The remote keyboard has no Ctrl+V and nothing serves the clipboard to a phone, so I found no way to read it back.
- **Allow sending room photos to Claude** (panels/assistant.rs, panels/settings_claude.rs), **Auto-approve read-only Co-Pilot steps** and the budget (settings_claude.rs): pictures of the room leave it, and money is spent.
- **Allow AI to access live camera**, **Let external AI override view filters**, **Let the AI change the ambient scene** (panels/steps/companion_vision.rs) and **Share the live camera** (companion_menu.rs): a link that runs the room can then read the camera's picture at `/api/companion/view.png`.
- *Record shows through the camera* in the settings: the next show is filmed.
- The two quiet times and **Let through** (panels/steps/ambient/quiet.rs): equal times are no quiet hours. **Undo** can also take back beam dimming.
- What is typed or sent in the companion's own box counts as the owner's: tonight's list says the owner asked, and a new request takes the place of the question that waits.

Use the same call. Turning any of the permissions off must always work. Done: one test per control over the remote's real socket. Docs: docs/interactive/phone-remote.md, CHANGELOG.md.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
