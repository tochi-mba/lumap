---
updated: 2026-12-22
related: [automations.md, ../design/status-and-now-playing.md]
---
# Notifications on the wall

Show this computer's notifications on the wall, as words or as a glow.

## What each app may show

Each app's name goes up when something comes, and nothing that was written. The words go up only
for the apps you pick them for, and a login code goes up for none.

Open **Ambient** and find **Notifications** under **Room behaviors**, or press
**What each app may show...** where a banner or a glow is set up, or in its right-click menu.
An app joins the list with its first notification, and lumap says so once on the status line.

| Pick | What the wall shows |
|---|---|
| **Words** | The app's name, the title, the words and the picture |
| **Just the name** | The app's name. This is what a new app shows |
| **Not on the wall** | Nothing, not even its name. A rule for it still runs, but its flash, its words and what it has the companion say stay off the wall too |

- **A login code is never shown.** That goes for the title and the words, whichever app sends it and
  whatever you picked. lumap looks for a number near words like "code", "PIN", "Passwort" or
  "код", in some thirty languages, also when the digits are cut up as `48-21` or `4 8 2 1`, and
  for a six-digit number by itself or one written out as "four eight two one". For two minutes after an
  app speaks of a code, a number from it counts as that code. When it is not sure it shows the name only.
- **What was up comes down.** It does so the moment you pick less for an app.
- **One app under two names is one line.** WhatsApp and WhatsAppDesktop are, for example.
- **Put back** beside the list takes your last pick back. Undo does not reach it, because the
  list is kept on this computer (`this-computer.toml` in the settings folder) and not in your
  show. It holds names and picks, never a word anybody wrote, and a show somebody sends you
  cannot change it.
- **What counts as an app.** The programs of this computer, and any program that posts to
  `/api/notify`. What is written for the wall shows its words at once: a message typed on the phone, a rule, OSC and the
  test button. Pick for its name, if it is on the list, and the pick counts for those too. A
  program that posts words you wrote yourself can say so with `"written": true`.
- lumap cannot see whether Windows itself is set not to disturb you: use the switch below.

## Friends are here

One switch for a room full of people: every notification shows its app's name at most, whatever
you picked, and an app that is not on the wall stays off it. What is up when you press it comes
down. It is at the top of **Ambient**, under the room in Perform, and on the phone's Room tab.

It says until when it lasts, and ends by itself at 6:00 the next morning (after twelve hours when
lumap does not know the time). It stays on when you open another show or start lumap again. A
rule, a controller or another program can turn it on with `/ambient/friends`; only a person turns it off: at the
computer, or on a phone lumap knows by name (see [Known phones](../interactive/phone-remote.md#known-phones)).
A phone that came in by a plain link can turn it on but not off, because a program could hold the
same link; the phone says so. Words you type on a phone lumap knows still go up on the wall, and so do
safety alerts. Words sent with a plain link show their name only until the friends have gone. With two lumaps open on one computer, the other one follows within a few seconds.

## What you missed

What comes while a show runs or the wall is blacked out does not go up, and in the
[quiet hours](room-switch.md#quiet-hours) it is held to a glow. When that is over, a line under
the room's switch says how many: "Not shown in full: 3 while the show ran, 4 in the quiet hours."
Rest the pointer on it for the apps. **Got it** clears it. The numbers are kept until lumap
closes, and never what was said.

## The banner

| Setting | What you can choose |
|---|---|
| *Banner style* | *Rich (chip, plate, entrance)*: the app's name in a coloured outline, on a faint plate. *Plain (one line)*: just the words. |
| *Banner entrance* | *Light sweep*: a bar of light leaves the words behind it. *Letters rise*: they come up one by one. *No entrance*: they are simply there. |
| *Frame colour* | *Auto (from the picture)* picks for you. *Analogous* is a neighbour of the picture's colour, *Complementary* its opposite, *Split complementary* a colour beside the opposite. |

The rest of this page says what each one does, and what it is called in the show file.

**Notifications banner.** *Notifications banner* in a piece's content menu (or
`"content": {"kind": "notifications"}`) shows the computer's own notifications as they
arrive: each scrolls across its surface in large letters, twice, and the band goes clear
again. Put it on a flat, wide place people can
read from the room, such as the tops of the doors, and give `wide` (how many times as wide as tall the place is, 4 when not given) so the letters keep their shape. Only notifications that come after
the show opened are shown, the words go to the wall and nowhere else, and hiding the piece (or
taking it out) keeps them off the wall. Windows only for now. If the
reader ever stops, lumap starts it again within seconds and shows what came meanwhile; if it keeps
stopping, the banner's settings and [Room health](after-a-restart.md#a-room-that-runs-all-week) say so. A very long notification is cut
the show opened are shown, each with what you [picked for its app](#what-each-app-may-show), and hiding the piece (or
taking it out) keeps them off the wall. The words go to the wall, to your rules and, if you ask for that, to your own
phone (whole, with a login code in it: only its full and room links get them), and nowhere else. Windows only for now. A very long notification is cut
to its first 200 characters of title and 1000 of message, with `...` where it was cut.
A notification that carries a picture (a photo or GIF sent through Phone Link, for one) shows
it at the head of its words, whole and in its own shape, filling most of the band's height
(*Picture size*, `picture_scale`, 0.92 of the band when not given, `/source/<id>/picture_scale`;
a very wide picture is fitted, never cropped), travelling with them on every pass; a GIF plays
as it goes. It is shown in its own colours, never tinted, held under *Picture brightness*
(`image_peak`, 0.6 when not given, live as `/source/<id>/image_peak`) so a white photo cannot
light the room: the cap dims the whole picture evenly, so its colours stay as they are, and a
gentle contrast lift helps it read on a grey wall. It fades in and out with
the words. A picture that is still arriving is waited for a few seconds, and the notification
comes with it. Untick *Show notification pictures* (`images = false`, `/source/<id>/images`)
to keep pictures off the wall and show the words alone.

*Banner style* (`style`, `/source/<id>/style`) is `rich` when not given: a small spark and a
pulsing dot (the new-badge, gone after the first pass) lead the line, then the app's name in
small capitals inside a rounded outline in the app's colour, the title in bold with an
underline in the same colour, a small dot, and the rest in regular weight, all on a faint
plate of that colour (about a tenth of full light, its ends feathered) so the words read on a
grey wall. A slow glint passes over the letters once a pass. Every app has its own colour, the
same every time, from its name (*A colour for each app*, `app_colours`, on when not given,
`/source/<id>/app_colours`; off, every app is amber); with a framed picture the words take
the frame's colours instead. *Banner entrance* (`entrance`, `/source/<id>/entrance`) is how
a new notification comes in on its first pass, all over in under a second: `sweep` (the
default, a soft bar of light runs along the band and leaves the words behind it), `rise` (the
letters rise into place one after another) or `none`; the underline draws itself as it comes.
*Backing plate behind the words* (`plate`, on when not given, `/source/<id>/plate`) turns the
plate off. `plain` is the banner's first look: one line in one weight, the app's name in amber.
Nothing is ever brighter than the words' colour, and the bright lights (the spark and the
dot) are a few hundred pixels of the band. No dash is ever drawn: a dash in a notification
becomes the banner's dot (a pause) or a hyphen (a range such as 10-12).

*Frame notification pictures* (`frame`, on when not given, `/source/<id>/frame`) puts the
picture in a dark mat and a thin frame with a soft glow that fades into the wall, the mat 8 %
and the frame 4 % of the picture's short side, the mat's bottom a quarter heavier, as framers
do. The frame's colour comes from the picture: lumap finds its five main colours and takes the most
colourful one that covers a fair share of it. *Frame colour*
(`frame_harmony`, `/source/<id>/frame_harmony`) turns that hue round the colour wheel:
`complementary` (opposite), `analogous` (30 degrees along), `split` (150 degrees, beside the
opposite), or `auto` (the default), which answers a grey or one-colour picture with its
complement and calms a busy, saturated one with a neighbour, and uses split between them. A
grey picture's hue comes from the letters' colour, else the app name's amber. The frame's
lightness is then the one nearest a mid-light that stands clearly apart from the picture's
outer edge and reads against a dark wall, and its colour is kept inside what the projector
can show by lowering only its strength, never its hue or lightness. The mat is a near-neutral
dark, tinted toward the accent so the eye goes to the picture. *Words follow the frame colour*
(`text_follows_frame`, on when not given, `/source/<id>/text_follows_frame`) draws the app's
name in the frame's colour and the words in a lighter tint of it, so picture, frame and words
read as one.

## The glow

**Notifications glow.** *Notifications glow* (or `"content": {"kind": "notice_glow"}`) is
the banner's partner for places too far or too soft for words, such as doors seen down a
hallway. At each notification the whole surface flashes twice, quickly and up to `peak`, 0.42 s
apart (under three flashes a second), so it is noticed from across the room; then a warm swell
blooms from the surface's centre and rings ripple out from it; the surface then breathes with a slow heartbeat for exactly as long as the
banner takes to scroll the words across, and fades out over a second and a half. Another
notification mid-glow swells again from where the light already is. `peak` caps how bright
it gets (0.6 when not given, live as `/source/<id>/peak`), `color` is its colour (the
banner's amber when not given), and `speed`, `passes`, `wide`, `images` and `style` (`/source/<id>/style`)
must be the banner's so the two keep time (the menu copies them from the show's banner; when
the show has a notifications banner the glow keeps that banner's time whatever its own say). It is clear while idle.

## Safety alerts and private notifications

With *Focus / Do Not Disturb* on, or with *Keep personal messages here* switched on in the phone
remote, a notification stays off the wall (a quiet corner dot, or your phone's private inbox).
Only a safety alert still reaches the wall, and lumap decides what is one by where it came from,
never by what it says. List those sources in *Safety alert sources* on the Focus card: the app
names or topics your smoke alarm, carbon monoxide sensor or doorbell send under, separated by
commas (for example `Smoke alarm, Doorbell`). The list is kept on this computer
(`this-computer.toml` in the settings folder), for every show, and is never in a show you send.
Nothing is listed at first, so nothing breaks through until you list it. A show saved by an older
lumap may hold a list: opening it asks once whether to add those names to this computer's list, and
none of them counts until you tick the box and save. A message whose words say
"security code", "urgent" or "fire" is still personal unless its source is on that list, so a
one-time code is never projected for the room to read. A safety alert always shows its words,
whatever is picked for its app; if it holds a code, its digits are drawn as stars, and so are the capitals right after "code:" or "code is".

At night a notification is held to a glow; see [Quiet hours](room-switch.md#quiet-hours). A safety
alert, or the one thing you let through there, comes as it does by day.
