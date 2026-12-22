---
id: guest-phone-sees-companion-answers
title: A guest's phone shows why the companion said no, and the owner's phone has Yes and No
status: open
priority: 3
area: remote
files: [crates/lumap-control/assets/remote.js]
depends: []
added: 2026-12-20
---
A guest's page gets no companion turns and the tell request is quiet, so 'one change every 20 seconds' and 'not for guests' show only on the wall. Send guests a slim refusal line. An owner or room phone can approve a pending ask only by typing yes: add Yes and No buttons to the phone's companion tab. The buttons are for a person: a program holding the link's token cannot approve an ask (decided, D12; friends-are-here-cannot-be-ended-by-a-program owns how the two are told apart).

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**What is wanted, in full:** two things on the phone remote's Companion tab.
1. A guest asks the companion to change the room. When it says no ("Guests may ask for one change every 20 seconds (wait 15 s)." from crates/lumap-control/src/web/roles.rs line 367, or that a thing is not for guests) the answer shows only on the wall. The guest's phone stays silent, so they tap again. Send the guest's page one short refusal line.
2. When the companion asks before it acts, the owner's phone can only approve by typing "yes". Give it buttons.

**Where it lives:** the page is crates/lumap-control/assets/remote.html (the Companion tab is `#tab-companion`, with `#companion-tell-section`), remote.js and remote-ask.js; what a page is sent is crates/lumap-control/src/web/wire.rs and stream.rs; who may do what is web/roles.rs; the rights are in crates/lumap-session/src/state/companion_tell.rs. Tests: tests/remote/ (at the repository root).

**UI/UX:**
- Guest: under the box they typed in, one line in the page's warning style with an icon and words: "Wait 15 s, then ask again" (counting down), or "Guests cannot change that. Ask the host." The Send button is greyed while the wait runs and says the seconds on it. The line is announced to a screen reader (`aria-live="polite"`).
- The guest gets only the refusal's words, never the companion's other turns or anybody else's asks.
- Owner or room phone: a pending ask shows as a card: the companion's question in full, then two big buttons, **Yes, do it** and **No**. Typing yes still works. After a tap the card says what happened ("Done" or "Left as it was"). An ask that ran out says "Too late: ask again".
- Buttons are at least 44 px high, have real `<button>` names, and are not told apart by colour alone.
- Live show: the same rules as today for what the companion may do in a show; this adds no new right.

**Done looks like:** a test in tests/remote/ (at the repository root) opens a guest's stream, sends two asks within 20 s and reads the refusal line on the guest's stream and not on another guest's; a page test taps **Yes, do it** and the ask is approved through the real route; docs/interactive/phone-remote.md and docs/interactive/companion.md say both; CHANGELOG.md has a line. A reviewer who did not write it reads it (what a phone may do).

## Docs & ADRs to update

- The page that explains it (docs/rig/scan-details.md, docs/interactive/companion.md or docs/interactive/phone-remote.md); CHANGELOG.md.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D12 decided: Yes and No on the phone are for a person; a program with the token cannot approve.
