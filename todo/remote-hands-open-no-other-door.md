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

Note (2026-12-22, the last reading): Decided by the lead: a guest's No (a phone on the Room link) is accepted as it is for now: one program refusing each ask is a nuisance the owner ends with Remove. The phone's trackpad page must say "use the Yes on this page", because the Yes in lumap's window is grey while the trackpad is used; the page files are another writer's, so it is a line of this task.

Note (2026-12-22, the last reading): Hold to show PIN is not closed to a press a phone keeps held: `TrackpadArbiter::apply_packet` (crates/lumap-core/src/couch_input.rs) sends nothing to the helper for a repeated "drag": true, so `phone_hands` runs out after a second while the button is still down, and `pairing_code` (panels/steps/controllers.rs) then shows the PIN on the computer's screen. The phone cannot read it there unless the camera sees that screen, and it needs the Full link already. A held drag should count as a phone's hands. A yes is not reached this way: it takes a release, which is counted.

Note (2026-12-22, the last reading): Phone routes that still take the Full link's bare token (crates/lumap-control/src/web/phones/http.rs, `handle_phones_admin`): GET /api/phones (every phone's name and id, and who waits), POST /api/phones/deny, POST /api/phones/remove (the owner's own phone too), POST /api/phones/party-over. POST /api/phones/allow takes a remembered Full phone only. No route changes a role, makes an invitation or a PIN, or shows a PIN; a rename (POST /api/phones/me) is of the caller's own remembered phone. Remove is the task a-program-cannot-remove-the-owners-phone, on the branch of only-a-person-lets-a-phone-in.
