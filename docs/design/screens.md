---
updated: 2026-12-22
related: [media.md, ../interactive/phone-remote.md, ../perform/go-live.md]
---
# Screens and windows

Show any live window or display on a surface, cover it in one press, and control it from your phone.

On Windows (with the bundled `ffmpeg` `gfxcapture` filter), the Library's **Screen or window** tile under **Live input** lets you put any open application window or display onto one or more mapped surfaces.

- **Pick a window or display.** Choose from *Windows* or *Whole displays*. Give it a plain name in lumap (window titles never leave the picker or get written to disk or logs), and toggle *Show mouse pointer* as needed.
- **Projector safety.** Displays hosting a lumap projector window are locked out of capture so you cannot create a mirror loop. On Windows 10 (2004 / build 19041) or newer, capturing the editor's own display automatically excludes the lumap window itself. If you drag an open projector onto a captured display, capture stops cleanly and says why.
- **Show it, Choose again, Take off.** Screen sources start in *Waiting* on show load or Undo so nothing shares your screen unasked. Use *Show it* to start one, *Choose again* if a window closed, or *Take off* to restore whatever was on the surface before.
- **A capture that will not start waits before it tries again.** When a capture fails to start, or a whole-display capture ends, lumap tries again after 2, 4 and then every 8 seconds, as it does for a camera, instead of on every frame.

## Get a show's windows back

When you open a show that had windows on the wall, one line under the top bar says so, for example *This show had 2 windows on the wall.* It names the window each one would use. Nothing is shared until you press.

- **Show them again** (or **Show it again**) puts every window named there on the wall. If only some were found, the button says **Show what was found**.
- **Choose which**: the program has several windows open, as a browser often has, or two of the show's windows were of the same program. lumap does not guess. The picker opens with that program's windows.
- **Open it**: the window is minimised, so it has no picture. This opens it and shares nothing. After that it is offered like the others.
- **Choose another**: the program has no window open. lumap does not start it, because it does not know what you had open in it. Start it yourself, and its window is offered on the same line.
- **Paste its link**: it was a web page that lumap opened. lumap keeps no addresses, so paste the link again.
- **Choose its window** or **Choose its display**: it was a whole display, or it was not shared from this show on this computer before. This is always so for a show somebody sent you: lumap does not look for its windows, and you choose each one.
- **Leave them off** (or **Leave it off**) hides the line until you open the show again. *Show it* beside a surface's content still brings one back.

lumap looks for the windows for two minutes and then rests. **Look again** starts it again. The line is not there in show mode, also when a show starts live with the computer: nothing is shared then, and the line comes when you leave show mode.

To know its windows again, lumap keeps the program's name (such as `vlc.exe`) for each window you share, in `this-computer.toml` in the settings folder. It keeps no window titles and no web addresses, and none of this is in the show's file. A window you shared with an older lumap has to be chosen once more. The lab gets no picture of the editor while a title is on this line or the window picker is open, and no title from either in its list of buttons and texts (`(the title of a window)` stands in for it, including inside longer labels and values, while the screen reader still reads the real title).

## Put a web page on a surface

On Windows, paste a link and the page plays on the wall. No window has to be open first.

1. Select a surface, then open **Screen or window** in the Library.
2. Paste the link beside **Web page** and press the button that names your surface (or Enter).
3. The page opens in a browser window of lumap's own (Microsoft Edge, or Google Chrome when Edge is not there), on a display without a projector. A YouTube film then goes full screen, so it fills the picture and also covers that display. Press `Esc` there to get the display back.

- **Your own tabs are never touched.** lumap's browser has its own folder for sign-ins and cookies. If a site asks you to sign in or about cookies, answer it once in that window and it is remembered.
- **Take off** closes that window, and only that one. So do Undo, opening another show, and closing lumap. lumap asks the window again until it is gone. If lumap stops unexpectedly, the browser window stays open: close it yourself.
- **Opened again on the same surface.** Until lumap closes or another show is opened, a page you open where something else took an earlier page's place uses that page's entry in the content list again, with the name and pointer setting you gave it, unless anything in the show still uses that entry.
- **What can be opened.** Links that start with `http://` or `https://` and lead out on the internet. Links to this computer or to a device on your own network are refused, also when the server says at the first request that it sends visitors on to one. A link that cannot be checked is not opened. This is a check of the link, not a wall round the page: a server can send only the browser on, and a page's own scripts can reach devices on your network once it is open.
- **Downloads and pop-ups are not blocked.** The page is in an ordinary browser window, so open only sites you trust.
- **Films that stay black.** Netflix, Disney+ and other sites with copy-protected films give lumap a black picture. There is no way round that.
- If it does not open, lumap says why, closes the window if it still comes in the next half minute, and offers **Show the link as a QR code**, for people to open on their own phone. A web link cast from a phone shows as a QR code too.
- **Sound** comes from the computer, like any other browser window.
- A show file keeps the site's name and never the address, so a show somebody sends you cannot open a page. While show mode is on or the show runs, no page is opened.

## Use a shared window from a phone

A phone with the **Full** link can ask to open a page. A phone that is also paired (see [Known phones](../interactive/phone-remote.md#known-phones)) can ask to use a window you share: see it, tap, scroll, type, and play or pause, go 10 seconds back or on, next, full screen and volume.

- **The computer is asked first.** *A phone asks* names the phone, and the page's whole site or the window. Only a person at the computer can say yes: not a script, a show file or a phone. A phone you let move the pointer cannot press it either: while a phone moves the pointer, types or works a window, and for a second after that, no yes counts. After a no, the phone has to wait half a minute.
- For a page, **Open it** lets the phone open web pages and nothing more. **Open it and let this phone work it** also lets it see that page and tap and type in it, which includes accounts you signed in to in lumap's browser. **Always let this phone open web pages** is kept, in every show and after lumap is started again, until you stop it or remove the phone. A phone that is not paired is asked about for each page, and nothing is remembered.
- For a window, lumap's own page included, **Allow this phone** covers that window only, not the next one you share in its place. A terminal, File Explorer or any other window that is not lumap's own page gives the phone the use of your computer, not only of that window.
- Every yes but the kept one ends when lumap closes or another show is opened.
- The top bar says so the whole time, in show mode too, with the phone's name and what it may do. One press stops every phone at once, also the ones you always let open pages, and what they had asked for and was not done yet.
- **Only the shared window is touched.** lumap brings it to the front, checks that the spot belongs to it at that moment, presses, and puts your pointer back. If another window lies over it, somebody is using the mouse or keyboard, the computer is locked, or the program runs as administrator, nothing is pressed and the phone is told why.
- Covered screens, blackout, show mode and a running show win, also over taps that were already on their way: a phone cannot use a window or close a page then. A window on the projector's display cannot be used either.
- When two phones use one window, it stays with the first until that one has let go for a second and a half.
- What is typed, and the address of a page, are never written to a log.

## Cover and privacy

One press hides everything sensitive without unplugging a cable or stopping a show:

- **Cover all / Uncover.** The top bar (in both the editor and show mode), `GET`/`POST /api/screens/cover`, OSC `/screens/cover`, and the **Cover** bar on the Phone Remote replace every shared screen on the wall with pure `#000000` black. Any connected phone (`Guest` included) can **Cover** screens, while only **Full** remotes or this computer can **Uncover** them.
- **Automatic lock & sleep protection.** Locking Windows (`Win+L`), opening a secure UAC prompt, or waking from sleep automatically covers shared screens -- and only unlocking and clicking **Uncover** on this computer brings them back.
- **Leaving-computer redaction.** Every picture that leaves this computer (AI Companion views, `lumap --lab` photos, exported thumbnails, and non-full phone previews) replaces shared or covered screens with a dark redacted card instead of live pixels. A lab picture of a projector is always drawn with that card while the show has a screen, and the lab's picture of the editor (`/lab/ui.png`) is refused while a screen is uncovered or the screen picker is open; no setting lets screen pixels out.
- **Go-Live check.** Pressing **Go live** warns if any screen surface is still uncovered, with a one-click **Cover** button right inside the checklist.

## Phone Trackpad and Couch Keyboard

From the Phone Remote (**Room** tab):

- **Phone Trackpad.** Both **Let phones move the pointer** and **Allow remote keyboard** default to OFF when lumap starts. While pointer control is enabled, the top bar displays **"A phone can move the pointer"** (click to disable and release any held drag). Full phones get a pure `#030404` OLED trackpad with tap-to-click, two-finger scroll, drag-hold with 0.5-second safety release, and **Bring it to the wall**.
- **Couch Keyboard & Clipboard Drop.** Collapsible drawer with OS speech dictation, 9 ergonomic special-key pills (`Enter`, `Tab`, `Esc`, `Backspace`, arrows, `Home`, `End`), target selector (*Active window*, *A link for the wall*, *Memory Pin*, *Message Board*, *Companion*), and explicit-tap **Paste & Send Clipboard** (with automatic URL detection offering an inline *Cast this URL to a wall instead?* pill). If Windows UIPI blocks input into an elevated administrator window, lumap reports *"Windows does not allow it here"* cleanly.
