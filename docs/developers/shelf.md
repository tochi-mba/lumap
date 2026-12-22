---
updated: 2026-12-22
related: [film-kit.md, game-kit.md, ../reference/cli.md]
---
# The Shelf

How a thing gets onto the Shelf, the page of the website where people find things to add to lumap.

[The Shelf](https://tochi-mba.github.io/lumap/shelf/) is empty today: this page is the form
that the first things will take. Each thing is a folder in the repository, `shelf/<id>/`, and one
command makes the page from those folders. Nothing runs on a server.

## What is in the folder

| File | What it is |
|---|---|
| `thing.toml` | What the thing says about itself |
| `poster.jpg` | A still picture, 1280 by 720, at most 80 KB |
| `clip.mp4` | A short film without sound, at most 1.5 MB |
| the file named by `file` | What a person gets |

The folder's name is the thing's id: lower-case words joined by `-`. It is in the thing's address,
so it never changes. Anything else in the folder, such as what the film was made from, is left alone.

## thing.toml

<!-- check-docs: fragment -->
```toml
name = "Paper lanterns"
kind = "room-effect"
line = "Lanterns drift up your wall and gather round a lamp."
alt = "Paper lanterns rising over a dark wall"
needs = ["lamps"]
heavy = false
flashes = false
made_by = "lumap"
licence = "CC0-1.0"
version = 1
needs_lumap = "0.17.0"
added = "2026-12-22"
file = "paper-lanterns.toml"
sha256 = "<the SHA-256 of that file, 64 letters and digits>"
```

| Key | What it says |
|---|---|
| `name` | The name on the card, at most 40 letters |
| `kind` | `look`, `room-effect`, `mask`, `wall-app`, `game`, `widget`, `tool`, `light`, `companion`, `media-treatment` or `show` |
| `line` | What it is, in one plain line of at most 120 letters |
| `alt` | What the still picture shows, for people who cannot see it |
| `needs` | Any of `camera`, `scan`, `lamps` and `music`; an empty list when a projector is enough |
| `heavy` | `true` when a slow computer has to run it smaller |
| `flashes` | `true` when it flashes; the card then says so and its film plays only when asked |
| `made_by` | Who made it |
| `licence` | `CC0-1.0`, `CC-BY-4.0` or `PolyForm-Noncommercial-1.0.0` |
| `version` | A whole number: 1, and one more each time the thing changes |
| `needs_lumap` | The oldest lumap it works in |
| `added` | The day it was first listed |
| `file` | The name of the file a person gets, in the same folder |
| `sha256` | The checksum of that file |

These may be left out:

| Key | What it says |
|---|---|
| `words` | More words to find it by, as a list; each at most 40 letters |
| `picked` | `true` when it goes first under Picked by us |
| `remix` | `true` when others may open and change it; the card then links to its folder |
| `[film]` | How its still picture and film are made |

Every other key has to be there, and a key that is not listed here is refused.

## Make the page

```sh
cargo xtask shelf
```

writes everything in `site/shelf/`; commit it with the thing. `cargo xtask check-shelf`, which is part
of `cargo xtask ci`, fails when the page is out of date, and names everything that is wrong with
a thing: a missing picture, film or licence, a checksum that does not fit, or a show that does
not open. It does not look inside the file of any other kind yet, so a person has to.

The card links to the file on the release with the tag `shelf` of this repository, under the
thing's id and version: `paper-lanterns-1.toml`. Put the file there before the page is published.
Make that release a pre-release. The website's download button and lumap's updater both take the
repository's latest release, and that has to stay lumap itself.

## index.json

`https://tochi-mba.github.io/lumap/shelf/index.json` is the same list for programs. It has
`version`, the version of its shape (1 today), and `things`, newest first. A thing has the keys of
`thing.toml` but `alt` and `[film]`, its `id`, the `size` of its file in bytes, and `poster`, `clip`
and `file` as whole addresses. New keys may be added without a new version, so ignore the ones you do
not know.
