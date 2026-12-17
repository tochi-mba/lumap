//! Thin OS integration helpers that keep `cfg(target_os)` isolated inside `live_input`.

/// Opens `dir` in the platform's default file manager without blocking the caller.
pub fn open_in_file_manager(dir: &std::path::Path) {
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(dir).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(dir).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
}

/// The environment variable the Windows speech script reads its words from.
#[cfg(target_os = "windows")]
const SPEECH_WORDS: &str = "LUMAP_SPEECH_WORDS";

/// The commands that can speak `words`, best first (`System.Speech` on Windows, `say` on macOS,
/// `spd-say` then `espeak` on Linux).
///
/// The words can come from a phone, another program or an AI's answer, so they are only ever
/// data: on Windows an environment variable, never part of the script (`PowerShell` takes curly
/// quotes for real ones, so no amount of stripping makes pasted text safe), and elsewhere an
/// argument after `--`, so words that start with a dash are not taken for an option.
fn speech_commands(words: &str) -> Vec<std::process::Command> {
    #[cfg(target_os = "windows")]
    {
        let script = format!(
            "Add-Type -AssemblyName System.Speech; \
             $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
             $s.Speak($env:{SPEECH_WORDS})"
        );
        let mut command = super::background("powershell");
        command
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .env(SPEECH_WORDS, words);
        vec![command]
    }
    #[cfg(target_os = "macos")]
    {
        let mut command = std::process::Command::new("say");
        command.args(["--", words]);
        vec![command]
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        ["spd-say", "espeak"]
            .into_iter()
            .map(|program| {
                let mut command = std::process::Command::new(program);
                command.args(["--", words]);
                command
            })
            .collect()
    }
}

/// Speaks plain text aloud with the operating system's own voice, and returns once it has been
/// said: call it from a thread. The text may hold anything: it is only ever data.
pub fn speak_text(words: &str) {
    for mut command in speech_commands(words) {
        match command.output() {
            Ok(out) if out.status.success() => return,
            Ok(out) => log::warn!("the speech voice ended with {}", out.status),
            Err(e) => log::debug!("no speech voice here: {e}"),
        }
    }
}

/// True when the OS GUI toolkit requires native file dialogs to open on the main UI thread.
#[must_use]
pub const fn file_dialogs_require_main_thread() -> bool {
    cfg!(target_os = "macos")
}

/// The names of this machine's sound outputs that are plugged in, as the operating system
/// names them (`Speakers (Wireless Controller)`): the names `ffplay` takes in
/// `SDL_AUDIO_DEVICE_NAME` to play somewhere other than the default output. Listed on Windows
/// (its playback endpoints, through `PowerShell`; this takes about a second, so ask from a
/// thread); empty elsewhere.
#[must_use]
pub fn audio_outputs() -> Vec<String> {
    #[cfg(target_os = "windows")]
    {
        // Render endpoints are `{0.0.0.*}`; capture ones (microphones) are `{0.0.1.*}`.
        let script = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; \
             Get-PnpDevice -Class AudioEndpoint -Status OK -ErrorAction SilentlyContinue | \
             Where-Object { $_.InstanceId -like 'SWD\\MMDEVAPI\\{0.0.0.*' } | \
             ForEach-Object { $_.FriendlyName }";
        super::background("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .map(|out| parse_audio_outputs(&String::from_utf8_lossy(&out.stdout)))
            .unwrap_or_default()
    }
    #[cfg(not(target_os = "windows"))]
    {
        Vec::new()
    }
}

/// Operating system family reported without exposing `cfg` checks to UI crates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostPlatform {
    /// Microsoft Windows.
    Windows,
    /// Apple macOS.
    MacOs,
    /// Linux / Unix.
    Linux,
    /// Any other platform.
    Other,
}

/// The platform this binary is built for.
#[must_use]
pub const fn host_platform() -> HostPlatform {
    if cfg!(target_os = "windows") {
        HostPlatform::Windows
    } else if cfg!(target_os = "macos") {
        HostPlatform::MacOs
    } else if cfg!(target_os = "linux") {
        HostPlatform::Linux
    } else {
        HostPlatform::Other
    }
}

/// Opens Windows Mobile Hotspot settings so the computer can share Wi-Fi with the phone directly.
pub fn open_mobile_hotspot_settings() {
    #[cfg(target_os = "windows")]
    {
        let _ = super::background("cmd")
            .args(["/C", "start", "", "ms-settings:network-mobilehotspot"])
            .spawn();
    }
}

/// The output names in a listing of one per line: trimmed, blank lines and repeats left out.
#[must_use]
pub fn parse_audio_outputs(text: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if !names.iter().any(|n| n == line) {
            names.push(line.to_string());
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Curly quotes are quotes to `PowerShell`, so words pasted into a script could run as one.
    #[test]
    fn spoken_words_are_never_part_of_a_script_or_an_option() {
        for words in [
            "\u{2019}); calc #",
            "'); calc #",
            "I\u{2019}ve put the globe on the shelf.",
            "--help",
            "$(calc)",
        ] {
            for command in speech_commands(words) {
                let args: Vec<&std::ffi::OsStr> = command.get_args().collect();
                let spoken = std::ffi::OsStr::new(words);
                if let Some(at) = args.iter().position(|a| *a == spoken) {
                    assert_eq!(args[at - 1], "--", "{words} could be taken for an option");
                } else {
                    assert!(command.get_envs().any(|(_, v)| v == Some(spoken)));
                    for arg in args {
                        assert!(
                            !arg.to_string_lossy().contains(words),
                            "{words} is in {arg:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn an_output_listing_is_read_one_name_a_line() {
        let text = "Speakers (Realtek(R) Audio)\r\n\r\n  Speakers (Wireless Controller)  \r\n\
                    Speakers (Realtek(R) Audio)\r\n";
        assert_eq!(
            parse_audio_outputs(text),
            [
                "Speakers (Realtek(R) Audio)",
                "Speakers (Wireless Controller)"
            ]
        );
        assert!(parse_audio_outputs("").is_empty());
        // Whatever this machine has, listing never fails.
        let _ = audio_outputs();
    }
}
