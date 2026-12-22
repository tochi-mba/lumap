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
  held at that moment covers them. This was so before. (Their name no longer counts: second reading.)

## Left on the to-do

Nothing of this one. Overheard words still go to the program after its alert; only the picture is
kept back: `todo/a-programs-question-does-not-open-the-microphone.md`.

## Changelog line

Security: talk the microphone overhears after a program makes the companion ask something no longer lets the live camera's picture leave; a voice has to say the companion's name or hold the talk button.

## Second reading

Read 2026-12-22 as an attacker would, not built or run. Every changed line was checked against the
source it names, and the tests' times by hand. rustfmt and `todo.py check` are clean; no file is
over 1000 lines.

One hole was left and is closed here, **with new behaviour that must be read once more**. A program
chooses what the companion says aloud (`/api/companion/say` with `speak: true`). lumap is deaf to its
own voice by the time of the sound, but a helper that sends bare text (a plain `LUMAP_STT_CMD`) gives
no time. Its words are then taken as said when they arrive, which is after the 0.3 s tail. So
"Nova, what do you see?", said by the companion itself, came back as a person naming it. Now the name,
in the words or alone before them, opens the camera view only when the words carry their sound's
time (`timed` in `drain_mic_events`). The talk button works as before. Such words still reach the
program. Test: `a_name_heard_without_its_sound_time_opens_no_camera_view`. The cost: with such a
helper a person holds the button or types.

Who can open the view (`camera_view_until` is set in `open_camera_view_for_an_ask` only, called from
two places, each only when the words went to an outside AI):

| Way | Who can cause it |
|---|---|
| Typed in lumap (`TellFrom::Lumap`) | A person here. Also a program that types for them: `/lab/ui` (this computer, lab token), or `/api/keyboard` once the owner allowed the remote keyboard and lumap has the focus. As before. |
| `/api/companion/tell` with a remembered phone | Whoever holds that phone's own token. A plain Full or Room token does not name a phone. As before. |
| The name in the words, or alone up to 6 s before | A voice in the room, or a loudspeaker. A program's own `say`: no longer. A web page with sound needs a person's yes at the computer first; casts are silent. |
| Talk button or F8 | A person here, or `/lab/ui`. `/api/keyboard` has no F8 key. |
| Controller's Share | A controller of this computer. The DS4Windows socket is on 127.0.0.1 and does not check the sender, so a program running here could forge one. No phone or network pad reaches `set_pads`. |
| Bare speech, guest, MCP, unpaired token, Co-Pilot, `/api/keyboard` to the companion, OSC, MIDI, rules, hand signs | Nobody: none of them opens it. |

The name: whole words, any case, punctuation at the ends ignored, in the first three words; never
part of a word. An empty name falls back to the wake word, then "Companion". Only lumap's own box and
the lab can rename it (or a show file that is opened); no remote route, OSC address or MCP tool can.
A name that is a common word ("the") makes ordinary talk count.

The 6 s after the name alone start only at `OpenFollowUp`, so a program's question neither starts nor
extends them. The clock is `Instant`; the test clock is set in tests only.

The changed assertion is the hole itself. No other existing test was edited.

The new to-do is true to the code. A program can still have overheard words sent to it.

Not confirmed: the time of the words is only as good as the helper's `open` line. If it has no `at_s`,
or is read late because the frame stood still, the deaf time is off by as much.

Verdict: ready for the lane, with doubts (built and tested before it lands; the `timed` rule was written in this reading and needs its own reader; a program running on this computer can still pose as a person through the lab, a forged controller or a loudspeaker)

## Third reading (the lead, who wrote none of it; no behaviour added)

Read `495d8bb5` line by line, because the second reader had to write behaviour here.

- `meant_for_companion` gains `timed`; the name in the words, or the name said alone just
  before, counts only when the words carry a sound time. The talk button is as it was.
- The six-second window is only opened by a timed name, and only used by timed words, so an
  untimed name cannot open it for later timed talk, nor the reverse.
- Seven parameters with `&self`: at clippy's limit, not over it.
- Nothing else changed in behaviour; the honest path (a person, a helper that sends times, the
  name in the words) still reaches `Emit` and is counted.

Not confirmed by reading: that a helper's times cannot be late enough for lumap's own voice to
fall outside the deaf window. That is the first thing to try on the rig.

Verdict: ready for the lane, with doubts (helper times arriving late; a program on this computer
can still reach the lab or the loudspeaker, as before this change)
