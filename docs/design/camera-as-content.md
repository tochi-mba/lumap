---
updated: 2026-12-22
related: [../rig/camera.md, media.md]
---
# The camera as content

Put the live camera picture on a surface.

**Before you start:** a camera chosen on Rig's **Camera** card, and a [surface](surfaces.md) in Design.

1. Select the surface.
2. Click the *Camera* tile in the **Library**, under *Live input*.

**You should see:** the live picture on the surface. It is the show's camera: when you choose another one
in Rig, the surface follows.

**If it goes wrong:**

- The surface is black: the camera has not sent its first picture yet. The content panel says when it is
  starting.
- The picture stands still: the camera went away (a phone that locked, a cable pulled, the Wi-Fi gone).
  Bring the camera back. The picture returns by itself in about eight seconds, with nothing to click.
- It never starts: see
  ["Starting the camera" never ends](../reference/troubleshooting.md#starting-the-camera-never-ends).

## How it works

A show that uses the camera opens at once, however long the camera takes to answer. When a camera will
not start, or drops out, the surface keeps the last picture it had. lumap tries the camera again in the
background, after 2, 4 and then every 8 seconds, and the content panel says why it is away. Adding or
changing other content does not restart a camera that is running.
