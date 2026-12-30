---
updated: 2026-12-30
related: [cli.md, ../get-started/files.md, ../rig/edge-blending.md]
---
# The project file

What is in a .lumap.toml file, and the smallest one that works.

lumap rewrites this file when you save. Comments are lost.

A show is one text file in **TOML**, a plain way to write settings, one to a line, that a person can
read. You can read it, keep it under version control and write it with a
script. Media paths are stored relative to the file when possible, so a folder with the show and its
media can be moved.

The smallest useful show is one thing to see, one projector, and one surface that shows it:

```toml
schema_version = 2
name = "Lobby show"

[[sources]]
id = "vault"
kind = "generator"
pattern = "astrolabe_vault"

[[outputs]]
id = "wall"
width = 1920
height = 1080

[[surfaces]]
id = "main_wall"
output = "wall"
source = "vault"
warp = { kind = "quad", corners = [{ x = 0.08, y = 0.06 }, { x = 0.92, y = 0.08 }, { x = 0.90, y = 0.92 }, { x = 0.09, y = 0.94 }] }
```

`schema_version` says which version of lumap's file format the file is in. An older file is brought
up to date when lumap opens it.

A surface may have a line such as `fit = { mode = "fill", focus = { x = 0.5, y = 0.42 } }`. The mode is
`stretch`, `fill` or `whole` ([Picture shape](../design/surfaces.md#picture-shape)); without the line
the picture is stretched.

Corners go top left, top right, bottom right, bottom left, as parts of the projector's picture from
0 to 1. `lumap validate show.lumap.toml` says what is wrong with a file, and `lumap new` writes a
longer one to start from ([Command line](cli.md)). For a full two-projector blended example, see
[`examples/two-projector-demo.lumap.toml`](../../examples/two-projector-demo.lumap.toml) and
[Edge blending](../rig/edge-blending.md).
