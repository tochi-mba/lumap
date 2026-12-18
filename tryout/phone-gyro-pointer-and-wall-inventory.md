---
id: phone-gyro-pointer-and-wall-inventory
title: Phone Gyro Aim, dark-room touchpad, On the Wall inventory, and Widget Decks
status: untested
priority: 2
area: remote
gear: [phone, projector]
session: phone-remote-sofa
todos: [phone-gyro-pointer-and-touchpad, phone-wall-inventory-and-item-menu, spatial-widget-and-media-controls]
added: 2026-12-18
last_tested: ""
---

## Setup

- Open the HTTPS Phone Remote on a smartphone (required on iOS for gyroscope permission) and project onto a room with multiple mapped surfaces and at least one media/clock/timer widget.

## Steps to try

1. Open **Pointer** on the phone, grant gyro motion permission if prompted, and aim the phone beam across the projected wall; test **Reset center** / **Lock beam**.
2. Switch to dark-room Touchpad fallback and test **Grab to move** on a movable wall piece plus **Quick pin**.
3. Open **On the Wall** spatial inventory map on the phone, tap a surface/piece, and open its bottom-sheet actions (`POST /api/wall/item/action`).
4. Select a media, clock, or timer widget from **On the Wall** and verify its tailored **Widget Control Deck** (play/pause/seek, timer start/reset, or widget presets).

## What good looks like

- Gyro aiming tracks hand rotation smoothly with negligible drift once centered; iOS shows a clear HTTPS permission button.
- Moving a piece via **Grab to move** snaps cleanly along surface bounds and updates **On the Wall** in real time.
- Widget decks show only the controls relevant to that widget type and stay synced with desktop changes.

## Edge cases to poke

- Aim with two phones at once (multi-phone pointer supports up to 4 phones) and verify both cursors stay distinct without fighting.
- Deny gyroscope permission on iOS/Android and confirm the dark-room Touchpad takes over seamlessly.
- Trigger a wall item action on a locked surface and check the bottom-sheet feedback.
