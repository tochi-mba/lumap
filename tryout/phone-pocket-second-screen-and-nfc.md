---
id: phone-pocket-second-screen-and-nfc
title: Take something with you on the phone, keep personal messages off the walls, and shortcuts and tags
status: untested
priority: 3
area: remote
gear: [phone, nfc-tag]
session: phone-remote-sofa
todos: [game-a-card-only-you-can-see]
added: 2026-12-18
last_tested: ""
---

Takes about 20 minutes. No projector is needed, but a wall (or the Wall Sim) shows what a
shortcut did.

## Setup

- Phone A paired as a *Full remote* (it has a name under **Known phones**), and Phone B on a
  *Guest remote* link.
- A note or a link on a wall (on Phone A: **Room**, *More*, **Put something up**).
- An NFC tag you can write to, and an Android phone with Chrome on the secure (`https`) page,
  if you want to write the tag from lumap. Without them, the link alone will do.

## Steps to try

1. On Phone A open **Room**, *More*, **On the walls**, tap the note or link, and press **Take
   with me**. *See:* *Saved to Phone Pocket*. Open *More*, **Kept on this phone**. *See:* the
   item there, with *Copy*, *Share* and, for a link, *Open link*.
2. Switch the phone to airplane mode and open **Kept on this phone** again. *See:* the item is
   still there (*Offline -- saved items remain in Phone Pocket*). Airplane mode off.
3. Turn on **Keep personal messages here**. Send yourself a notification, or ask the companion
   something with a long answer. *See on the phone:* the whole message under *Only for you*.
   *See on the wall:* a calm dot with a count, and no words.
4. On Phone B look for **Kept on this phone**. *See:* no personal messages there, ever.
5. On Phone A open **Set up the room**, *Shortcuts and tags*. Type a *Shortcut label* (Reading
   light), choose a *Shortcut action* (*Toggle Focus mode*), press **Create shortcut**. *See:*
   it is listed as *Active*.
6. Press *Copy the link for a tag*. Paste it into the phone's browser and open it. *See:* the
   action happens at once on the wall or the computer, and the page offers nothing else.
7. Press *Write it to a tag* and hold the tag to the phone (Android Chrome, secure page). Then
   tap the tag with the phone locked. *See:* the same action.
8. Press *End this link*. Tap the tag again. *See:* it is refused, with plain words.

## What good looks like

- What you took with you is on the phone, readable offline, and nothing was thrown onto the
  wall to get it there.
- Personal messages are on your phone only. A guest cannot read them.
- A shortcut link does its one action and gives no other access, also from a home-screen icon
  (*Put it on the home screen*).
- Only `http` and `https` links are kept; anything else says *Blocked unsafe link*.

## What a fail looks like, and what to note

- A personal message in words on the wall, or on the guest's phone.
- A shortcut link that opens the whole remote, or that still works after *End this link*.
- Note: both phones' screens, the link with its secret part blacked out, what the wall did,
  and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Tap the same tag twice within a second.
- Use a shortcut during a live show: it obeys the lock, and says so.
- *Make a new link* for a shortcut: the old link stops, the new one works.
- On an iPhone press *Write it to a tag*: *This browser cannot write a tag itself. Copy the
  link below into a tag app.*
- *Clear Pocket*, and *Clear them* for the personal messages.

## Back to normal

- *End this link* on every test shortcut, **Keep personal messages here** off if it was off,
  *Clear Pocket*.

## Where this stands

- Not built yet: a card or prompt shown on one player's phone only (a secret hand). The guide
  says so (*planned: no game deals one yet*). To-do:
  `game-a-card-only-you-can-see`.
- This sheet used to give the link as `/go/<slug>?t=<secret>`. It is `/go/<id>?k=<secret>`.
- The to-dos this sheet named when it was written
  (`phone-pull-from-wall-and-private-second-screen`, `nfc-stickers-and-home-screen-shortcuts`)
  are not in `todo/` now.
