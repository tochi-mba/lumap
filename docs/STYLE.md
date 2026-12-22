# How to write a lumap docs page

This page is for anyone who writes or changes a page in `docs/`, the README or the site. It says
what kinds of page there are, the shape of each, the words to use, and what does not belong on
a page for users. The meaning of each word is in the [glossary](reference/glossary.md).
How a page gets onto the website is in [CONTRIBUTING.md](../CONTRIBUTING.md#the-docs).

## Four kinds of page

A page is one kind. When a page tries to be two, split it.

| Kind | It is for | Example title |
|---|---|---|
| Tutorial | Learning by doing one thing from start to finish | "Your first show on one projector" |
| How-to | One task, for someone who knows what they want | "Blend two projectors" |
| Explanation | How something works and why | "How the room scan reads the wall" |
| Reference | Tables and lists to look things up in | "Keyboard shortcuts", "OSC addresses" |

### Tutorial

1. Title: what you will make ("Your first show on one projector").
2. One sentence saying what you will have at the end, and how long it takes.
3. **Before you start**: what you need (a projector, a camera, a song), with links.
4. Numbered steps, one action each. Say what the reader should see after each step that changes
   the screen or the wall.
5. **What you made**, with a picture, and where to go next.

### How-to

1. Title: the task, as a verb ("Blend two projectors").
2. One sentence saying what you will have at the end.
3. **Before you start**: what must already be true, with links ("Two projectors in Rig, each on
   its display").
4. Numbered steps, one action each, about nine at most. More than that is two tasks.
5. **You should see**, with a picture.
6. **If it goes wrong**: links to the entries in [Troubleshooting](reference/troubleshooting.md).
7. **Related**: two to five links.

### Explanation

1. Title: the thing explained ("How the room scan reads the wall").
2. A short paragraph saying why it matters to the person running the show.
3. Sections that each answer one question. Pictures and diagrams over long paragraphs.
4. **Related**: the how-to pages that use it.

### Reference

1. Title: what is listed ("Keyboard shortcuts").
2. One sentence saying where the list comes from (for keys: the app's own list, `?` in the app).
3. Tables, grouped the way the app groups them. No prose between rows.
4. Where a list is generated from the code, say so, and change the code, not the page.

## Words

- Write to "you". Short sentences. The reader's task first, then the detail.
- Name things the way the screen does. Interface names are in **bold**, spelled and capitalised
  exactly as on screen: **Go live**, **Suggest blends**, **Use every display**.
  `cargo xtask check-docs` fails when a bold or italic name is in no string of the code.
- A menu path is written with `>`: **Menu > Settings... > Updates**.
- Keys go in backticks, spelled as the app's own list spells them (`SHORTCUTS` in
  `crates/lumap-app/src/editor/panels/widgets.rs`, shown in the app with `?`): `Ctrl+K`,
  `Alt+[`, `Space`, `F10`. Write a range with a hyphen: `1-5`.
- OSC addresses, file names, commands, settings in the project file and anything typed go in
  backticks: `/cue/go`, `show.lumap.toml`, `lumap validate`.
- In the app red (the theme's live colour) on a button means one thing: this removes something or
  stops the show. Elsewhere it marks show mode, recording and learning. A warning, a failure or a
  piece of news has no colour of its own; it has an icon and says so in words. Do not write "the red message" or "turns amber": say what the words or the icon are.
- Four verbs take things away: "Delete" for a thing in the show, "Remove" for taking something off
  a list, "Clear" for emptying, "Forget" for something lumap remembered.
- British spelling, as the app has it: colour, centre, licence (the noun).
- ASCII punctuation in Markdown: straight quotes, `...` for an ellipsis, `-` or `:` instead of a
  dash. The app's own labels keep their characters (**Save as...** on screen may be written
  either way: the check reads both).
- Numbers: digits for anything the reader sets or counts on screen (`25 %`, 3 seconds);
  a count of the app's things must match the code (`check-docs` checks looks, tabs, widgets,
  clock faces, style packs and more).

## Callouts

Start a paragraph with one of these, in bold, and use each for its purpose only:

- **Note:** something the reader would otherwise miss.
- **Tip:** a faster or better way.
- **Warning:** something that can hurt a show or a person. Never hide one in a table cell. The
  strobe's seizure warning, a projector that can fall, a show that goes dark are warnings.
- **Studio only:** the control is open by itself only in Studio (see
  [Starter and Studio](workspaces.md#starter-and-studio)); in Starter it is folded.

## Pictures

- At least one picture per screenful on a page for users: the screen the steps happen on, or
  the wall the reader should see.
- Use the named screenshots of the five workspaces once they exist; never a picture of an older
  app.
- Alt text says what the picture shows ("The Rig workspace with two projector cards"), never the
  file name.

## What does not belong on a page for users

Crate and module names, HID report ids, endpoint lists, internal timings, how a cache works.
They go under a "How it works" heading at the end of the page, or in the developer pages
([lab.md](developers/lab.md), [companion.md](developers/companion.md), [game-kit.md](developers/game-kit.md)).

## Length

A page for users over about 1,200 words is two pages. Split it by task.

## Words that get a link by themselves

`docs/terms.json` has every word that lumap uses in a way of its own. `cargo xtask docs` makes the
glossary from it and links the first mention of each in a section to the page that explains it, so
write the word and leave the link out. At most one link comes to 25 words.

- **A new name** gets its sentence on the page it belongs to and a line in `docs/terms.json`: `name`,
  `also` (other spellings), `goes_to` (the page and heading), `group`, and `says` (one or two plain
  sentences, 45 words at most: people read it in a small box).
- **`search`** has what people type and no page says ("beamer" for a projector): the docs search finds
  the term by it.
- **`how`** says which mentions count: `N` a name, only with these capitals; `W` a word in any
  capitals, also its plural; `H` an ordinary word too (window, look), which is never linked by
  itself. Link it by hand to `../reference/glossary.md#window` where a reader needs it.
- **A changed name** is one changed line there. Never write `docs/reference/glossary.md` by hand, but
  for its first lines.

## The word list

One word for each thing. Use the word in the first column. The words in the last column are not
used in prose; where they are allowed (an address, the project file, a quoted label) the column
says so. `cargo xtask check-docs` fails on the ones marked "checked".

| Say | Meaning | Do not say |
|---|---|---|
| projector | One output window and the projector it fills | "output" in prose (it stays in addresses such as `/output/<id>/...`, the project file's `[[outputs]]`, and where a label says it); "display" for a projector |
| display | A screen or projector as the computer sees it (Display 2) | |
| workspace | Rig, Design, Ambient, Interactive or Perform | "step", "step 4", "the Show step", "the Setup step", "four steps" (checked) |
| Rig, Design, Ambient, Interactive, Perform | The five workspaces, always capitalised | "Setup", "Map", "Content" or "Show" as places in the app (checked as "the Setup step" and so on) |
| Library | Design's tab of things to put on a surface | "Content Library", "Widgets library" (checked) |
| surface | One shape on a projector that shows content | "quad", "layer" in prose (Layers is the list's name) |
| content | What a surface shows: a look, a picture, a film, a widget | "source" in prose (it stays in the project file's `[[sources]]` and `/source/<id>/...`); "media" except for files you add |
| look | A ready-made animated picture from the Library | "generator", "pattern" or "scene" for a look (they name kinds of look, see the glossary) |
| mask | A shape that hides part of a surface; it is a cut-out or a window | "shape" for a mask (except in a quoted label) |
| cut-out, window | The two kinds of mask: hides what is inside, shows only what is inside | "hole" |
| cue | A stored look of the whole show that GO fades to | "scene" for a cue |
| GO | The button and `Space`, always in capitals | "Go" for the button |
| show mode | The locked state after **Go live** | "Show Mode", "live mode" (checked: "Show Mode") |
| Go live | The button that checks the show and enters show mode | |
| LIVE LOCK | The bar across the top in show mode | |
| room spot | A saved room calibration you can bring back | "mapping file" in prose (the file is a `.lumap-map.toml`) |
| scan | Calibrating projectors through the camera | "room scan" and "Quick Scan" only when quoting a label |
| phone remote | The page a phone opens from the QR code | "Phone Remote" capitalised in prose, "companion app" |
