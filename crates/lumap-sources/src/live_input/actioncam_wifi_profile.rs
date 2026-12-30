//! Pure-Rust Wi-Fi SSID classification, Windows WLAN profile XML generation,
//! self-cleaning temporary profile file guard, and `netsh` error translation.

use std::fmt::Write as _;
#[cfg(any(windows, test))]
use std::fs::OpenOptions;
#[cfg(any(windows, test))]
use std::io::Write as _;
#[cfg(any(windows, test))]
use std::path::{Path, PathBuf};
#[cfg(any(windows, test))]
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(any(windows, test))]
use std::time::{SystemTime, UNIX_EPOCH};

/// Manual fallback instruction shown when automatic Wi-Fi switching is declined or unavailable.
pub const MANUAL_JOIN_FALLBACK: &str =
    "join it in Windows yourself (connect a free Wi-Fi adapter to the camera's network)";

#[cfg(any(windows, test))]
static TEMP_PROFILE_SEQ: AtomicU64 = AtomicU64::new(0);

/// Coarse brand/category hint derived from a Wi-Fi SSID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CameraSsidHint {
    /// Generalplus / Sightline action camera (`ActionCam_*`, `Sightline_*`).
    Generalplus,
    /// Body camera or action camera hotspot (`ZC_*`, `BodyCam*`, `Novatek*`, `SJCAM*`, etc.).
    BodyOrActionCam,
    /// Network / IP camera (`IPC_*`, `IPCam*`, `Tapo_*`, `Reolink_*`, etc.).
    IpCamera,
    /// Any other Wi-Fi network (kept visible so unknown OEM cameras remain selectable).
    Other,
}

impl CameraSsidHint {
    /// True when the SSID matches a known camera naming pattern.
    #[must_use]
    pub const fn is_likely_camera(self) -> bool {
        !matches!(self, Self::Other)
    }

    /// Plain-English label describing this camera hint.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Generalplus => "Generalplus / Sightline",
            Self::BodyOrActionCam => "Body / Action cam",
            Self::IpCamera => "IP camera",
            Self::Other => "Other Wi-Fi",
        }
    }
}

/// Wi-Fi security mode parsed from `netsh wlan show networks mode=bssid`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum WifiAuth {
    /// Open network without a passphrase.
    Open,
    /// WPA / WPA2 personal (PSK) passphrase network.
    Wpa2,
    /// WPA3 personal (SAE) network.
    Wpa3,
    /// Enterprise 802.1X authentication.
    Enterprise,
    /// Security mode not reported or unrecognized.
    #[default]
    Unknown,
}

impl WifiAuth {
    /// True when connecting typically requires a passphrase.
    #[must_use]
    pub const fn needs_password(self) -> bool {
        matches!(self, Self::Wpa2 | Self::Wpa3)
    }

    /// Short human-readable security label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Wpa2 => "WPA2",
            Self::Wpa3 => "WPA3",
            Self::Enterprise => "Enterprise",
            Self::Unknown => "Unknown",
        }
    }
}

const BODY_OR_ACTION_PREFIXES: &[&str] = &[
    "zc_", "bodycam", "novatek", "nvt_", "sjcam", "gopro", "akaso", "apeman", "campark", "dvr_",
    "roadcam", "viidure", "sports", "cardv", "action", "dv_", "v720", "wificam", "hdwifi",
];

const IP_CAM_PREFIXES: &[&str] = &[
    "ipc_", "ipcam", "camera_", "cam_", "tapo_", "reolink", "yi_", "wyze", "rtsp",
];

/// True when an SSID belongs to a Generalplus / Sightline action camera.
#[must_use]
pub fn is_actioncam_ssid(ssid: &str) -> bool {
    let lower = ssid.trim().to_ascii_lowercase();
    lower.starts_with("actioncam_") || lower.starts_with("sightline_")
}

/// Classifies any Wi-Fi SSID into a coarse camera category hint.
#[must_use]
pub fn classify_camera_ssid(ssid: &str) -> CameraSsidHint {
    let lower = ssid.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return CameraSsidHint::Other;
    }
    if lower.starts_with("actioncam_") || lower.starts_with("sightline_") {
        return CameraSsidHint::Generalplus;
    }
    if BODY_OR_ACTION_PREFIXES.iter().any(|p| lower.starts_with(p)) {
        return CameraSsidHint::BodyOrActionCam;
    }
    if IP_CAM_PREFIXES.iter().any(|p| lower.starts_with(p)) {
        return CameraSsidHint::IpCamera;
    }
    CameraSsidHint::Other
}

/// True when `ssid` matches any known camera hotspot/AP naming pattern.
#[must_use]
pub fn is_camera_like_ssid(ssid: &str) -> bool {
    classify_camera_ssid(ssid).is_likely_camera()
}

/// Escapes XML special characters (`&`, `<`, `>`, `"`, `'`).
#[must_use]
pub fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Validates a Wi-Fi SSID before writing a profile or calling `netsh`.
pub fn validate_ssid(ssid: &str) -> Result<(), String> {
    if ssid.trim().is_empty() {
        return Err("Wi-Fi network name (SSID) cannot be empty.".into());
    }
    if ssid.chars().any(char::is_control) {
        return Err("Wi-Fi network name (SSID) contains invalid control characters.".into());
    }
    Ok(())
}

/// Validates an adapter name before passing it to `netsh`.
pub fn validate_adapter_name(adapter_name: &str) -> Result<(), String> {
    if adapter_name.trim().is_empty() {
        return Err("Wi-Fi adapter name cannot be empty.".into());
    }
    if adapter_name.chars().any(char::is_control) {
        return Err("Wi-Fi adapter name contains invalid control characters.".into());
    }
    Ok(())
}

fn push_xml_line(out: &mut String, indent: usize, body: &str) {
    for _ in 0..indent {
        out.push(' ');
    }
    out.push_str(body);
    out.push('\n');
}

/// Builds a standard Windows `WLANProfile` XML string for open or WPA2-PSK Wi-Fi networks.
///
/// Rejects empty/whitespace-only SSIDs and control characters in either SSID or passphrase.
/// Never echoes the passphrase in returned error strings.
pub fn build_wlan_profile_xml(ssid: &str, password: Option<&str>) -> Result<String, String> {
    validate_ssid(ssid)?;
    let pass = password.filter(|p| !p.is_empty());
    if let Some(p) = pass {
        if p.chars().any(char::is_control) {
            return Err("Wi-Fi password contains invalid control characters.".into());
        }
    }

    let escaped_ssid = escape_xml(ssid);
    let mut hex_ssid = String::with_capacity(ssid.len() * 2);
    for byte in ssid.as_bytes() {
        let _ = write!(hex_ssid, "{byte:02X}");
    }

    let mut xml = String::with_capacity(512);
    push_xml_line(&mut xml, 0, "<?xml version=\"1.0\"?>");
    push_xml_line(
        &mut xml,
        0,
        "<WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\">",
    );
    push_xml_line(&mut xml, 2, &format!("<name>{escaped_ssid}</name>"));
    push_xml_line(&mut xml, 2, "<SSIDConfig>");
    push_xml_line(&mut xml, 4, "<SSID>");
    push_xml_line(&mut xml, 6, &format!("<hex>{hex_ssid}</hex>"));
    push_xml_line(&mut xml, 6, &format!("<name>{escaped_ssid}</name>"));
    push_xml_line(&mut xml, 4, "</SSID>");
    push_xml_line(&mut xml, 2, "</SSIDConfig>");
    push_xml_line(&mut xml, 2, "<connectionType>ESS</connectionType>");
    push_xml_line(&mut xml, 2, "<connectionMode>manual</connectionMode>");
    push_xml_line(&mut xml, 2, "<MSM>");
    push_xml_line(&mut xml, 4, "<security>");
    push_xml_line(&mut xml, 6, "<authEncryption>");
    if let Some(p) = pass {
        let escaped_pass = escape_xml(p);
        push_xml_line(&mut xml, 8, "<authentication>WPA2PSK</authentication>");
        push_xml_line(&mut xml, 8, "<encryption>AES</encryption>");
        push_xml_line(&mut xml, 8, "<useOneX>false</useOneX>");
        push_xml_line(&mut xml, 6, "</authEncryption>");
        push_xml_line(&mut xml, 6, "<sharedKey>");
        push_xml_line(&mut xml, 8, "<keyType>passPhrase</keyType>");
        push_xml_line(&mut xml, 8, "<protected>false</protected>");
        push_xml_line(
            &mut xml,
            8,
            &format!("<keyMaterial>{escaped_pass}</keyMaterial>"),
        );
        push_xml_line(&mut xml, 6, "</sharedKey>");
    } else {
        push_xml_line(&mut xml, 8, "<authentication>open</authentication>");
        push_xml_line(&mut xml, 8, "<encryption>none</encryption>");
        push_xml_line(&mut xml, 8, "<useOneX>false</useOneX>");
        push_xml_line(&mut xml, 6, "</authEncryption>");
    }
    push_xml_line(&mut xml, 4, "</security>");
    push_xml_line(&mut xml, 2, "</MSM>");
    push_xml_line(&mut xml, 0, "</WLANProfile>");
    Ok(xml)
}

/// Self-deleting temporary XML profile file for `netsh wlan add profile`.
#[cfg(any(windows, test))]
pub(super) struct TempProfileFile {
    path: PathBuf,
}

#[cfg(any(windows, test))]
impl TempProfileFile {
    /// Creates a unique temporary XML file in `std::env::temp_dir()`.
    pub(super) fn create(xml: &str) -> Result<Self, String> {
        let dir = std::env::temp_dir();
        let pid = std::process::id();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());

        for _ in 0..16 {
            let seq = TEMP_PROFILE_SEQ.fetch_add(1, Ordering::Relaxed);
            let candidate = dir.join(format!("lumap-wlan-{pid}-{nanos}-{seq}.xml"));
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&candidate)
            {
                Ok(mut file) => {
                    let guard = Self { path: candidate };
                    file.write_all(xml.as_bytes())
                        .and_then(|()| file.flush())
                        .map_err(|e| format!("Could not write temporary Wi-Fi profile: {e}"))?;
                    return Ok(guard);
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => {
                    return Err(format!("Could not create temporary Wi-Fi profile: {e}"));
                }
            }
        }
        Err("Could not allocate a unique temporary Wi-Fi profile file.".into())
    }

    pub(super) fn path(&self) -> &Path {
        &self.path
    }
}

#[cfg(any(windows, test))]
impl Drop for TempProfileFile {
    fn drop(&mut self) {
        if let Ok(meta) = std::fs::metadata(&self.path) {
            let len = meta.len() as usize;
            if len > 0 {
                if let Ok(mut file) = OpenOptions::new().write(true).open(&self.path) {
                    let zeroes = vec![0u8; len.min(64 * 1024)];
                    let mut left = len;
                    while left > 0 {
                        let chunk = left.min(zeroes.len());
                        if file.write_all(&zeroes[..chunk]).is_err() {
                            break;
                        }
                        left -= chunk;
                    }
                    let _ = file.flush();
                }
            }
        }
        let _ = std::fs::remove_file(&self.path);
    }
}

/// True when `netsh` output indicates no saved WLAN profile exists for the SSID.
#[must_use]
pub(super) fn is_missing_profile_error(raw_output: &str) -> bool {
    let lower = raw_output.to_ascii_lowercase();
    lower.contains("there is no profile")
        || lower.contains("kein profil")
        || lower.contains("aucun profil")
        || lower.contains("no hay ningún perfil")
        || lower.contains("no hay ningun perfil")
}

/// Translates raw Windows `netsh wlan` output into a plain-English user-facing error.
///
/// Never assumes or embeds any passphrase.
#[must_use]
pub fn friendly_netsh_join_error(adapter_name: &str, ssid: &str, raw_output: &str) -> String {
    let lower = raw_output.to_ascii_lowercase();

    if is_missing_profile_error(raw_output) {
        return format!(
            "No saved Wi-Fi profile exists for {ssid:?} on {adapter_name:?}. Enter the camera's Wi-Fi password and try again; {MANUAL_JOIN_FALLBACK}."
        );
    }

    if lower.contains("no wireless interface")
        || lower.contains("cannot find")
        || lower.contains("not found")
        || lower.contains("wurde nicht gefunden")
        || (lower.contains("specified interface") && lower.contains("not"))
        || (lower.contains("schnittstelle") && lower.contains("nicht"))
    {
        return format!(
            "Could not find Wi-Fi adapter {adapter_name:?}. Check that it is plugged in and enabled; {MANUAL_JOIN_FALLBACK}."
        );
    }

    if lower.contains("powered off")
        || lower.contains("software off")
        || lower.contains("hardware off")
        || lower.contains("radio")
        || lower.contains("ausgeschaltet")
        || lower.contains("deaktiviert")
        || lower.contains("wlansvc")
        || lower.contains("not running")
    {
        return format!(
            "Wi-Fi is turned off on adapter {adapter_name:?}. Turn Wi-Fi on in Windows and try again; {MANUAL_JOIN_FALLBACK}."
        );
    }

    if lower.contains("authentication")
        || lower.contains("security key")
        || lower.contains("passphrase")
        || lower.contains("key material")
        || lower.contains("invalid profile")
        || lower.contains("profile is not valid")
        || lower.contains("timeout")
        || lower.contains("timed out")
        || lower.contains("authentifizierung")
        || lower.contains("sicherheitsschlüssel")
        || lower.contains("zeitüberschreitung")
        || lower.contains("802.11")
    {
        return format!(
            "Could not connect {adapter_name:?} to {ssid:?}: authentication failed or timed out (check the Wi-Fi password); {MANUAL_JOIN_FALLBACK}."
        );
    }

    let summary: String = raw_output.split_whitespace().collect::<Vec<_>>().join(" ");
    if summary.is_empty() {
        format!("Could not join {ssid:?} on {adapter_name:?}; {MANUAL_JOIN_FALLBACK}.")
    } else {
        format!("Could not join {ssid:?} on {adapter_name:?} ({summary}); {MANUAL_JOIN_FALLBACK}.")
    }
}
