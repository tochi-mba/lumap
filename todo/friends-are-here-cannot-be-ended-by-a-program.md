---
id: friends-are-here-cannot-be-ended-by-a-program
title: Owner decides: may a program with the Full or Room link end Friends are here
status: open
priority: 2
area: security
files: [crates/lumap-session/src/state/notify.rs]
depends: []
added: 2026-12-22
---
From the review of 2026-12-22. Any program holding the Full or Room link's token can POST /api/param with /ambient/friends 0 and end Friends are here, or send a notice with written true; lumap takes it for a person on a phone. Accepting only paired phones would break the button on the default one-tap link. Also open: Keep personal on phone still sends whole messages, codes included, to Full and Room links.

Added 2026-12-22 (to-do review).

Where it lives (seen by grep): `crates/lumap-session/src/state/control.rs`, the arm
`RemoteCommand::Param(p) if p.address.to_string() == "/ambient/friends"` ("By a person's
hand, unlike the same address over OSC: it may turn it off"); the rule for OSC, rules and
faders is `friends_control` in `crates/lumap-session/src/state/notify/manners.rs` (only 1 is taken); the phone's
roles and tokens are in `crates/lumap-control/src/web/roles.rs` and `auth.rs`; the words on
the card are in `crates/lumap-app/src/editor/panels/steps/ambient/notices.rs`.

This is the owner's decision: nothing is built until they answer. The choices, in plain
words, to put to them:
1. Leave it: anything holding the Full or Room link may end it (today).
2. Only a paired phone or this computer may end it; the one-tap link can still turn it on.
   The button on a one-tap link then says "Ask at the computer to end this".
3. Ending it from a phone asks at the computer first ("A phone wants to end Friends are
   here. Allow?"), as other asks do (`assets/remote-ask.js`).
The same question for "Keep personal on phone": should Full and Room links get whole
messages, or only paired phones.

UI/UX once decided: whoever is refused is told why and what to do, in one sentence on the
phone; the card in Ambient says who may end it; nothing shows on the wall. An HTTP test
posts `/api/param` with `/ambient/friends 0` with each kind of token and finds what was
decided. A reviewer who did not write it reads the change (it is about what a phone or a
program may do). `docs/ambient/notifications.md` and `docs/interactive/phone-remote.md`.

## Docs & ADRs to update

- docs/ambient/notifications.md

Note (2026-12-22, the-last-reading): The same token wakes a bedroom: a program holding the Full or Room link counts as a person on a phone (Actor::PhoneRemote, Editor::note_person in crates/lumap-session/src/state/ambient_night.rs), so it lights a room that lumap started dark or asleep (night-a-restart-does-not-wake-the-room). Whatever is decided here should hold there too. Read, not run.
