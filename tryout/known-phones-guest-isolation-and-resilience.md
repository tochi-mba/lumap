---
id: known-phones-guest-isolation-and-resilience
title: Known phones, guest links that stay guests, taps that say they landed, and help when a phone cannot open the page
status: untested
priority: 1
area: remote
gear: [phone]
session: phone-remote-sofa
todos: [a-full-crowd-cannot-be-faked]
added: 2026-12-18
last_tested: ""
---

Takes about 20 minutes. Two phones on the same Wi-Fi as the laptop (or one phone and a
private tab in its browser to play the guest). No projector is needed.

## Setup

- lumap open on a show with a cue or two. Open **Perform**, tab *Control*, card *Phone
  remote*, and press *Start remote*. *See:* a code to scan, and under it the plain link.
- If Windows asks about the network, allow lumap on private networks.
- Phone A is yours. Phone B plays the guest.

## Steps to try

1. Under *Who is this link for?* choose *Full remote*. Scan the code with Phone A and tap
   through the browser's warning once (Chrome: *Advanced*, *Proceed*; Safari: *Show Details*,
   *visit this website*). *See on both:* the same 2-digit code. Press **Allow** on the
   computer. *See:* Phone A's page with the tabs Show, Room, Companion, Game and Ask; Phone A
   listed under **Known phones**.
2. On Phone A open *Room*, *More*, **This phone**, type a name and press **Save name**. *See:*
   the computer shows that name under **Known phones**.
3. On the computer choose *Guest remote*, choose **10 minutes**, press **Make an invite link**
   and **Copy invite link**, and send it to Phone B. Open it there. *See on Phone B:* a short
   welcome that names only the lamp (and a game or a wall to draw on, if one is open). No Show
   tab, no cues, no Master.
4. On Phone A press a few buttons that are not sliders (**Pause show**, **Mute**, a look under
   *The scene*). *See:* each shows that it was sent and then that it landed, and looks pressed
   while it is on. The wall or the canvas changes.
5. Reload the page on Phone A. *See:* it is let in again without the code or a PIN.
6. On the computer press **Remove** beside Phone B. *See on Phone B:* one card, *This phone
   was removed*, and nothing else: no controls, no names.
7. On the computer open **My phone can't open it**. *See:* one plain sentence about the
   network (and **Fix it** when Windows is blocking phones).

## What good looks like

- A known phone stays known across reloads. A guest link opens the guest page and nothing
  more, whatever the guest types into the address bar.
- Every tap shows at once that it was sent, and then that it landed. A tap lumap did not
  answer is given up and said so (*No answer yet. Look at the wall before you press it again.*),
  never done late.
- No PIN and no invite code is readable on the guest's page or left in its address bar.

## What a fail looks like, and what to note

- A guest phone that can press GO, change Master, or see the owner's notes.
- A tap that does nothing and says nothing, or lands seconds later.
- A removed phone that still works.
- Note: a screenshot from each phone, the browser and phone model, the card's words on the
  computer, and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- On Phone B start sending a large film to a wall on poor Wi-Fi (as an owner, on another
  link), and meanwhile tap controls on Phone A: Phone A is answered at once.
- Type a wrong PIN five times: that phone must wait at least 30 seconds, and longer each time.
- Press **Party's over** and **End the party**: every guest phone is out, and the old guest
  code stops working.
- Switch the laptop's Wi-Fi off for ten seconds: the phone shows *Reconnecting...*, dims its
  controls, and what you press meanwhile is not sent later.
- Press `Escape` on *End the party*: everyone stays in.

## Back to normal

- Press **Remove** on the test phones, **Close this link** on the invite, and *Stop remote* if
  the remote was off before.

## Where this stands

- The to-dos this sheet named when it was written (`remote-knows-each-phone`,
  `remote-guest-link-stays-a-guest`, `remote-cannot-be-hung`, `remote-taps-land-and-say-so`,
  `remote-my-phone-cant-open-it`) are not in `todo/` now; the features are in the app. Open
  to-do near it: `a-full-crowd-cannot-be-faked`.
- This sheet used to say a phone is told *lumap is busy*. No such words exist; the phone says
  *No answer yet...* or *Not sent: ...*.
