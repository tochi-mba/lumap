//! Stdin-capable supervisor controller for the optional `lumap-kinect-bridge` sidecar.
//!
//! Spawns the sidecar with `--parent-pid`, `--depth-port`, `--osc-port`, `--sensor`, and
//! `--wall-z`, pipes stdin for live `TILT` and `WALL_Z` control, drains stderr on a dedicated
//! thread keeping only the last non-empty line, and applies a 5-try exponential backoff cap.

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

/// Maximum consecutive launch/exit attempts before stopping until the user presses Try again.
pub const KINECT_MAX_RETRIES: u32 = 5;
/// Plain-English status after [`KINECT_MAX_RETRIES`] failed tries.
pub const KINECT_GAVE_UP_STATUS: &str =
    "The Kinect helper would not start. lumap will not try again until you press Try again.";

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
    /// Stopped retrying after [`KINECT_MAX_RETRIES`] failures until the user presses Try again.
    GaveUp,
}

use std::io::Write as _;

/// Maximum characters kept from the helper's last stderr line.
const MAX_STDERR_LINE_CHARS: usize = 240;
/// Default wall distance passed to the bridge when unspecified or non-finite.
const DEFAULT_WALL_Z_M: f32 = 2.2;
/// Minimum clamped wall distance in meters.
const MIN_WALL_Z_M: f32 = 0.5;
/// Maximum clamped wall distance in meters.
const MAX_WALL_Z_M: f32 = 8.0;
/// Minimum clamped Kinect v1 tilt angle in degrees.
const MIN_TILT_DEG: i8 = -27;
/// Maximum clamped Kinect v1 tilt angle in degrees.
const MAX_TILT_DEG: i8 = 27;

/// Sensor generation selector passed as `--sensor` to `lumap-kinect-bridge`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum KinectSensorArg {
    /// Let the bridge auto-detect v1 or v2 hardware.
    #[default]
    Auto,
    /// Force Kinect v1 (Xbox 360).
    V1,
    /// Force Kinect v2 (Xbox One).
    V2,
}

impl KinectSensorArg {
    /// Command-line flag value for `--sensor`.
    #[must_use]
    pub const fn as_flag(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::V1 => "v1",
            Self::V2 => "v2",
        }
    }
}

/// Launch configuration for [`KinectBridgeController`].
#[derive(Debug, Clone, PartialEq)]
pub struct KinectBridgeConfig {
    /// Which sensor generation the bridge should open.
    pub sensor: KinectSensorArg,
    /// Distance from the Kinect to the projection wall, in meters (`0.5..=8.0`).
    pub wall_z_m: f32,
    /// Explicit sidecar executable override (used in tests or custom installs).
    pub override_exe: Option<std::path::PathBuf>,
}

impl Default for KinectBridgeConfig {
    fn default() -> Self {
        Self {
            sensor: KinectSensorArg::Auto,
            wall_z_m: DEFAULT_WALL_Z_M,
            override_exe: None,
        }
    }
}

/// Clamps wall distance in meters into `0.5..=8.0`, falling back to `2.2` for non-finite values.
#[must_use]
pub fn clamp_wall_z(meters: f32) -> f32 {
    if meters.is_finite() {
        meters.clamp(MIN_WALL_Z_M, MAX_WALL_Z_M)
    } else {
        DEFAULT_WALL_Z_M
    }
}

/// Formats a clamped `TILT <deg>\n` command for the bridge stdin pipe.
#[must_use]
pub fn format_tilt_command(degrees: i8) -> String {
    format!("TILT {}\n", degrees.clamp(MIN_TILT_DEG, MAX_TILT_DEG))
}

/// Formats a clamped `WALL_Z <m:.3>\n` command for the bridge stdin pipe.
#[must_use]
pub fn format_wall_z_command(meters: f32) -> String {
    format!("WALL_Z {:.3}\n", clamp_wall_z(meters))
}

/// Builds the hidden background command launching `lumap-kinect-bridge` with piped stdin/stderr.
#[must_use]
pub fn kinect_controller_command(
    exe_path: &std::path::Path,
    parent_pid: u32,
    tcp_port: u16,
    udp_port: u16,
    config: &KinectBridgeConfig,
) -> std::process::Command {
    let mut cmd = super::background(exe_path);
    let wall_z = format!("{:.3}", clamp_wall_z(config.wall_z_m));
    cmd.args([
        "--parent-pid",
        &parent_pid.to_string(),
        "--depth-port",
        &tcp_port.to_string(),
        "--osc-port",
        &udp_port.to_string(),
        "--sensor",
        config.sensor.as_flag(),
        "--wall-z",
        &wall_z,
    ])
    .stdin(std::process::Stdio::piped())
    .stdout(std::process::Stdio::null())
    .stderr(std::process::Stdio::piped());
    cmd
}

struct StderrCapture {
    last: std::sync::Arc<std::sync::Mutex<Option<String>>>,
}

impl StderrCapture {
    fn attach(stderr: Option<std::process::ChildStderr>) -> Self {
        let last = std::sync::Arc::new(std::sync::Mutex::new(None));
        if let Some(stream) = stderr {
            let last_ref = std::sync::Arc::clone(&last);
            let _ = std::thread::Builder::new()
                .name("lumap-kinect-err".into())
                .spawn(move || {
                    use std::io::BufRead as _;
                    for line in std::io::BufReader::new(stream)
                        .lines()
                        .map_while(Result::ok)
                    {
                        let trimmed = line.trim();
                        if !trimmed.is_empty() {
                            let kept: String =
                                trimmed.chars().take(MAX_STDERR_LINE_CHARS).collect();
                            if let Ok(mut guard) = last_ref.lock() {
                                *guard = Some(kept);
                            }
                        }
                    }
                });
        }
        Self { last }
    }

    fn take_last(&self) -> Option<String> {
        self.last
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

fn retry_delay(failures: u32) -> std::time::Duration {
    let shift = failures.saturating_sub(1).min(4);
    std::time::Duration::from_secs(2u64 << shift)
}

fn format_stopped_status(detail: &str) -> String {
    let detail = detail.trim_end_matches('.');
    format!(
        "The Kinect helper stopped: {detail}. Check that the Kinect is plugged in and has power, then Try again."
    )
}

fn spawn_error_reason(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => {
            "permission denied (check app permissions)".to_string()
        }
        std::io::ErrorKind::NotFound => "helper program not found".to_string(),
        _ => e.to_string(),
    }
}

/// Supervises the optional `lumap-kinect-bridge` sidecar with live stdin control commands.
pub struct KinectBridgeController {
    enabled: bool,
    config: KinectBridgeConfig,
    child: Option<std::process::Child>,
    stdin: Option<std::process::ChildStdin>,
    stderr: Option<StderrCapture>,
    tcp_port: u16,
    udp_port: u16,
    retry_after: Option<std::time::Instant>,
    attempts: u32,
    gave_up: bool,
    last_error: Option<String>,
    status: String,
    state: BridgeSupervisorState,
}

impl KinectBridgeController {
    /// Creates a disabled controller targeting `tcp_port` and `udp_port`.
    #[must_use]
    pub fn new(tcp_port: u16, udp_port: u16) -> Self {
        Self {
            enabled: false,
            config: KinectBridgeConfig::default(),
            child: None,
            stdin: None,
            stderr: None,
            tcp_port,
            udp_port,
            retry_after: None,
            attempts: 0,
            gave_up: false,
            last_error: None,
            status: "Using standard webcam tracking".to_string(),
            state: BridgeSupervisorState::Disabled,
        }
    }

    /// Updates the TCP depth and UDP OSC ports used on the next launch.
    pub fn set_ports(&mut self, tcp_port: u16, udp_port: u16) {
        self.tcp_port = tcp_port;
        self.udp_port = udp_port;
    }

    /// Replaces the bridge launch configuration used on the next launch.
    pub fn set_config(&mut self, config: KinectBridgeConfig) {
        self.config = config;
    }

    /// Enables or disables the bridge. Disabling stops any running child cleanly; transitioning
    /// from disabled to enabled clears the retry cap and backoff.
    pub fn set_enabled(&mut self, enabled: bool) {
        let turning_on = enabled && !self.enabled;
        self.enabled = enabled;
        if !enabled {
            self.stop_async();
            self.attempts = 0;
            self.gave_up = false;
            self.retry_after = None;
            self.last_error = None;
            self.state = BridgeSupervisorState::Disabled;
            self.status = "Using standard webcam tracking".to_string();
        } else if turning_on {
            self.attempts = 0;
            self.gave_up = false;
            self.retry_after = None;
            self.last_error = None;
        }
    }

    /// Stops any running child cleanly, applies `config` and ports, and resets retry counters so
    /// the next [`Self::tick`] starts fresh.
    pub fn restart_with(&mut self, config: KinectBridgeConfig, tcp_port: u16, udp_port: u16) {
        self.stop();
        self.config = config;
        self.tcp_port = tcp_port;
        self.udp_port = udp_port;
        self.attempts = 0;
        self.gave_up = false;
        self.retry_after = None;
        self.last_error = None;
        if self.enabled {
            self.state = BridgeSupervisorState::Exited;
        }
    }

    /// Clears the retry cap, backoff delay, and last error so the next [`Self::tick`] retries.
    pub fn try_again(&mut self) {
        self.attempts = 0;
        self.gave_up = false;
        self.retry_after = None;
        self.last_error = None;
        if self.enabled && self.child.is_none() {
            self.state = BridgeSupervisorState::Exited;
        }
    }

    fn send_line(&mut self, line: &str) -> bool {
        if self.child.is_none() {
            return false;
        }
        let Some(stdin) = self.stdin.as_mut() else {
            return false;
        };
        stdin.write_all(line.as_bytes()).is_ok() && stdin.flush().is_ok()
    }

    /// Sends a clamped `TILT <deg>\n` command (`-27..=27`) over piped stdin.
    /// Returns `false` if no child is running or writing failed.
    pub fn send_tilt(&mut self, degrees: i8) -> bool {
        let cmd = format_tilt_command(degrees);
        self.send_line(&cmd)
    }

    /// Sends a clamped `WALL_Z <m:.3>\n` command (`0.5..=8.0`) over piped stdin.
    /// Returns `false` if no child is running or writing failed.
    pub fn send_wall_z(&mut self, meters: f32) -> bool {
        let cmd = format_wall_z_command(meters);
        self.send_line(&cmd)
    }

    /// Number of launch attempts made since the last enable, restart, or [`Self::try_again`].
    #[must_use]
    pub const fn attempts(&self) -> u32 {
        self.attempts
    }

    /// Last non-empty stderr line printed by the helper (or spawn error reason), when known.
    #[must_use]
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Current plain-English supervisor status.
    #[must_use]
    pub fn status(&self) -> &str {
        &self.status
    }

    /// Latest supervisor state.
    #[must_use]
    pub const fn state(&self) -> &BridgeSupervisorState {
        &self.state
    }

    /// True when a child process is currently running.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.child.is_some() && matches!(self.state, BridgeSupervisorState::Running)
    }

    /// True when the controller is enabled.
    #[must_use]
    pub const fn enabled(&self) -> bool {
        self.enabled
    }

    fn record_failure(&mut self, now: std::time::Instant, detail: String, unavailable: bool) {
        log::warn!(
            "Kinect helper try {}/{} stopped: {}",
            self.attempts,
            KINECT_MAX_RETRIES,
            detail
        );
        self.last_error = Some(detail.clone());
        if self.attempts >= KINECT_MAX_RETRIES {
            self.gave_up = true;
            self.retry_after = None;
            self.status = KINECT_GAVE_UP_STATUS.to_string();
            self.state = BridgeSupervisorState::GaveUp;
        } else {
            self.retry_after = Some(now + retry_delay(self.attempts));
            self.status = format_stopped_status(&detail);
            self.state = if unavailable {
                BridgeSupervisorState::Unavailable(detail)
            } else {
                BridgeSupervisorState::Exited
            };
        }
    }

    fn poll_running_child(&mut self, now: std::time::Instant) -> bool {
        let Some(child) = self.child.as_mut() else {
            return false;
        };
        match child.try_wait() {
            Ok(None) => {
                self.state = BridgeSupervisorState::Running;
            }
            Ok(Some(code)) => {
                self.child = None;
                self.stdin = None;
                let captured = self.stderr.take().and_then(|s| s.take_last());
                let detail = captured.unwrap_or_else(|| {
                    let c = code
                        .code()
                        .map_or_else(|| "unknown".to_string(), |n| n.to_string());
                    format!("exit code {c}")
                });
                self.record_failure(now, detail, false);
            }
            Err(e) => {
                self.child = None;
                self.stdin = None;
                self.stderr = None;
                self.record_failure(now, e.to_string(), true);
            }
        }
        true
    }

    fn spawn_bridge(&mut self, now: std::time::Instant) {
        let exe = self.config.override_exe.clone().or_else(kinect_bridge_path);
        let Some(path) = exe.filter(|p| p.is_file()) else {
            self.status =
                "Optional Kinect bridge not found beside lumap; using standard webcam tracking."
                    .to_string();
            self.state = BridgeSupervisorState::Missing;
            return;
        };
        self.attempts += 1;
        log::info!(
            "Starting Kinect helper (try {}/{}).",
            self.attempts,
            KINECT_MAX_RETRIES
        );
        let mut cmd = kinect_controller_command(
            &path,
            std::process::id(),
            self.tcp_port,
            self.udp_port,
            &self.config,
        );
        match cmd.spawn() {
            Ok(mut child) => {
                self.stdin = child.stdin.take();
                self.stderr = Some(StderrCapture::attach(child.stderr.take()));
                self.child = Some(child);
                self.retry_after = None;
                self.status = "Kinect dark-room bridge running.".to_string();
                self.state = BridgeSupervisorState::Running;
            }
            Err(e) => self.record_failure(now, spawn_error_reason(&e), true),
        }
    }

    /// Advances supervisor state: polls a running child or spawns with exponential backoff
    /// (2, 4, 8, 16, 32 s) up to [`KINECT_MAX_RETRIES`] attempts.
    pub fn tick(&mut self, now: std::time::Instant) -> &BridgeSupervisorState {
        if !self.enabled {
            self.stop_async();
            self.state = BridgeSupervisorState::Disabled;
            return &self.state;
        }
        if self.poll_running_child(now) {
            return &self.state;
        }
        if self.gave_up || self.retry_after.is_some_and(|t| now < t) {
            return &self.state;
        }
        if self.attempts >= KINECT_MAX_RETRIES {
            self.gave_up = true;
            self.status = KINECT_GAVE_UP_STATUS.to_string();
            self.state = BridgeSupervisorState::GaveUp;
            return &self.state;
        }
        self.spawn_bridge(now);
        &self.state
    }

    /// Sends `QUIT`, closes piped stdin, and waits briefly before terminating so the sensor IR
    /// projector shuts off cleanly and no USB device stays locked.
    pub fn stop(&mut self) {
        if let Some(mut stdin) = self.stdin.take() {
            let _ = stdin.write_all(b"QUIT\n");
            let _ = stdin.flush();
        }
        if let Some(child) = self.child.take() {
            reap_child(child);
        }
        self.stderr = None;
    }

    /// Sends `QUIT`, closes piped stdin, and reaps the child process on a background
    /// `"lumap-kinect-stop"` thread so disabling or unplugging the Kinect never blocks the UI.
    pub fn stop_async(&mut self) {
        let stdin = self.stdin.take();
        let child = self.child.take();
        let stderr = self.stderr.take();
        if stdin.is_none() && child.is_none() {
            return;
        }
        if let Err(e) = std::thread::Builder::new()
            .name("lumap-kinect-stop".into())
            .spawn(move || {
                if let Some(mut stdin) = stdin {
                    let _ = stdin.write_all(b"QUIT\n");
                    let _ = stdin.flush();
                }
                if let Some(child) = child {
                    reap_child(child);
                }
                drop(stderr);
            })
        {
            log::warn!("could not start Kinect stop reaper thread: {e}");
        }
    }
}

fn reap_child(mut child: std::process::Child) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(450);
    let mut exited = false;
    while std::time::Instant::now() < deadline {
        if matches!(child.try_wait(), Ok(Some(_))) {
            exited = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    if !exited {
        let _ = child.kill();
    }
    let _ = child.wait();
}

impl Drop for KinectBridgeController {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn write_fake_script(
        dir: &std::path::Path,
        name: &str,
        body_win: &str,
        body_unix: &str,
    ) -> std::path::PathBuf {
        #[cfg(target_os = "windows")]
        {
            let _ = body_unix;
            let path = dir.join(format!("{name}.cmd"));
            std::fs::write(&path, body_win).unwrap();
            path
        }
        #[cfg(not(target_os = "windows"))]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let _ = body_win;
            let path = dir.join(format!("{name}.sh"));
            std::fs::write(&path, body_unix).unwrap();
            let mut perms = std::fs::metadata(&path).unwrap().permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&path, perms).unwrap();
            path
        }
    }

    #[test]
    fn command_includes_sensor_and_wall_z_args_and_formats_stdin() {
        let cfg = KinectBridgeConfig {
            sensor: KinectSensorArg::V1,
            wall_z_m: 3.45,
            override_exe: None,
        };
        let cmd = kinect_controller_command(
            std::path::Path::new("lumap-kinect-bridge.exe"),
            4242,
            9470,
            9471,
            &cfg,
        );
        let args: Vec<String> = cmd
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args,
            [
                "--parent-pid",
                "4242",
                "--depth-port",
                "9470",
                "--osc-port",
                "9471",
                "--sensor",
                "v1",
                "--wall-z",
                "3.450"
            ]
        );
        assert_eq!(KinectSensorArg::Auto.as_flag(), "auto");
        assert_eq!(KinectSensorArg::V1.as_flag(), "v1");
        assert_eq!(KinectSensorArg::V2.as_flag(), "v2");

        assert_eq!(format_tilt_command(-40), "TILT -27\n");
        assert_eq!(format_tilt_command(12), "TILT 12\n");
        assert_eq!(format_tilt_command(90), "TILT 27\n");
        assert_eq!(format_wall_z_command(0.1), "WALL_Z 0.500\n");
        assert_eq!(format_wall_z_command(2.75), "WALL_Z 2.750\n");
        assert_eq!(format_wall_z_command(12.0), "WALL_Z 8.000\n");
        assert_eq!(format_wall_z_command(f32::NAN), "WALL_Z 2.200\n");
    }

    #[test]
    fn controller_keeps_last_stderr_caps_at_five_tries_and_resets_on_try_again() {
        let dir = tempfile::tempdir().unwrap();
        let script = write_fake_script(
            dir.path(),
            "fake-bridge",
            "@echo off\r\necho first line 1>&2\r\necho last args %* 1>&2\r\nexit /b 2\r\n",
            "#!/bin/sh\necho 'first line' >&2\necho \"last args $*\" >&2\nexit 2\n",
        );

        let mut ctrl = KinectBridgeController::new(9470, 9471);
        ctrl.set_config(KinectBridgeConfig {
            sensor: KinectSensorArg::V2,
            wall_z_m: 3.1,
            override_exe: Some(script),
        });
        assert!(!ctrl.enabled());
        assert!(!ctrl.is_running());
        assert!(!ctrl.send_tilt(5));
        assert!(!ctrl.send_wall_z(2.5));

        ctrl.set_enabled(true);
        assert!(ctrl.enabled());
        let mut now = std::time::Instant::now();
        for attempt in 1..=KINECT_MAX_RETRIES {
            ctrl.tick(now);
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
            while ctrl.state() == &BridgeSupervisorState::Running
                && std::time::Instant::now() < deadline
            {
                std::thread::sleep(std::time::Duration::from_millis(10));
                ctrl.tick(now);
            }
            assert_eq!(ctrl.attempts(), attempt);
            let err = ctrl.last_error().unwrap();
            assert!(err.starts_with("last args "), "got: {err}");
            assert!(err.contains("--sensor v2"), "got: {err}");
            assert!(err.contains("--wall-z 3.100"), "got: {err}");
            if attempt < KINECT_MAX_RETRIES {
                assert_eq!(ctrl.state(), &BridgeSupervisorState::Exited);
                now += retry_delay(attempt);
            } else {
                assert_eq!(ctrl.state(), &BridgeSupervisorState::GaveUp);
                assert_eq!(ctrl.status(), KINECT_GAVE_UP_STATUS);
            }
        }
        assert_eq!(
            ctrl.tick(now + std::time::Duration::from_hours(1)),
            &BridgeSupervisorState::GaveUp
        );
        assert_eq!(ctrl.attempts(), KINECT_MAX_RETRIES);

        ctrl.try_again();
        assert_eq!(ctrl.attempts(), 0);
        assert_eq!(ctrl.last_error(), None);
        ctrl.set_ports(9500, 9501);
        ctrl.restart_with(
            KinectBridgeConfig {
                sensor: KinectSensorArg::V1,
                wall_z_m: 1.8,
                override_exe: None,
            },
            9600,
            9601,
        );
        assert_eq!(ctrl.attempts(), 0);
    }

    #[test]
    fn controller_round_trips_tilt_and_wall_z_over_stdin() {
        let dir = tempfile::tempdir().unwrap();
        let log_path = dir.path().join("stdin.log");
        let script = write_fake_script(
            dir.path(),
            "stdin-echo",
            "@echo off\r\nfindstr \"^\" > \"%~dp0stdin.log\"\r\n",
            "#!/bin/sh\ncat > \"$(dirname \"$0\")/stdin.log\"\n",
        );

        let mut ctrl = KinectBridgeController::new(9470, 9471);
        ctrl.set_config(KinectBridgeConfig {
            sensor: KinectSensorArg::V1,
            wall_z_m: 2.0,
            override_exe: Some(script),
        });
        ctrl.set_enabled(true);
        ctrl.tick(std::time::Instant::now());
        assert!(ctrl.is_running());

        assert!(ctrl.send_tilt(12));
        assert!(ctrl.send_wall_z(3.25));
        // Close stdin so `findstr` / `cat` flushes and exits cleanly before checking the log.
        ctrl.stdin = None;

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        let content = loop {
            if let Ok(text) = std::fs::read_to_string(&log_path) {
                if text.contains("WALL_Z 3.250") {
                    break text;
                }
            }
            assert!(
                std::time::Instant::now() < deadline,
                "timed out waiting for stdin log"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        ctrl.stop();
        let lines: Vec<&str> = content
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        assert_eq!(lines, ["TILT 12", "WALL_Z 3.250"]);
    }
}
