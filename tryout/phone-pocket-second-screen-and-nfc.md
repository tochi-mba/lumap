---
id: phone-pocket-second-screen-and-nfc
title: Phone Pocket pull, Private Second Screen, and NFC/home-screen shortcuts
status: untested
priority: 3
area: remote
gear: [phone, nfc-tag]
session: phone-remote-sofa
todos: [phone-pull-from-wall-and-private-second-screen, nfc-stickers-and-home-screen-shortcuts]
added: 2026-12-18
last_tested: ""
---

## Setup

- Pair Phone A (Owner/Full) and optionally Phone B (Guest/Game seat).
- Put a piece/link or memory note on the wall, and optionally have a programmable NFC tag (or test the generated `/go/<slug>?t=<secret>` shortcut URL directly in a mobile browser).

## Steps to try

1. Use **Phone Pocket** (`POST /api/pocket/pull`) on Phone A to pull an item/link from the wall down to the phone without throwing it onto the projector.
2. Open the **Private Second Screen** owner inbox on Phone A, then start a card/hidden-info game and inspect per-seat private info (`GET /api/game/player/<seat>/private`) on Phone A vs. Phone B.
3. Create an **NFC Sticker / Home-Screen Shortcut** for a scoped action (such as toggling Reading Light or Work Mode) and copy/write its `/go/<slug>?t=<secret>` URL.
4. Tap the NFC tag (or open the `/go/...` link) from a locked/idle phone browser and verify the scoped action fires immediately without granting full admin access.

## What good looks like

- Phone A never sees Phone B's secret hand, and Phone B (or a Guest) cannot read the Owner inbox.
- Scoped `/go/<slug>?t=<secret>` links trigger only their assigned action even when tapped straight from a home-screen icon or NFC scan.
- Pulled links with non-`http`/`https` schemes are strictly blocked.

## Edge cases to poke

- Try accessing Phone B's `/api/game/player/<seat>/private` URL using Phone A's or a Guest's cookie/token and confirm `403` isolation.
- Revoke or delete a shortcut slug and tap the old NFC tag to verify clean rejection (`404`/`403`) with clear user text.
- Tap the same NFC tag twice within 1 second to verify clean debounce/toggle behavior.
