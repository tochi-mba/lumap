---
id: copy-buttons-reach-the-clipboard
title: Copy buttons and pasting reach the computer's clipboard
status: untested
priority: 1
area: app
gear: [laptop-only]
session: laptop-5min
todos: [copy-buttons-reach-the-clipboard]
added: 2026-12-29
last_tested: ""
---

Takes about 5 minutes on Windows and about 5 minutes on Linux. On Linux, run it once on Wayland
and once on X11 (`echo $XDG_SESSION_TYPE` says which you are on).

## Setup

- A built copy of lumap with `eframe`'s `clipboard` feature turned on in `Cargo.toml`.
- A plain text editor (Notepad on Windows, or a text editor on Linux) open beside lumap.
- A show open in lumap with at least one surface or invite link available.

## Steps to try

1. Copy a short line of text (for example `hello-lumap-123`) in the text editor. Click a text box
   in lumap (such as a surface name or the search box) and press `Ctrl+V`. *See:* `hello-lumap-123`
   appears inside the box.
2. In lumap, press **Copy link** (on an invite link or **Menu > Help**) or right-click a control
   and copy its address. Switch to the text editor and press `Ctrl+V`. *See:* the exact text
   lumap said it copied arrives in the text editor.
3. Open a page with an invite link without pressing **Copy link**. Check the text editor with
   `Ctrl+V`. *See:* whatever was on your clipboard before is still there (lumap never copies an
   invite link by itself).
4. Turn the projector output on (or open a practice window) and press a **Copy** button in the
   editor. *See:* the button says *Copied* in the editor only; nothing about copying appears on
   the projector.

## What good looks like

- Every **Copy** button puts its exact text on the computer's clipboard within a moment, and
  pasting from another program into a lumap text box works the same way.
- Nothing is placed on the clipboard until you press a **Copy** button or press `Ctrl+C`.

## What a fail looks like, and what to note

- lumap shows *Copied* but pasting in the text editor gives nothing or the previous text.
- Pasting into a lumap text box does nothing.
- Note: operating system and version, desktop session (Windows, Wayland, or X11), which **Copy**
  button was pressed, and what arrived in the text editor.

## Edge cases to poke

- Test on Windows, Linux Wayland, and Linux X11 (`echo $XDG_SESSION_TYPE`), noting any difference between `Ctrl+C`/`Ctrl+V` and clicking **Copy**.
- With an empty clipboard or non-text content (such as a screenshot), press `Ctrl+V` inside a lumap text box: nothing should crash or paste garbage.
- Copy a long invite URL with query parameters and paste it into the text editor: verify no characters are truncated or mangled.
- Open a page with an invite link, close it without clicking **Copy link**, and verify your previous clipboard text is untouched.
- Paste into both a surface name field and the `Ctrl+K` command search box to make sure both accept clipboard text.

## Back to normal

- Close the test text editor without saving. Nothing in the show needs to be changed.

## Where this stands

- Written on 2026-12-29 after `cargo tree` confirmed `egui-winit`'s `clipboard` feature was off
  because `eframe` in `Cargo.toml` omitted `"clipboard"`. Automated tests see only egui's own
  output command, so a real computer check on Windows and Linux is still needed once
  `"clipboard"` is added to `Cargo.toml`.
