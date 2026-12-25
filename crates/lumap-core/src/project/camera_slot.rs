//! The cameras of a show one by one: what each is for (its role), how it is reached (a device
//! or a Wi-Fi action camera) and how its picture is set upright. Split from `camera.rs`.

use serde::{Deserialize, Serialize};

/// Where every Sightline / Generalplus action camera answers on its own Wi-Fi network.
pub const ACTIONCAM_ADDRESS: &str = "192.168.100.1";

/// Purpose/role of a camera in a multi-camera setup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CameraRole {
    /// Main room camera used for the whole-room canvas, Map step, crops, and checks.
    #[default]
    Main,
    /// Secondary room angle joining scans to fill blind spots and glare.
    SecondView,
    /// Camera placed at the audience seat to preview "looks right from here".
    AudienceView,
    /// Desk-facing camera reserved for hand gestures and paint strokes.
    Drawing,
    /// Extra camera recorded alongside main angles for multi-cut show films.
    FilmOnly,
}

impl CameraRole {
    /// Every camera role in menu order.
    pub const ALL: [Self; 5] = [
        Self::Main,
        Self::SecondView,
        Self::AudienceView,
        Self::Drawing,
        Self::FilmOnly,
    ];

    /// Short badge label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Main => "Main",
            Self::SecondView => "Second view",
            Self::AudienceView => "Audience view",
            Self::Drawing => "Drawing",
            Self::FilmOnly => "Film only",
        }
    }

    /// Plain-language purpose shown in Setup's Add camera chooser.
    #[must_use]
    pub const fn purpose(self) -> &'static str {
        match self {
            Self::Main => "Main room view (canvas, map, checks)",
            Self::SecondView => "Fill blind spots & glare during scans",
            Self::AudienceView => "Preview how the room looks from a seat",
            Self::Drawing => "Hand tracking & desk paint",
            Self::FilmOnly => "Record another angle of the show",
        }
    }
}

/// Transport/protocol used to open a [`CameraKind::WifiCam`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WifiCamProtocol {
    /// Detect the stream transport automatically from the URL and server response.
    #[default]
    Auto,
    /// Standard RTSP stream (H.264, H.265, or MJPEG).
    Rtsp,
    /// HTTP `multipart/x-mixed-replace` MJPEG stream.
    HttpMjpeg,
    /// HTTP single-frame JPEG snapshot polling (`/shot.jpg`, `/capture`).
    HttpSnapshot,
    /// Novatek CGI wakeup followed by RTSP.
    NovatekRtsp,
    /// Viidure / Roadcam / ZC-series CGI wakeup (`/app/getmediainfo`) followed by RTSP.
    ViidureRtsp,
    /// Generalplus `GPSOCKET` + RTSP action camera protocol.
    Generalplus,
}

impl WifiCamProtocol {
    /// Every protocol variant in display order.
    pub const ALL: [Self; 7] = [
        Self::Auto,
        Self::Rtsp,
        Self::HttpMjpeg,
        Self::HttpSnapshot,
        Self::NovatekRtsp,
        Self::ViidureRtsp,
        Self::Generalplus,
    ];

    /// Canonical snake-case tag matching serde and `wificam://` stream keys.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Rtsp => "rtsp",
            Self::HttpMjpeg => "http_mjpeg",
            Self::HttpSnapshot => "http_snapshot",
            Self::NovatekRtsp => "novatek_rtsp",
            Self::ViidureRtsp => "viidure_rtsp",
            Self::Generalplus => "generalplus",
        }
    }

    /// Plain-language protocol label for UI pickers and badges.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Rtsp => "RTSP",
            Self::HttpMjpeg => "HTTP MJPEG",
            Self::HttpSnapshot => "JPEG Snapshot",
            Self::NovatekRtsp => "Novatek RTSP",
            Self::ViidureRtsp => "Viidure RTSP",
            Self::Generalplus => "Generalplus",
        }
    }

    /// Parses a canonical tag from [`Self::as_str`].
    #[must_use]
    pub fn from_tag(tag: &str) -> Option<Self> {
        match tag.trim() {
            "auto" => Some(Self::Auto),
            "rtsp" => Some(Self::Rtsp),
            "http_mjpeg" => Some(Self::HttpMjpeg),
            "http_snapshot" => Some(Self::HttpSnapshot),
            "novatek_rtsp" => Some(Self::NovatekRtsp),
            "viidure_rtsp" => Some(Self::ViidureRtsp),
            "generalplus" => Some(Self::Generalplus),
            _ => None,
        }
    }
}

/// How a camera is connected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CameraKind {
    /// Standard OS/DirectShow/AVFoundation/V4L2 webcam or phone camera stream.
    Device {
        /// OS device name or identifier.
        device: String,
    },
    /// Sightline Wi-Fi RTSP/JPEG action camera (`192.168.100.1`).
    ActionCam {
        /// Camera IP address (typically `192.168.100.1`).
        address: String,
        /// The Wi-Fi adapter that is on the camera's network: its name, or its address.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        adapter: Option<String>,
        /// How much brighter (or, below zero, darker) than its own choice the camera is asked to
        /// expose, in thirds of a stop within [`EXPOSURE_LIMIT`]. `None` leaves it as it is.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        exposure: Option<i8>,
    },
    /// Universal Wi-Fi / IP network camera (RTSP, HTTP MJPEG, JPEG snapshots, bodycam CGI).
    #[serde(rename = "wifi_cam")]
    WifiCam {
        /// Stream URL (`rtsp://...`, `http://...`, `https://...`), stored without a password.
        url: String,
        /// Transport protocol hint ([`WifiCamProtocol::Auto`] by default).
        #[serde(default)]
        protocol: WifiCamProtocol,
        /// Wi-Fi adapter name or local IPv4 address for multi-adapter hotspot routing.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        adapter: Option<String>,
        /// Optional HTTP GET CGI wakeup URL called before opening the stream.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wakeup_url: Option<String>,
        /// Optional username for HTTP/RTSP authentication (a password is never in a show).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        username: Option<String>,
    },
}

/// The most an action camera's exposure can be moved either way, in thirds of a stop.
pub const EXPOSURE_LIMIT: i8 = 6;

const SECRET_QUERY_KEYS: &[&str] = &[
    "password",
    "passwd",
    "pwd",
    "pass",
    "pw",
    "p",
    "loginpas",
    "userpassword",
    "passcode",
    "token",
    "apikey",
    "api_key",
    "key",
    "secret",
    "auth",
    "pin",
];

const USER_QUERY_KEYS: &[&str] = &["user", "usr", "username", "loginuse", "u", "account"];

const PLACEHOLDER: &str = "***";

fn is_secret_key(k: &str) -> bool {
    let lower = k.to_ascii_lowercase();
    SECRET_QUERY_KEYS.contains(&lower.as_str())
}

fn is_user_key(k: &str) -> bool {
    let lower = k.to_ascii_lowercase();
    USER_QUERY_KEYS.contains(&lower.as_str())
}

/// Credentials extracted from a camera URL (userinfo `@`, query param, or path param).
#[derive(Clone, PartialEq, Eq, Default)]
pub struct UrlCredentials {
    /// Extracted username (may be empty).
    pub username: String,
    /// Extracted password (masked in `Debug`).
    pub password: String,
}

impl std::fmt::Debug for UrlCredentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("url_credentials")
            .field("username", &self.username)
            .field(
                "password",
                &if self.password.is_empty() {
                    ""
                } else {
                    PLACEHOLDER
                },
            )
            .finish()
    }
}

fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn split_scheme_auth_rest(url: &str) -> Option<(&str, &str, &str)> {
    let scheme_end = url.find("://")?;
    let after = &url[scheme_end + 3..];
    let auth_end = after.find(['/', '?', '#']).unwrap_or(after.len());
    Some((&url[..scheme_end], &after[..auth_end], &after[auth_end..]))
}

fn split_path_query_frag(rest: &str) -> (&str, Option<&str>, Option<&str>) {
    let (without_frag, frag) = match rest.split_once('#') {
        Some((a, f)) => (a, Some(f)),
        None => (rest, None),
    };
    let (path, query) = match without_frag.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (without_frag, None),
    };
    (path, query, frag)
}

fn map_kv_pairs(
    segment: &str,
    sep: char,
    mut f: impl FnMut(&str, &str) -> Option<String>,
) -> (String, bool) {
    let mut changed = false;
    let out: Vec<String> = segment
        .split(sep)
        .map(|part| {
            if let Some((k, v)) = part.split_once('=') {
                if let Some(new_v) = f(k, v) {
                    changed = true;
                    return format!("{k}={new_v}");
                }
            }
            part.to_string()
        })
        .collect();
    (out.join(&sep.to_string()), changed)
}

fn rewrite_path_kv(path: &str, mut f: impl FnMut(&str, &str) -> Option<String>) -> (String, bool) {
    let mut changed = false;
    let segs: Vec<String> = path
        .split('/')
        .map(|seg| {
            if !seg.contains('=') {
                return seg.to_string();
            }
            let parts: Vec<String> = seg
                .split(';')
                .map(|semi| {
                    let (s, c) = map_kv_pairs(semi, '&', &mut f);
                    changed |= c;
                    s
                })
                .collect();
            parts.join(";")
        })
        .collect();
    (segs.join("/"), changed)
}

/// Extracts credentials embedded in `url`'s authority (`user:pass@`), query params, or path
/// key=value segments (e.g. Xiongmai `/user=admin&password=secret&channel=1`).
#[must_use]
pub fn extract_url_credentials(url: &str) -> Option<UrlCredentials> {
    let trimmed = url.trim();
    let mut creds = UrlCredentials::default();
    let (_, authority, rest) = split_scheme_auth_rest(trimmed)?;
    if let Some(at_pos) = authority.rfind('@') {
        let userinfo = &authority[..at_pos];
        let (u, p) = userinfo
            .split_once(':')
            .map_or((userinfo, ""), |(u, p)| (u, p));
        creds.username = percent_decode(u);
        creds.password = percent_decode(p);
    }
    let (path, query, _) = split_path_query_frag(rest);
    let mut inspect = |k: &str, v: &str| -> Option<String> {
        if v.is_empty() || v == PLACEHOLDER {
            return None;
        }
        if is_secret_key(k) && creds.password.is_empty() {
            creds.password = percent_decode(v);
        } else if is_user_key(k) && creds.username.is_empty() {
            creds.username = percent_decode(v);
        }
        None
    };
    let _ = rewrite_path_kv(path, &mut inspect);
    if let Some(q) = query {
        let _ = map_kv_pairs(q, '&', &mut inspect);
    }
    (!creds.username.is_empty() || !creds.password.is_empty()).then_some(creds)
}

/// Masks any embedded password in `url` (authority, query parameters, and path parameters) so
/// secrets never appear in logs, UI, probe reports, or error strings.
#[must_use]
pub fn redact_url(url: &str) -> String {
    let trimmed = url.trim();
    let redacted_auth = if let Some((scheme, authority, rest)) = split_scheme_auth_rest(trimmed) {
        if let Some(at_pos) = authority.rfind('@') {
            let userinfo = &authority[..at_pos];
            if let Some((user, _pass)) = userinfo.split_once(':') {
                format!("{scheme}://{user}:***@{}{rest}", &authority[at_pos + 1..])
            } else {
                trimmed.to_string()
            }
        } else {
            trimmed.to_string()
        }
    } else {
        trimmed.to_string()
    };
    scrub_query_and_path_secrets(&redacted_auth)
}

/// Strips any `userinfo@` segment from `url` and replaces known query/path secret values with
/// `***` so saved show files and stream keys never carry passwords while preserving the slot so
/// [`inject_url_credentials`] can restore them at connect time.
#[must_use]
pub fn strip_url_credentials(url: &str) -> String {
    let trimmed = url.trim();
    let stripped = if let Some((scheme, authority, rest)) = split_scheme_auth_rest(trimmed) {
        if let Some(at_pos) = authority.rfind('@') {
            format!("{scheme}://{}{rest}", &authority[at_pos + 1..])
        } else {
            trimmed.to_string()
        }
    } else {
        trimmed.to_string()
    };
    scrub_query_and_path_secrets(&stripped)
}

/// Restores `username`/`password` into `url`: fills any masked query/path placeholder slots in
/// place (without duplicating `user:pass@` into the authority), or injects `user:pass@` before
/// the host when no query/path password slot exists.
#[must_use]
pub fn inject_url_credentials(url: &str, username: &str, password: &str) -> String {
    let clean = strip_url_credentials(url);
    if username.is_empty() && password.is_empty() {
        return clean;
    }
    let Some((scheme, authority, rest)) = split_scheme_auth_rest(&clean) else {
        return clean;
    };
    let (path, query, frag) = split_path_query_frag(rest);
    let enc_user = encode_wificam_param(username);
    let enc_pass = encode_wificam_param(password);
    let mut filled_pass_slot = false;
    let mut filler = |k: &str, v: &str| -> Option<String> {
        if is_secret_key(k) && v == PLACEHOLDER && !password.is_empty() {
            filled_pass_slot = true;
            Some(enc_pass.clone())
        } else if is_user_key(k) && (v.is_empty() || v == PLACEHOLDER) && !username.is_empty() {
            Some(enc_user.clone())
        } else {
            None
        }
    };
    let (new_path, pc) = rewrite_path_kv(path, &mut filler);
    let (new_query, qc) = match query {
        Some(q) => {
            let (nq, c) = map_kv_pairs(q, '&', &mut filler);
            (Some(nq), c)
        }
        None => (None, false),
    };
    let mut rebuilt_rest = new_path;
    if let Some(q) = new_query {
        rebuilt_rest.push('?');
        rebuilt_rest.push_str(&q);
    }
    if let Some(f) = frag {
        rebuilt_rest.push('#');
        rebuilt_rest.push_str(f);
    }
    if filled_pass_slot || ((pc || qc) && enc_pass.is_empty()) {
        return format!("{scheme}://{authority}{rebuilt_rest}");
    }
    if enc_pass.is_empty() {
        format!("{scheme}://{enc_user}@{authority}{rebuilt_rest}")
    } else {
        format!("{scheme}://{enc_user}:{enc_pass}@{authority}{rebuilt_rest}")
    }
}

/// True when `url` still appears to hold a login/secret in a place lumap did not strip, so the
/// camera form can warn the user that the typed address is saved in the show file.
#[must_use]
pub fn looks_like_login_in_url(url: &str) -> bool {
    let clean = strip_url_credentials(url);
    let Some((_, _, rest)) = split_scheme_auth_rest(&clean) else {
        return false;
    };
    let (path, query, _) = split_path_query_frag(rest);
    let suspicious_key = |k: &str, v: &str| {
        if v.is_empty() || v == PLACEHOLDER {
            return false;
        }
        let l = k.to_ascii_lowercase();
        [
            "pass", "auth", "cred", "tok", "sig", "key", "secret", "login", "pwd",
        ]
        .iter()
        .any(|needle| l.contains(needle))
    };
    let mut hit = false;
    let _ = rewrite_path_kv(path, |k, v| {
        hit |= suspicious_key(k, v);
        None
    });
    if let Some(q) = query {
        let _ = map_kv_pairs(q, '&', |k, v| {
            hit |= suspicious_key(k, v);
            None
        });
    }
    hit || path.split('/').any(|seg| {
        seg.split_once(':').is_some_and(|(a, b)| {
            !a.is_empty()
                && !b.is_empty()
                && !a.chars().all(|c| c.is_ascii_digit())
                && !b.chars().all(|c| c.is_ascii_digit())
                && !a.eq_ignore_ascii_case("channel")
        })
    })
}

fn scrub_query_and_path_secrets(url: &str) -> String {
    let Some((scheme, authority, rest)) = split_scheme_auth_rest(url) else {
        return url.to_string();
    };
    let (path, query, frag) = split_path_query_frag(rest);
    let mut scrub = |k: &str, v: &str| -> Option<String> {
        (is_secret_key(k) && v != PLACEHOLDER).then(|| PLACEHOLDER.to_string())
    };
    let (new_path, pc) = rewrite_path_kv(path, &mut scrub);
    let (new_query, qc) = match query {
        Some(q) => {
            let (nq, c) = map_kv_pairs(q, '&', &mut scrub);
            (Some(nq), c)
        }
        None => (None, false),
    };
    if !pc && !qc {
        return url.to_string();
    }
    let mut out = format!("{scheme}://{authority}{new_path}");
    if let Some(q) = new_query {
        out.push('?');
        out.push_str(&q);
    }
    if let Some(f) = frag {
        out.push('#');
        out.push_str(f);
    }
    out
}

fn encode_wificam_param(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'%' => out.push_str("%25"),
            b'&' => out.push_str("%26"),
            b'=' => out.push_str("%3D"),
            b'?' => out.push_str("%3F"),
            b'#' => out.push_str("%23"),
            b'+' => out.push_str("%2B"),
            b' ' => out.push_str("%20"),
            _ => out.push(char::from(byte)),
        }
    }
    out
}

fn has_netcam_scheme(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.starts_with("rtsp://") || lower.starts_with("http://") || lower.starts_with("https://")
}

impl CameraKind {
    /// Displayable device identifier or network address.
    #[must_use]
    pub fn device_name(&self) -> &str {
        match self {
            Self::Device { device } => device,
            Self::ActionCam { address, .. } => address,
            Self::WifiCam { url, .. } => url,
        }
    }

    /// Stream key passed to `lumap_sources::camera::backend` and `lumap_sources::camera::shared`.
    ///
    /// USB/virtual devices pass their device string unchanged; [`Self::ActionCam`] normalises
    /// to `actioncam://host:port`, with `?bind=<ipv4>` when `adapter` holds an address and
    /// `?adapter=<name>` when it holds a name, so every connection leaves by that adapter and
    /// two cameras at the one address all of them have are two streams. [`Self::WifiCam`]
    /// strips embedded credentials and emits either a clean canonical URL or a `wificam://` key
    /// encoding `(url, protocol, adapter, wakeup_url, username)` with zero secret leakage.
    #[must_use]
    pub fn stream_key(&self) -> String {
        match self {
            Self::Device { device } => device.clone(),
            Self::ActionCam {
                address, adapter, ..
            } => {
                let raw = address.trim().trim_start_matches("actioncam://");
                let base = if raw.is_empty() {
                    format!("{ACTIONCAM_ADDRESS}:8080")
                } else if raw.contains(':') {
                    raw.to_string()
                } else {
                    format!("{raw}:8080")
                };
                match adapter.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    Some(ip) if ip.parse::<std::net::Ipv4Addr>().is_ok() => {
                        format!("actioncam://{base}?bind={ip}")
                    }
                    Some(name) => {
                        let name = name.replace('%', "%25").replace('&', "%26");
                        format!("actioncam://{base}?adapter={name}")
                    }
                    None => format!("actioncam://{base}"),
                }
            }
            Self::WifiCam {
                url,
                protocol,
                adapter,
                wakeup_url,
                username,
            } => {
                let clean_url = strip_url_credentials(url);
                if clean_url.is_empty() {
                    return String::new();
                }
                let adapter_clean = adapter.as_deref().map(str::trim).filter(|s| !s.is_empty());
                let wakeup_clean = wakeup_url
                    .as_deref()
                    .map(strip_url_credentials)
                    .filter(|s| !s.is_empty());
                let user_clean = username.as_deref().map(str::trim).filter(|s| !s.is_empty());

                if *protocol == WifiCamProtocol::Auto
                    && adapter_clean.is_none()
                    && wakeup_clean.is_none()
                    && user_clean.is_none()
                    && has_netcam_scheme(&clean_url)
                {
                    return clean_url;
                }

                let mut params = vec![format!("url={}", encode_wificam_param(&clean_url))];
                if *protocol != WifiCamProtocol::Auto {
                    params.push(format!("protocol={}", protocol.as_str()));
                }
                match adapter_clean {
                    Some(ip) if ip.parse::<std::net::Ipv4Addr>().is_ok() => {
                        params.push(format!("bind={ip}"));
                    }
                    Some(name) => {
                        params.push(format!("adapter={}", encode_wificam_param(name)));
                    }
                    None => {}
                }
                if let Some(wakeup) = wakeup_clean {
                    params.push(format!("wakeup={}", encode_wificam_param(&wakeup)));
                }
                if let Some(user) = user_clean {
                    params.push(format!("user={}", encode_wificam_param(user)));
                }
                format!("wificam://open?{}", params.join("&"))
            }
        }
    }
}

/// Configured camera slot in [`super::CameraSetup::views`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameraSlot {
    /// Stable slot slug (`"main"`, `"side-1"`, etc.).
    pub id: String,
    /// Human-friendly display name.
    pub name: String,
    /// Hardware backend descriptor.
    #[serde(flatten)]
    pub kind: CameraKind,
    /// Role played by this camera.
    #[serde(default)]
    pub role: CameraRole,
    /// Rotation, mirror, and crop applied to this slot's frames.
    #[serde(default, skip_serializing_if = "crate::camview::CameraView::is_plain")]
    pub view: crate::camview::CameraView,
    /// Beam dimming: a `SecondView` camera turns a projector's light off where it sees
    /// somebody in the beam, and all of it when it cannot see.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub beam_dimming: bool,
    /// What it looks at, when that is not what its role says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub looks_at: Option<super::LooksAt>,
}

impl CameraSlot {
    /// The name the camera hub opens this camera by, so every feature shares its one stream:
    /// [`CameraKind::stream_key`], whatever the slot's role. A device is opened by its name;
    /// an action camera by its `actioncam://` address with the Wi-Fi adapter it binds to, so
    /// on a computer with two adapters its stream and keep-alive go out of the right one.
    #[must_use]
    pub fn hub_key(&self) -> String {
        self.kind.stream_key()
    }

    /// True for a legacy Generalplus Wi-Fi action camera (`ActionCam_*`).
    #[must_use]
    pub fn is_actioncam(&self) -> bool {
        matches!(self.kind, CameraKind::ActionCam { .. })
    }

    /// True for any wireless / network camera (`ActionCam` or universal `WifiCam`).
    #[must_use]
    pub fn is_wifi_cam(&self) -> bool {
        matches!(
            self.kind,
            CameraKind::ActionCam { .. } | CameraKind::WifiCam { .. }
        )
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn slot(kind: CameraKind, role: CameraRole) -> CameraSlot {
        CameraSlot {
            id: "side".into(),
            name: "Side".into(),
            kind,
            role,
            view: crate::camview::CameraView::default(),
            beam_dimming: false,
            looks_at: None,
        }
    }

    #[test]
    fn every_camera_has_one_key_the_hub_opens_it_by() {
        let usb = slot(
            CameraKind::Device {
                device: "USB Cam".into(),
            },
            CameraRole::SecondView,
        );
        assert_eq!(usb.hub_key(), "USB Cam");
        assert!(!usb.is_actioncam());
        let cam = |address: &str, adapter: Option<&str>| CameraKind::ActionCam {
            address: address.into(),
            adapter: adapter.map(str::to_string),
            exposure: None,
        };
        // No address is the camera's own; a port given is kept; an adapter keeps its name.
        assert_eq!(cam("", None).stream_key(), "actioncam://192.168.100.1:8080");
        assert_eq!(
            cam("actioncam://10.0.0.5:554", None).stream_key(),
            "actioncam://10.0.0.5:554"
        );
        assert_eq!(
            cam(" 192.168.100.1 ", Some("Wi-Fi 2")).stream_key(),
            "actioncam://192.168.100.1:8080?adapter=Wi-Fi 2"
        );
        let side = slot(
            cam(ACTIONCAM_ADDRESS, Some("192.168.100.30")),
            CameraRole::SecondView,
        );
        assert!(side.is_actioncam());
        assert_eq!(
            side.hub_key(),
            "actioncam://192.168.100.1:8080?bind=192.168.100.30"
        );
        // The main camera is opened the same way, keeping the adapter it binds to.
        let main = slot(
            cam(ACTIONCAM_ADDRESS, Some("192.168.100.30")),
            CameraRole::Main,
        );
        assert_eq!(
            main.hub_key(),
            "actioncam://192.168.100.1:8080?bind=192.168.100.30"
        );
        let unbound = slot(cam(ACTIONCAM_ADDRESS, None), CameraRole::Main);
        assert_eq!(unbound.hub_key(), "actioncam://192.168.100.1:8080");
        // A main device is still opened by its name.
        let webcam = slot(
            CameraKind::Device {
                device: "USB Cam".into(),
            },
            CameraRole::Main,
        );
        assert_eq!(webcam.hub_key(), "USB Cam");
    }

    #[test]
    fn a_show_saved_before_beam_dimming_opens_with_it_off_and_it_is_kept_when_on() {
        let old = "id = \"side\"\nname = \"Side\"\nkind = \"device\"\ndevice = \"Cam\"\nrole = \"second_view\"\n";
        let mut slot: CameraSlot = toml::from_str(old).unwrap();
        assert!(!slot.beam_dimming);
        assert!(!toml::to_string(&slot).unwrap().contains("beam_dimming"));
        slot.beam_dimming = true;
        let back: CameraSlot = toml::from_str(&toml::to_string(&slot).unwrap()).unwrap();
        assert!(back.beam_dimming);
    }

    #[test]
    fn an_exposure_is_kept_in_the_show_and_a_show_without_one_still_opens() {
        let mut side = slot(
            CameraKind::ActionCam {
                address: ACTIONCAM_ADDRESS.into(),
                adapter: None,
                exposure: Some(-4),
            },
            CameraRole::SecondView,
        );
        let kept = toml::to_string(&side).unwrap();
        assert!(kept.contains("exposure = -4"), "{kept}");
        assert_eq!(toml::from_str::<CameraSlot>(&kept).unwrap(), side);
        // It is no part of what the camera is opened by: changing it opens nothing afresh.
        assert_eq!(side.hub_key(), "actioncam://192.168.100.1:8080");
        let before = kept.replace("exposure = -4", "");
        if let CameraKind::ActionCam { exposure, .. } = &mut side.kind {
            *exposure = None;
        }
        assert_eq!(toml::from_str::<CameraSlot>(&before).unwrap(), side);
        assert!(!toml::to_string(&side).unwrap().contains("exposure"));
    }

    #[test]
    fn wifi_cam_roundtrips_toml_and_never_leaks_credentials_in_stream_keys() {
        let wifi = slot(
            CameraKind::WifiCam {
                url: "rtsp://admin:hunter2@192.168.169.1:5000/live".into(),
                protocol: WifiCamProtocol::ViidureRtsp,
                adapter: Some("Wi-Fi 2".into()),
                wakeup_url: Some("http://user:pw@192.168.169.1/app/getmediainfo".into()),
                username: Some("admin".into()),
            },
            CameraRole::SecondView,
        );
        assert!(!wifi.is_actioncam());
        assert!(wifi.is_wifi_cam());
        assert_eq!(
            wifi.kind.device_name(),
            "rtsp://admin:hunter2@192.168.169.1:5000/live"
        );

        let key = wifi.hub_key();
        assert!(key.starts_with("wificam://open?"), "{key}");
        assert!(!key.contains("hunter2"), "password leaked: {key}");
        assert!(!key.contains("pw@"), "wakeup password leaked: {key}");
        assert!(key.contains("protocol=viidure_rtsp"), "{key}");
        assert!(key.contains("adapter=Wi-Fi%202"), "{key}");
        assert!(key.contains("user=admin"), "{key}");

        // Distinct keys per (url, adapter).
        let other_adapter = slot(
            CameraKind::WifiCam {
                url: "rtsp://192.168.169.1:5000/live".into(),
                protocol: WifiCamProtocol::ViidureRtsp,
                adapter: Some("Wi-Fi 3".into()),
                wakeup_url: Some("http://192.168.169.1/app/getmediainfo".into()),
                username: Some("admin".into()),
            },
            CameraRole::SecondView,
        );
        assert_ne!(key, other_adapter.hub_key());

        // Plain RTSP/HTTP with Auto and no metadata uses the canonical URL directly.
        let simple = slot(
            CameraKind::WifiCam {
                url: "http://192.168.1.50:8080/video".into(),
                protocol: WifiCamProtocol::Auto,
                adapter: None,
                wakeup_url: None,
                username: None,
            },
            CameraRole::Main,
        );
        assert_eq!(simple.hub_key(), "http://192.168.1.50:8080/video");

        // TOML roundtrip preserves all WifiCam fields cleanly.
        let clean_wifi = slot(
            CameraKind::WifiCam {
                url: "rtsp://192.168.169.1:5000/".into(),
                protocol: WifiCamProtocol::ViidureRtsp,
                adapter: Some("192.168.169.2".into()),
                wakeup_url: Some("http://192.168.169.1/app/getmediainfo".into()),
                username: Some("admin".into()),
            },
            CameraRole::SecondView,
        );
        let serialized = toml::to_string(&clean_wifi).unwrap();
        assert!(serialized.contains("kind = \"wifi_cam\""), "{serialized}");
        assert!(
            serialized.contains("protocol = \"viidure_rtsp\""),
            "{serialized}"
        );
        let roundtripped: CameraSlot = toml::from_str(&serialized).unwrap();
        assert_eq!(roundtripped, clean_wifi);

        // Minimal wifi_cam TOML without optional fields defaults protocol to Auto.
        let minimal = "id = \"cam\"\nname = \"Bodycam\"\nkind = \"wifi_cam\"\nurl = \"rtsp://192.168.1.50/live\"\n";
        let parsed: CameraSlot = toml::from_str(minimal).unwrap();
        assert_eq!(
            parsed.kind,
            CameraKind::WifiCam {
                url: "rtsp://192.168.1.50/live".into(),
                protocol: WifiCamProtocol::Auto,
                adapter: None,
                wakeup_url: None,
                username: None,
            }
        );

        // Existing ActionCam slots still report both is_actioncam() and is_wifi_cam().
        let legacy_action = "id = \"side\"\nname = \"Side\"\nkind = \"action_cam\"\naddress = \"192.168.100.1\"\nrole = \"second_view\"\n";
        let legacy_slot: CameraSlot = toml::from_str(legacy_action).unwrap();
        assert!(legacy_slot.is_actioncam());
        assert!(legacy_slot.is_wifi_cam());
    }

    #[test]
    fn redact_url_masks_passwords_without_breaking_paths_or_cgi_queries() {
        assert_eq!(
            redact_url("rtsp://admin:hunter2@192.168.1.50:554/stream1"),
            "rtsp://admin:***@192.168.1.50:554/stream1"
        );
        assert_eq!(
            redact_url("rtsp://:secret@192.168.1.50:554/"),
            "rtsp://:***@192.168.1.50:554/"
        );
        assert_eq!(
            redact_url("http://192.168.1.50/user@room/shot.jpg"),
            "http://192.168.1.50/user@room/shot.jpg"
        );
        assert_eq!(
            redact_url("http://192.168.1.254/?custom=1&cmd=3001&par=1"),
            "http://192.168.1.254/?custom=1&cmd=3001&par=1"
        );
        assert_eq!(
            redact_url("http://192.168.1.50/live?user=admin&password=secret"),
            "http://192.168.1.50/live?user=admin&password=***"
        );
        // Xiongmai path-embedded credentials and other maker query names.
        assert_eq!(
            redact_url("rtsp://192.168.1.50:554/user=admin&password=secret&channel=1&stream=0.sdp"),
            "rtsp://192.168.1.50:554/user=admin&password=***&channel=1&stream=0.sdp"
        );
        assert_eq!(
            strip_url_credentials("http://192.168.1.50/cgi?loginuse=admin&loginpas=topsecret"),
            "http://192.168.1.50/cgi?loginuse=admin&loginpas=***"
        );
        assert_eq!(
            strip_url_credentials("http://192.168.1.50/stream;passcode=9876"),
            "http://192.168.1.50/stream;passcode=***"
        );
        let extracted =
            extract_url_credentials("rtsp://192.168.1.50:554/user=admin&password=p%201&channel=1")
                .unwrap();
        assert_eq!(extracted.username, "admin");
        assert_eq!(extracted.password, "p 1");
        assert_eq!(
            inject_url_credentials(
                "rtsp://192.168.1.50:554/user=admin&password=***&channel=1",
                "admin",
                "p 1"
            ),
            "rtsp://192.168.1.50:554/user=admin&password=p%201&channel=1"
        );
        assert!(looks_like_login_in_url(
            "http://192.168.1.50/feed?custom_auth_val=mysecret"
        ));
        assert!(!looks_like_login_in_url(
            "http://192.168.1.50/live?password=secret"
        ));
    }
}
