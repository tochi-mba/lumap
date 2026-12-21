//! What the latest release offers, and whether a downloaded installer is the file that release
//! lists (an integrity check, not proof of who made it: see [`verify_sha256_file`]).
//!
//! Pure: the GitHub release JSON comes in as text and decisions come out. The worker does the
//! network and the files.

use serde::Deserialize;
use std::fmt::{self, Write as _};
use std::io::Read;
use std::path::Path;
use std::time::{Duration, SystemTime};

/// Where releases are asked about: this repository's latest, never a pre-release.
pub const LATEST_RELEASE_API: &str = "https://api.github.com/repos/tochi-mba/lumap/releases/latest";
/// Only installers published by this repository are ever run.
pub const DOWNLOAD_PREFIX: &str = "https://github.com/tochi-mba/lumap/releases/download/";
/// The releases page, for the "see what changed" link when the JSON lacks one.
pub const RELEASES_PAGE: &str = "https://github.com/tochi-mba/lumap/releases/latest";

/// A released version: exactly `major.minor.patch`. Anything else is a developer's own build,
/// which never updates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    /// Parses `x.y.z` (a leading `v` is allowed). `None` for anything else.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.trim().trim_start_matches('v').split('.');
        let mut next = || parts.next()?.parse::<u32>().ok();
        let v = Self(next()?, next()?, next()?);
        parts.next().is_none().then_some(v)
    }

    /// The website's page on what this version brought: one page for each `major.minor`.
    #[must_use]
    pub fn whats_new(self) -> String {
        format!(
            "https://tochi-mba.github.io/lumap/docs/reference/whats-new/{}-{}.html",
            self.0, self.1
        )
    }

    /// The version this binary was built as, when it is a release version.
    pub fn running() -> Option<Self> {
        Self::parse(env!("CARGO_PKG_VERSION"))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// A newer version and where its installer and checksum are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// The newer version.
    pub version: Version,
    /// `lumap-Setup-<version>.exe`.
    pub installer_name: String,
    /// Where the installer is.
    pub installer_url: String,
    /// Where its `.sha256` is.
    pub checksum_url: String,
    /// The release page.
    pub page_url: String,
    /// Installer size in bytes as the release states it (0 when it does not say).
    pub size: u64,
    /// Release notes, as plain text.
    pub notes: String,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    html_url: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

impl Offer {
    /// The offer in the API's description of the latest release, when it is newer than
    /// `current` and carries the installer with its checksum, both hosted by this repository.
    /// `None` otherwise, and for anything that is not such a description.
    pub fn from_release_json(json: &str, current: Version) -> Option<Self> {
        let release: Release = serde_json::from_str(json).ok()?;
        let version = Version::parse(&release.tag_name)?;
        if version <= current || release.prerelease {
            return None;
        }
        let installer_name = format!("lumap-Setup-{version}.exe");
        let checksum_name = format!("{installer_name}.sha256");
        let hosted = |a: &&Asset| is_hosted_release_asset(&a.browser_download_url);
        let installer = release
            .assets
            .iter()
            .filter(hosted)
            .find(|a| a.name == installer_name)?;
        let checksum = release
            .assets
            .iter()
            .filter(hosted)
            .find(|a| a.name == checksum_name)?;
        Some(Self {
            version,
            installer_url: installer.browser_download_url.clone(),
            checksum_url: checksum.browser_download_url.clone(),
            page_url: release
                .html_url
                .filter(|u| u.starts_with("https://github.com/"))
                .unwrap_or_else(|| RELEASES_PAGE.to_string()),
            size: installer.size,
            notes: plain_notes(release.body.as_deref().unwrap_or_default()),
            installer_name,
        })
    }
}

/// Release notes in Markdown as plain text: headings lose their marks, list items become
/// bullets, emphasis and link syntax go, generated credits and the "Full Changelog" line are
/// dropped.
pub fn plain_notes(markdown: &str) -> String {
    let mut lines = Vec::new();
    for raw in markdown.lines() {
        let mut line = raw.trim().to_string();
        if line.is_empty() || line.starts_with("**Full Changelog**") || line.starts_with("<!--") {
            continue;
        }
        line = line.trim_start_matches('#').trim().to_string();
        if let Some(rest) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            line = format!("{} {}", '\u{2022}', rest.trim());
        }
        if let Some(i) = line.find(" by @") {
            if line[i..].contains(" in https://") {
                line.truncate(i);
            }
        }
        line = strip_links(&line).replace("**", "").replace('`', "");
        lines.push(line);
    }
    lines.join("\n")
}

/// `[text](https://...)` becomes `text`.
fn strip_links(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        let Some(close) = rest[open..].find("](") else {
            break;
        };
        let Some(end) = rest[open + close..].find(')') else {
            break;
        };
        let text = &rest[open + 1..open + close];
        out.push_str(&rest[..open]);
        out.push_str(text);
        rest = &rest[open + close + end + 1..];
    }
    out.push_str(rest);
    out
}

/// Whether a check is due: never checked, a day since the last one, or the clock was put back
/// (a last check in the future could mean no check for weeks).
pub fn check_due(last_check: Option<SystemTime>, now: SystemTime, every: Duration) -> bool {
    match last_check {
        None => true,
        Some(last) => match now.duration_since(last) {
            Ok(since) => since >= every,
            Err(_) => now + Duration::from_hours(1) < last,
        },
    }
}

/// Whether `url` names one file of one release of this repository: [`DOWNLOAD_PREFIX`], then
/// exactly a tag and a file name, each made only of ASCII letters, digits, `.`, `_` and `-`,
/// and neither made only of dots.
///
/// A prefix test alone is not enough: curl removes dot segments before it sends a request
/// (`%2e` included), so `.../releases/download/../../other/...` passes `starts_with` and then
/// asks GitHub for another repository. This form has no `/`, `%`, `?`, `#` or `\` past the
/// prefix, so the path curl sends is the path checked. The host is fixed by the prefix too.
///
/// What is checked is the first URL only. GitHub answers it with a redirect to its own storage
/// host, which curl follows; that is sound because the redirect comes from github.com over
/// verified https (curl is never given `--insecure`) and may itself only be https
/// (`--proto-redir =https`), so the storage host is the one GitHub chose for this repository's
/// asset, the same trust as the release JSON from api.github.com. lumap does not pin the
/// storage host: GitHub has changed it before, and pinning it would stop updates when it moves.
pub fn is_hosted_release_asset(url: &str) -> bool {
    let Some(rest) = url.strip_prefix(DOWNLOAD_PREFIX) else {
        return false;
    };
    let mut segments = rest.split('/');
    let (Some(tag), Some(name), None) = (segments.next(), segments.next(), segments.next()) else {
        return false;
    };
    [tag, name].iter().all(|s| {
        !s.bytes().all(|b| b == b'.')
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    })
}

/// Whether `name` is a single safe installer filename (`lumap-Setup-*.exe`) with no path
/// separators or traversal segments.
pub fn is_safe_installer_name(name: &str) -> bool {
    !name.is_empty()
        && name.starts_with("lumap-Setup-")
        && Path::new(name)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        && !name.contains(['/', '\\', '\0'])
        && !name.contains("..")
}

/// Extracts the expected 64-hex SHA-256 digest for `installer_name` from a checksum file
/// (`hash  name`, `hash *name`, or a bare hash).
pub fn parse_checksum_expected<'a>(
    checksum_text: &'a str,
    installer_name: &str,
) -> Option<&'a str> {
    checksum_text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter_map(|l| {
            let mut parts = l.splitn(2, ' ');
            let hash = parts.next()?;
            let name = parts.next().map(|n| n.trim().trim_start_matches('*'));
            (name.is_none() || name == Some(installer_name)).then_some(hash)
        })
        .find(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Whether `installer` matches the checksum file's hash for `installer_name` (`hash  name`,
/// `hash *name`, or the hash alone), ignoring case.
#[cfg(test)]
pub fn verify_sha256(installer: &[u8], checksum_text: &str, installer_name: &str) -> bool {
    let Some(expected) = parse_checksum_expected(checksum_text, installer_name) else {
        return false;
    };
    sha256_hex(installer).eq_ignore_ascii_case(expected)
}

const SHA256_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

/// Streaming SHA-256 hasher so installers can be verified in fixed-size chunks without reading
/// the whole executable into RAM.
#[derive(Debug, Clone)]
pub struct Sha256 {
    state: [u32; 8],
    len: u64,
    buf: [u8; 64],
    buf_len: usize,
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    /// Starts a fresh SHA-256 computation.
    pub fn new() -> Self {
        Self {
            state: [
                0x6a09_e667,
                0xbb67_ae85,
                0x3c6e_f372,
                0xa54f_f53a,
                0x510e_527f,
                0x9b05_688c,
                0x1f83_d9ab,
                0x5be0_cd19,
            ],
            len: 0,
            buf: [0; 64],
            buf_len: 0,
        }
    }

    /// Feeds `data` into the hasher.
    pub fn update(&mut self, mut data: &[u8]) {
        self.len = self.len.wrapping_add(data.len() as u64);
        if self.buf_len > 0 {
            let need = 64 - self.buf_len;
            let take = need.min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let block = self.buf;
                self.compress(&block);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[..64]);
            self.compress(&block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    /// Finalizes the digest as 32 raw bytes.
    pub fn finalize(mut self) -> [u8; 32] {
        let bit_len = self.len.wrapping_mul(8);
        self.update(&[0x80]);
        if self.buf_len > 56 {
            let pad = [0u8; 64];
            self.update(&pad[..64 - self.buf_len]);
        }
        let zeros = 56 - self.buf_len;
        if zeros > 0 {
            self.update(&[0u8; 56][..zeros]);
        }
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let block = self.buf;
        self.compress(&block);
        let mut out = [0u8; 32];
        for (dst, word) in out.chunks_exact_mut(4).zip(self.state) {
            dst.copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    /// Finalizes the digest as a 64-character lowercase hex string.
    pub fn finalize_hex(self) -> String {
        let digest = self.finalize();
        digest.iter().fold(String::with_capacity(64), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
    }

    fn compress(&mut self, chunk: &[u8; 64]) {
        let mut w = [0u32; 64];
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = self.state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, v) in self.state.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(v);
        }
    }
}

/// SHA-256 of `data` as lowercase hex.
#[must_use]
pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher.finalize_hex()
}

/// Streaming SHA-256 digest of a file on disk in fixed 16 KiB chunks.
pub fn sha256_file_hex(path: &Path) -> Result<String, String> {
    let mut file =
        std::fs::File::open(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 16_384];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize_hex())
}

/// Verifies `path` on disk against `checksum_text` for `installer_name`, returning the lowercase
/// hex digest when it matches.
///
/// What a match proves: `checksum_text` is the release's `.sha256` asset, fetched from the same
/// release, the same host and the same way as the installer, so a match shows the download
/// arrived whole and is the file that release lists. It does not show who made the release:
/// whoever can publish a release on this repository can publish a matching pair. Nothing here
/// checks a signature.
pub fn verify_sha256_file(
    path: &Path,
    checksum_text: &str,
    installer_name: &str,
) -> Result<String, String> {
    let Some(expected) = parse_checksum_expected(checksum_text, installer_name) else {
        return Err("the downloaded installer does not match its checksum".into());
    };
    let actual = sha256_file_hex(path)?;
    if actual.eq_ignore_ascii_case(expected) {
        Ok(actual)
    } else {
        Err("the downloaded installer does not match its checksum".into())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn release(tag: &str, prerelease: bool, assets: &[(&str, &str)]) -> String {
        let assets: Vec<String> = assets
            .iter()
            .map(|(n, u)| {
                format!(r#"{{"name":"{n}","browser_download_url":"{u}","size":1234567}}"#)
            })
            .collect();
        format!(
            r###"{{"tag_name":"{tag}","prerelease":{prerelease},"html_url":"https://github.com/tochi-mba/lumap/releases/tag/{tag}","body":"## What\n- Faster [blends](https://x.y/z) by @me in https://github.com/tochi-mba/lumap/pull/9\n**Full Changelog**: x","assets":[{}]}}"###,
            assets.join(",")
        )
    }

    const EXE: &str =
        "https://github.com/tochi-mba/lumap/releases/download/v0.4.0/lumap-Setup-0.4.0.exe";
    const SHA: &str =
        "https://github.com/tochi-mba/lumap/releases/download/v0.4.0/lumap-Setup-0.4.0.exe.sha256";

    #[test]
    fn versions_parse_only_as_three_numbers() {
        assert_eq!(Version::parse("v1.2.3"), Some(Version(1, 2, 3)));
        assert_eq!(Version::parse(" 0.10.0 "), Some(Version(0, 10, 0)));
        for bad in ["1.2", "1.2.3.4", "1.2.x", "", "0.3.0-build.5"] {
            assert_eq!(Version::parse(bad), None, "{bad:?}");
        }
        assert!(Version(0, 4, 0) > Version(0, 3, 9));
        assert_eq!(Version(1, 2, 3).to_string(), "1.2.3");
        assert!(Version::running().is_some());
    }

    #[test]
    fn an_offer_needs_a_newer_release_with_a_hosted_installer_and_checksum() {
        let json = release(
            "v0.4.0",
            false,
            &[
                ("lumap-Setup-0.4.0.exe", EXE),
                ("lumap-Setup-0.4.0.exe.sha256", SHA),
                ("lumap-0.4.0-windows-x64.zip", EXE),
            ],
        );
        let offer = Offer::from_release_json(&json, Version(0, 3, 0)).unwrap();
        assert_eq!(offer.version, Version(0, 4, 0));
        assert_eq!(offer.installer_name, "lumap-Setup-0.4.0.exe");
        assert_eq!(offer.installer_url, EXE);
        assert_eq!(offer.checksum_url, SHA);
        assert_eq!(offer.size, 1_234_567);
        assert_eq!(
            offer.page_url,
            "https://github.com/tochi-mba/lumap/releases/tag/v0.4.0"
        );
        assert_eq!(offer.notes, "What\n\u{2022} Faster blends");

        assert!(
            Offer::from_release_json(&json, Version(0, 4, 0)).is_none(),
            "same version"
        );
        assert!(
            Offer::from_release_json(&json, Version(1, 0, 0)).is_none(),
            "older release"
        );
        let pre = release(
            "v0.4.0",
            true,
            &[
                ("lumap-Setup-0.4.0.exe", EXE),
                ("lumap-Setup-0.4.0.exe.sha256", SHA),
            ],
        );
        assert!(
            Offer::from_release_json(&pre, Version(0, 3, 0)).is_none(),
            "pre-release"
        );
        let no_sum = release("v0.4.0", false, &[("lumap-Setup-0.4.0.exe", EXE)]);
        assert!(
            Offer::from_release_json(&no_sum, Version(0, 3, 0)).is_none(),
            "no checksum"
        );
        let foreign = release(
            "v0.4.0",
            false,
            &[
                (
                    "lumap-Setup-0.4.0.exe",
                    "https://evil.example/lumap-Setup-0.4.0.exe",
                ),
                ("lumap-Setup-0.4.0.exe.sha256", SHA),
            ],
        );
        assert!(
            Offer::from_release_json(&foreign, Version(0, 3, 0)).is_none(),
            "foreign host"
        );
        let odd_tag = release(
            "build-12",
            false,
            &[
                ("lumap-Setup-0.4.0.exe", EXE),
                ("lumap-Setup-0.4.0.exe.sha256", SHA),
            ],
        );
        assert!(
            Offer::from_release_json(&odd_tag, Version(0, 3, 0)).is_none(),
            "tag is not a version"
        );
        assert!(Offer::from_release_json("not json", Version(0, 3, 0)).is_none());
        assert!(Offer::from_release_json("[]", Version(0, 3, 0)).is_none());
        let no_page = r#"{"tag_name":"v0.4.0","assets":[{"name":"lumap-Setup-0.4.0.exe","browser_download_url":"EXE"},{"name":"lumap-Setup-0.4.0.exe.sha256","browser_download_url":"SHA"}]}"#
            .replace("EXE", EXE)
            .replace("SHA", SHA);
        let offer = Offer::from_release_json(&no_page, Version(0, 3, 0)).unwrap();
        assert_eq!(offer.page_url, RELEASES_PAGE);
        assert_eq!(offer.size, 0);
        assert_eq!(offer.notes, "");
    }

    #[test]
    fn a_hosted_asset_cannot_climb_out_of_this_repository() {
        assert!(is_hosted_release_asset(EXE));
        assert!(is_hosted_release_asset(SHA));
        let escapes = [
            "https://github.com/tochi-mba/lumap/releases/download/../../../evil/x/releases/download/v1/lumap-Setup-0.4.0.exe",
            "https://github.com/tochi-mba/lumap/releases/download/%2e%2e/%2e%2e/x/lumap-Setup-0.4.0.exe",
            "https://github.com/tochi-mba/lumap/releases/download/v0.4.0/../lumap-Setup-0.4.0.exe",
            "https://github.com/tochi-mba/lumap/releases/download/../lumap-Setup-0.4.0.exe",
            "https://github.com/tochi-mba/lumap/releases/download/v0.4.0/lumap-Setup-0.4.0.exe?x=1",
            "https://github.com/tochi-mba/lumap/releases/download/v0.4.0/lumap-Setup-0.4.0.exe#x",
            "https://github.com/tochi-mba/lumap/releases/download/v0.4.0/a\\..\\b.exe",
            "https://github.com/tochi-mba/lumap/releases/download/v0.4.0/",
            "https://github.com/tochi-mba/lumap/releases/download/lumap-Setup-0.4.0.exe",
            "http://github.com/tochi-mba/lumap/releases/download/v0.4.0/lumap-Setup-0.4.0.exe",
            "https://github.com/tochi-mba/lumap/releases/download/v0.4.0/x/lumap-Setup-0.4.0.exe",
        ];
        for url in escapes {
            assert!(!is_hosted_release_asset(url), "{url}");
        }
        let climbing = release(
            "v0.4.0",
            false,
            &[
                ("lumap-Setup-0.4.0.exe", escapes[0]),
                ("lumap-Setup-0.4.0.exe.sha256", SHA),
            ],
        );
        assert!(
            Offer::from_release_json(&climbing, Version(0, 3, 0)).is_none(),
            "a dot segment is no hosted installer"
        );
    }

    #[test]
    fn notes_become_plain_text() {
        let md = "# lumap 0.4.0\r\n\r\n* **Bezier** meshes in `show` mode by @x in https://github.com/t/l/pull/1\n- See [the manual](https://a.b/c) and [this](https://d.e)\n<!-- hidden -->\n**Full Changelog**: https://x";
        assert_eq!(
            plain_notes(md),
            "lumap 0.4.0\n\u{2022} Bezier meshes in show mode\n\u{2022} See the manual and this"
        );
        assert_eq!(strip_links("[broken](no-close"), "[broken](no-close");
        assert_eq!(strip_links("plain"), "plain");
    }

    #[test]
    fn checks_are_due_daily_and_when_the_clock_went_back() {
        let day = Duration::from_hours(24);
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
        assert!(check_due(None, now, day));
        assert!(check_due(Some(now - day), now, day));
        assert!(!check_due(
            Some(now - day + Duration::from_secs(1)),
            now,
            day
        ));
        assert!(
            !check_due(Some(now + Duration::from_mins(10)), now, day),
            "a little ahead is clock skew"
        );
        assert!(
            check_due(Some(now + Duration::from_hours(2)), now, day),
            "far ahead means the clock was put back"
        );
    }

    #[test]
    fn every_version_has_its_page_on_what_is_new() {
        assert_eq!(
            Version(0, 14, 2).whats_new(),
            "https://tochi-mba.github.io/lumap/docs/reference/whats-new/0-14.html"
        );
    }

    #[test]
    fn sha256_matches_the_reference_vectors_and_checksum_files() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let long = vec![b'a'; 1000];
        assert_eq!(
            sha256_hex(&long),
            "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3"
        );
        let hash = sha256_hex(b"installer bytes");
        assert!(verify_sha256(
            b"installer bytes",
            &format!("{hash}  lumap-Setup-0.4.0.exe\n"),
            "lumap-Setup-0.4.0.exe"
        ));
        assert!(verify_sha256(
            b"installer bytes",
            &format!("{} *lumap-Setup-0.4.0.exe", hash.to_uppercase()),
            "lumap-Setup-0.4.0.exe"
        ));
        assert!(verify_sha256(
            b"installer bytes",
            &hash,
            "lumap-Setup-0.4.0.exe"
        ));
        assert!(
            !verify_sha256(
                b"installer bytes",
                &format!("{hash}  other.exe"),
                "lumap-Setup-0.4.0.exe"
            ),
            "names a different file"
        );
        assert!(!verify_sha256(
            b"other bytes",
            &hash,
            "lumap-Setup-0.4.0.exe"
        ));
        assert!(!verify_sha256(
            b"installer bytes",
            "short  lumap-Setup-0.4.0.exe",
            "lumap-Setup-0.4.0.exe"
        ));
        assert!(!verify_sha256(
            b"installer bytes",
            "",
            "lumap-Setup-0.4.0.exe"
        ));
    }
}
