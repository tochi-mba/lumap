//! Which monitor each display is, whatever number the system gives it today.
//!
//! Windows numbers its displays afresh when one is plugged in, taken away or made by a program,
//! so `\\.\DISPLAY2` may be the projector tonight and the laptop's own screen tomorrow. The
//! monitor's device path stays: it names the model and the connection. winit does not give it,
//! and every crate lumap has that could ask Windows for it needs unsafe code, so a hidden
//! `PowerShell` asks (`EnumDisplayDevices`, and WMI for the kind of connection), the way
//! `awake.rs` holds the displays on.
//!
//! A device path may hold a serial number, so it never leaves that `PowerShell`: it is made into
//! two short digests there, and only those come back. They are not logged either.
//!
//! macOS and Linux keep their displays' names, so there is nothing to ask there.

use super::awake::System;
use lumap_core::project::DisplayIdentity;
use std::sync::mpsc::{channel, Receiver};

/// What sort of display it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    /// A monitor or a projector on a cable, or on a wireless link.
    #[default]
    Plain,
    /// The computer's own screen.
    BuiltIn,
    /// No screen at all: made by a program, an extra-screen driver or a remote desktop.
    Virtual,
}

/// One display, as the system's own list of monitors has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    /// Its name today, e.g. `\\.\DISPLAY2`.
    pub name: String,
    /// Which monitor it is; `None` when the system did not say.
    pub identity: Option<DisplayIdentity>,
    /// What sort of display it is.
    pub kind: Kind,
}

/// Prints one line for each monitor on the desktop, `display|name|flags|adapter|model|monitor|link`,
/// then `done`: `model` and `monitor` are digests, `link` is how it is connected (empty when WMI
/// does not say). Any error ends it before `done`.
const SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
$list = Add-Type -PassThru -Name Displays -Namespace Lumap -MemberDefinition '
[StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
public struct Device {
    public int Size;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Name;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Words;
    public int Flags;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Id;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Key;
}
[DllImport("user32.dll", CharSet = CharSet.Unicode)]
static extern bool EnumDisplayDevicesW(string of, uint index, ref Device device, uint flags);
public static Device[] All(string of, uint flags) {
    var all = new System.Collections.Generic.List<Device>();
    for (uint i = 0; i < 64; i++) {
        var d = new Device();
        d.Size = Marshal.SizeOf(d);
        if (!EnumDisplayDevicesW(of, i, ref d, flags)) break;
        all.Add(d);
    }
    return all.ToArray();
}' | Where-Object { $_.Name -eq 'Displays' }
$sha = [Security.Cryptography.SHA256]::Create()
function Get-Mark([string]$text) {
    $bytes = $sha.ComputeHash([Text.Encoding]::UTF8.GetBytes($text.ToUpperInvariant()))
    ([BitConverter]::ToString($bytes) -replace '-', '').Substring(0, 16)
}
$links = @{}
try {
    Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorConnectionParams -OperationTimeoutSec 3 | ForEach-Object {
        $links[($_.InstanceName -replace '_\d+$', '').ToUpperInvariant()] = [uint32]$_.VideoOutputTechnology
    }
} catch { }
foreach ($a in $list::All([NullString]::Value, 0)) {
    if (-not ($a.Flags -band 1)) { continue }
    $adapter = (($a.Id -split '\\') | Select-Object -First 2) -join '/'
    foreach ($m in $list::All($a.Name, 1)) {
        if (-not ($m.Flags -band 1)) { continue }
        $path = $m.Id -split '#'
        $link = $links["DISPLAY\$($path[1])\$($path[2])".ToUpperInvariant()]
        'display|{0}|{1}|{2}|{3}|{4}|{5}' -f $a.Name, $a.Flags, $adapter, (Get-Mark $path[1]), (Get-Mark "$($path[1])#$($path[2])"), $link
    }
}
'done'
"#;

/// Starts reading which monitor each display is, on a thread: it takes a second or more. The
/// answer is `None` when the system would not say. `None` at once where there is nothing to ask.
#[must_use]
pub fn ask() -> Option<Receiver<Option<Vec<Seen>>>> {
    if System::current() != System::Windows {
        return None;
    }
    let (tell, answer) = channel();
    std::thread::Builder::new()
        .name("lumap-displays".into())
        .spawn(move || {
            let args = ["-NoProfile", "-NonInteractive", "-Command", SCRIPT];
            let said = super::device_status::output("powershell", &args);
            let _ = tell.send(said.as_deref().and_then(parse));
        })
        .ok()?;
    Some(answer)
}

/// `DISPLAY_DEVICE_MIRRORING_DRIVER` and `DISPLAY_DEVICE_REMOTE`: no screen of its own.
const NO_SCREEN: u32 = 0x0400_0008;

/// The kinds of connection (`D3DKMDT_VIDEO_OUTPUT_TECHNOLOGY`) inside a computer: LVDS, embedded
/// `DisplayPort`, embedded UDI, and "internal".
const INSIDE: [u32; 4] = [6, 11, 13, 0x8000_0000];

/// A wireless projector (Miracast).
const WIRELESS: u32 = 15;

/// A display a driver made up (`INDIRECT_VIRTUAL`).
const MADE_UP: u32 = 17;

fn kind(flags: u32, adapter: &str, link: Option<u32>) -> Kind {
    let adapter = adapter.to_ascii_uppercase();
    // A graphics card or a USB display adapter hangs on a bus; an adapter with none is software.
    // The one exception is the plain driver of a computer whose card has no driver yet.
    let software = (adapter.starts_with("ROOT/") || adapter.starts_with("SWD/"))
        && !adapter.contains("BASICDISPLAY");
    match link {
        Some(WIRELESS) => Kind::Plain,
        Some(link) if INSIDE.contains(&link) => Kind::BuiltIn,
        _ if flags & NO_SCREEN != 0 || link == Some(MADE_UP) || software => Kind::Virtual,
        _ => Kind::Plain,
    }
}

/// Reads what [`SCRIPT`] printed; `None` when it did not come to its end. Two monitors that show
/// the same desktop are one display: the one that is not the computer's own screen names it.
fn parse(text: &str) -> Option<Vec<Seen>> {
    let mut all: Vec<Seen> = Vec::new();
    let mut whole = false;
    for line in text.lines().map(str::trim) {
        if line == "done" {
            whole = true;
        }
        let parts: Vec<&str> = line.split('|').collect();
        let ["display", name, flags, adapter, model, monitor, link] = parts[..] else {
            continue;
        };
        let seen = Seen {
            name: name.to_string(),
            identity: DisplayIdentity::new(model, monitor),
            kind: kind(flags.parse().unwrap_or(0), adapter, link.parse().ok()),
        };
        match all.iter_mut().find(|s| s.name == seen.name) {
            Some(twin) if twin.kind == Kind::BuiltIn => *twin = seen,
            Some(_) => {}
            None => all.push(seen),
        }
    }
    whole.then_some(all)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const LAPTOP: &str = r"display|\\.\DISPLAY1|5|PCI/VEN_8086&DEV_9B41|00112233445566AA|1111111111111111|2147483648";
    const PROJECTOR: &str =
        r"display|\\.\DISPLAY2|1|PCI/VEN_8086&DEV_9B41|AABBCCDDEEFF0011|2222222222222222|5";

    #[test]
    fn a_whole_answer_names_every_monitor_and_half_an_answer_none() {
        let seen = parse(&format!("{LAPTOP}\r\n{PROJECTOR}\r\ndone\r\n")).unwrap();
        assert_eq!(seen.len(), 2);
        assert_eq!(
            (seen[0].name.as_str(), seen[0].kind),
            (r"\\.\DISPLAY1", Kind::BuiltIn)
        );
        assert_eq!(seen[1].kind, Kind::Plain);
        assert_eq!(
            seen[1].identity,
            DisplayIdentity::new("aabbccddeeff0011", "2222222222222222")
        );
        assert_eq!(parse(&format!("{LAPTOP}\n")), None, "it stopped half way");
        assert!(parse("done").unwrap().is_empty(), "no display on a desktop");
    }

    #[test]
    fn a_display_made_by_a_program_or_a_remote_desktop_is_told_from_a_screen() {
        // An extra-screen driver, a remote desktop, a mirror driver, and what the link says.
        assert_eq!(kind(1, "Root/ParsecVDA", None), Kind::Virtual);
        assert_eq!(kind(1, "SWD/REMOTEDISPLAYENUM", None), Kind::Virtual);
        assert_eq!(kind(0x0400_0001, "", None), Kind::Virtual);
        assert_eq!(kind(0x9, "PCI/VEN_10DE", None), Kind::Virtual);
        assert_eq!(kind(1, "PCI/VEN_10DE", Some(17)), Kind::Virtual);
        // Real ones: HDMI, a USB adapter, a wireless projector, a card with no driver yet.
        assert_eq!(kind(1, "PCI/VEN_10DE", Some(5)), Kind::Plain);
        assert_eq!(kind(1, "USB/VID_17E9&PID_6006", Some(16)), Kind::Plain);
        assert_eq!(kind(1, "SWD/WIFIDISPLAY", Some(15)), Kind::Plain);
        assert_eq!(kind(5, "ROOT/BasicDisplay", None), Kind::Plain);
        assert_eq!(kind(5, "PCI/VEN_8086", Some(11)), Kind::BuiltIn);
    }

    #[test]
    fn a_laptop_and_a_projector_that_show_the_same_are_the_projector() {
        let twin = PROJECTOR.replace("DISPLAY2", "DISPLAY1");
        for text in [
            format!("{LAPTOP}\n{twin}\ndone"),
            format!("{twin}\n{LAPTOP}\ndone"),
        ] {
            let seen = parse(&text).unwrap();
            assert_eq!(seen.len(), 1);
            assert_eq!(seen[0].kind, Kind::Plain);
            assert_eq!(
                seen[0].identity,
                DisplayIdentity::new("AABBCCDDEEFF0011", "2222222222222222")
            );
        }
    }

    /// The monitor's own path may hold a serial number: the script prints digests of it only.
    #[test]
    fn a_monitors_own_words_never_leave_the_helper() {
        let printed = SCRIPT.lines().find(|l| l.contains("'display|")).unwrap();
        for private in ["$m.Id", "$m.Name", "$m.Key", "$m.Words", "$a.Key"] {
            assert!(!printed.contains(private), "{printed}");
        }
        assert_eq!(
            printed.matches("$path[").count(),
            printed.matches("Get-Mark $path[1]").count()
                + 2 * printed
                    .matches("Get-Mark \"$($path[1])#$($path[2])\"")
                    .count(),
            "{printed}"
        );
        // A path that did get out is no identity, so it could not be kept.
        let raw = r"display|\\.\DISPLAY2|1|PCI/X|ACR0123|5&1a2b&0&UID4352|5";
        assert_eq!(
            parse(&format!("{raw}\ndone")).unwrap()[0].identity,
            None::<DisplayIdentity>
        );
    }
}
