//! Starting lumap when the computer starts.
//!
//! A room that projects all day has to come back by itself after a restart, with nobody at the
//! keyboard. Each system keeps its own list of what to run when somebody signs in; this module is
//! the one place that knows how to read and write that list. Everything else asks through
//! [`StartWithComputer`], which the tests stand in for.
//!
//! On Windows the list is the `Run` key of the user's registry, written by the PowerShell that
//! ships with every Windows (no unsafe code, no extra crate), under the same value name the
//! installer uses, so the app and the installer never add lumap twice. Other systems say they
//! cannot yet.

use super::awake::System;
use std::process::Stdio;

/// The registry key Windows reads at sign-in.
const RUN_KEY: &str = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Run";

/// The value under the `Run` key: the installer's "Start with Windows" writes the same one.
pub const VALUE_NAME: &str = "lumap";

/// What runs when the computer starts.
pub trait StartWithComputer: Send + Sync {
    /// The system's name for the place, for the settings ("Windows"), or `None` where lumap
    /// cannot start with the computer yet.
    fn system(&self) -> Option<&'static str>;

    /// The command lumap is started with, or `None` when it does not start with the computer.
    ///
    /// # Errors
    /// The list could not be read.
    fn read(&self) -> Result<Option<String>, String>;

    /// Starts lumap with `command` from now on, or not at all with `None`.
    ///
    /// # Errors
    /// The list could not be written, or this system has none lumap knows.
    fn write(&self, command: Option<&str>) -> Result<(), String>;
}

/// The command line that starts `program` straight into the show `show`: live, with the
/// ambient scene up, the projector windows on their displays, and a watchdog that starts it
/// again if it ever stops drawing.
#[must_use]
pub fn show_command(program: &std::path::Path, show: &std::path::Path) -> String {
    let quote = |p: &std::path::Path| format!("\"{}\"", p.display());
    format!(
        "{} show {} --start-up --restart-on-stall 30",
        quote(program),
        quote(show)
    )
}

/// This system's list.
#[must_use]
pub fn platform() -> std::sync::Arc<dyn StartWithComputer> {
    std::sync::Arc::new(SystemList(System::current()))
}

/// The list of the system lumap runs on.
struct SystemList(System);

impl StartWithComputer for SystemList {
    fn system(&self) -> Option<&'static str> {
        match self.0 {
            System::Windows => Some("Windows"),
            System::MacOs | System::Other => None,
        }
    }

    fn read(&self) -> Result<Option<String>, String> {
        let Some(script) = script(self.0, Change::Read) else {
            return Ok(None);
        };
        let out = run(&script)?;
        let value = out.trim();
        Ok((!value.is_empty()).then(|| value.to_string()))
    }

    fn write(&self, command: Option<&str>) -> Result<(), String> {
        let change = command.map_or(Change::Remove, Change::Set);
        let script = script(self.0, change)
            .ok_or_else(|| "lumap cannot start with the computer on this system yet".to_string())?;
        run(&script).map(|_| ())
    }
}

/// What to do to the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change<'a> {
    Read,
    Set(&'a str),
    Remove,
}

/// The PowerShell that does `change` on Windows; `None` elsewhere.
///
/// It holds no double quote, so it passes as one argument however the command line is quoted;
/// a double quote in the value is made from `[char]34`, and a single quote is doubled, which
/// is how a single-quoted PowerShell string holds one.
fn script(system: System, change: Change<'_>) -> Option<String> {
    if system != System::Windows {
        return None;
    }
    let target = format!("-Path '{RUN_KEY}' -Name '{VALUE_NAME}'");
    Some(match change {
        Change::Read => {
            format!("(Get-ItemProperty {target} -ErrorAction SilentlyContinue).'{VALUE_NAME}'")
        }
        Change::Remove => {
            format!("Remove-ItemProperty {target} -ErrorAction SilentlyContinue; exit 0")
        }
        Change::Set(value) => {
            let parts: Vec<String> = value
                .split('"')
                .map(|part| format!("'{}'", part.replace('\'', "''")))
                .collect();
            format!(
                "$ErrorActionPreference = 'Stop'; New-Item -Path '{RUN_KEY}' -Force | Out-Null; \
                 Set-ItemProperty {target} -Value ({})",
                parts.join(" + [char]34 + ")
            )
        }
    })
}

/// Runs `script` and returns what it printed, or what went wrong.
fn run(script: &str) -> Result<String, String> {
    let out = super::background("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cannot run PowerShell: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let why = String::from_utf8_lossy(&out.stderr);
        Err(format!(
            "the start-up list could not be changed: {}",
            why.lines()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("no reason given")
                .trim()
        ))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn the_command_starts_the_show_live_and_quotes_both_paths() {
        let line = show_command(
            Path::new(r"C:\Program Files\lumap\lumap.exe"),
            Path::new(r"D:\Rooms\Lounge's wall.lumap.toml"),
        );
        assert_eq!(
            line,
            r#""C:\Program Files\lumap\lumap.exe" show "D:\Rooms\Lounge's wall.lumap.toml" --start-up --restart-on-stall 30"#
        );
    }

    #[test]
    fn windows_writes_its_run_key_and_other_systems_have_no_script() {
        let line = r#""C:\lumap\lumap.exe" show "D:\Bob's room.toml" --start-up"#;
        let set = script(System::Windows, Change::Set(line)).unwrap();
        assert!(!set.contains('"'), "{set}");
        assert!(set.contains(r"'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'"));
        assert!(set.contains("-Name 'lumap'"), "{set}");
        assert!(
            set.ends_with(
                r"-Value ('' + [char]34 + 'C:\lumap\lumap.exe' + [char]34 + ' show ' + [char]34 + 'D:\Bob''s room.toml' + [char]34 + ' --start-up')"
            ),
            "{set}"
        );
        assert!(set.starts_with("$ErrorActionPreference = 'Stop';"));
        let read = script(System::Windows, Change::Read).unwrap();
        assert!(read.ends_with(".'lumap'"), "{read}");
        let remove = script(System::Windows, Change::Remove).unwrap();
        assert!(remove.starts_with("Remove-ItemProperty"), "{remove}");
        for system in [System::MacOs, System::Other] {
            assert_eq!(script(system, Change::Read), None);
            assert_eq!(script(system, Change::Remove), None);
        }
    }

    #[test]
    fn only_windows_says_it_can_and_the_others_refuse_politely() {
        assert_eq!(SystemList(System::Windows).system(), Some("Windows"));
        for system in [System::MacOs, System::Other] {
            let list = SystemList(system);
            assert_eq!(list.system(), None);
            assert_eq!(list.read(), Ok(None));
            assert!(list
                .write(Some("lumap show x"))
                .unwrap_err()
                .contains("cannot"));
            assert!(list.write(None).is_err());
        }
        assert_eq!(
            platform().system().is_some(),
            System::current() == System::Windows
        );
    }
}
