---
updated: 2026-12-22
related: [companion.md]
---
# Companion clients for Python and Node

Move a character on the wall and make it speak, from a few lines of script.

**Export Companion SDK…** writes both clients into a folder, with nothing else to install. It is on the
*AI Companion* card in Interactive, under *More*, on the *Connect AI (MCP & SDK)* tab. (An **SDK** is a folder of ready-made code and examples for connecting your own
program to something.) What each call does is in [The companion API](companion.md).

## Before you start

1. Turn on the companion: tick *Enable AI Companion* on the card.
2. Start the phone remote with **Start remote** on the **Phone remote** card (Perform, **Control** tab).
   The clients talk to the same server. Export the folder after this, so the clients know its address.
3. Under *Who is this link for?* choose *Room remote* and press *Copy plain link*, or *Copy remote URL*
   when the plain link is not there. What stands between `token=` and `&role=` is your token. Keep it out
   of files you share. Stopping the remote, or closing lumap, makes new tokens.
4. Put the token in a variable called `LUMAP_TOKEN`, where both clients read it, or pass it to
   `CompanionClient(url, token)`.

Both clients send `Authorization: Bearer <token>` on every request (including `view_png` /
`viewPng`) to their own base URL only, never in a URL query string and never through a global
opener. Without a token, lumap answers `401`.

The clients use the address of this computer on your network, over plain `http`. When the script runs on the
same computer, give them `"http://127.0.0.1:8080"` instead, as the examples do, and the token stays on it.

## Python

```python
from lumap_companion import CompanionClient

ai = CompanionClient("http://127.0.0.1:8080")  # reads LUMAP_TOKEN from the environment

ai.move(0.62, 0.38, surface="wall-right")
ai.say("Stage calibrated!", mood="happy", speak=True)
ai.card(title="Rig", bullets=["60 fps", "12 cues"], progress=1.0)
events = ai.events(since=0)
```

## Node

```js
import { CompanionClient } from "./lumap_companion.mjs";

const ai = new CompanionClient("http://127.0.0.1:8080");  // reads LUMAP_TOKEN from the environment

await ai.move({ x: 0.62, y: 0.38, surface: "wall-right" });
await ai.say("Stage calibrated!", "happy", 5.0, true);
const zones = await ai.zones();
const frame = await ai.viewPng();
```

Both clients raise an error when lumap refuses a request.

## Where it may stand

Every move keeps off places that are out of focus, in shadow, cluttered, not mapped, or that you
marked as a dead zone. *What your AI sees* in the *AI Companion* card shows the picture it gets: the
clean picture, the wall as it really looks, both side by side, or with the unreadable parts cut out.

## Your own companion in ten minutes

### Python

1. Turn on *Enable AI Companion* and click **Start remote** on Perform -> Control.
2. Copy the room token into `LUMAP_TOKEN` in your shell.
3. Click **Export Companion SDK...** (Interactive -> AI Companion -> More -> Connect AI).
4. Run a loop that polls `ai.events(since=seq)` and answers only `user_message` events with
   `answered_by == "outside_ai"`.

### Node

1. Export the SDK folder from **Export Companion SDK...** with `LUMAP_TOKEN` set.
2. Import `./lumap_companion.mjs`, call `await ai.move(...)`, `await ai.say(...)`, and check
   `await ai.events(seq)` every second (or subscribe via SSE format helpers in
   `lumap_core::companion::dev_kit`).

### MCP client

1. Under Interactive -> AI Companion -> More -> **Connect AI (MCP & SDK)**, pick your profile
   (*Companion only*, *Companion and show*, or *Everything*).
2. Click **Copy Claude Desktop set-up** or **Copy Cursor set-up**, or run
   `lumap mcp-companion --remote 127.0.0.1:8080 --token <key>`.
3. Every tool call is checked by the single rights table (`Does it`, `Says it, waits for a yes`,
   `Never`). Custom tools (`OwnToolRegistry`) stay blocked until the owner approves them by name.

### Custom models and offline bench

- Any OpenAI-compatible chat endpoint works via `BrainEndpoint` (HTTPS remote, or plain HTTP only on
  `127.0.0.1` / `localhost`, referencing an environment variable name rather than a raw API key).
- Replaying a recorded evening with no projector is supported by `dev_kit::run_bench`.
