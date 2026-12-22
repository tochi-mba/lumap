# One way to join a camera's Wi-Fi is left in the code

## Files changed

- `crates/lumap-sources/src/live_input/actioncam_wifi.rs`: gone, because only tests or nothing called them: `plan_join`, `join_network`, `joined_cameras`, `joined_wifi_cameras`, `parse_netsh_networks`, `list_actioncam_networks`, `parse_netsh_addresses`, `pick_address`, and the types only they used, `JoinedCamera`, `JoinedWifiCamera`, `ActionCamNetwork`. Nothing was added and no function that stays was changed.
- `crates/lumap-sources/src/live_input/actioncam_wifi_tests.rs`: the tests that called them call the functions the app uses.

## Tests written

No new test: a deletion has none that would fail before it. Five were already there and stay; the first four were moved to `plan_wifi_join`, `parse_all_netsh_networks`, `parse_netsh_interface_addresses` and `pick_interface_address`. All run with `cargo nextest run -p lumap-sources actioncam_wifi`:

- `parses_netsh_interfaces_and_actioncam_networks`
- `a_join_says_what_it_cuts_off_and_never_takes_the_only_adapter`
- `an_adapter_already_on_the_camera_s_network_is_not_offered_a_join`
- `two_joined_adapters_give_two_cameras_and_only_same_gateway_ip_conflicts` (also new in it: the same address behind two different gateways is not a conflict, and a gateway Windows leaves out still counts as the same one)
- `join_validation_rejects_empty_ssid_and_never_leaks_password` (unchanged: it already drove `join_network_with_password`)

The app's side: `cargo nextest run -p lumap-app wifi_camera_tests multicam_setup_tests`. Windows compiles the real `netsh` calls, so CI's Windows job has to build this too.

## To check by hand in the app

Nothing changes on screen. On Windows, open the Wi-Fi camera setup once and see that adapters and networks are still listed.

## To check on the real rig

Nothing new. The next time an action camera is joined, the join works as before.

## Least sure of

- That no caller sits outside the repository: the functions were `pub` in a crate that is not published.
- `joined_wifi_cameras` had a rule of its own, that two joined cameras with one address are refused in the list. The app never showed it. The rule lives on in `pick_interface_address`, which `address_of` calls when a camera is opened, and the test now pins it there.
- The assertions that a joined list has two entries went with the function that made the list.

## Left on the to-do

Nothing but the proving: build, tests, and the Windows build.

## Changelog line

None needed: nobody using lumap would notice. If one is wanted: "The unused second way to join a camera's Wi-Fi is gone from the code."

## Second reading

Read only; nothing was built or run except `rustfmt --check` on the two source files (clean) and `scripts/todo.py check` (well formed).

- **Users of what went.** Whole-word search of every tracked file, which includes the `cfg(target_os = "windows")` blocks, tests, examples, xtask, workflows, installer, docs, site and `docs/platforms.json`. Zero users left for each of `plan_join`, `join_network`, `joined_cameras`, `joined_wifi_cameras`, `parse_netsh_networks`, `list_actioncam_networks`, `parse_netsh_addresses`, `pick_address`, `JoinedCamera`, `JoinedWifiCamera`, `ActionCamNetwork`; only this page and the to-do name them. No Rust file outside this module and its tests names them on `origin/main`, the pull request's branch or the local `w4/`, `worktree-` and `claude/` branches either.
- **Imports, re-exports, links.** `live_input/mod.rs` only declares the module. Every name in the `pub use profile::{...}` list still exists; `is_actioncam_ssid` and `is_camera_like_ssid` are used by the app. `same_address`, `is_connected_state` and `camera_gateway_for` still have callers. No doc link points at a removed item. The `platforms.json` cell names `advisor_picks_spare_adapter_and_refuses_main_camera_adapter`, which is untouched.
- **Rules that remain.** Never take the only adapter: same assertions, now through `plan_wifi_join` with the classifier the app passes; the app's own test `with_one_wifi_adapter_no_join_is_offered_and_a_second_adapter_is_recommended` covers it too. Two adapters with one address: still refused, with the other adapter and the address in the words, now both ways round; worked by hand, the missing gateway is inferred as 192.168.100.1 and equals the reported one, and .1 against .254 is no conflict. No password in an error: that test is unchanged.
- **Assertions that went.** That a joined list has two entries, with the right network and adapter on the second, none refused, and the gateway of each. All were about the deleted list. The gateway rule keeps its own test in `parses_localized_addresses_and_default_gateways`. No rule lost its only test. The old case where neither adapter reports a gateway is now the case where one does not; both go through the same inference.
- **Fixed:** nothing needed fixing.
- **Watch:** the Windows build is the only compiler of the `netsh` code (`list_adapters`, `list_all_networks`, `add_temp_profile_and_connect`, `join_network_with_password`). A green Linux build says nothing about those blocks. By reading, none of them names a removed item.

Verdict: ready for the lane
