---
updated: 2026-12-22
related: [notifications.md, pieces.md, ../reference/osc.md]
---
# Every banner and glow setting

What each setting of the Notifications banner and the Notifications glow does, and its name in the show file.

To put them up, see [Notifications on the wall](notifications.md). The addresses are under `/source/<id>/`, where
`<id>` is the banner's own name.

## Words

| Setting | In the file | What it does |
|---|---|---|
| *Scroll speed* | `speed` | How fast the words run |
| *Passes* | `passes` | How many times. Twice when not given |
| *Band aspect* | `wide` | How many times as wide as tall the place is. 4 when not given |
| *Text colour* | `color` | The colour of the words |
| *Banner style* | `style` | `rich` or `plain`. Rich has a dot for something new, the app's name in an outline, and a bold title |
| *Banner entrance* | `entrance` | `sweep`, `rise` or `none`. Under a second, on the first pass only |
| *Backing plate behind the words* | `plate` | A faint wash of the app's colour, so that the words read on a grey wall |
| *A colour for each app* | `app_colours` | Each app has its own colour, the same every time. Off, every app is amber |

A very long notification is cut to its first 200 letters of title and 1000 of message, with `...` where it
was cut.

## Pictures

A photo or a GIF that comes with a message travels at the head of its words, whole and in its own colours.

| Setting | In the file | What it does |
|---|---|---|
| *Show notification pictures* | `images` | Off, only the words are shown |
| *Picture brightness* | `image_peak` | The brightest a picture gets. 0.6 when not given |
| *Picture size* | `picture_scale` | How much of the band's height it fills. 0.92 when not given |
| *Frame notification pictures* | `frame` | A dark mat and a thin frame round it |
| *Frame colour* | `frame_harmony` | How the frame's colour goes with the picture: see below |
| *Words follow the frame colour* | `text_follows_frame` | The words take a lighter tint of the frame's colour |

| *Frame colour* | What you get |
|---|---|
| *Auto (from the picture)* | lumap picks one of the others to suit the picture |
| *Analogous* | A neighbour of the picture's main colour |
| *Complementary* | Its opposite |
| *Split complementary* | A colour beside the opposite |

## The glow

| Setting | In the file | What it does |
|---|---|---|
| *Glow brightness* | `peak` | The brightest it gets. 0.6 when not given |
| *Glow colour* | `color` | Its colour. The banner's amber when not given |

When something comes, the surface flashes twice, slower than three flashes a second. Then a warm light opens from its
middle, breathes for as long as the banner runs, and fades out. The glow keeps time with the show's banner by
itself.

## How it works

In the show file a banner is `"content": {"kind": "notifications"}` and a glow is `"content": {"kind": "notice_glow"}`.
Another program can send lumap a notification through `/api/notify`: see [Build on lumap](../developers/build-on-lumap.md#send-one-message). A program
that posts words you wrote yourself can say so with `"written": true`.

The words go to the wall, to your rules and, if you ask for that, to your own phone. They go nowhere else. Your phone gets
them whole, with a login code if there is one, but only through its full and room links.

## Related

- [Notifications on the wall](notifications.md)
- [OSC addresses](../reference/osc.md)
