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
