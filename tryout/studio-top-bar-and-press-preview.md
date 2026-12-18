---
id: studio-top-bar-and-press-preview
title: Studio top bar toggles, press previews, and Library tile feedback
status: untested
priority: 1
area: ui
gear: [laptop-only]
session: laptop-5min
todos: [controls-top-bar, controls-press-preview, controls-library-and-effects]
added: 2026-12-18
last_tested: ""
---

## Setup

- Launch lumap on the laptop with no projector plugged in and open **Simulated wall**.
- Open a project with at least two mapped surfaces (or create two quick rectangles in **Design**).

## Steps to try

1. Inspect the Studio top bar, status bar, output pill, and **Practice wall** controls; toggle **Hold the wall**, **Blackout**, and the output menu switches.
2. Resize the Studio window narrow (`< 960 px`) and toggle **Show more tools** / **Show fewer tools**; verify **Blackout** / **End blackout** stays reachable.
3. Open **Design** and hover/keyboard-focus Library tiles, room-edge items, and effect tiles; observe the press preview on the canvas and Simulated Wall.
4. Click a Library tile once to apply it to a surface, note the active marker (`on <surface> now`), then press the same tile again to restore what was there before.
5. Trigger an error condition (such as removing or locking a needed surface) and check the status bar prompt.

## What good looks like

- Every switch renders as a real interactive toggle with clear on/off state and `End blackout` / `Let it follow again` wording when active.
- Hovering or focusing a tile previews the effect immediately without mutating the show until clicked; clicking again cleanly restores the prior look.
- Error prompts stay visible with a clear **Go to Rig** or **Dismiss** action instead of vanishing after a few seconds.

## Edge cases to poke

- Rapidly Tab through top-bar controls and Library tiles with `Space`/`Enter` to verify focus rings and press previews never stick.
- Test Undo (`Ctrl+Z`) after toggling a Library tile vs. after switching **Blackout**.
- Check `< 960 px` narrow layout recovery when restoring a maximized window.
