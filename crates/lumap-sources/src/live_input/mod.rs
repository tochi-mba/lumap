//! Live inputs: textures shared by another application on the same machine. Each platform has
//! its own protocol (Spout on Windows, Syphon on macOS), so this is the one place that knows
//! which exist, which this build carries, and how to open one. Nothing outside this module
//! mentions a platform.

pub mod actioncam_wifi;
pub mod awake;
pub mod camera;
pub mod clipboard;
pub mod depth_bridge;
pub mod device_status;
pub mod display_id;
pub mod feed;
pub mod gamepad;
pub mod input_inject;
pub mod kinect;
pub mod kinect_camera;
pub mod kinect_probe;
pub mod localtime;
pub mod newest;
pub mod notice_colour;
pub mod notice_frame;
pub mod notice_pictures;
pub mod notices;
pub mod now_playing;
pub mod os;
pub mod screens;
#[cfg(feature = "spout")]
pub mod spout;
pub mod startup;
pub mod system_sound;
pub mod telemetry;
pub mod web_page;

/// A command for a console program (ffmpeg, ffprobe) that never opens a console window. lumap is
/// a windowed app on Windows, where a console child would otherwise pop up its own black
/// terminal, possibly over a projector.
pub fn background(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    quiet_command(program, false)
}

/// A [`background`] command for work nobody waits for with a finger on GO, like listening to a
/// song: on Windows the program runs below everything else, so pictures and sound go first.
pub fn unhurried(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    quiet_command(program, true)
}

#[cfg(target_os = "windows")]
fn system_tool_relpath(name: &str) -> Option<&'static str> {
    if name.eq_ignore_ascii_case("powershell") || name.eq_ignore_ascii_case("powershell.exe") {
        Some(r"System32\WindowsPowerShell\v1.0\powershell.exe")
    } else if name.eq_ignore_ascii_case("netsh") || name.eq_ignore_ascii_case("netsh.exe") {
        Some(r"System32\netsh.exe")
    } else if name.eq_ignore_ascii_case("curl") || name.eq_ignore_ascii_case("curl.exe") {
        Some(r"System32\curl.exe")
    } else if name.eq_ignore_ascii_case("tar") || name.eq_ignore_ascii_case("tar.exe") {
        Some(r"System32\tar.exe")
    } else if name.eq_ignore_ascii_case("cmd") || name.eq_ignore_ascii_case("cmd.exe") {
        Some(r"System32\cmd.exe")
    } else {
        None
    }
}

#[cfg(target_os = "windows")]
fn resolve_system_program(program: &std::ffi::OsStr) -> std::ffi::OsString {
    if let Some(rel) = program.to_str().and_then(system_tool_relpath) {
        let root = std::env::var_os("SystemRoot")
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| std::ffi::OsString::from(r"C:\Windows"));
        let candidate = std::path::PathBuf::from(root).join(rel);
        if candidate.is_file() {
            return candidate.into_os_string();
        }
    }
    program.to_os_string()
}

#[cfg_attr(not(windows), allow(unused_variables, unused_mut))]
fn quiet_command(program: impl AsRef<std::ffi::OsStr>, unhurried: bool) -> std::process::Command {
    #[cfg(target_os = "windows")]
    let mut command = std::process::Command::new(resolve_system_program(program.as_ref()));
    #[cfg(not(target_os = "windows"))]
    let mut command = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
        let priority = if unhurried {
            BELOW_NORMAL_PRIORITY_CLASS
        } else {
            0
        };
        command.creation_flags(CREATE_NO_WINDOW | priority);
    }
    command
}

/// Spawns `command`, drains stdout and stderr concurrently on reader threads so large output
/// never deadlocks the pipe buffer, and kills + reaps the child if it exceeds `timeout`.
pub(crate) fn run_with_timeout(
    command: &mut std::process::Command,
    timeout: std::time::Duration,
) -> std::io::Result<std::process::Output> {
    use std::io::Read as _;
    use std::process::Stdio;
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let read_pipe = |pipe: Option<Box<dyn std::io::Read + Send>>| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut r) = pipe {
                let _ = r.read_to_end(&mut buf);
            }
            buf
        })
    };
    let stdout_pipe = child
        .stdout
        .take()
        .map(|s| Box::new(s) as Box<dyn std::io::Read + Send>);
    let stderr_pipe = child
        .stderr
        .take()
        .map(|s| Box::new(s) as Box<dyn std::io::Read + Send>);
    let stdout_thread = read_pipe(stdout_pipe);
    let stderr_thread = read_pipe(stderr_pipe);
    let deadline = std::time::Instant::now() + timeout;
    let mut sleep_ms = 1u64;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                let now = std::time::Instant::now();
                if now >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = stdout_thread.join();
                    let _ = stderr_thread.join();
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::TimedOut,
                        format!("command timed out after {:.1} s", timeout.as_secs_f64()),
                    ));
                }
                let rem = deadline.saturating_duration_since(now);
                std::thread::sleep(std::time::Duration::from_millis(sleep_ms).min(rem));
                sleep_ms = (sleep_ms * 2).min(10);
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_thread.join();
                let _ = stderr_thread.join();
                return Err(e);
            }
        }
    };
    let stdout = stdout_thread.join().unwrap_or_default();
    let stderr = stderr_thread.join().unwrap_or_default();
    Ok(std::process::Output {
        status,
        stdout,
        stderr,
    })
}

use crate::{FrameSource, SourceError};

/// A live-input protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Provider {
    /// Spout 2 (Windows, DirectX shared textures).
    Spout,
    /// Syphon (macOS, `IOSurface`).
    Syphon,
}

impl Provider {
    /// Every provider lumap knows of.
    pub const ALL: [Self; 2] = [Self::Spout, Self::Syphon];

    /// The name used in project files and messages.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Spout => "spout",
            Self::Syphon => "syphon",
        }
    }

    /// The platform the protocol belongs to.
    #[must_use]
    pub fn platform(self) -> &'static str {
        match self {
            Self::Spout => "Windows",
            Self::Syphon => "macOS",
        }
    }

    /// Whether this build can open the provider. Spout is compiled in with the `spout` feature
    /// (native on Windows, a never-connected stand-in elsewhere so a show file still opens).
    #[must_use]
    pub fn available(self) -> bool {
        match self {
            Self::Spout => cfg!(feature = "spout"),
            Self::Syphon => false,
        }
    }
}

/// The providers this build can open.
#[must_use]
pub fn available() -> Vec<Provider> {
    Provider::ALL
        .into_iter()
        .filter(|p| p.available())
        .collect()
}

/// The Spout senders on this machine as a running receiver last listed them; empty without
/// Spout (other platforms, or a build without the `spout` feature) or with no receiver open.
#[must_use]
pub fn spout_senders() -> Vec<String> {
    #[cfg(feature = "spout")]
    {
        spout::senders()
    }
    #[cfg(not(feature = "spout"))]
    {
        Vec::new()
    }
}

/// Opens a live input, or says why it cannot be opened here. The error names the platform the
/// protocol belongs to, so a project written on a PC reads sensibly on a Mac and back.
pub fn open(
    id: &str,
    provider: Provider,
    sender: &str,
) -> Result<Box<dyn FrameSource>, SourceError> {
    match provider {
        #[cfg(feature = "spout")]
        Provider::Spout => Ok(Box::new(spout::SpoutReceiver::new(sender))),
        _ => {
            let _ = sender;
            Err(SourceError::Unavailable(id.to_string(), provider.name()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn providers_name_their_platform_and_only_the_native_one_is_available() {
        assert_eq!(Provider::Spout.name(), "spout");
        assert_eq!(Provider::Syphon.platform(), "macOS");
        assert!(!Provider::Syphon.available());
        assert_eq!(Provider::Spout.available(), cfg!(feature = "spout"));
        let here = available();
        assert!(here.iter().all(|p| p.available()));
        assert!(!here.contains(&Provider::Syphon));
        let Err(err) = open("cam", Provider::Syphon, "Server") else {
            panic!("Syphon cannot open here")
        };
        assert!(matches!(err, SourceError::Unavailable(ref id, "syphon") if id == "cam"));
        if Provider::Spout.available() {
            assert!(open("tex", Provider::Spout, "Resolume").is_ok());
        } else {
            assert!(open("tex", Provider::Spout, "Resolume").is_err());
        }
    }
}
