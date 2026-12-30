---
updated: 2026-12-22
related: [notice-banner.md, automations.md, ../design/status-and-now-playing.md]
---
# Notifications on the wall

Show this computer's notifications on the wall, as words or as a glow.

**Before you start:** you need Windows, and a [mapped surface](../design/surfaces.md) that people can read from
the room. A flat, wide place, such as the tops of the doors, is best.

1. In the **Ambient** workspace, find **Pieces on your wall**.
2. Choose the surface in *Ambient surface* and *Notifications banner* in *Ambient content*, then press
   *Add to ambient*.
3. Click the piece and press **Settings** on its card. Press *Send test notification*.
4. Choose what each app may show, as below.

You should see the test run across the surface twice, and then the band is clear again.

## What each app may show

A new app shows only its name when something comes, and nothing that was written. The words go up only for the
apps you pick them for.

Open **Notifications** under **Room behaviors**, or press **What each app may show...** in the banner's
settings. An app joins the list with its first notification.

| Pick | What the wall shows |
|---|---|
| **Words** | The app's name, the title, the words and the picture |
| **Just the name** | The app's name. This is what a new app shows |
| **Not on the wall** | Nothing, not even its name. A rule for it still runs, but nothing of it goes on the wall |

- **A login code is never shown.** That holds whatever you picked. When lumap is not sure whether a number is a code, it shows
  the name only. For two minutes after an app speaks of a code, any number from it counts as one.
- **What was up comes down.** That is the moment you pick less for an app.
- **To take a pick back:** press **Put back** beside the list. Undo does not reach it, because the list belongs to
  this computer and not to your show. It holds names and picks, never what anybody wrote, and a show somebody sends
  you cannot change it.
- **What you wrote for the wall:** its words show at once. That is a message typed on the phone, a rule and the
  test button. If its name is on the list, your pick for it counts here too.

## Friends are here

One switch for a room full of people. Every notification shows its app's name at most, whatever you picked, and
what is up comes down.

It is at the top of **Ambient**, in Perform under **Room ambient**, and on the phone. It ends by itself at 6:00 the
next morning, or after twelve hours when lumap does not know the time, and stays on through a restart. Use it when you
have set Windows not to disturb you, because lumap cannot see that. A rule, a controller, or a
one-tap phone link can turn it on, but only this computer or a paired *Full* or *Room* phone can
turn it off. A one-tap link or program that tries to end it is refused with "Ask at the computer
to end this." (or told that a program cannot end it). Words you type on a paired phone still go
up, and so do safety alerts; a message sent by a program or an unpaired link with `written: true`
is treated like any other program notification and shows only its app's name.

## What you missed

What comes while a show runs or the wall is blacked out does not go up. In the
[quiet hours](room-switch.md#quiet-hours) it is held to a glow. Afterwards a line under the room's switch says how
many, for example "Not shown in full: 3 while the show ran, 4 in the quiet hours." Rest the pointer on it for the
apps. **Got it** clears it.

## The banner

The **Notifications banner** runs each notification across its surface in large letters, twice. Only what comes
after the show opened is shown.

| Setting | What you can choose |
|---|---|
| *Banner style* | *Rich (chip, plate, entrance)*: the app's name in a coloured outline, on a faint plate. *Plain (one line)*: just the words |
| *Banner entrance* | *Light sweep*: a bar of light leaves the words behind it. *Letters rise*: they come up one by one. *No entrance*: they are simply there |
| *Scroll speed*, *Passes* | How fast it goes, and how many times |
| *Band aspect* | How many times as wide as tall the place is, so that the letters keep their shape |
| *Show notification pictures* | Pictures that come with a message. *Picture brightness* keeps a white photo from lighting the room |

[Every banner and glow setting](notice-banner.md) has the rest.

## The glow

The **Notifications glow** is for a place too far away for words, such as a door at the end of a hallway. The surface
flashes twice, and then glows and breathes for as long as the banner takes to run. Set *Glow brightness* and
*Glow colour* in its settings.

## Safety alerts and private notifications

With **Focus / Do Not Disturb** on, a notification stays off the wall and becomes a small dot in the corner. With
*Keep personal messages here* on in the phone remote, whole messages and codes go only to a paired
*Full* or *Room* phone (an unpaired link receives a redacted notice instead). Only a safety alert
still reaches the wall.

lumap knows a safety alert by who sent it, never by what it says. A message with the word "urgent" or "fire" in it is
still private. To list your smoke alarm or doorbell:

1. Find the **Focus / Do Not Disturb** card under **Room behaviors**. You do not have to turn it on.
2. Under *Safety alert sources*, tick any name lumap has already heard, or type names separated
   by commas, for example `Smoke alarm, Doorbell`. Nothing is ticked by itself.

Nothing is on the list at first, so nothing breaks through. The list belongs to this computer, for every
show, and is never in a show you send. A show saved by an older lumap may hold a list: lumap asks once, and none of its
names counts until you say yes. A
safety alert always shows its words. If there is a code in them, its digits are drawn as stars.

**Warning:** lumap is not an alarm. A blacked-out wall, a sleeping projector or a closed lumap shows nothing.

## If it goes wrong

- **Nothing comes up:** check that a show is not running, that the wall is not blacked out, and that Focus is
  off. Then press *Send test notification*.
- **Only a name comes up:** pick **Words** for that app.
- **It is only a faint glow:** these are the [quiet hours](room-switch.md#quiet-hours).
- **It stopped working:** lumap starts the reader again by itself. If it keeps stopping, *Room health* at the top of
  **Ambient** says so.

## Related

- [Every banner and glow setting](notice-banner.md)
- [Flash the wall when the doorbell rings](automation-recipes.md#flash-the-wall-when-the-doorbell-rings)
- [Quiet hours](room-switch.md#quiet-hours)
