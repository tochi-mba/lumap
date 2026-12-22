# paste-files-on-linux-and-mac

Written 2026-12-22 by reading. Nothing here was compiled or run by cargo.

**It runs a program.** The README of this folder lists "anything that runs or fetches a program"
as never written-first. The lead gave this out as written-first; it needs the build, the tests and
a second reader before it lands. What limits it: the three program names are fixed in the code,
there is no shell, every argument is a constant, and what was copied is never made an argument.

## Files changed

- `crates/lumap-sources/src/live_input/clipboard.rs`: `file://` addresses, the Mac's reader, and
  one runner shared by the Windows and Mac readers (moved out of the Windows one, same arguments).
  The "works on Windows only" sentence is gone.
- `crates/lumap-sources/src/live_input/clipboard/linux.rs` (new): `wl-paste` and `xclip`.
- `docs/design/media.md`, `CHANGELOG.md`, `tryout/paste-a-picture-on-linux.md` (new), the to-do's note.

For the lead, not done here:

- `docs/platforms.json`, row `paste-files`: `"linux": "planned"` becomes `"linux": "supported"`, and
  `"test"` becomes `"copied_files_win_over_a_picture_on_linux"`, once the tests pass. Leave
  `"macos": "planned"` until a person has pasted on a real Mac. Then `cargo xtask platforms`.
- `docs/design/media.md` changed: run `cargo xtask docs`.
- The 0.17 notes (`docs/reference/whats-new/0-17.md`) do not exist yet.

## Tests written

    cargo nextest run -p lumap-sources --all-features -E 'test(/live_input::clipboard/)'
    cargo clippy -p lumap-sources --all-features --all-targets -- -D warnings

- `an_address_is_only_ever_a_file_on_this_computer`: spaces, accents, `localhost`, other hosts, `%00`.
- `the_macs_reader_prints_addresses`
- `copied_files_win_over_a_picture_on_linux`: comments, CRLF, several files, a web address left out.
- `a_copied_picture_is_kept_as_it_came`: byte for byte, and never over an earlier one.
- `what_cannot_be_pasted_says_why_and_leaves_no_file`
- `a_missing_helper_is_named_and_an_empty_clipboard_is_no_fault`
- `a_helper_is_run_up_to_its_limit`: runs the test program itself, never a real helper.

None of them exists without the change. The way in from the app (`Ctrl+V`, the menu, what the
answer does) did not change and has its test already: the paste test in
`crates/lumap-app/src/editor/ui_tests/drop_tests.rs`, over `FakeClipboard`.

By hand: the Mac's script was run in node against stand-ins for the pasteboard (files, a PNG, a
TIFF, nothing). That shows its syntax and its branches, nothing about a Mac.

## To check by hand in the app

`tryout/paste-a-picture-on-linux.md`, on Wayland and on X11. On Windows, paste one picture and one
file again: its runner moved.

Not tried, and it cannot be here:

- a real Wayland clipboard or a real X11 one: neither program is in this container;
- a real Mac: `osascript`, Finder's addresses, a TIFF made a PNG, and the question newer macOS may
  ask before a program reads what was copied (a "no" probably reads as "nothing to paste").

## To check on the real rig

Only the try-out card's GNOME step: `wl-paste` may open a tiny window for a moment on desktops
without a data-control protocol. It must not disturb the projector's window.

## Least sure of

- What the programs say when nothing was copied ("Nothing is copied", "No selection", "target
  TARGETS not available"): from memory, not from a run. If wrong, the person reads "could not read
  what was copied" instead of "nothing to paste".
- The Mac's script: how JavaScript for Automation treats a nil (`isNil`, `.js`), and whether
  `representationUsingTypeProperties(4, $({}))` is the right spelling.
- The 10 seconds a Linux helper gets is chosen, not measured. The Mac's has no limit, like Windows'.
- That an unknown option makes the test program fail with words on stderr
  (`a_helper_is_run_up_to_its_limit`).
- Slice patterns against `(&u8, &[u8])` in `unescape`, and the closures passed as `Run<'_>`.
- `dead_code` on Windows and the Mac: the attribute sits on `mod linux`, and nothing here built there.
- On Wayland only `wl-paste` is used, even with `xclip` there: through XWayland it may see an old copy.
- Files and web addresses copied together: the files are pasted and the addresses are left out
  without a word, because `Copied::Files` holds paths only.
- `unescape` is the third such function in lumap-sources (`notice_pictures.rs`,
  `camera/netcam_discover.rs`): both are private and in files this change was not given.
- How many files, how many pixels, and paths like `//host/share` are judged where dropped files are
  (`Handed::sort`), not here. Here only bytes are limited: 4 MiB of list, 256 MB of picture.
- A file whose name is not UTF-8 is reported as one that could not be opened.

## Left on the to-do

- Linux: the build, the tests, and the try-out card on both kinds of desktop.
- The Mac: one real paste of files, of a PNG and of a screenshot, then its cell in `docs/platforms.json`.

## Second reading

2026-12-22, by an agent that did not write it, also as its security reviewer. By reading only:
nothing was compiled or run (`rustfmt --check`, `todo.py check` and `tryout.py check` pass).

**Verdict: `ready for the lane`.** It may land once the build and the tests below pass; the row
"runs a program" in the README allows nothing sooner.

Fixed:

- `clipboard/linux.rs`, `run`: the 10 seconds covered only what the helper prints. One that closed
  its output and did not end, or whose child kept the error pipe open, was waited for without an
  end, and `Ctrl+V` then stayed dead until lumap was started again. The limit now covers printing,
  ending and the error text; both pipes are read on threads (`read_apart`), so neither can fill and
  block; past the limit the helper is killed.
- `docs/design/media.md`: with "Windows only" gone, the guide read as if the Mac worked. It now
  says that pasting has not been tried on a Mac yet.

Checked:

- **Windows is the same.** The script is byte for byte the old one. The program, the five arguments
  and their order, `LUMAP_PASTE`, the null stdin, `background` (`CREATE_NO_WINDOW`), `output()`
  without a time limit, UTF-8 without a mark, the log lines and the sentences are unchanged. `parse`
  gained only the `U ` lines, which that script never prints. CRLF is still trimmed.
- **Running programs.** No shell; names and arguments are constants; the Mac's script is a constant
  and the path reaches it through the environment. The names are looked up on PATH, so a program
  planted earlier on PATH would run as the person. lumap already trusts PATH that way (`ffmpeg`,
  `xdg-open`, `say`, `powershell`, `curl` off Windows): no new kind of trust.
- **Limits.** The caps hold while reading (`take`), not afterwards. A helper that is killed may leave
  its own child (`wl-paste` starts `cat`) and one reading thread until the copying program answers
  or ends: one for each such paste.
- **Addresses.** Only `file://` with no host or `localhost`; the path always begins with `/`; `%00`
  is refused. `%2F` and `..` give nothing the person could not drop by hand. `//host`, also made
  with `%2F` or a backslash, is refused by `Handed::sort` (`local_path::remote`) before it is
  opened. Bytes that are not UTF-8 become a name that is not found. Nothing is fetched or run.
- **The picture.** Its PNG signature and header are read before anything is written; the pixel limit
  is applied by `Handed::sort` (`photo_too_big`). The name is fixed (`pasted-N.png`), and
  `create_new` never writes over a file or through a link.
- **Unused code.** Linux: `parse` is allowed, the rest is used by `linux.rs`. Windows and the Mac:
  `mod linux` is allowed, the rest is used by `run_script` and `parse`. Same form as `spout.rs`.
- **Types.** The slice patterns bind by reference, and the closures given as `Run<'_>` name their
  argument types, so both should compile.
- **The helpers' words** choose a sentence and nothing else.

Tests: all seven run on every platform and none runs a real helper. None compiles without the
change, and each fails when its rule is taken out:

- `an_address_is_only_ever_a_file_on_this_computer`: the host check, the `%00` check or the escapes.
- `the_macs_reader_prints_addresses`: the `U ` lines or `ELSEWHERE`. It says nothing about a Mac.
- `copied_files_win_over_a_picture_on_linux`: the order, the comments or the web address.
- `a_copied_picture_is_kept_as_it_came`: the bytes, the name, or going on to the picture.
- `what_cannot_be_pasted_says_why_and_leaves_no_file`: the PNG check or a sentence.
- `a_missing_helper_is_named_and_an_empty_clipboard_is_no_fault`: the names or `EMPTY`.
- `a_helper_is_run_up_to_its_limit`: the cap, `Missing` or the error text.

Not covered by a test: the time limit, which would need a program that hangs.

Not decided by reading:

- Newer versions of `xclip` may say "There is no owner for the CLIPBOARD selection" when nothing was
  copied. Then the person reads `UNREAD`. The try-out card should note the real words.
- The Mac's reader has no time or size limit, like Windows'. Decide that when a Mac is tried: newer
  macOS may ask the person first, which takes as long as they do.
- Only CI builds the Windows and Mac arms.
