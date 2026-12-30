---
updated: 2026-12-22
related: [film-kit.md, game-kit.md, ../reference/cli.md]
---
# The Shelf

How a thing gets onto the Shelf, the page of the website where people find things to add to lumap.

[The Shelf](https://tochi-mba.github.io/lumap/shelf/) is empty today: this page is the form
that the first things will take. Each thing is a folder in the repository, `shelf/<id>/`, and one
command makes the pages from those folders: the list, and a page for each thing at
`shelf/<id>/`. Nothing runs on a server.

## What is in the folder

| File | What it is |
|---|---|
| `thing.toml` | What the thing says about itself |
| `poster.jpg` | A still picture, 1280 by 720, at most 80 KB |
| `clip.mp4` | A short film without sound, at most 1.5 MB |
| the file named by `file` | What a person gets, at most 10 MB |

The folder's name is the thing's id: lower-case words joined by `-`. It is in the thing's address,
so it never changes. Anything else in the folder, such as what the film was made from, is left alone.
All things on the Shelf together may be at most 256 MB (pictures, films and download files).
Symbolic links anywhere in `shelf/` or `site/shelf/` are refused.

## thing.toml

<!-- check-docs: fragment -->
```toml
name = "Paper lanterns"
kind = "room-effect"
line = "Lanterns drift up your wall and gather round a lamp."
about = "Paper lanterns rise slowly from the floor. They like the light and stay near it."
alt = "Paper lanterns rising over a dark wall"
needs = ["lamps"]
without = { lamps = "The lanterns drift by themselves." }
uses = []
does = ["Gathers round a lamp"]
settings = ["Colour", "How many"]
heavy = false
flashes = false
made_by = "lumap"
licence = "CC0-1.0"
version = 1
needs_lumap = "0.16.0"
added = "2026-12-22"
file = "paper-lanterns.toml"
sha256 = "<the SHA-256 of that file, 64 letters and digits>"
```

| Key | What it says |
|---|---|
| `name` | The name on the card, at most 40 letters |
| `kind` | `look`, `room-effect`, `mask`, `wall-app`, `game`, `widget`, `tool`, `light`, `companion`, `media-treatment` or `show` |
| `line` | What it is, in one plain line of at most 120 letters |
| `about` | What it is in two or three plain sentences, at most 400 letters |
| `alt` | What the still picture shows, for people who cannot see it |
| `needs` | Any of `camera`, `scan`, `lamps` and `music`; an empty list when a projector is enough |
| `without` | For each of `needs`, what happens without it, in one line of at most 120 letters. Leave it out when `needs` is empty |
| `uses` | What it may use while it runs: any of `camera`, `microphone` and `time`, or an empty list. A thing that needs the camera uses it. `network` is refused for now |
| `heavy` | `true` when a slow computer has to run it smaller |
| `flashes` | `true` when it flashes; the card and the page then say so, and its film plays only when asked |
| `made_by` | Who made it |
| `licence` | `CC0-1.0`, `CC-BY-4.0` or `PolyForm-Noncommercial-1.0.0` |
| `version` | A whole number: 1, and one more each time the thing changes. It is not in quotes and has no point: `1`, not `"1.0"` |
| `changed` | What is new in this version, in one line. It has to be there from version 2 on |
| `needs_lumap` | The oldest lumap it works in, never newer than the one in this repository |
| `added` | The day it was first listed |
| `file` | The name of the file a person gets, in the same folder |
| `sha256` | The checksum of that file |

These may be left out:

| Key | What it says |
|---|---|
| `does` | What it does with what it needs, a list of lines of at most 120 letters |
| `settings` | What a person can change after adding it, a list of names of at most 40 letters |
| `still` | `true` when it does not move: it then has no `clip.mp4`, and its page shows the picture alone |
| `words` | More words to find it by, as a list; each at most 40 letters |
| `picked` | `true` when it goes first under Picked by us |
| `remix` | `true` when others may open and change it; the card and the page then link to its folder |
| `[film]` | How its still picture and film are made |

Every other key has to be there, and a key that is not listed here is refused.

All of it is shown as plain text: nothing in it becomes HTML or a link, and a line break, a tab or a
hidden text-direction or zero-width mark (`U+061C`, `U+200B`, `U+200E`, `U+200F`, `U+202A`-`U+202E`,
`U+2060`, `U+2066`-`U+2069`, `U+FEFF`) is refused. Letters in Arabic, Hebrew or Hindi, accents, emoji
joiners (`U+200D`) and non-joiners (`U+200C`) are allowed.

## The page of a thing

Its address, `shelf/<id>/`, never changes, also when the thing does. From the top it has the film
or the picture, the name, the kind, who made it, what was checked, the button for the file, three
steps, and then what `thing.toml` says. A warning stands before the film of a thing that flashes, and no film
starts by itself. Up to three others of the same kind, or with the same needs, are listed below.

## Take a thing down

Do not delete its folder: its page would be gone, and a link to it would find nothing. Leave only these
three keys in its `thing.toml`; the other files in the folder can go.

<!-- check-docs: fragment -->
```toml
name = "Paper lanterns"
removed = "2026-12-22"
why = "It flashed and did not say so."
```

It leaves the list and `index.json`, and its page says on what day it was removed and why.

## Make the pages

```sh
cargo xtask shelf
```

writes everything in `site/shelf/`; commit it with the thing. `cargo xtask check-shelf`, which is part
of `cargo xtask ci`, fails when a page is out of date or missing, and names everything that is wrong with
a thing: a missing picture, film or licence, a file over the size limit, a symbolic link, a checksum that does not fit, or a show that does
not open. It does not look inside the file of any other kind yet, so a person has to.

The button on a thing's page links to the file on the release with the tag `shelf` of this repository, under the
thing's id and version: `paper-lanterns-1.toml`. Put the file there before the page is published.
Make that release a pre-release. The website's download button and lumap's updater both take the
repository's latest release, and that has to stay lumap itself.

## index.json

`https://tochi-mba.github.io/lumap/shelf/index.json` is the same list for programs. It has
`version`, the version of its shape (1 today), and `things`, newest first. A thing has the keys of
`thing.toml` but `about`, `alt`, `changed`, `does`, `settings`, `still`, `uses`, `without` and
`[film]`; its `id`; the `size` of its file in bytes; and `page`, `poster`, `clip` and `file` as
whole addresses. One that does not move has no `clip`. New keys may be added without a new version,
so ignore the ones you do not know.
