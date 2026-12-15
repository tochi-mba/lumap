---
id: docs-links-3-links-made-by-the-generator
title: Keyword links 3 of 7: cargo xtask docs turns the first mention of every term into a link
status: open
priority: 1
area: docs
files: [xtask/src/site_docs/markdown.rs, xtask/src/site_docs/mod.rs, xtask/src/site_docs/tests.rs, site/docs.css, docs/STYLE.md]
depends: [docs-links-2-one-term-list]
added: 2026-12-15
---
The owner's wish (2026-12-15): as on Wikipedia, a reader who does not know a word, for example
"Light Bridge", clicks it and comes to the place that explains it; "literally all keywords; the
docs must be perfect". Found by reading every page of `docs/nav.json`, What's new and the landing
page, and every name on the app's screens.

What is wrong: of 798 places where a page uses a name or a trade word (counted once per page and
term, not on the term's own page, ordinary words left out), 31 have a link. Not one term is
linked on every page that uses it.

Why the generator and not by hand: 90 pages change every week, and nobody would remember 200 words
on each. The generator does it the same way everywhere, a new page gets its links for nothing, and
a moved page is mended in one line of `docs/terms.json`. The Markdown stays clean for GitHub.

What to do, in the event writer of `xtask/src/site_docs/markdown.rs`:
1. In each `##` section (and in the part before the first one), the first mention of each N and W
   term becomes `<a class="term" href="...">the words as written</a>`. A section, not the page:
   people land in the middle of a page from the search. A table is part of its section. By the
   audit's count this makes about 970 links at most, 11 on a page.
2. The longest name wins ("blend gamma" before "gamma"), a word is used once, whole words only,
   "cues" counts for "cue", and text broken over two lines still matches.
3. Never in: a heading, code, `kbd`, a code block, an existing link, a picture's alt text, a table
   head, the "On this page" list, "Related pages", the page a term goes to (for a term that goes to
   a heading: not inside that section; elsewhere on that page it is linked), or a bold or italic
   name inside a numbered step (there it is the button to press, and a link would pull the reader
   off the step). Outside steps a bold or italic name is linked, inside its emphasis.
4. If the writer already linked a term in that section, the generator does not link it again.
5. The glossary is linked like any page, except an entry's own name within its entry.
6. The search index (`site/search.json`) keeps plain text.
7. At most one link per 25 words of a paragraph: when more terms meet, names (N) go first, then
   the order of the text. A row of names in one sentence is a list, not a hundred links.

How it looks (`site/docs.css`): the colour of the text around it, a dotted underline in `--muted`
3px below; solid and `--signal` on hover and keyboard focus. Ordinary links keep their solid line,
so a reader can tell "what is this word" from "go there". Only palette variables, so it also works
if docs-site-light-reading-theme turns the colours over. On paper: no line, and no address printed
after it (the print block adds " (address)" to every link: leave `.term` out).

Edge cases: "Design" and "Perform" are also words that start sentences: H. "GO" only in capitals.
"Companion" alone is the AI Companion, not Bitfocus Companion: name that one in full. "OSC
addresses" beats "OSC". "corner-pin" counts for "corner pin". A term inside a quoted message of the
app in troubleshooting.md stays plain when the whole message is one italic phrase.

Done when: tests in `xtask/src/site_docs/tests.rs` cover each rule above with a small page of their
own; "Light Bridge" on rig/scan.md, rig/controllers.md and ambient/controller-lamps.md leads to
ambient/room-lamp.html#light-bridge; all pages are rebuilt and committed; `check-site-docs` passes.
