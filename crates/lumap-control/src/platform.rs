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

/// Makes a new file at `path` for writing, owner read/write only (`0o600`) from the moment it
/// exists on Unix, so nobody else can open it even for an instant. Whatever is at `path` first
/// (a file left by a run that crashed) is removed, never followed if it is a link, and the
/// file is then made with `create_new`, which refuses anything that appeared there meanwhile
/// (a link included). On Windows the file takes its folder's permissions: in the settings
/// folder under the user's profile only that user can read it (see [`folder_is_private`]).
pub(crate) fn create_owner_only(path: &Path) -> std::io::Result<std::fs::File> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

/// True when `err` means another program is temporarily holding the file open
/// (Windows `ERROR_SHARING_VIOLATION` 32 or `ERROR_LOCK_VIOLATION` 33). On other
/// platforms renames over open files succeed, so this returns `false`.
#[must_use]
pub fn is_sharing_violation(err: &std::io::Error) -> bool {
    #[cfg(windows)]
    {
        matches!(err.raw_os_error(), Some(32 | 33))
    }
    #[cfg(not(windows))]
    {
        let _ = err;
        false
    }
}

/// Writes `text` to `path` whole or not at all, in a file only this user can read from the
/// moment it exists (see [`folder_is_private`] for Windows): a file beside it first, then
/// renamed over it. The old file is never removed before the rename has worked; one refused for
/// a moment (an antivirus holding the file) is tried again a few times.
///
/// # Errors
/// The folder or file could not be made, written or renamed; the old file is as it was.
pub fn write_owner_only(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    let mut file = create_owner_only(&tmp)?;
    let mut done = file
        .write_all(text.as_bytes())
        .and_then(|()| file.sync_all());
    drop(file);
    if done.is_ok() {
        for attempt in 0..4u64 {
            std::thread::sleep(std::time::Duration::from_millis(25 * attempt));
            done = std::fs::rename(&tmp, path);
            if done.is_ok() {
                return Ok(());
            }
        }
    }
    let _ = std::fs::remove_file(&tmp);
    done
}

/// True when files this user makes in `dir` are readable by this user only, as far as can be
/// told simply. On Unix that is the file's own mode (`create_owner_only`), so always true.
/// On Windows a file takes its folder's permissions, and only the user's profile folder
/// (`%USERPROFILE%`, which holds `%APPDATA%`) is the user's own by default: a folder outside
/// it (a `LUMAP_CONFIG_DIR` on a shared drive, say) is not. A folder inside the profile whose
/// permissions someone widened by hand is not seen.
#[must_use]
pub fn folder_is_private(dir: &Path) -> bool {
    #[cfg(windows)]
    {
        let Some(profile) = std::env::var_os("USERPROFILE") else {
            return false;
        };
        // Both in their long, real form, so `RUNNER~1` and `runneradmin` agree.
        let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        real(dir).starts_with(real(Path::new(&profile)))
    }
    #[cfg(not(windows))]
    {
        let _ = dir;
        true
    }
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

#[cfg(windows)]
fn system_powershell() -> std::path::PathBuf {
    let root = std::env::var_os("SystemRoot")
        .filter(|v| !v.is_empty())
        .map_or_else(
            || std::path::PathBuf::from(r"C:\Windows"),
            std::path::PathBuf::from,
        );
    root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe")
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
        let mut command = std::process::Command::new(system_powershell());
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
        let mut command = std::process::Command::new(system_powershell());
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
        let ps = system_powershell();
        let ps_quoted = ps.to_string_lossy().replace('\'', "''");
        let full = std::fs::canonicalize(exe_path).unwrap_or_else(|_| exe_path.to_path_buf());
        let encoded = encode_base64(&utf16_bytes(&allow_rule_script(&full.to_string_lossy())));
        let script = format!(
            "$p = Start-Process '{ps_quoted}' -ArgumentList @('-NoProfile','-NonInteractive','-EncodedCommand','{encoded}') -Verb RunAs -WindowStyle Hidden -PassThru -Wait; \
             exit $p.ExitCode"
        );
        let out = std::process::Command::new(&ps)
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
        let ps = system_powershell();
        let ps_quoted = ps.to_string_lossy().replace('\'', "''");
        let script = format!(
            "$p = Start-Process '{ps_quoted}' -ArgumentList @('-NoProfile','-NonInteractive','-Command',\"Remove-NetFirewallRule -DisplayName 'lumap Phone Remote' -ErrorAction SilentlyContinue\") -Verb RunAs -WindowStyle Hidden -PassThru -Wait; exit $p.ExitCode"
        );
        let out = std::process::Command::new(&ps)
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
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

/// The PowerShell the elevated "Fix it" runs to let `program` through the firewall.
///
/// The elevated PowerShell does not inherit lumap's environment, so the path cannot travel in
/// a variable. It travels as Base64 of its UTF-16 text instead, decoded inside the script: the
/// Base64 alphabet holds no quote, `$` or `;`, so no character in the path can become code.
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "only the Windows firewall fix runs it")
)]
fn allow_rule_script(program: &str) -> String {
    let path = encode_base64(&utf16_bytes(program));
    format!(
        "$exe = [Text.Encoding]::Unicode.GetString([Convert]::FromBase64String('{path}')); \
         Remove-NetFirewallRule -DisplayName 'lumap Phone Remote' -ErrorAction SilentlyContinue; \
         New-NetFirewallRule -DisplayName 'lumap Phone Remote' -Direction Inbound -Action Allow \
         -Profile Private -Program $exe -ErrorAction Stop | Out-Null"
    )
}

/// `text` as little-endian UTF-16 bytes, which is what PowerShell's `-EncodedCommand` and
/// `[Text.Encoding]::Unicode` read.
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "only the Windows firewall fix uses it")
)]
fn utf16_bytes(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "only the Windows firewall fix uses it")
)]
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

/// Credential name used in the OS password store for the Anthropic Claude API key.
pub const CLAUDE_KEY_TARGET: &str = "lumap/anthropic_api_key";

#[cfg(windows)]
const WIN_CRED_CSHARP: &str = r#"
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class LumapCred {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct CREDENTIAL {
        public uint Flags;
        public uint Type;
        public string TargetName;
        public string Comment;
        public System.Runtime.InteropServices.ComTypes.FILETIME LastWritten;
        public uint CredentialBlobSize;
        public IntPtr CredentialBlob;
        public uint Persist;
        public uint AttributeCount;
        public IntPtr Attributes;
        public string TargetAlias;
        public string UserName;
    }
    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    private static extern bool CredWriteW(ref CREDENTIAL userCredential, uint flags);
    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    private static extern bool CredReadW(string target, uint type, uint reservedFlag, out IntPtr credentialPtr);
    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    private static extern bool CredDeleteW(string target, uint type, uint flags);
    [DllImport("advapi32.dll", SetLastError = true)]
    private static extern void CredFree(IntPtr cred);
    public static void Save(string target, string secret) {
        byte[] bytes = Encoding.Unicode.GetBytes(secret);
        IntPtr blob = Marshal.AllocHGlobal(bytes.Length);
        try {
            Marshal.Copy(bytes, 0, blob, bytes.Length);
            CREDENTIAL c = new CREDENTIAL {
                Type = 1,
                TargetName = target,
                CredentialBlobSize = (uint)bytes.Length,
                CredentialBlob = blob,
                Persist = 2,
                UserName = "lumap"
            };
            if (!CredWriteW(ref c, 0)) {
                throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
            }
        } finally {
            Marshal.FreeHGlobal(blob);
        }
    }
    public static string Load(string target) {
        IntPtr ptr;
        if (!CredReadW(target, 1, 0, out ptr)) {
            int err = Marshal.GetLastWin32Error();
            if (err == 1168) return null;
            throw new System.ComponentModel.Win32Exception(err);
        }
        try {
            CREDENTIAL c = (CREDENTIAL)Marshal.PtrToStructure(ptr, typeof(CREDENTIAL));
            if (c.CredentialBlob == IntPtr.Zero || c.CredentialBlobSize == 0) return "";
            byte[] bytes = new byte[c.CredentialBlobSize];
            Marshal.Copy(c.CredentialBlob, bytes, 0, (int)c.CredentialBlobSize);
            return Encoding.Unicode.GetString(bytes);
        } finally {
            CredFree(ptr);
        }
    }
    public static void Delete(string target) {
        if (!CredDeleteW(target, 1, 0)) {
            int err = Marshal.GetLastWin32Error();
            if (err == 1168) return;
            throw new System.ComponentModel.Win32Exception(err);
        }
    }
}
"#;

#[cfg(windows)]
fn run_win_cred(action_script: &str, target: &str, secret: Option<&str>) -> Result<String, String> {
    use std::io::Write;
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let script = format!(
        "[Console]::InputEncoding = [Text.Encoding]::UTF8; \
         [Console]::OutputEncoding = [Text.Encoding]::UTF8; \
         Add-Type -TypeDefinition $env:LUMAP_CRED_CS; \
         {action_script}"
    );
    let mut cmd = std::process::Command::new(system_powershell());
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .env("LUMAP_CRED_CS", WIN_CRED_CSHARP)
        .env("LUMAP_CRED_TARGET", target)
        .creation_flags(CREATE_NO_WINDOW);
    let out = if let Some(val) = secret {
        let mut child = cmd
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("Could not access Windows Credential Manager: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(val.as_bytes());
            let _ = stdin.write_all(b"\n");
        }
        child
            .wait_with_output()
            .map_err(|e| format!("Could not access Windows Credential Manager: {e}"))?
    } else {
        cmd.stdin(std::process::Stdio::null())
            .output()
            .map_err(|e| format!("Could not access Windows Credential Manager: {e}"))?
    };
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() {
            "Windows Credential Manager returned an error.".into()
        } else {
            err
        })
    }
}

/// Saves `secret` under `target` in the OS password store (Windows Credential Manager,
/// macOS Keychain, or Secret Service on Linux). `secret` is one line of text.
pub fn save_secret(target: &str, secret: &str) -> Result<(), String> {
    if target.trim().is_empty() {
        return Err("Secret target name must not be empty.".into());
    }
    // The Keychain tool reads a line of its own words: nothing in either may end it.
    if target.contains(['"', '\\']) || format!("{target}{secret}").contains(char::is_control) {
        return Err("The password store takes one line of plain text.".into());
    }
    #[cfg(windows)]
    {
        run_win_cred(
            "[LumapCred]::Save($env:LUMAP_CRED_TARGET, [Console]::In.ReadLine())",
            target,
            Some(secret),
        )?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        use std::io::Write;
        let escaped = secret.replace('\\', "\\\\").replace('"', "\\\"");
        let line = format!("add-generic-password -U -s \"{target}\" -a lumap -w \"{escaped}\"\n");
        let mut child = std::process::Command::new("security")
            .arg("-i")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("Could not run macOS Keychain tool: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(line.as_bytes());
        }
        let out = child
            .wait_with_output()
            .map_err(|e| format!("macOS Keychain error: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            Err("Could not save key in macOS Keychain.".into())
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use std::io::Write;
        // What the person reads in the keyring's own window.
        let label = if target == CLAUDE_KEY_TARGET {
            "--label=lumap Claude key".to_string()
        } else {
            format!("--label={target}")
        };
        let mut child = std::process::Command::new("secret-tool")
            .args(["store", &label, "service", "lumap", "key", target])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("Could not run secret-tool: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(secret.as_bytes());
        }
        let out = child
            .wait_with_output()
            .map_err(|e| format!("secret-tool error: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            Err("Could not save key in the system keyring.".into())
        }
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = secret;
        Err("OS password store is not available on this platform.".into())
    }
}

/// Reads `target` from the OS password store (`Ok(None)` when absent).
pub fn load_secret(target: &str) -> Result<Option<String>, String> {
    if target.trim().is_empty() {
        return Ok(None);
    }
    #[cfg(windows)]
    {
        let raw = run_win_cred(
            "$v = [LumapCred]::Load($env:LUMAP_CRED_TARGET); if ($null -ne $v) { Write-Output ('FOUND:' + $v) }",
            target,
            None,
        )?;
        let trimmed = raw.trim_end_matches(['\r', '\n']);
        Ok(trimmed
            .strip_prefix("FOUND:")
            .map(str::to_string)
            .filter(|s| !s.is_empty()))
    }
    #[cfg(target_os = "macos")]
    {
        let out = std::process::Command::new("security")
            .args(["find-generic-password", "-s", target, "-a", "lumap", "-w"])
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|e| format!("Could not run macOS Keychain tool: {e}"))?;
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout)
                .trim_end_matches(['\r', '\n'])
                .to_string();
            Ok((!s.is_empty()).then_some(s))
        } else if out.status.code() == Some(44) {
            // errSecItemNotFound, as the tool ends with it: a locked Keychain is another answer.
            Ok(None)
        } else {
            Err("macOS Keychain did not answer.".into())
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let out = std::process::Command::new("secret-tool")
            .args(["lookup", "service", "lumap", "key", target])
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|e| format!("Could not run secret-tool: {e}"))?;
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout)
                .trim_end_matches(['\r', '\n'])
                .to_string();
            Ok((!s.is_empty()).then_some(s))
        } else if out.stderr.is_empty() {
            Ok(None)
        } else {
            Err("The system keyring did not answer.".into())
        }
    }
    #[cfg(not(any(windows, unix)))]
    {
        Ok(None)
    }
}

/// Removes `target` from the OS password store (succeeds even when already absent).
pub fn delete_secret(target: &str) -> Result<(), String> {
    if target.trim().is_empty() {
        return Ok(());
    }
    #[cfg(windows)]
    {
        run_win_cred("[LumapCred]::Delete($env:LUMAP_CRED_TARGET)", target, None)?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("security")
            .args(["delete-generic-password", "-s", target, "-a", "lumap"])
            .stdin(std::process::Stdio::null())
            .output();
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("secret-tool")
            .args(["clear", "service", "lumap", "key", target])
            .stdin(std::process::Stdio::null())
            .output();
        Ok(())
    }
    #[cfg(not(any(windows, unix)))]
    {
        Ok(())
    }
}

/// Stores the Claude API key in the OS password store (or deletes it when blank).
pub fn save_claude_key(key: &str) -> Result<(), String> {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        delete_claude_key()
    } else {
        save_secret(CLAUDE_KEY_TARGET, trimmed)
    }
}

/// Loads the Claude API key from the OS password store, if present and non-empty.
#[must_use]
pub fn load_claude_key() -> Option<String> {
    load_secret(CLAUDE_KEY_TARGET)
        .ok()
        .flatten()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Removes the stored Claude API key from the OS password store.
pub fn delete_claude_key() -> Result<(), String> {
    delete_secret(CLAUDE_KEY_TARGET)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn an_owner_only_file_is_written_over_whole_with_nothing_left_beside_it() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("made").join("kept.toml");
        write_owner_only(&file, "a longer first text").unwrap();
        write_owner_only(&file, "second").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "second");
        let beside = std::fs::read_dir(dir.path().join("made")).unwrap().count();
        assert_eq!(beside, 1);
    }

    #[test]
    fn sharing_violation_check_distinguishes_locks_from_permission_denied() {
        let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        assert!(!is_sharing_violation(&denied));
        let not_found = std::io::Error::from(std::io::ErrorKind::NotFound);
        assert!(!is_sharing_violation(&not_found));
        #[cfg(windows)]
        {
            assert!(is_sharing_violation(&std::io::Error::from_raw_os_error(32)));
            assert!(is_sharing_violation(&std::io::Error::from_raw_os_error(33)));
            assert!(!is_sharing_violation(&std::io::Error::from_raw_os_error(5)));
        }
    }

    #[test]
    fn os_secret_store_roundtrip_under_test_target() {
        let target = format!("lumap/test-secret-{}", std::process::id());
        // Clean slate even if a prior run aborted.
        let _ = delete_secret(&target);
        assert_eq!(load_secret(&target).ok().flatten(), None);
        if save_secret(&target, "sk-test-roundtrip").is_ok() {
            assert_eq!(
                load_secret(&target).ok().flatten().as_deref(),
                Some("sk-test-roundtrip")
            );
            assert_eq!(delete_secret(&target), Ok(()));
            assert_eq!(load_secret(&target).ok().flatten(), None);
        }
    }

    #[test]
    fn a_secret_that_could_end_its_line_never_reaches_the_store() {
        let name = format!("lumap/test-line-{}", std::process::id());
        for (target, secret) in [
            (name.clone(), "made-up\nadd-generic-password"),
            (format!("{name}\" -a other"), "made-up"),
            (format!("{name}\n"), "made-up"),
        ] {
            let said = save_secret(&target, secret).unwrap_err();
            assert!(said.contains("one line") && !said.contains("made-up"));
        }
    }

    #[test]
    fn the_firewall_rule_script_never_holds_the_path_as_text() {
        let path = "C:\\Users\\Bob\u{2019}s'; Start-Process calc; $x\\lumap.exe";
        let script = allow_rule_script(path);
        for piece in ["Bob", "calc", "$x", "\u{2019}", "lumap.exe", "';"] {
            assert!(!script.contains(piece), "{piece} leaked into {script}");
        }
        assert!(script.contains("-Program $exe "), "{script}");
        let start = script.find("FromBase64String('").unwrap() + "FromBase64String('".len();
        let end = start + script[start..].find('\'').unwrap();
        assert_eq!(&script[start..end], encode_base64(&utf16_bytes(path)));
        assert!(script[start..end]
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+/=".contains(c)));
        assert_eq!(encode_base64(b"lumap"), "bHVtYXA=");
    }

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

    #[test]
    fn an_owner_only_file_replaces_a_leftover_and_never_writes_through_a_link() {
        use std::io::Write;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("keys.tmp");
        std::fs::write(&path, "left by a crash").unwrap();
        let mut f = create_owner_only(&path).unwrap();
        f.write_all(b"new").unwrap();
        drop(f);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
        assert!(folder_is_private(dir.path()) || cfg!(windows));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "owner-only from the start");
            // A link planted at the name is taken away, not written through.
            let target = dir.path().join("elsewhere");
            std::fs::write(&target, "theirs").unwrap();
            std::fs::remove_file(&path).unwrap();
            std::os::unix::fs::symlink(&target, &path).unwrap();
            let mut f = create_owner_only(&path).unwrap();
            f.write_all(b"mine").unwrap();
            assert_eq!(std::fs::read_to_string(&target).unwrap(), "theirs");
            assert!(!std::fs::symlink_metadata(&path)
                .unwrap()
                .file_type()
                .is_symlink());
        }
    }
}
