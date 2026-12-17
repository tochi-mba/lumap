//! OS-specific helpers for `lumap-control` (file mode on Unix, `ListenAddr` unwrapping, and
//! asking the OS which network interfaces it has).

use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;

/// Restricts `path` to owner read/write (`0o600`) on Unix. No-op on Windows.
pub(crate) fn restrict_owner_only(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// Extracts an IP socket address from a `tiny_http::ListenAddr`.
#[allow(clippy::unnecessary_wraps, clippy::needless_pass_by_value)]
pub(crate) fn listen_addr_ip(addr: tiny_http::ListenAddr) -> Result<SocketAddr, String> {
    #[cfg_attr(not(unix), allow(clippy::infallible_destructuring_match))]
    match addr {
        tiny_http::ListenAddr::IP(a) => Ok(a),
        #[cfg(unix)]
        tiny_http::ListenAddr::Unix(_) => Err("unix socket".into()),
    }
}

/// What a system tool printed, or nothing when it is missing or failed.
fn tool_output(mut command: std::process::Command) -> String {
    command
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .unwrap_or_default()
}

/// Every network interface's name and IPv4 address, as the OS lists them. It runs a system
/// tool (`Get-NetIPAddress` through PowerShell on Windows, `ip` on Linux, `ifconfig` on macOS
/// and the BSDs), so it blocks, for up to a second or two on Windows: call it from a thread.
/// Empty when the tool is missing.
pub(crate) fn list_ipv4_interfaces() -> Vec<(String, Ipv4Addr)> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Without a console of its own, so a windowed lumap never flashes one.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const SCRIPT: &str = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; \
             Get-NetIPAddress -AddressFamily IPv4 | \
             ForEach-Object { $_.InterfaceAlias + '|' + $_.IPAddress }";
        let mut command = std::process::Command::new("powershell");
        command
            .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
            .creation_flags(CREATE_NO_WINDOW);
        crate::web::nics::parse_pipe_list(&tool_output(command))
    }
    #[cfg(target_os = "linux")]
    {
        let mut command = std::process::Command::new("ip");
        command.args(["-o", "-4", "addr", "show"]);
        crate::web::nics::parse_ip_addr(&tool_output(command))
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        crate::web::nics::parse_ifconfig(&tool_output(std::process::Command::new("ifconfig")))
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = tool_output;
        Vec::new()
    }
}

/// Windows network category seen when inspecting the firewall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkProfile {
    /// Home or studio private network.
    Private,
    /// Coffee-shop or venue public network.
    Public,
    /// Managed domain network.
    Domain,
    /// Could not determine profile (or non-Windows OS).
    Unknown,
}

/// Result of inspecting Windows Firewall for inbound connections to lumap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirewallReport {
    /// Active network profile reported by Windows.
    pub profile: NetworkProfile,
    /// Whether an inbound Allow rule permits `lumap` on Private networks (`None` off Windows).
    pub rule_allows_lumap: Option<bool>,
    /// Error message when Windows Firewall state could not be read.
    pub error: Option<String>,
}

/// Parses `PROFILE=...` and `RULE=...` output from the Windows firewall inspection command.
#[must_use]
pub fn parse_firewall_output(text: &str) -> FirewallReport {
    let mut profile = None;
    let mut rule = None;
    for raw in text.lines() {
        let line = raw.trim();
        if let Some(val) = line.strip_prefix("PROFILE=") {
            profile = Some(match val.trim() {
                "Private" => NetworkProfile::Private,
                "Public" => NetworkProfile::Public,
                "DomainAuthenticated" | "Domain" => NetworkProfile::Domain,
                _ => NetworkProfile::Unknown,
            });
        } else if let Some(val) = line.strip_prefix("RULE=") {
            rule = Some(match val.trim() {
                "Allow" => Some(true),
                "Block" | "None" => Some(false),
                _ => None,
            });
        } else if let Some(err) = line.strip_prefix("ERROR=") {
            return FirewallReport {
                profile: NetworkProfile::Unknown,
                rule_allows_lumap: None,
                error: Some(err.trim().to_string()),
            };
        }
    }
    match (profile, rule.flatten()) {
        (Some(p), Some(allows)) => FirewallReport {
            profile: p,
            rule_allows_lumap: Some(allows),
            error: None,
        },
        _ => FirewallReport {
            profile: profile.unwrap_or(NetworkProfile::Unknown),
            rule_allows_lumap: None,
            error: Some("Could not read Windows Firewall status.".into()),
        },
    }
}

/// Inspects the active Windows network profile and inbound rule for `exe_path` on Private networks.
/// Runs `PowerShell` without a window and blocks briefly: call from a background thread.
#[must_use]
pub fn inspect_firewall(exe_path: &Path) -> FirewallReport {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const SCRIPT: &str = "\
            try { \
              [Console]::OutputEncoding = [Text.Encoding]::UTF8; \
              $p = (Get-NetConnectionProfile -ErrorAction Stop | Select-Object -First 1 -ExpandProperty NetworkCategory); \
              Write-Output ('PROFILE=' + $p); \
              $exe = [IO.Path]::GetFullPath($env:LUMAP_FW_EXE); \
              $rules = Get-NetFirewallApplicationFilter -Program $exe -ErrorAction SilentlyContinue | \
                Get-NetFirewallRule -Direction Inbound -Enabled True -ErrorAction SilentlyContinue; \
              $allow = $rules | Where-Object { $_.Action -eq 'Allow' -and ($_.Profile.ToString() -match 'Private|Any') }; \
              $block = $rules | Where-Object { $_.Action -eq 'Block' -and ($_.Profile.ToString() -match 'Private|Any') }; \
              if ($allow -and -not $block) { Write-Output 'RULE=Allow' } \
              elseif ($block) { Write-Output 'RULE=Block' } \
              else { Write-Output 'RULE=None' } \
            } catch { Write-Output ('ERROR=' + $_.Exception.Message) }";
        let mut command = std::process::Command::new("powershell");
        command
            .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
            .env("LUMAP_FW_EXE", exe_path)
            .creation_flags(CREATE_NO_WINDOW);
        parse_firewall_output(&tool_output(command))
    }
    #[cfg(not(windows))]
    {
        let _ = exe_path;
        FirewallReport {
            profile: NetworkProfile::Unknown,
            rule_allows_lumap: None,
            error: None,
        }
    }
}

/// Asks Windows for permission (UAC) and adds an inbound allow rule for `exe_path` on Private networks only.
pub fn allow_in_firewall(exe_path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let full = std::fs::canonicalize(exe_path).unwrap_or_else(|_| exe_path.to_path_buf());
        let escaped = full.to_string_lossy().replace('\'', "''");
        let inner = format!(
            "Remove-NetFirewallRule -DisplayName 'lumap Phone Remote' -ErrorAction SilentlyContinue; \
             New-NetFirewallRule -DisplayName 'lumap Phone Remote' -Direction Inbound -Action Allow \
             -Profile Private -Program '{escaped}' -ErrorAction Stop | Out-Null"
        );
        let bytes: Vec<u8> = inner.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let encoded = encode_base64(&bytes);
        let script = format!(
            "$p = Start-Process powershell -ArgumentList @('-NoProfile','-NonInteractive','-EncodedCommand','{encoded}') -Verb RunAs -WindowStyle Hidden -PassThru -Wait; \
             exit $p.ExitCode"
        );
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .stdin(std::process::Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Could not ask Windows to add the firewall rule: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            Err("Adding the Windows Firewall rule was cancelled or failed.".into())
        }
    }
    #[cfg(not(windows))]
    {
        let _ = exe_path;
        Err("Windows Firewall rules are only available on Windows.".into())
    }
}

/// Asks Windows for permission (UAC) and removes the inbound rule added for lumap.
pub fn remove_firewall_rule() -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let script = "$p = Start-Process powershell -ArgumentList @('-NoProfile','-NonInteractive','-Command',\"Remove-NetFirewallRule -DisplayName 'lumap Phone Remote' -ErrorAction SilentlyContinue\") -Verb RunAs -WindowStyle Hidden -PassThru -Wait; exit $p.ExitCode";
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .stdin(std::process::Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Could not remove the firewall rule: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            Err("Removing the Windows Firewall rule was cancelled or failed.".into())
        }
    }
    #[cfg(not(windows))]
    {
        Err("Windows Firewall rules are only available on Windows.".into())
    }
}

#[cfg(windows)]
fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn firewall_output_parser_handles_allowed_blocked_public_and_errors() {
        let allowed = parse_firewall_output("PROFILE=Private\nRULE=Allow\n");
        assert_eq!(allowed.profile, NetworkProfile::Private);
        assert_eq!(allowed.rule_allows_lumap, Some(true));
        assert_eq!(allowed.error, None);

        let blocked = parse_firewall_output("PROFILE=Private\r\nRULE=None\r\n");
        assert_eq!(blocked.profile, NetworkProfile::Private);
        assert_eq!(blocked.rule_allows_lumap, Some(false));
        assert_eq!(blocked.error, None);

        let public = parse_firewall_output("PROFILE=Public\nRULE=Allow\n");
        assert_eq!(public.profile, NetworkProfile::Public);
        assert_eq!(public.rule_allows_lumap, Some(true));

        let err = parse_firewall_output("ERROR=access denied\n");
        assert!(err.error.as_deref().is_some_and(|e| e.contains("denied")));
        assert_eq!(err.rule_allows_lumap, None);

        let empty = parse_firewall_output("");
        assert!(empty.error.is_some());
        assert_eq!(empty.rule_allows_lumap, None);
    }
}
