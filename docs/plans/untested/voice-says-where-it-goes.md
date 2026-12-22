# voice-says-where-it-goes: Hold to talk says where the voice goes, in the page

Most of the to-do was done already (on-device recognition asked for, a `confirm` box before the
first use elsewhere). This is the rest of it. Page only: no Rust line changed.

Decided: the answer lasts for this visit and is not remembered, so nothing has to be taken back.
A no takes **Hold to talk** away until the page is opened again. The to-do's sentence said "This
browser sends"; it says "may send", because the page cannot know that it does.

## Files changed

- `crates/lumap-control/assets/remote-ask.js`, `remote.html`
- `tests/remote/remote-ask.test.mjs`, `tests/remote/harness.mjs` (`speech: 'local'`; the switch now
  stands on the prototype, where browsers have it)
- `docs/interactive/phone-remote.md`, `docs/reference/troubleshooting.md`, `docs/ordinary-names.txt`, `tryout/remote-phones-stay-awake-and-talk.md`,
  `CHANGELOG.md`

## Tests written (name, and the exact command that runs them)

`node --test tests/remote/*.test.mjs` (ran 2026-12-22: `# tests 227`, `# pass 227`, `# fail 0`)

- `I will type puts the question and the button away for this visit, and nothing ever listens`
- `a browser that can keeps the voice on the phone, says so and has nothing to ask`
- changed: `hold to talk fills the box and never sends by itself` and `voice explains network...`
  (they pinned the `confirm` box, which is the fault). `voice stays off when the browser cannot
  promise local processing and consent is declined` became the first test above.

`cargo xtask docs` (`site/docs` is stale until then), then `cargo xtask check-site-docs`.

## To check by hand in the app

- The Ask tab on a phone, secure page: the line or the question, both buttons, a screen reader.

## To check on the real rig

- Android Chrome and iPhone Safari: which of the two each shows. With the on-device switch and no
  language pack, the first word should bring up the question.

## Least sure of

- A browser that has `processLocally` but reports a missing language with another error than
  `language-not-supported`: the person then gets a toast, never a silent change of where it goes.
- `role="status"` on words that appear with their box: some screen readers may not speak them by
  themselves. They are read on the way to the buttons.

## Left on the to-do

Nothing but the checks above.
