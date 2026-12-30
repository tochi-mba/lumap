# Architecture Decision Records (ADRs)

Lightweight records capturing *why* significant architectural, protocol, schema, safety, and multi-crate boundaries were chosen in lumap.

Like `docs/plans/`, ADRs live for developers and contributors rather than end users.

## File Naming & Template

Name files `NNNN-short-kebab-title.md` (for example `0001-straight-on-by-the-rooms-own-edges.md`). Use plain ASCII (`-` or `:`, standard quotes).

```markdown
# NNNN: Short Decision Title

- **Status:** Proposed | Accepted | Superseded by NNNN
- **Date:** YYYY-MM-DD
- **Related todo / PR:** `<todo-id>` / PR #...

## Context
What problem, constraint, or hardware reality forced a design choice?

## Decision
What did we choose, and where does the boundary live in code?

## Alternatives Considered
What other options were evaluated and why were they rejected?

## Consequences
What becomes easier, what becomes harder or requires ongoing invariants (e.g. `SCHEMA_VERSION` compatibility, platform isolation, privacy/redaction)?
```

## Index

Numbers `0011` and `0012` are intentionally unused (skipped during parallel authoring).

- [0001-straight-on-by-the-rooms-own-edges.md](0001-straight-on-by-the-rooms-own-edges.md): Straight-on squaring from the room's own edges.
- [0002-wifi-camera-ui-rename-and-guided-setup.md](0002-wifi-camera-ui-rename-and-guided-setup.md): Universal Wi-Fi camera UI, guided probing, adapter binding, and credential redaction.
- [0003-depth-dome-over-your-mug.md](0003-depth-dome-over-your-mug.md): Dome over Your Mug (glass dome, seasonal snow physics, and shake wiring).
- [0004-show-av-sync-and-mutual-buffer-lock.md](0004-show-av-sync-and-mutual-buffer-lock.md): Show A/V sync clock, pre-roll barrier, and two-way mutual buffer lock.
- [0005-looks-know-hour-beat-and-dial.md](0005-looks-know-hour-beat-and-dial.md): Looks get one dial, the hour of the show, and start again.
- [0006-creator-film-kit-export-for-blender-and-nle.md](0006-creator-film-kit-export-for-blender-and-nle.md): Film & Story Kit: a separate manifest for films, beside the game kit.
- [0007-companion-rights-and-undo-tonight.md](0007-companion-rights-and-undo-tonight.md): One rights table for the companion, and undo by opposite change.
- [0008-better-ears-for-songs.md](0008-better-ears-for-songs.md): Keep the heard beats, the metre, and how sure listening was.
- [0009-bumped-put-it-back.md](0009-bumped-put-it-back.md): A bumped projector is put back from two photos of guard dots.
- [0010-depth-for-every-reading.md](0010-depth-for-every-reading.md): One two-view rule and one lens bend for the whole room.
- [0013-honest-error-on-every-reading.md](0013-honest-error-on-every-reading.md): An error on every reading, kept beside the map.
- [0014-flight-recorder.md](0014-flight-recorder.md): The Flight Recorder: one event format, a heartbeat, and a verdict.
- [0015-one-place-decides-what-may-light-or-sound.md](0015-one-place-decides-what-may-light-or-sound.md): One place decides what may light or sound at night.
- [0016-undo-never-takes-back-what-was-moved-live.md](0016-undo-never-takes-back-what-was-moved-live.md): Undo never takes back what was moved live.
- [0017-the-show-clock-stands-still-while-the-computer-sleeps.md](0017-the-show-clock-stands-still-while-the-computer-sleeps.md): The show clock stands still while the computer sleeps.
- [0018-looks-drawn-by-the-graphics-card.md](0018-looks-drawn-by-the-graphics-card.md): Looks drawn by the graphics card.
- [0019-what-a-hand-sign-may-do-live.md](0019-what-a-hand-sign-may-do-live.md): What a hand sign may do live.
- [0020-camera-ir-night-vision.md](0020-camera-ir-night-vision.md): Camera IR night-vision detection and role guidance.
- [0021-the-phones-focal-length.md](0021-the-phones-focal-length.md): Learning the phone's focal length from right angles and a turned pair.
- [0022-know-what-kind-of-room-it-is.md](0022-know-what-kind-of-room-it-is.md): Know what kind of room a scan can measure.
- [0023-creases-and-steps-meet-exactly.md](0023-creases-and-steps-meet-exactly.md): Creases and steps meet exactly.
- [0024-proof-light-with-a-code.md](0024-proof-light-with-a-code.md): Coded inset-light proof check.
- [0025-depth-checked-against-the-photo-edges.md](0025-depth-checked-against-the-photo-edges.md): Check two-scan room depth against straight edges in the photo.
- [0026-room-keep-your-shadow.md](0026-room-keep-your-shadow.md): Keep your shadow (glow-in-the-dark paint and kept silhouettes).
- [0027-room-your-things-go-for-a-walk.md](0027-room-your-things-go-for-a-walk.md): Your things go for a walk (photo cut-out extraction and safety).
