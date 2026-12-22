---
updated: 2026-12-22
related: [companion.md]
---
# Companion clients for Python and Node

Move a character on the wall and make it speak, from a few lines of script.

**Export Companion SDK...** in the *AI Companion* card writes both clients into a folder, with nothing
else to install. (An **SDK** is a folder of ready-made code and examples for connecting your own
program to something.) What each call does is in [The companion API](companion.md).

**The token.** The exported clients do not send the phone remote's token yet, and lumap answers a
request without one `401`. Until they do, add `Authorization: Bearer <token>` to the headers of every
request in the exported file, the one for the picture too. What each token may do is in
[The companion API](companion.md).

## Python

```python
from lumap_companion import CompanionClient

ai = CompanionClient()
ai.move(0.62, 0.38, surface="wall-right")
ai.say("Stage calibrated!", mood="happy", speak=True)
ai.card(title="Rig", bullets=["60 fps", "12 cues"], progress=1.0)
events = ai.events(since=0)
```

## Node

```js
import { CompanionClient } from "./lumap_companion.mjs";

const ai = new CompanionClient();
await ai.move({ x: 0.62, y: 0.38, surface: "wall-right" });
await ai.say("Stage calibrated!", "happy", 5.0, true);
const zones = await ai.zones();
const frame = await ai.viewPng();
```

## Where it may stand

Every move keeps off places that are out of focus, in shadow, cluttered, not mapped, or that you
marked as a dead zone. *What your AI sees* in the *AI Companion* card shows the picture it gets: the
clean picture, the wall as it really looks, both side by side, or with the unreadable parts cut out.
