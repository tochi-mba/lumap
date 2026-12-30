---
updated: 2026-12-15
related: [project-file.md, ../developers/lab.md]
---
# Command line

Everything lumap does without its window, and the options for starting it. Type `lumap --help`, or `lumap <command> --help`, for the same text. On Windows, open a terminal in the folder lumap is installed in, or type the whole path to `lumap.exe`.

## lumap

lumap: projection mapping editor, show player and headless CLI.

```text
lumap [OPTIONS] [PROJECT] [COMMAND]
```

| Option | What it does | If you leave it out |
|---|---|---|
| `<PROJECT>` | Project file to open in the editor | - |
| `--new-show` | Start with a blank show (Start menu action) | - |
| `--open-show` | Show the native Open dialog at launch | - |
| `--check-updates` | Open updates and look for new releases at launch | - |
| `--osc-port <OSC_PORT>` | UDP port for OSC control (0 disables; omit to use the saved setting, 9000 by default) | - |
| `--lab` | Serve the lab: a local automation API for driving lumap from scripts (see docs/developers/lab.md) | - |
| `--lab-port <LAB_PORT>` | Port for the lab (with --lab) | `7414` |

Example: Open a show in the editor.

```text
lumap show.lumap.toml
```

## lumap show

Open a project straight into locked show mode with every output window up.

```text
lumap show [OPTIONS] [PROJECT]
```

| Option | What it does | If you leave it out |
|---|---|---|
| `<PROJECT>` | Project file; omit it for the show opened last | - |
| `--start-up` | Started with the computer: the ambient scene goes up at once (see Settings, Start with Windows, which writes this command) | - |
| `--osc-port <OSC_PORT>` | UDP port for OSC control (0 disables; omit to use the saved setting, 9000 by default) | - |
| `--restart-on-stall <RESTART_ON_STALL>` | Seconds a frame may be stuck before lumap starts again with the show as it was. A live show does that after 20 seconds without this | - |
| `--remote-port <REMOTE_PORT>` | Serve the phone remote on this port (0 disables; omit to use the saved setting) | - |

Example: Start the show locked, with the phone remote on, and start again if the picture stops for 30 seconds.

```text
lumap show show.lumap.toml --remote-port 8080 --restart-on-stall 30
```

## lumap render

Render outputs to PNG files without opening a window.

```text
lumap render [OPTIONS] <PROJECT>
```

| Option | What it does | If you leave it out |
|---|---|---|
| `<PROJECT>` | Project file | you must give it |
| `-o, --output <OUTPUTS>` | Output ids to render; defaults to every output | - |
| `--out <OUT>` | Destination: a `.png` file for a single output, otherwise a directory that receives `<output>.png` per output. Defaults to the current directory | - |
| `--size <SIZE>` | Render size as `WxH`; defaults to the output's own size | - |
| `--software` | Use the CPU reference renderer instead of the GPU | - |
| `--ambient` | Render the ambient scene (what the room shows between shows) instead of the show. Set `LUMAP_CLOCK_TIME=10:10:30` for a clock that does not move | - |
| `--cue <CUE>` | Render the show at this cue (1-based number, cue id, or name). Example: `--cue 3` | - |
| `--at <AT>` | Render the show at this time in seconds. Example: `--at 12.5` | - |

Example: Write one picture per projector into the folder frames.

```text
lumap render show.lumap.toml --out frames
```

## lumap validate

Check a project file and report problems. What opening puts right is a warning. Exit code 1 when there are errors.

```text
lumap validate [OPTIONS] <PROJECT>
```

| Option | What it does | If you leave it out |
|---|---|---|
| `<PROJECT>` | Project file | you must give it |
| `--json` | Print one JSON object per fault or warning, one per line | - |

Example: Say what is wrong with a show, before the audience does.

```text
lumap validate show.lumap.toml
```

## lumap migrate

Rewrite a project file in the current schema, as lumap opens it, saying what it put right. A show that holds a smart home access token, a home address or safety alert sources is not written over: give --out, and they stay out of the new file.

```text
lumap migrate [OPTIONS] <PROJECT>
```

| Option | What it does | If you leave it out |
|---|---|---|
| `<PROJECT>` | Project file | you must give it |
| `--out <OUT>` | Write here instead of in place | - |

Example: Bring a show from an older lumap up to date, in a new file.

```text
lumap migrate old.lumap.toml --out new.lumap.toml
```

## lumap new

Write the two-projector demo project.

```text
lumap new [OPTIONS] <PATH>
```

| Option | What it does | If you leave it out |
|---|---|---|
| `<PATH>` | Destination `.lumap.toml` | you must give it |
| `--force` | Overwrite an existing file | - |
| `--look <LOOK>` | Put a built-in look (for example "Campfire") on every surface | - |

Example: Start a show with the Campfire look on every surface.

```text
lumap new party.lumap.toml --look Campfire
```

## lumap looks

List the built-in looks.

```text
lumap looks
```

Example: List the names --look takes.

```text
lumap looks
```

## lumap icon

Write the app icon as a Windows `.ico` (the installer and the executable use it).

```text
lumap icon <OUT>
```

| Option | What it does | If you leave it out |
|---|---|---|
| `<OUT>` | Destination `.ico` | you must give it |

Example: Draw the app's icon again (for people building lumap).

```text
lumap icon assets/lumap.ico
```

## lumap crop-recording

Copy a recording of a show cut to where its projectors show, at the video's own shape.

```text
lumap crop-recording [OPTIONS] <VIDEO> <SHOW>
```

| Option | What it does | If you leave it out |
|---|---|---|
| `<VIDEO>` | The recording | you must give it |
| `<SHOW>` | The show it is a recording of (its scans say where the projectors show) | you must give it |
| `--force` | Write the cropped copy again when it is there already | - |

Example: Cut a recording of the wall down to where the projectors shine.

```text
lumap crop-recording take.mp4 show.lumap.toml
```

## lumap export-mapping

Export a show's projector & surface calibration (plus optional scans) as `.lumap-map.toml`.

```text
lumap export-mapping [OPTIONS] --out <OUT> <PROJECT>
```

| Option | What it does | If you leave it out |
|---|---|---|
| `<PROJECT>` | Source show `.lumap.toml` | you must give it |
| `-o, --out <OUT>` | Destination `.lumap-map.toml` path | you must give it |
| `--name <NAME>` | Spot name stored inside the exported mapping | - |
| `--note <NOTE>` | Placement note stored inside the exported mapping | - |
| `--no-scans` | Omit camera scans when exporting | - |

Example: Keep how the projectors fit this room, without what they show.

```text
lumap export-mapping show.lumap.toml -o hall.lumap-map.toml --name Hall
```

## lumap import-mapping

Import a `.lumap-map.toml` room mapping onto a show file while keeping existing content. A show that holds a smart home access token, a home address or safety alert sources is not written over: give --out, and they stay out of the new file.

```text
lumap import-mapping [OPTIONS] <PROJECT> <MAPPING>
```

| Option | What it does | If you leave it out |
|---|---|---|
| `<PROJECT>` | Target show `.lumap.toml` | you must give it |
| `<MAPPING>` | `.lumap-map.toml` mapping to apply | you must give it |
| `-o, --out <OUT>` | Write to this show path instead of updating `project` in place | - |

Example: Put another show on the same walls.

```text
lumap import-mapping party.lumap.toml hall.lumap-map.toml
```

## lumap mappings

List saved room spots in the user library.

```text
lumap mappings
```

Example: List the rooms you saved.

```text
lumap mappings
```

## lumap pack

Bundle a show with its media into a portable folder or `.zip` with relative paths.

```text
lumap pack [OPTIONS] --out <OUT> <SHOW>
```

| Option | What it does | If you leave it out |
|---|---|---|
| `<SHOW>` | Show file (`.lumap.toml`) | you must give it |
| `--zip` | Write one `.zip` archive (STORE method) instead of a folder | - |
| `--with-scan` | Include room scan folders (off by default because scans can be large) | - |
| `--allow-missing` | Exit with code 0 even when referenced files are missing and left out | - |
| `-o, --out <OUT>` | Destination folder or `.zip` path (never overwritten; adds ` (2)` when taken) | you must give it |

Example: Bundle a show and its media into one portable zip with relative paths.

```text
lumap pack show.lumap.toml -o portable-show.zip --zip
```

## lumap scans

List the room scans in a show's scan folder that nothing names any more, with their sizes; with `--yes`, move them into `<show>.scan/.lumap-removed`, kept 30 days; with `--delete-old`, delete for good the ones moved there more than 30 days ago.

```text
lumap scans [OPTIONS] <PROJECT>
```

| Option | What it does | If you leave it out |
|---|---|---|
| `--clean` | Look for scans nothing names (what this command does; the flag says so in scripts) | - |
| `--yes` | Move the listed unused scans away, where they can be moved back. Refused while lumap is open | - |
| `--delete-old` | Delete for good the scans moved away more than 30 days ago. This cannot be undone. Refused while lumap is open | - |
| `<PROJECT>` | The show file | you must give it |

Example: List the room scans the show no longer uses, with their sizes; add --yes to move them away.

```text
lumap scans --clean show.lumap.toml
```

## lumap logs why

Say how a run ended and why, as far as its log shows: clean, a crash, a hang, a kill; what was slow; how busy the machine was; the last minute; what the log cannot tell.

```text
lumap logs why [OPTIONS]
```

| Option | What it does | If you leave it out |
|---|---|---|
| `--run <RUN>` | The run to read, by its id or the end of it (see `lumap logs list`) | - |
| `--last` | The last run of the app (the default) | - |
| `--json` | Print the verdict as JSON | - |

Example: lumap failed: read what its last run left behind, and how it ended.

```text
lumap logs why
```

## lumap logs list

List the runs whose logs are kept, oldest first, with how each one ended.

```text
lumap logs list
```

Example: See which runs still have their logs, and which of them died.

```text
lumap logs list
```

## lumap logs report

Save a report on a run to a folder: its two log files, the verdict and the settings, with paths, tokens and file names of songs and films taken out. Nothing is sent.

```text
lumap logs report [OPTIONS]
```

| Option | What it does | If you leave it out |
|---|---|---|
| `--run <RUN>` | The run to report on (the last run of the app when left out) | - |
| `-o, --out <OUT>` | The folder the report's folder is made in (a `reports` folder beside the logs when left out) | - |

Example: Put the last run's logs and the verdict in one folder to send, your name taken out.

```text
lumap logs report --out Desktop
```

## lumap export-stage

Export a Game Mode Stage Kit (`stage.json` and `stage_template.png`) for Unity or other engines.

```text
lumap export-stage [OPTIONS] <PROJECT>
```

| Option | What it does | If you leave it out |
|---|---|---|
| `<PROJECT>` | Project file | you must give it |
| `--out <OUT>` | Output directory for `stage.json` and `stage_template.png` | `stage-kit` |
| `--baked-warp` | Also export baked 16-bit UV warp maps, L8 edge-blend masks, and `LumapBakedWarp.shader` | - |
| `--complete` | Export the Complete Game Kit: the baked warps plus the Unity (Built-in, URP, HDRP), Godot 4 and `TouchDesigner` starter packs | - |

Example: Write everything a Unity or Godot game needs to know about the room.

```text
lumap export-stage show.lumap.toml --out stage-kit --complete
```

## lumap mcp-companion

Run a stdio MCP server forwarding Companion tool calls to a running lumap Remote server.

```text
lumap mcp-companion [OPTIONS]
```

| Option | What it does | If you leave it out |
|---|---|---|
| `--remote <REMOTE>` | Host:port (or http:// URL) of the running lumap Phone Remote server | `127.0.0.1:8080` |
| `--token <TOKEN>` | Key for the MCP server (required; copy from Companion studio > Connect AI). Give it with `LUMAP_REMOTE_TOKEN` (better: other programs on this computer cannot read it), `--token`, or `?token=` in the `--remote` URL | - |
| `--profile <PROFILE>` | Tools offered: `companion` (the companion only), `show` (plus live-safe commands and queries) or `studio` (every command the MCP client may run) | `companion` |

Example: Let an AI app on this computer use lumap's tools, through a running phone remote. Copy the key from Companion studio > Connect AI; better than --token (which other programs on this computer can read), put the key in the variable LUMAP_REMOTE_TOKEN and leave --token out.

```text
lumap mcp-companion --remote 127.0.0.1:8080 --token <key> --profile show
```

## lumap assistant fix-scan

Diagnose and tighten a room scan using the Co-Pilot.

```text
lumap assistant fix-scan [OPTIONS]
```

| Option | What it does | If you leave it out |
|---|---|---|
| `--project <PROJECT>` | Show `.lumap.toml` file to work on (loads `<show>.assistant/notes.md`; saved after approved changes). Without it the Co-Pilot works on the demo show and saves nothing | - |
| `--model <MODEL>` | Claude model | `claude-opus-5-6` |
| `--effort <EFFORT>` | Reasoning effort (`low`, `high`, or `xhigh`) | `high` |
| `--max-budget-usd <MAX_BUDGET_USD>` | Hard USD budget ceiling | `0.5` |
| `--allow-photos` | Allow attaching room photos to model messages | - |
| `--yes` | Approve every change without asking (each is still dry-run and checked by the bus) | - |
| `--read-only` | Only look: refuse every change | - |

Example: Ask the Co-Pilot what is wrong with a scan, without letting it change anything.

```text
lumap assistant fix-scan --project show.lumap.toml --read-only
```

## lumap assistant chat

Ask the Co-Pilot something about, or to change, the show.

```text
lumap assistant chat [OPTIONS] <PROMPT>
```

| Option | What it does | If you leave it out |
|---|---|---|
| `<PROMPT>` | Question or instruction | you must give it |
| `--project <PROJECT>` | Show `.lumap.toml` file to work on (loads `<show>.assistant/notes.md`; saved after approved changes). Without it the Co-Pilot works on the demo show and saves nothing | - |
| `--model <MODEL>` | Claude model | `claude-opus-5-6` |
| `--effort <EFFORT>` | Reasoning effort (`low`, `high`, or `xhigh`) | `high` |
| `--max-budget-usd <MAX_BUDGET_USD>` | Hard USD budget ceiling | `0.5` |
| `--allow-photos` | Allow attaching room photos to model messages | - |
| `--yes` | Approve every change without asking (each is still dry-run and checked by the bus) | - |
| `--read-only` | Only look: refuse every change | - |

Example: Ask for a change; the Co-Pilot asks before it makes it.

```text
lumap assistant chat "dim the logo" --project show.lumap.toml
```

## lumap assistant eval

Run deterministic offline fake-client assistant evaluations.

```text
lumap assistant eval
```

Example: Run the Co-Pilot's built-in tests, without the internet (for people building lumap).

```text
lumap assistant eval
```

## lumap assistant prompts

Generate or verify the system prompt derived from `.claude/skills/lumap-show/SKILL.md`.

```text
lumap assistant prompts [OPTIONS]
```

| Option | What it does | If you leave it out |
|---|---|---|
| `--check` | Verify the generated prompt matches `SKILL.md` without drift (exit 1 on drift) | - |
| `--mode <MODE>` | Prompt specialization (`fix-scan`, `chat`, or `eval`) | `fix-scan` |

Example: Check that the Co-Pilot's instructions are current (for people building lumap).

```text
lumap assistant prompts --check
```
