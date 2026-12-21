---
id: use-a-shared-window-from-the-phone
title: Tap the shared window on your phone and it answers on the wall
status: open
priority: 2
area: remote
files: [crates/lumap-session/src/state/control_batch7.rs]
depends: []
added: 2026-12-21
---
Asked by the owner on 2026-12-21: with YouTube on a surface, can the phone work the window? Today the phone has a trackpad and keyboard (Room tab, Full link, two switches in the computer's phone remote card, off at every start). They move the computer's real mouse, blind: 'Bring it to the wall' puts the pointer in the middle of the first display that is not at 0,0 (bring_pointer_to_wall), usually the projector, where lumap's own picture is and not the shared window. Keys go to whatever window is in front.

Build a 'Use this window' sheet, opened from the shared window's card on the phone: the window's live picture, to tap, scroll and type on. A tap lands on the same spot in the real window, brought to the front first (and restored when minimised), with the pointer put back after. Big buttons for play or pause, back and forward 10 seconds, next, volume and full screen, sent as media keys or the page's own keys.

Think through: finding it (from the surface and from the Room tab); the first yes, asked at the computer in one plain question for that window, instead of two switches in a card; a window that is closed, covered, minimised, locked or run as administrator; the picture arriving late (show the tap at once); two phones at once; somebody using the computer's mouse at that moment; leaving at once from the computer. Safety: only the window that was shared, never another one or the desktop, and a tap whose spot is not on that window any more does nothing; Full links only unless the owner says otherwise; guests never; the picture stays covered when screens are covered; nothing is logged of what is typed. In a show, covering still wins.

Wait for phone-remote-is-honest: it is changing the same phone files.

## Docs & ADRs to update

docs/design/screens.md and docs/interactive/phone-remote.md.
