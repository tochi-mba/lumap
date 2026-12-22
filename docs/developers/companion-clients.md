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
4. Put the token in a variable called `LUMAP_TOKEN`, where the examples read it.

The clients do not send a token yet, and lumap answers `401` without one. Until they do, the examples add
it themselves, and only to what goes to lumap: a script that also talks to another service must not hand
it your token.

The clients use the address of this computer on your network, over plain `http`. When the script runs on the
same computer, give them `"http://127.0.0.1:8080"` instead, as the examples do, and the token stays on it.

## Python

```python
import os
import urllib.request
from lumap_companion import CompanionClient

ai = CompanionClient("http://127.0.0.1:8080")

class LumapToken(urllib.request.BaseHandler):
    def http_request(self, request):
        if request.full_url.startswith(ai.base_url + "/"):
            request.add_unredirected_header("Authorization", "Bearer " + os.environ["LUMAP_TOKEN"])
        return request

urllib.request.install_opener(urllib.request.build_opener(LumapToken()))

ai.move(0.62, 0.38, surface="wall-right")
ai.say("Stage calibrated!", mood="happy", speak=True)
ai.card(title="Rig", bullets=["60 fps", "12 cues"], progress=1.0)
events = ai.events(since=0)
```

## Node

```js
import { CompanionClient } from "./lumap_companion.mjs";

const ai = new CompanionClient("http://127.0.0.1:8080");

const plainFetch = globalThis.fetch;
globalThis.fetch = (url, options = {}) => {
  if (!String(url).startsWith(`${ai.baseUrl}/`)) return plainFetch(url, options);
  const headers = { ...options.headers, Authorization: `Bearer ${process.env.LUMAP_TOKEN}` };
  return plainFetch(url, { ...options, headers });
};

await ai.move({ x: 0.62, y: 0.38, surface: "wall-right" });
await ai.say("Stage calibrated!", "happy", 5.0, true);
const zones = await ai.zones();
const frame = await ai.viewPng();
```

The Python client raises an error when lumap refuses. The Node client hands you the answer, so look for
`error` in it.

## Where it may stand

Every move keeps off places that are out of focus, in shadow, cluttered, not mapped, or that you
marked as a dead zone. *What your AI sees* in the *AI Companion* card shows the picture it gets: the
clean picture, the wall as it really looks, both side by side, or with the unreadable parts cut out.
