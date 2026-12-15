---
updated: 2026-12-15
related: [zones-and-gestures.md, ../design/room-effects.md]
---
# Paint and grab with your hand

Draw on the wall with a pinch, and drag corners from where you stand.

## Hands

Hands are followed by two small models from Google MediaPipe (a palm detector and a hand
landmark model, Apache-2.0), in the ONNX versions published by OpenCV Zoo. The installer puts
them in a `models` folder beside `lumap.exe`; `installer/fetch-models.ps1` downloads them, each
pinned to one revision and checked against a SHA-256. lumap runs them itself, on this computer;
the `LUMAP_MODELS` environment variable points at another folder.

**Paint with your hand** (Design, the *Room FX* group of the **Library**). Pinch thumb and finger to
draw, open your hand to stop, make a fist to clear. Its panel has *Draw at this computer*: choose
a *Drawing webcam* (a webcam on the desk, facing you) and draw in its mirrored preview. The scan
stays calibrated to the wall camera; with a separate drawing webcam its whole picture stands for
the projector's whole picture. *Clear the paint* wipes it.

**Grab corners with a pinch.** In Design, on the projector's own picture (*View* ▸ *Projector*),
turn on *Edit on the wall*; once the projector has a scan, *Hands* appears beside it. Pinch near a corner on the real wall to grab it, move, and open your
hand to let go: one undo step per grab. It moves the corners of four-corner surfaces only.

**What can go wrong.** If the models are missing, or the build has no hand tracking, the paint
panel says *Hands cannot be followed here* and why (which model is missing from which folder),
and *Paint with light* still works. Hands are tracked in the camera's picture, so a hand the
camera cannot see clearly (backlit, far away, half out of frame) is not followed.
