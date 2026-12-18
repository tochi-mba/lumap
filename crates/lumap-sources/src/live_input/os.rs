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

/// Formats `path` (and an optional `#fragment`) as a `file://` URL suitable for opening in a
/// web browser across Windows, macOS, and Linux.
#[must_use]
pub fn local_file_url(path: &std::path::Path, fragment: Option<&str>) -> String {
    let raw = path.to_string_lossy();
    let stripped = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    let slashed = stripped.replace('\\', "/");
    let mut out = if slashed.starts_with('/') {
        String::from("file://")
    } else {
        String::from("file:///")
    };
    for byte in slashed.bytes() {
        let keep =
            byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b':' | b'-' | b'_' | b'.' | b'~');
        if keep {
            out.push(char::from(byte));
        } else {
            use std::fmt::Write as _;
            let _ = write!(out, "%{byte:02X}");
        }
    }
    if let Some(frag) = fragment.map(str::trim).filter(|f| !f.is_empty()) {
        out.push('#');
        out.push_str(frag.trim_start_matches('#'));
    }
    out
}

/// Opens a local HTML documentation file in the platform's default browser without blocking the
/// caller.
pub fn open_local_docs(path: &std::path::Path) {
    open_local_docs_at(path, None);
}

/// Opens a local HTML documentation file (optionally scrolled to `#fragment`) in the platform's
/// default browser without blocking the caller.
pub fn open_local_docs_at(path: &std::path::Path, fragment: Option<&str>) {
    let target = match fragment.map(str::trim).filter(|f| !f.is_empty()) {
        Some(frag) => local_file_url(path, Some(frag)),
        None => path.to_string_lossy().into_owned(),
    };
    #[cfg(target_os = "windows")]
    let _ = super::background("cmd")
        .args(["/C", "start", "", &target])
        .spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(&target).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(&target).spawn();
}

/// The environment variable the Windows speech script reads its words from.
#[cfg(target_os = "windows")]
const SPEECH_WORDS: &str = "LUMAP_SPEECH_WORDS";

/// Fixed `PowerShell` loop used by the persistent Windows speech worker: reads `<id>|<wav_b64>|<text_b64>`
/// lines from standard input, writes the WAV file into the cache folder, and prints `<id>` (or
/// `ERR:<id>` on failure). Spoken text is never part of the script.
pub const WINDOWS_SPEECH_SCRIPT: &str = "\
Add-Type -AssemblyName System.Speech; \
$s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
while ($null -ne ($l = [Console]::In.ReadLine())) { \
  $p = $l.Split([char]'|', 3); \
  if ($p.Length -lt 3) { continue }; \
  $id = $p[0]; \
  try { \
    $w = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($p[1])); \
    $t = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($p[2])); \
    $s.SetOutputToWaveFile($w); \
    $s.Speak($t); \
    $s.SetOutputToNull(); \
    [Console]::Out.WriteLine($id); \
  } catch { \
    [Console]::Out.WriteLine('ERR:' + $id); \
  }; \
  [Console]::Out.Flush(); \
}";

/// Command launching the persistent Windows speech worker without opening a console window.
/// Spoken text travels only as base64 data on standard input; the script is always identical.
#[must_use]
pub fn windows_speech_command() -> std::process::Command {
    let mut cmd = super::background("powershell");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        WINDOWS_SPEECH_SCRIPT,
    ])
    .stdin(std::process::Stdio::piped())
    .stdout(std::process::Stdio::piped())
    .stderr(std::process::Stdio::null());
    cmd
}

/// Commands that synthesize standard-input text into `wav_path` on macOS (`say -f -`) and Linux
/// (`espeak-ng --stdin`, `espeak --stdin`). Empty on Windows.
#[must_use]
pub fn posix_speech_commands(wav_path: &std::path::Path) -> Vec<std::process::Command> {
    #[cfg(target_os = "macos")]
    {
        let mut command = std::process::Command::new("say");
        command
            .arg("-f")
            .arg("-")
            .arg("-o")
            .arg(wav_path)
            .arg("--file-format=WAVE")
            .arg("--data-format=LEI16@22050")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        vec![command]
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        ["espeak-ng", "espeak"]
            .into_iter()
            .map(|program| {
                let mut command = std::process::Command::new(program);
                command
                    .arg("--stdin")
                    .arg("-w")
                    .arg(wav_path)
                    .stdin(std::process::Stdio::piped())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null());
                command
            })
            .collect()
    }
    #[cfg(target_os = "windows")]
    {
        let _ = wav_path;
        Vec::new()
    }
}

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

/// Detected playback endpoint capability (channels, mask, sample rate).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioOutputFormat {
    /// OS endpoint friendly name.
    pub name: String,
    /// Output channel count (`1`, `2`, `4`, `6`, `8`).
    pub channels: u16,
    /// Windows `WAVEFORMATEXTENSIBLE` channel bitmask (`0x3` for stereo, `0x3F` for 5.1, `0x63F` for 7.1).
    pub channel_mask: u32,
    /// Mix sample rate in Hz (typically `48_000`).
    pub sample_rate: u32,
    /// True when this is the primary default device.
    pub is_default: bool,
}

impl AudioOutputFormat {
    /// Standard 48 kHz stereo fallback.
    #[must_use]
    pub fn stereo_default() -> Self {
        Self {
            name: "Default output".to_string(),
            channels: 2,
            channel_mask: 0x0003,
            sample_rate: 48_000,
            is_default: true,
        }
    }

    /// Maps channel count and mask to [`lumap_core::room_sound::SpeakerTopology`].
    #[must_use]
    pub const fn topology(&self) -> lumap_core::room_sound::SpeakerTopology {
        lumap_core::room_sound::SpeakerTopology::from_channels_and_mask(
            self.channels,
            self.channel_mask,
        )
    }
}

/// Parses a Windows `PROPVARIANT` (`8`-byte header + `WAVEFORMATEX`/`WAVEFORMATEXTENSIBLE`)
/// registry blob into `(channels, sample_rate, channel_mask)`.
#[must_use]
pub fn parse_waveformat_blob(blob: &[u8]) -> Option<(u16, u32, u32)> {
    if blob.len() < 26 {
        return None;
    }
    let tag = u16::from_le_bytes([blob[8], blob[9]]);
    let channels = u16::from_le_bytes([blob[10], blob[11]]);
    let sample_rate = u32::from_le_bytes([blob[12], blob[13], blob[14], blob[15]]);
    let mask = if tag == 0xFFFE && blob.len() >= 32 {
        u32::from_le_bytes([blob[28], blob[29], blob[30], blob[31]])
    } else {
        match channels {
            1 => 0x0004,
            4 => 0x0033,
            6 => 0x003F,
            8 => 0x063F,
            _ => 0x0003,
        }
    };
    (channels > 0 && sample_rate > 0).then_some((channels, sample_rate, mask))
}

/// Parses `<name>|<channels>|<mask>|<rate>` lines returned by the Windows endpoint probe.
#[must_use]
pub fn parse_audio_output_formats(text: &str) -> Vec<AudioOutputFormat> {
    let mut out = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let mut parts = line.splitn(4, '|');
        let Some(name) = parts.next().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let channels = parts
            .next()
            .and_then(|s| s.trim().parse::<u16>().ok())
            .unwrap_or(2);
        let mask = parts
            .next()
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(0x0003);
        let sample_rate = parts
            .next()
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(48_000);
        out.push(AudioOutputFormat {
            name: name.to_string(),
            channels: channels.max(1),
            channel_mask: mask,
            sample_rate: sample_rate.max(8_000),
            is_default: out.is_empty(),
        });
    }
    out
}

/// Lists active playback endpoints with their OS mix channel count and mask.
///
/// On non-Windows platforms this reports a single standard stereo endpoint.
#[must_use]
pub fn audio_output_formats() -> Vec<AudioOutputFormat> {
    #[cfg(target_os = "windows")]
    {
        let script = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; \
            Get-ChildItem 'HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\MMDevices\\Audio\\Render' -ErrorAction SilentlyContinue | \
            ForEach-Object { \
                $st = (Get-ItemProperty $_.PSPath -Name DeviceState -ErrorAction SilentlyContinue).DeviceState; \
                if ($st -eq 1) { \
                    $p = Get-ItemProperty ($_.PSPath + '\\Properties') -ErrorAction SilentlyContinue; \
                    $n = $p.'{a45c254e-df1c-4efd-8020-67d146a850e0},2'; \
                    $f = $p.'{f19f064d-082c-4e27-bc73-6882a1bb8e4c},0'; \
                    if ($n -and $f -and $f.Length -ge 26) { \
                        $tag = [BitConverter]::ToUInt16($f, 8); \
                        $ch = [BitConverter]::ToUInt16($f, 10); \
                        $sr = [BitConverter]::ToUInt32($f, 12); \
                        $mk = if ($tag -eq 65534 -and $f.Length -ge 32) { [BitConverter]::ToUInt32($f, 28) } else { 3 }; \
                        \"$n|$ch|$mk|$sr\" \
                    } \
                } \
            }";
        let parsed = super::background("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .map(|out| parse_audio_output_formats(&String::from_utf8_lossy(&out.stdout)))
            .unwrap_or_default();
        if !parsed.is_empty() {
            return parsed;
        }
    }
    vec![AudioOutputFormat::stereo_default()]
}

/// Detects the machine's default audio output format (channels, channel mask, sample rate).
///
/// Honors `LUMAP_AUDIO_CHANNELS` (and optional `LUMAP_AUDIO_MASK`) when set.
#[must_use]
pub fn default_audio_format() -> AudioOutputFormat {
    if let Ok(ch_str) = std::env::var("LUMAP_AUDIO_CHANNELS") {
        if let Ok(channels) = ch_str.trim().parse::<u16>() {
            let mask = std::env::var("LUMAP_AUDIO_MASK")
                .ok()
                .and_then(|s| s.trim().parse::<u32>().ok())
                .unwrap_or_else(|| {
                    lumap_core::room_sound::SpeakerTopology::from_channels_and_mask(channels, 0)
                        .channel_mask()
                });
            return AudioOutputFormat {
                name: "Default output".to_string(),
                channels: channels.max(1),
                channel_mask: mask,
                sample_rate: 48_000,
                is_default: true,
            };
        }
    }
    audio_output_formats()
        .into_iter()
        .next()
        .unwrap_or_else(AudioOutputFormat::stereo_default)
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

/// Default executable name for the optional Kinect dark-room bridge sidecar.
#[cfg(target_os = "windows")]
pub const KINECT_BRIDGE_EXE: &str = "lumap-kinect-bridge.exe";
/// Default executable name for the optional Kinect dark-room bridge sidecar.
#[cfg(not(target_os = "windows"))]
pub const KINECT_BRIDGE_EXE: &str = "lumap-kinect-bridge";

/// Finds `lumap-kinect-bridge` beside the running `lumap` executable when installed.
#[must_use]
pub fn kinect_bridge_path() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let path = exe.parent()?.join(KINECT_BRIDGE_EXE);
    path.is_file().then_some(path)
}

/// Builds the hidden background command launching `lumap-kinect-bridge` with lumap's PID so the
/// sidecar self-terminates immediately if lumap exits or crashes (never leaving USB devices locked).
#[must_use]
pub fn kinect_bridge_command(
    exe_path: &std::path::Path,
    parent_pid: u32,
    tcp_port: u16,
    udp_port: u16,
) -> std::process::Command {
    let mut cmd = super::background(exe_path);
    cmd.args([
        "--parent-pid",
        &parent_pid.to_string(),
        "--depth-port",
        &tcp_port.to_string(),
        "--osc-port",
        &udp_port.to_string(),
    ])
    .stdin(std::process::Stdio::null())
    .stdout(std::process::Stdio::null())
    .stderr(std::process::Stdio::null());
    cmd
}

/// Current lifecycle state of the optional Kinect bridge sidecar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeSupervisorState {
    /// Disabled by user setting (using standard webcam tracking).
    Disabled,
    /// Enabled, but `lumap-kinect-bridge` is not installed beside `lumap`.
    Missing,
    /// Sidecar process is running.
    Running,
    /// Sidecar exited on its own (e.g. no Kinect runtime or sensor connected).
    Exited,
    /// Launch or wait failed with an error note.
    Unavailable(String),
}

/// Supervises the optional `lumap-kinect-bridge` child process and ensures clean shutdown.
pub struct KinectBridgeSupervisor {
    enabled: bool,
    override_exe: Option<std::path::PathBuf>,
    child: Option<std::process::Child>,
    tcp_port: u16,
    udp_port: u16,
    retry_after: Option<std::time::Instant>,
    status: String,
    state: BridgeSupervisorState,
}

impl KinectBridgeSupervisor {
    /// Creates a supervisor targeting `tcp_port` and `udp_port`, looking beside `lumap.exe`.
    #[must_use]
    pub fn new(tcp_port: u16, udp_port: u16) -> Self {
        Self {
            enabled: false,
            override_exe: None,
            child: None,
            tcp_port,
            udp_port,
            retry_after: None,
            status: "Using standard webcam tracking".to_string(),
            state: BridgeSupervisorState::Disabled,
        }
    }

    /// Creates a supervisor pointing at an explicit sidecar path (for testing or custom paths).
    #[must_use]
    pub fn with_exe(exe_path: std::path::PathBuf, tcp_port: u16, udp_port: u16) -> Self {
        let mut s = Self::new(tcp_port, udp_port);
        s.override_exe = Some(exe_path);
        s
    }

    /// Enables or disables the optional Kinect bridge, stopping any running child immediately when
    /// disabled.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.stop();
            self.state = BridgeSupervisorState::Disabled;
            self.status = "Using standard webcam tracking".to_string();
        }
    }

    /// Current plain-English supervisor status.
    #[must_use]
    pub fn status(&self) -> &str {
        &self.status
    }

    /// Latest supervisor state.
    #[must_use]
    pub fn state(&self) -> &BridgeSupervisorState {
        &self.state
    }

    /// Advances supervisor state: checks running child, spawns when enabled and present, or falls
    /// back calmly if the bridge binary or Kinect runtime is absent.
    pub fn tick(&mut self, now: std::time::Instant) -> &BridgeSupervisorState {
        if !self.enabled {
            self.stop();
            self.state = BridgeSupervisorState::Disabled;
            return &self.state;
        }
        if let Some(child) = &mut self.child {
            match child.try_wait() {
                Ok(None) => {
                    self.state = BridgeSupervisorState::Running;
                    return &self.state;
                }
                Ok(Some(code)) => {
                    self.child = None;
                    self.retry_after = Some(now + std::time::Duration::from_secs(3));
                    self.status =
                        format!("Kinect bridge stopped ({code}); using standard webcam tracking.");
                    self.state = BridgeSupervisorState::Exited;
                    return &self.state;
                }
                Err(e) => {
                    self.child = None;
                    self.status =
                        format!("Kinect bridge unavailable ({e}); using standard webcam tracking.");
                    self.state = BridgeSupervisorState::Unavailable(e.to_string());
                    return &self.state;
                }
            }
        }
        if self.retry_after.is_some_and(|t| now < t) {
            return &self.state;
        }
        let exe = self.override_exe.clone().or_else(kinect_bridge_path);
        let Some(path) = exe.filter(|p| p.is_file()) else {
            self.status =
                "Optional Kinect bridge not found beside lumap; using standard webcam tracking."
                    .to_string();
            self.state = BridgeSupervisorState::Missing;
            return &self.state;
        };
        let mut cmd =
            kinect_bridge_command(&path, std::process::id(), self.tcp_port, self.udp_port);
        match cmd.spawn() {
            Ok(child) => {
                self.child = Some(child);
                self.retry_after = None;
                self.status = "Kinect dark-room bridge running.".to_string();
                self.state = BridgeSupervisorState::Running;
            }
            Err(e) => {
                self.retry_after = Some(now + std::time::Duration::from_secs(3));
                self.status =
                    format!("Could not start Kinect bridge ({e}); using standard webcam tracking.");
                self.state = BridgeSupervisorState::Unavailable(e.to_string());
            }
        }
        &self.state
    }

    /// Terminates and reaps the child process so no USB device remains locked.
    pub fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for KinectBridgeSupervisor {
    fn drop(&mut self) {
        self.stop();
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
#[allow(clippy::unwrap_used)]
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

    #[test]
    fn windows_speech_script_is_fixed_for_every_quote_mark_powershell_knows() {
        let cmd = windows_speech_command();
        let baseline: Vec<&std::ffi::OsStr> = cmd.get_args().collect();
        assert_eq!(
            baseline.last().copied(),
            Some(std::ffi::OsStr::new(WINDOWS_SPEECH_SCRIPT))
        );

        let hostile = [
            "don't",
            "don\u{2019}t",
            "\u{2018}single\u{2019} \u{201c}double\u{201d}",
            "\u{201a}low-single\u{201b} \u{201e}low-double\u{201f}",
            "`backtick` $(calc) ; Remove-Item -Recurse",
            "'); calc # \" ); calc #",
        ];
        for _ in hostile {
            let next = windows_speech_command();
            let args: Vec<&std::ffi::OsStr> = next.get_args().collect();
            assert_eq!(args, baseline);
            assert_eq!(
                args.last().unwrap().to_str().unwrap(),
                WINDOWS_SPEECH_SCRIPT
            );
            assert_eq!(next.get_envs().count(), 0);
        }

        for cmd in posix_speech_commands(std::path::Path::new("/tmp/voice.wav")) {
            let args: Vec<String> = cmd
                .get_args()
                .map(|a| a.to_string_lossy().into_owned())
                .collect();
            assert!(
                args.windows(2).any(|w| w == ["-f", "-"]) || args.iter().any(|a| a == "--stdin"),
                "expected stdin flag in {args:?}"
            );
        }
    }

    #[test]
    fn kinect_supervisor_falls_back_when_absent_and_stops_mock_child_cleanly() {
        let now = std::time::Instant::now();
        let mut missing = KinectBridgeSupervisor::with_exe(
            std::path::PathBuf::from("nonexistent-lumap-kinect-bridge.exe"),
            9470,
            9471,
        );
        missing.set_enabled(true);
        assert_eq!(missing.tick(now), &BridgeSupervisorState::Missing);
        assert!(missing.status().contains("webcam"));

        let cmd = kinect_bridge_command(
            std::path::Path::new("lumap-kinect-bridge.exe"),
            12345,
            9470,
            9471,
        );
        let args: Vec<String> = cmd
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args,
            [
                "--parent-pid",
                "12345",
                "--depth-port",
                "9470",
                "--osc-port",
                "9471"
            ]
        );

        // Spawn a benign mock binary (`cmd.exe` on Windows, `sh` elsewhere) and verify clean stop.
        #[cfg(target_os = "windows")]
        let mock_bin = std::path::PathBuf::from(r"C:\Windows\System32\cmd.exe");
        #[cfg(not(target_os = "windows"))]
        let mock_bin = std::path::PathBuf::from("/bin/sh");
        if mock_bin.is_file() {
            let mut sup = KinectBridgeSupervisor::with_exe(mock_bin, 9470, 9471);
            sup.set_enabled(true);
            let st = sup.tick(now).clone();
            assert!(matches!(
                st,
                BridgeSupervisorState::Running | BridgeSupervisorState::Exited
            ));
            sup.set_enabled(false);
            assert_eq!(sup.state(), &BridgeSupervisorState::Disabled);
        }
    }

    #[test]
    fn audio_output_format_parsers_handle_mono_stereo_51_and_71() {
        let mut blob = vec![0u8; 48];
        blob[8..10].copy_from_slice(&0xFFFEu16.to_le_bytes());
        blob[10..12].copy_from_slice(&6u16.to_le_bytes());
        blob[12..16].copy_from_slice(&48_000u32.to_le_bytes());
        blob[28..32].copy_from_slice(&0x003Fu32.to_le_bytes());
        assert_eq!(parse_waveformat_blob(&blob), Some((6, 48_000, 0x003F)));
        assert_eq!(parse_waveformat_blob(&[0u8; 10]), None);

        let parsed =
            parse_audio_output_formats("AVR HDMI|6|63|48000\nSpeakers|2|3|48000\nTiny|1|4|44100\n");
        assert_eq!(parsed.len(), 3);
        assert_eq!(
            parsed[0].topology(),
            lumap_core::room_sound::SpeakerTopology::Surround51
        );
        assert!(parsed[0].is_default);
        assert!(!parsed[1].is_default);
        assert_eq!(
            parsed[2].topology(),
            lumap_core::room_sound::SpeakerTopology::Mono
        );
    }

    #[test]
    fn local_file_url_formats_windows_and_unix_paths_with_fragments() {
        let win = std::path::Path::new(r"\\?\C:\Program Files\lumap\docs\rig\camera.html");
        assert_eq!(
            local_file_url(win, Some("phone-camera")),
            "file:///C:/Program%20Files/lumap/docs/rig/camera.html#phone-camera"
        );
        let posix = std::path::Path::new("/usr/share/lumap/docs/get-started/window.html");
        assert_eq!(
            local_file_url(posix, None),
            "file:///usr/share/lumap/docs/get-started/window.html"
        );
    }
}
