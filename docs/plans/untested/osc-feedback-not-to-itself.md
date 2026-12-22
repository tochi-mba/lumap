# osc-feedback-not-to-itself: lumap's own OSC port is refused as the place to send changes to

**The dangerous kind: it is about OSC on the network. Written by reading; nothing was compiled or
run. A second agent reads it, then it is built and tested, before it lands.**

The fault, by reading: `set_feedback` opened any address. With OSC on 9000 and changes sent to
`127.0.0.1:9000`, each value came back, was applied by `handle_control` and was sent again, once a
frame for ever.

## Files changed

- `crates/lumap-control/src/feedback.rs`: `comes_back`, and `OscFeedback::keep_off` and `held_back`.
  Every sender ends in `send_message`, which is where nothing goes out to lumap's own port.
- `crates/lumap-session/src/state/osc_feedback.rs` (new): `set_feedback`, moved out of `control.rs`;
  the look-up of a name on a thread; the refusal in words.
- `crates/lumap-session/src/state/control.rs`: tells the sender when OSC starts, stops or moves;
  carries a look-up over to the next show. `state/mod.rs`: one field, one module.
- `crates/lumap-app/src/editor/frame.rs`, `frame_actions.rs`: take the look-up's answer and remember
  a name only once it is in force. `panels/steps/controllers.rs`: the lines under the field.
- `crates/lumap-app/src/editor/ui_tests/osc_feedback_tests.rs` (new).
- `docs/perform/control.md`, `CHANGELOG.md`. To make again: `cargo xtask docs` (`site/docs`).

## Tests written (name, and the exact command that runs them)

- `every_spelling_of_this_computer_comes_back_on_lumaps_own_port_only` and
  `nothing_is_sent_to_lumaps_own_port_and_sending_goes_on_when_it_is_no_longer`:
  `cargo nextest run -p lumap-control --all-features -E 'test(/feedback/)'`. Without the change there
  is no such check, and the second receives a packet.
- `lumaps_own_port_is_refused_and_the_old_target_stays`,
  `a_name_is_looked_up_beside_the_frame_and_refused_when_it_is_this_computer`,
  `osc_started_on_the_targets_port_later_hears_nothing_of_itself` (without the change the listener
  hears `/show/master`), `what_is_typed_is_read_without_asking_the_network`:
  `cargo nextest run -p lumap-session --all-features -E 'test(/feedback|osc/)'`
- `lumaps_own_port_is_refused_where_it_is_typed_and_the_old_target_stays`:
  `cargo nextest run -p lumap-app --all-features -E 'test(/osc_feedback|control_section|settings_open_controllers/)'`

`cargo clippy -p lumap-control -p lumap-session -p lumap-app --all-features --all-targets -- -D warnings`

## To check by hand in the app

- OSC on 9000, type `localhost:9000`, `127.0.0.1:9000` and this computer's own address: the line is
  there before the button is pressed. `127.0.0.1:9001` is taken.
- Type this computer's name with `:9000`: "Looking for ...", then the refusal. The picture does not stop.
- Send to `127.0.0.1:9000` with OSC off, then start OSC on 9000: the card says nothing is sent.

## To check on the real rig

- On Windows: this computer's Wi-Fi address and a VPN's are refused, and another computer on port 9000
  is not. No firewall question appears when the line is checked.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

- **How "this computer" is asked.** Not from the list in `platform.rs`: that runs a system tool, knows
  IPv4 only, drops some addresses and can be old. A socket is opened on the address instead, which the
  system allows only for its own. A Linux machine set to allow foreign addresses
  (`ip_nonlocal_bind`) would refuse another computer on the same port number. Not tried on Windows.
- The check is asked again at most every 250 ms while sending, so an address that becomes this
  computer's can loop for that long.
- Not caught: a router that sends its outside address back in, and a second program that forwards
  what lumap sends back to it.
- A name keeps the address found when it was set, as before.
- With OSC off lumap has no port, so its remembered one is accepted; starting OSC then holds sending
  back rather than refusing to start.
- The external game's OSC sender (`live_camera.rs`) uses `OscFeedback` too and is not checked: the
  to-do is about feedback.
- The 300 ms bound in the look-up test on a very busy machine. The `Cell` in `OscFeedback` makes it
  not `Sync`; `Editor` holds receivers already, so I took it that nothing shares one between threads.

## Left on the to-do

Nothing of the loop. The empty hook secret, described there too, belongs to
`secrets-leave-the-show-file-and-the-rules-panel`.

## Second reading 2026-12-22

Read, not built. The lead's decisions, applied:

- Only `AddrNotAvailable` means another computer (`whose`). Any other failure is `ComesBack::Unknown`:
  refused on lumap's own port, in words that say it could not be checked and to use another port.
- The card keeps its answer until the text or lumap's port changes, or for 250 ms, as sending does.
- `255.255.255.255` is refused on lumap's own port, as multicast was. A network's own broadcast address
  (`192.168.1.255`) is refused where the system lets a socket open on it (Linux). On Windows it is
  probably not refused, but sending there fails anyway: lumap never asks for the right to broadcast.

Also fixed: sending that stops by itself later is said once on the status line, not only on the card;
`localhost.` is read as `localhost`; pressing the button again while the same name is looked up starts
no second thread.

Read and right: a name with several addresses is sent to the first only, and that one is checked; the
address found is kept, and whether it is this computer's is asked again at most every 250 ms while
sending and while the card is drawn; `[::1]`, this computer's IPv6 addresses and `::ffff:` spellings;
`2130706433` and `127.000.000.001` are looked up like a name and refused after it (not while typing);
another lumap or app on another port works; a thread still looking when lumap closes ends with it, and
an answer for a destination that was replaced is dropped with its channel. Other names pressed one
after another each start a thread, which ends when the system gives up on the name.

Stricter than needed: `[::1]` on lumap's port is refused while lumap listens on IPv4 only. An IPv6
address on the local link without its network (`fe80::1` with no `%`) cannot be checked, so it is
refused on lumap's own port.

For the lane, first: `cargo check -p lumap-control -p lumap-session -p lumap-app --all-features --all-targets`,
then `cargo nextest run -p lumap-control -p lumap-session --all-features -E 'test(/feedback/)'`. Most
likely not to compile: `keep_feedback_off_own_port` (the closure over `feedback`), `feedback_blocked`
(`RefCell` in `Aim`), `whose` in the tests. Most likely to fail:
`numbers_only_the_system_reads_as_this_computer_are_refused_once_looked_up` where the system reads
those numbers differently.

## Last reading 2026-12-22

**READY for the lane** (read, not built). Changed, no behaviour: a test in `feedback.rs` wrote
`std::time::Duration` where `Duration` is imported now, which `unused_qualifications` refuses with
`-D warnings`.

Can a change still reach lumap's own port on this computer? By spelling: no way found. Every sender ends
in `send_message`, which asks about the address itself, IPv6 and `::ffff:` included. A name is looked up
once, checked when it is found, and never looked up again. By timing: only as written above, for at most
250 ms after the target's address becomes this computer's. When lumap's own port changes the kept answer
is dropped at once (`keep_off`).

Can a far target on another port be refused? No: `comes_back` answers `No` before it asks the system
whenever the port is not lumap's own. On the same port number a far one is refused only where the system
gives another error than `AddrNotAvailable`: an IPv6 target on a computer without IPv6, `fe80::1` without
its network, or Linux with `ip_nonlocal_bind`.

Can wait: the game's OSC sender in `live_camera.rs` is still not checked, as the writer says.
