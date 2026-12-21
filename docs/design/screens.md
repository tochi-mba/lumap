---
updated: 2026-12-21
related: [media.md, ../interactive/phone-remote.md, ../perform/go-live.md]
---
# Screens and windows

Show any live window or display on a surface, cover it in one press, and control it from your phone.

On Windows (with the bundled `ffmpeg` `gfxcapture` filter), the Library's **Screen or window** tile under **Live input** lets you put any open application window or display onto one or more mapped surfaces.

- **Pick a window or display.** Choose from *Windows* or *Whole displays*. Give it a plain name in lumap (window titles never leave the picker or get written to disk or logs), and toggle *Show mouse pointer* as needed.
- **Projector safety.** Displays hosting a lumap projector window are locked out of capture so you cannot create a mirror loop. On Windows 10 (2004 / build 19041) or newer, capturing the editor's own display automatically excludes the lumap window itself. If you drag an open projector onto a captured display, capture stops cleanly and says why.
- **Show it, Choose again, Take off.** Screen sources start in *Waiting* on show load or Undo so nothing shares your screen unasked. Use *Show it* to start, *Choose again* if a window closed, or *Take off* to restore whatever was on the surface before.
- **A capture that will not start waits before it tries again.** When a capture fails to start, or a whole-display capture ends, lumap tries again after 2, 4 and then every 8 seconds, as it does for a camera, instead of on every frame.

## Cover and privacy

One press hides everything sensitive without unplugging a cable or stopping a show:

- **Cover all / Uncover.** The top bar (in both the editor and show mode), `GET`/`POST /api/screens/cover`, OSC `/screens/cover`, and the **Cover** bar on the Phone Remote replace every shared screen on the wall with pure `#000000` black. Any connected phone (`Guest` included) can **Cover** screens, while only **Full** remotes or this computer can **Uncover** them.
- **Automatic lock & sleep protection.** Locking Windows (`Win+L`), opening a secure UAC prompt, or waking from sleep automatically covers shared screens -- and only unlocking and clicking **Uncover** on this computer brings them back.
- **Leaving-computer redaction.** Every picture that leaves this computer (AI Companion views, `lumap --lab` photos, exported thumbnails, and non-full phone previews) replaces shared or covered screens with a dark redacted card instead of live pixels. A lab picture of a projector is always drawn with that card while the show has a screen, and the lab's picture of the editor (`/lab/ui.png`) is refused while a screen is uncovered or the screen picker is open; no setting lets screen pixels out.
- **Go-Live check.** Pressing **Go live** warns if any screen surface is still uncovered, with a one-click **Cover** button right inside the checklist.

## Phone Trackpad and Couch Keyboard

From the Phone Remote (**Room** tab):

- **Phone Trackpad.** Both **Let phones move the pointer** and **Allow remote keyboard** default to OFF when lumap starts. While pointer control is enabled, the top bar displays **"A phone can move the pointer"** (click to disable and release any held drag). Full phones get a pure `#030404` OLED trackpad with tap-to-click, two-finger scroll, drag-hold with 0.5-second safety release, and **Bring pointer to the wall**.
- **Couch Keyboard & Clipboard Drop.** Collapsible drawer with OS speech dictation, 9 ergonomic special-key pills (`Enter`, `Tab`, `Esc`, `Backspace`, arrows, `Home`, `End`), target selector (*Active window*, *Cast URL*, *Memory pin*, *Message Board*, *Companion*), and explicit-tap **Paste & Send Clipboard** (with automatic URL detection offering an inline *Cast this URL to a wall instead?* pill). If Windows UIPI blocks input into an elevated administrator window, lumap reports *"Windows does not allow it here"* cleanly.
