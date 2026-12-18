---
id: contextual-help-and-offline-docs
title: Contextual F1 and ? help links opening local offline docs
status: untested
priority: 2
area: ui
gear: [laptop-only]
session: laptop-5min
todos: [app-help-opens-docs]
added: 2026-12-18
last_tested: ""
---

## Setup

- Launch lumap on the laptop with no internet dependency required.
- Visit **Rig**, **Design**, **Ambient**, **Interactive**, **Perform**, and **Settings**.

## Steps to try

1. Press `F1` while focused in **Design**, then again in **Ambient** and **Rig**; confirm the relevant local docs page opens cleanly without breaking projector focus.
2. Click the top-bar **Help** menu and card-level `?` help buttons across different cards (such as Speakers, Screens, or Companion).
3. Verify the opened docs render locally with working search, glossary links, and keyboard navigation.

## What good looks like

- Every workspace and major card `?` icon resolves to a valid local topic/anchor rather than a broken path or generic fallback.
- Opening help never steals or blacks out an active projector output window.

## Edge cases to poke

- Press `F1` while a modal dialog or **Command Palette** is open and confirm it degrades cleanly.
- Disconnect Wi-Fi briefly and open several `?` card links to confirm offline docs load cleanly.
