---
updated: 2026-12-30
related: [index.md, 05-blocks.md, safety.md]
---
# Draw or bring a picture

*Sketch or bring a picture - two minutes.*

**Note:** this Make pathway is planned and is not wired as its own editor screen in lumap 0.17.1.
Today, you can add images directly to a surface as [project media](../design/media.md).

Draw directly or bring an image (`png`, `jpg`, `jpeg`, or `webp`) stored inside the made thing's
`assets/` folder. Path checks refuse files outside the folder and non-image extensions.

- **Works for**: looks, room effects, and masks (not games or Wall apps).
- **Files**: images stay beside `thing.toml` under `assets/` so the folder stays self-contained.
- **Planned next**: driving your picture from room inputs using [blocks](05-blocks.md).

All output still obeys [Keeping made things safe](safety.md).
