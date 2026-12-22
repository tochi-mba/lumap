# A program's alert cannot leave the camera open to overheard talk

Written 2026-12-22, not built or run. **It guards consent: it needs a second reader and a built,
passing test run before it lands.** It stands on `companion-view-waits-for-a-person`.

The finding is true. `POST /api/companion/say` with the mood `alert` reaches `ask_you` in
`apply_companion_command`; `sync_question_and_face` sees the new question and opens the 6 s
follow-up window; `decide_utterance` passes on any speech in it, before it looks at the name or the
button; `drain_mic_events` sent it as `TellFrom::Speech`, so as `CompanionAsker::Voice`, which
`is_a_known_person` took for a person. The 30 s then opened. In hold-to-talk mode too, with nobody
holding the button. A program's own `/api/companion/tell` that makes lumap ask "Which one?" opens
the same window.

Now a voice alone opens nothing. The microphone opens the camera view itself, for words that say
the companion's name, that follow the name said alone within 6 s, or that were said while the talk
button was held in hold-to-talk mode. A name with nothing to say in it (`***`), which lets all talk
through, does not count as said.

An answer without the name to a question lumap itself asked opens nothing either: lumap does not
know whose words led to the question. The person says the name, holds the button or types.

## Files changed

- `crates/lumap-session/src/state/companion_mic.rs`: `meant_for_companion`, `named_until_s`.
- `crates/lumap-session/src/state/companion_view.rs`: a voice alone is not a known person;
  `open_camera_view_for_an_ask`.
- `crates/lumap-session/src/state/companion_view_tests.rs`: tests.
- `docs/rig/camera.md`, `docs/developers/companion.md` (run `cargo xtask docs` for the site).
- `todo/a-programs-question-does-not-open-the-microphone.md`: what is left open, below.

## Tests written

`cargo nextest run -p lumap-session companion_view companion_mic`

Each drives a real remote over HTTP, `poll_remote` and `poll_companion_mic` with the fake ears.

- `talk_overheard_after_a_programs_alert_opens_no_camera_view`: both microphone modes, over HTTP
  and MCP; then a typed ask opens it.
- `overheard_talk_does_not_make_a_persons_ask_last_longer`
- `a_name_said_before_an_alert_does_not_cover_talk_after_its_own_six_seconds`
- `a_name_that_cannot_be_said_opens_no_camera_view`
- `speech_meant_for_the_companion_opens_the_camera_view_even_after_an_alert`: a guard; it passes
  without the change too. It fails if a voice is simply shut out.
- `only_words_a_known_person_sent_to_an_outside_ai_open_the_camera_view`: existing. It said that a
  bare `TellFrom::Speech` opens the view; that was the hole, so it now says that it does not.

## To check by hand in the app

- Live camera view, a program polling: hold the talk button and ask; a picture. Have the program
  post an `alert`, talk without the button; 503.

## To check on the real rig

- With the real ears: "Nova, what do you see?" is heard with the name in it. If the recogniser
  misspells the name, the words may still go through in a follow-up window but open no camera.

## Least sure of

- The controller's Share button counts as the talk button. `set_pads` is given the controllers of
  this computer only; a program that makes a virtual controller there could press it.
- A loudspeaker that says the companion's name counts as a voice, as everywhere else in lumap.
- Words with no sound times from the helper are taken as said when they arrive, so the button
  held at that moment covers them. This was so before.

## Left on the to-do

Nothing of this one. Overheard words still go to the program after its alert; only the picture is
kept back: `todo/a-programs-question-does-not-open-the-microphone.md`.

## Changelog line

Security: talk the microphone overhears after a program makes the companion ask something no longer lets the live camera's picture leave; a voice has to say the companion's name or hold the talk button.
