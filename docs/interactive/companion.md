---
updated: 2026-12-15
related: [co-pilot.md, ../developers/companion.md]
---
# AI Companion

Put a talking character on the wall.

Two words on the card: **TTS** is text to speech, the computer reading words out loud.
**Speech-to-text** is the other way round, a program that writes down what you say.

**AI Companion (`lumap.companion.v1`).** The Interactive workspace's *AI Companion* card plugs any
assistant (HTTP/OSC/Lab or Python/Node SDK) into mapped room surfaces with an uploaded face or
expressive avatar, speech bubbles + TTS, camera user tracking, automatic blurry/shadowed/cluttered/user
dead-zone avoidance, show-pause & inactivity sleep options, adaptive bubble text scaling on soft
walls, incremental event polling (`/api/companion/events`), granular simulated-wall vs. clean vs.
masked AI vision feeds (*Leave out blurry/shadowed/unmapped zones*, per-surface allow/block
policies, camera privacy guard, and live *Preview what your AI sees*) (see [the Companion guide](../developers/companion.md)).
