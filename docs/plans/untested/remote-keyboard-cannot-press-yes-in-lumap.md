# remote-keyboard-cannot-press-yes-in-lumap: a phone's trackpad or keyboard cannot say yes in lumap's own window

**THE DANGEROUS KIND (who may approve what a program asks for).** Written by reading; **nothing here
has been compiled or run**, the tests included. It must not land until the commands below pass and
somebody who did not write it has read it.

lumap already knew when a phone's hands are on the computer: `Editor::look_for_phone_hands` reads the
injector's counters, and `web_page_ui::say_whose_hands` tells every control before any of them looks
at the frame's clicks. It held for a phone's own questions and for "this show asks". This change asks
the same thing at the controls that did not. No new rule, no new state in the session.

The rule: while anything a phone sent is waiting or was done within the last second, no yes counts,
whoever's it is.

- **Both kinds in one frame**: refused.
- **The phone presses, a person lets go** (or the other way round): refused, the phone's press is
  less than a second old, or is still held and its safety release is on its way.
- **The phone puts the keyboard on the button, a person presses Enter later**: a greyed button gives
  up the focus, so that Enter presses nothing.
- **The phone types "yes" in the talk box, a person presses Enter later**: the box remembers that a
  phone typed in it until it is empty. The yes is not sent, the box is emptied, the question waits.
- **What it costs the owner**: with the phone as a trackpad they wait a second and use the real
  mouse, or press Yes on the phone's own page. A phone that never stops sending keeps every yes on
  the computer greyed out; the two switches end that. No, Deny, Stop and Later always work.

## Files changed

- `crates/lumap-app/src/editor/web_page_ui.rs`: the two new sentences; "mouse" became "mouse or keyboard".
- `panels/steps/companion_tell_ui.rs`: **Yes, do it**, and a typed yes.
- `panels/assistant.rs`: **Approve**, **Allow photos & approve**.
- `panels/steps/controllers.rs`: **Allow** for a waiting phone; the words of the two switches.
- `panels/steps/record.rs`, `panels/show_mode.rs`, `record/app.rs`: **Record now**, **Record show**, the R key.
- `panels/settings.rs`, `panels/status_bar.rs`, `panels/dialogs.rs`: **Install and restart**, and the
  two answers that install in the question about unsaved changes.
- `ui_tests/remote_hands_tests.rs` (new), `ui_tests/mod.rs`, `ui_tests/web_page_tests.rs` (helpers shared).
- `docs/interactive/phone-remote.md`, `docs/design/screens.md`, `docs/developers/companion.md`, `CHANGELOG.md`.

Already held before this change, and not touched: "A phone asks" (open this link, use this window) and
"this show asks".

## Tests written (name, and the exact command that runs them)

`cargo nextest run -p lumap-app -E 'test(/remote_hands_tests/)'` (with `WGPU_BACKEND=vulkan`). The
phone's half goes over the remote's real socket (`/api/trackpad`, `/api/keyboard`); the click or key it
ends in is sent to the window by the test, because the helper that would move the mouse is a fake.
Each presses the real button, and each should fail without the change:

- `a_phones_click_is_no_yes_to_the_companion`
- `a_phone_cannot_leave_the_yes_under_the_next_enter`
- `a_yes_a_phone_typed_in_the_talk_box_is_no_yes_even_when_a_person_sends_it`
- `a_phones_click_does_not_approve_the_co_pilots_card` (both buttons)
- `a_phones_click_lets_no_other_phone_in`
- `a_phones_click_or_key_starts_no_recording` (both buttons and the key; a phone may still stop one)
- `a_phones_click_installs_no_update` (status bar, settings, the question about unsaved changes)

Then the whole of `cargo nextest run -p lumap-app`, clippy with `-D warnings`, and `cargo xtask docs`
(the `site/docs` pages are stale until then).

## To check by hand in the app

- Both switches on, a Full phone as trackpad, the companion waiting for a yes: move onto **Yes, do it**
  and tap. It is grey, and the line below the buttons says why. A second after the last move the
  real mouse presses it.
- Nothing jumps: the line comes below the buttons, so what is under it moves down, the buttons do not.
- The words fit in the companion's card and in the Co-Pilot's drawer.

## To check on the real rig

On Windows, with the real helper: a tap on the phone lands while the button is grey, not just before
it greys. The counter goes up when lumap asks for the click, before the helper makes it, so it should.

## Least sure of

- **The attack that is left**: a click made before lumap asked for it. Every click a phone makes
  is counted as waiting before the helper has it, so I found no such order, but only the real
  helper on Windows proves it.
- A second of show clock, at most 0.1 s a frame: if Windows holds an injected click back for longer
  than that after the helper said it was done, it would count. The existing questions lean on the same second.
- The sender reads no refusal: `/api/trackpad` answers 200 when the move is taken, before the click lands,
  and cannot know what is under it. The refusal is on the computer's screen, which is what the
  trackpad's user is looking at.
- The two buttons that ask nothing (Record, Install) say why only when the pointer rests on them;
  the R key says it on the status line.
- The line for the companion and the Co-Pilot says the phone's own page can answer. For lumap's own
  controls (storing a cue, a projector window) that page then says it needs a yes at the computer.
- Test details that lean on egui: `.focus()` on a greyed button, and one `Install and restart` on screen
  until the settings open.

## Left on the to-do

- `lab-cannot-press-yes-for-a-person`: the lab's own clicks (`lumap --lab`) still press these.
- `remote-hands-open-no-other-door`: switches and invitations that are no answer to a question, but
  give something away, still take a phone's click.

## Second reading 2026-12-22

By somebody who did not write it. Read, not compiled or run.

**The time rule, as the code has it.** It starts when lumap queues the phone's move or key (counted before
the helper has it) and is looked at after the frame's events are in hand. It ends one second after the
helper said it was done. That second is show clock, at most 0.1 s a frame, so a 2 s hitch takes 0.1 s
off it: a click that came before or during the hitch meets a grey button.

- **The pointer a phone leaves on a yes**: the computer has one pointer, and a person's press made without
  moving the mouse did approve a second later. **Fixed**: the first press after a phone's hands, with no
  move of the pointer since, counts as the phone's and starts the second again
  (`Editor::pointer_used_here`). A second is longer than the 0.8 s egui allows a click, so holding the
  button does not get past it. Cost to the owner: that one press.
- **The focus a phone leaves on a yes**: a greyed button gives up the focus in egui 0.37
  (`Context::create_widget`, `Memory::ignore_focus`), and Tab passes it by, so Enter or Space later needs
  a focus put there by this computer's own input. The lead's rule holds as written; no change.
- **Press by one, release by the other**: a press on a greyed button is no candidate for a click, and a
  release on one is none either. **Both in one frame**: grey. Touch and pen come as a move and a press,
  so they are a person's. A screen reader's click is a person's; the remote cannot send one.
- **The lab** presses all of them: `lab-cannot-press-yes-for-a-person` is now priority 1 and names each.

**Fixed as well**, with `refuse_all_but_a_person` (which refuses the lab too): a phone's hands could turn on
**Let phones move the pointer** and **Allow remote keyboard**, make an invite link or a PIN, show the PIN,
and turn off beam dimming, the quiet hours or tonight's quiet. What is still open is listed with its worst
case in `remote-hands-open-no-other-door`, now priority 1. There is no switch for a flash limit yet.

**Tests added**: `a_press_where_a_phone_left_the_pointer_is_no_yes`, `a_phone_gives_itself_and_others_nothing_more`.
No test covers **Hold to show PIN**, beam dimming and the quiet hours against a phone's hands.

**Not decided by reading**: whether Windows sends lumap a move of its own when nothing moved (it would give the
pointer back to the person early). The phone's page does not say, on its trackpad, why Yes is grey.

For the lane, first: `cargo clippy -p lumap-app --all-targets -- -D warnings`, then
`cargo nextest run -p lumap-app -E 'test(/remote_hands_tests/) + test(/web_page_tests/) + test(/quiet_tests/) + test(/beam_tests/) + test(/invite_links/) + test(/smart_home_calls_tests/)'`
and `cargo nextest run -p lumap-session -E 'test(/window_remote/)'`.
Most likely to fail to compile: the closures over `ann` and the `switches` array in
`ui_tests/remote_hands_tests.rs`; the `greyed` closure in `panels/dialogs.rs`; the event closure in
`web_page_ui::say_whose_hands`.

## Last reading 2026-12-22

**STOP, by the lead's rule for a late click.** Read, not compiled or run. The rule set for this reading: if an
injected click that comes more than a second after the helper said it was done would approve, stop. It can.

**What the code does with one that comes late.** Nothing marks an event as injected.
- A late click alone is refused, once: it is a press with no move before it.
- A late move and then a late click approve: the move is taken for a person's and clears the mark.
- A late click approves as well when a person has moved the mouse since the second ended.
- Late keys approve: the mark is about the pointer only, so a late "yes" and Enter in the talk box, or a late
  Tab and Space, count as a person's.
- Where: `web_page_ui::say_whose_hands` (`moved` is any `PointerMoved`), `Editor::pointer_used_here`
  (`if !w.left_by_a_phone || w.phone_hands > 0.0`, then `left_by_a_phone = false`), and
  `tick_window_remote` (`w.phone_hands - passed`).

**No order was found that brings one late.** The move or key is counted before it is queued; the helper answers
after `SendInput` has returned; the second then takes at least ten frames, each of which reads the window's
events. A helper ended for silence fails its line only when its process has gone. So it needs Windows to hold
an event back for ten frames. To lift the stop: measure on the rig how long after the helper's answer the event
is in the window, or the lead accepts it. The questions that shipped before lean on the same second, and
without this change such a click approves at any time, so landing it is no step back.

**The mark (`left_by_a_phone`).** Set by anything of a phone's that waits or is done: moves, keys, a worked
window. Nothing clears it while the second runs. After that any `PointerMoved` clears it, or one press.
- The remote cannot clear it itself: its own move, key or a second phone's sets it and starts the second again;
  time and the window's focus do nothing to it. winit drops a Windows move to the place the pointer already
  has; a window that moves under a still pointer does count as a move. That alone gives no yes: it takes a
  person's press.
- Cost to the owner: one press, never two. A move made during the second is not remembered, so somebody who
  moved then and waited pays it too, and so does somebody after a phone that only typed.
- Touch and pen: none. egui-winit sends a move and the press together, and the move clears the mark first.
- Enter and Space on a button this computer's own Tab focused work as before.
- What a person is told: the grey button and the line below it (companion, Co-Pilot, Allow), the words where the
  pointer rests (Record, Install), or the status line (the switches, the invite link and the PIN).

**Changed** (no behaviour): `WindowRemote` has four bools with the new one, which clippy pedantic refuses
(`struct_excessive_bools`), so it has the `allow` other structs here have; the comment on the mark; the guide's
sentence on moving the mouse says when a move counts.

**Can wait** (noted on `remote-hands-open-no-other-door`): a phone that keeps a press held gets
**Hold to show PIN** to show it after a second.

**When `only-a-person-lets-a-phone-in` (ec0ce5d5) meets this branch**: `pending_phone_rows` in
`panels/steps/controllers.rs`. Keep both: the greyed button here, and its `refuse_all_but_a_person` on the
click, which refuses the lab too. Its test `a_phone_that_has_the_pointer_lets_no_phone_in` expects the status line
after a press on **Allow**, which a greyed button never sets: that assertion must change to the line below.

Tests read: each fails without what it guards. `node --test tests/remote/*.mjs`: 228 pass, 0 fail.
