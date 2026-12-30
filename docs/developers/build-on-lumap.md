---
updated: 2026-12-30
related: [../reference/osc.md, ../reference/cli.md, ../reference/project-file.md]
---
# Build on lumap

What you can make with lumap, and which page to open for it.

These pages are for people who write games, scripts or tools, or who want an AI of their own on the wall.
To use lumap itself, start with [First light](../get-started/first-light.md); no page here is needed for that.

Map a room, or open the practice wall, before you begin: everything here draws on, or asks about, the
surfaces of the show that is open.

## What do you want to make?

| You want | Open | You need |
|---|---|---|
| A game on the wall | [The game kit](game-kit.md) | A game engine |
| The same, in Unity | [Unity, step by step](unity.md) | Unity, and Windows for the live picture |
| Live pictures from TouchDesigner | [TouchDesigner, step by step](touchdesigner.md) | TouchDesigner, and Windows for the live picture |
| A film that fits the room | [The film kit](film-kit.md) | Blender, After Effects, DaVinci Resolve or Premiere |
| An AI character of your own on the wall | [The companion API](companion.md) | Anything that can send a web request |
| The same, from a few lines of script | [Companion clients for Python and Node](companion-clients.md) | Python or Node |
| An AI app that uses lumap as a tool | [MCP](mcp.md) | An AI app that speaks MCP |
| A button box, QLab or a MIDI controller that runs the show | [Control from other apps](../perform/control.md) | The other program or controller |
| A script that sends one value or one message | [OSC addresses](../reference/osc.md), or [the phone remote's API](../interactive/phone-remote.md) | Anything that can send OSC or a web request |
| A script that drives the whole editor, the scan and the camera | [The lab](lab.md) | Python, on the same computer |
| Pictures of a show without opening a window | [Command line](../reference/cli.md) | A terminal |
| To write a show file yourself | [The project file](../reference/project-file.md) | A text editor |

You may not need any of it. [The built-in room games](../interactive/room-games.md) are ready to play, and
[Make your own game](../interactive/own-game.md) builds one from a sentence, with no code.

## Which door is which?

lumap has four main ways in. Each is shut until you open it, except OSC, which listens on this computer from
the start. A phone remote you started comes back on with lumap until you stop it, and MCP with it.

| Door | Who can reach it | What it can do | How it knows you |
|---|---|---|---|
| OSC, port 9000 | This computer, or your network if you allow it | Values, cues, games, notifications, the companion (recording is loopback only) | It does not: anything that can reach the port is obeyed |
| The phone remote, port 8080 | Your network | What the phone page does, and the companion's routes | A token for each kind of link |
| MCP | As the phone remote | What the key's profile allows | A key for each profile |
| The lab | This computer only | The whole editor, the scan and the camera | A new token each time lumap starts |

A webhook you make in lumap also comes in through the phone remote's port, with
[a secret of its own](../ambient/smart-home.md#let-another-service-start-a-rule).

**Warning:** treat a token or a key like a password, and never put one in a file you share. Scripts reach the
phone remote and MCP over plain `http`, which others on the same network could read: use a network that is
yours, and `127.0.0.1` when the script runs on this computer. Let OSC in from other devices only on such a
network too.

## Send one message

Press **Start remote** on the **Phone remote** card. Under *Who is this link for?* choose *Room remote*, which
is enough for this and cannot run the cues, and copy its link. Your token is what stands between `token=` and
`&role=`. Put it in place of `<token>`:

```sh
curl http://127.0.0.1:8080/api/notify \
  -H "Authorization: Bearer <token>" \
  -H "Content-Type: application/json" \
  -d '{"topic": "doorbell", "title": "Front gate"}'
```

Send the token in the header, as here, and not in the address: addresses are kept in logs and histories.

The answer is `{"ok": true}`, and your [automations](../ambient/automations.md) and
[notice banners](../ambient/notice-banner.md) hear it. The same over OSC is `/notify/doorbell "Front gate"`.

## When something is wrong

- [The logs](logs.md) say how a run ended, what was slow and what the first error was.
- [Platforms](../reference/platforms.md) says what works on Windows, macOS and Linux.
- [Troubleshooting](../reference/troubleshooting.md) is for the wall, the camera and the picture.

## Add something to lumap

[The Shelf](shelf.md) is the page of the website for things to add to lumap, and says how to write one down.
