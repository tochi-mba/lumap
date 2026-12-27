---
updated: 2026-12-26
related: [library.md, media.md, ../developers/game-kit.md]
---
# Story packs

A **Story Pack** lets a visual artist, VJ, or storyteller build one mapped show (`story.json` plus
media files) that fits any bedroom or stage automatically.

Instead of naming one room's exact surface IDs, each layer declares the **part of the room** it
wants (`hero_wall`, `portal`, `ledge`, `header`, and so on). When someone opens the pack in another
room, lumap matches every layer to the best surface it finds and shows a calm preview before
anything changes on the wall.

## Semantic surface roles

| Role | Plain name | What belongs there |
| --- | --- | --- |
| `hero_wall` | Main wall | Primary flat wall for characters, heroes, and big visuals |
| `portal` | Doorway | Recessed doorway or deep frame for depth portals |
| `door_upper` | Upper door panel | Upper vertical inset panel on a door |
| `door_lower` | Lower door panel | Lower vertical inset panel on a door |
| `ledge` | Shelf or ledge | Horizontal shelf, desk, or counter edge |
| `header` | Top strip | Wide narrow lintel, transom, or upper band for words |
| `side_wall` | Side wall | Companion side wall or pillar |
| `accent` | Accent or lamp | Small highlight spot such as a lamp shade or switch |
| `whole_room` | Whole room | Full-projector ambient wash or border chase |

## The `story.json` manifest

```json
{
  "format_version": 1,
  "id": "neon-bedroom",
  "title": "Neon Bedroom",
  "author": "Your Name",
  "min_lumap_version": "0.16.1",
  "layers": [
    {
      "id": "hero",
      "name": "Main picture",
      "target_role": "hero_wall",
      "fallback_roles": ["whole_room"],
      "fit": "cover",
      "safe_rect": { "x": 0.1, "y": 0.1, "w": 0.8, "h": 0.8 },
      "media": "media/hero.mp4",
      "required": true
    }
  ]
}
```

### Fit modes

- `cover`: fills the whole surface and trims overflow evenly.
- `contain`: keeps the entire picture visible (used automatically on narrow walls for required
  hero or header layers so faces and words are never cut off).
- `anchor_bottom`: pins the bottom edge to a shelf or ledge.
- `anchor_top`: pins the top edge to a header or lintel.
- `tile`: repeats evenly across the surface.

### How minimal rooms are handled

If a room has only one or two walls:

- Required layers are **never dropped silently**.
- lumap places them on the largest lit surface using clear sub-bands (for example, `header` along
  the top strip and `ledge` along the bottom strip) and marks them as shared.
- Optional layers with no matching surface are listed clearly as skipped with the reason.

### Safety rules

A pack downloaded from someone else is content only:

- Media paths must stay relative to the pack folder (no absolute paths, no `..`, no web links).
- Scripts and executable files (`.js`, `.mjs`, `.sh`, `.bat`, `.ps1`, `.exe`, `.py`, `.wasm`) are
  refused with a plain reason.
