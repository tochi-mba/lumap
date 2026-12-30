//! No secrets in the repository: a key that is committed is a key that is public.
//!
//! lumap is written largely by agents that handle the owner's keys (the companion's API key,
//! the GitHub token of whoever pushes), so a pasted key is one careless commit away. This check
//! reads every tracked text file and refuses the shapes real keys have: an Anthropic, `OpenAI`,
//! `GitHub`, AWS, Google or Slack key, and a PEM private key. It looks at shapes, not at names,
//! so a field called `token` holding a made-up test value is left alone.
//!
//! It also refuses a real camera's identity: the owner's cameras were once named in tests, docs
//! and the site by their Wi-Fi names, which end in the camera's hardware address. A burned-in
//! address (on its own, or at the end of an `ActionCam_`, `Sightline_` or `ZC_` name) is refused;
//! a made-up one (locally administered, a group address, the documentation range or an obvious
//! run) is allowed, so tests keep realistic lines without a list of files to skip.
//!
//! A test that needs a key-shaped string builds it at run time (`format!` or `repeat`), as this
//! file's own tests do, so that no source line ever holds one.

use anyhow::{bail, Context};
use std::path::Path;
use std::process::Command;

/// A kind of key: what it starts with and what follows.
struct Shape {
    /// What to call it in the error.
    name: &'static str,
    /// The fixed start of the key.
    prefix: &'static str,
    /// The fewest characters of `body` that follow the prefix in a real key.
    min: usize,
    /// The characters the rest of the key is made of.
    body: fn(char) -> bool,
}

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric()
}

fn word_dash(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

fn upper_digit(c: char) -> bool {
    c.is_ascii_uppercase() || c.is_ascii_digit()
}

/// The key shapes that are refused. Longest prefixes first, so the name is the nearest one.
const SHAPES: &[Shape] = &[
    Shape {
        name: "an Anthropic API key",
        prefix: "sk-ant-",
        min: 20,
        body: word_dash,
    },
    Shape {
        name: "an OpenAI project key",
        prefix: "sk-proj-",
        min: 20,
        body: word_dash,
    },
    Shape {
        name: "an API key",
        prefix: "sk-",
        min: 40,
        body: word,
    },
    Shape {
        name: "a GitHub token",
        prefix: "github_pat_",
        min: 22,
        body: word_dash,
    },
    Shape {
        name: "a GitHub token",
        prefix: "ghp_",
        min: 36,
        body: word,
    },
    Shape {
        name: "a GitHub token",
        prefix: "gho_",
        min: 36,
        body: word,
    },
    Shape {
        name: "a GitHub token",
        prefix: "ghu_",
        min: 36,
        body: word,
    },
    Shape {
        name: "a GitHub token",
        prefix: "ghs_",
        min: 36,
        body: word,
    },
    Shape {
        name: "a GitHub token",
        prefix: "ghr_",
        min: 36,
        body: word,
    },
    Shape {
        name: "an AWS access key",
        prefix: "AKIA",
        min: 16,
        body: upper_digit,
    },
    Shape {
        name: "an AWS temporary access key",
        prefix: "ASIA",
        min: 16,
        body: upper_digit,
    },
    Shape {
        name: "a Hugging Face token",
        prefix: "hf_",
        min: 30,
        body: word,
    },
    Shape {
        name: "a Google API key",
        prefix: "AIza",
        min: 35,
        body: word_dash,
    },
    Shape {
        name: "a Slack token",
        prefix: "xoxb-",
        min: 10,
        body: word_dash,
    },
    Shape {
        name: "a Slack token",
        prefix: "xoxp-",
        min: 10,
        body: word_dash,
    },
];

/// The two halves of a PEM private key's first line, apart so this file does not hold one.
const PEM: (&str, &str) = ("-----BEGIN ", "PRIVATE KEY-----");
/// Ending of an armored PGP private key block, apart from [`PEM.0`].
const PEM_BLOCK: &str = "PRIVATE KEY BLOCK-----";

/// What kind of secret `line` holds, if it holds one.
#[must_use]
pub fn secret_in(line: &str) -> Option<&'static str> {
    if let Some(at) = line.find(PEM.0) {
        // Only a kind of key stands between the halves: "RSA ", "EC ", "PKCS8 ", "OPENSSH " or nothing.
        let rest = &line[at + PEM.0.len()..];
        let kind = rest
            .find(PEM.1)
            .or_else(|| rest.find(PEM_BLOCK))
            .map(|end| &rest[..end]);
        if kind.is_some_and(|k| {
            k.chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == ' ')
        }) {
            return Some("a private key");
        }
    }
    for shape in SHAPES {
        for (at, _) in line.match_indices(shape.prefix) {
            // Part of a longer word ("task-", "risk-") is not the start of a key.
            let begins = !line[..at]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
            let rest = &line[at + shape.prefix.len()..];
            let length = rest.chars().take_while(|c| (shape.body)(*c)).count();
            if begins && length >= shape.min {
                return Some(shape.name);
            }
        }
    }
    None
}

fn is_placeholder_credential(user: &str, pass: &str, host: &str) -> bool {
    const PLACEHOLDER_PASSWORDS: &[&str] = &[
        "pass",
        "password",
        "passwd",
        "pw",
        "pwd",
        "secret",
        "token",
        "key",
        "x",
        "xxx",
        "hunter2",
        "changeme",
        "placeholder",
        "your_password",
        "your-password",
        "secret-cam",
        "super_secret_pw",
        "made-up-plum",
        "pa@ss",
    ];
    let user_l = user.to_ascii_lowercase();
    let pass_l = pass.to_ascii_lowercase();
    let host_only = host
        .split(':')
        .next()
        .unwrap_or(host)
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if host_only.contains("example")
        || matches!(host_only.as_str(), "localhost" | "127.0.0.1" | "127.0.0.2")
        || host_only.starts_with("192.0.2.")
        || host_only.starts_with("198.51.100.")
        || host_only.starts_with("203.0.113.")
    {
        return true;
    }
    if pass_l.is_empty()
        || pass_l.contains("...")
        || pass_l.chars().all(|c| c == '*')
        || (pass_l.starts_with('<') && pass_l.ends_with('>'))
        || (pass_l.starts_with('{') && pass_l.ends_with('}'))
    {
        return true;
    }
    if PLACEHOLDER_PASSWORDS.contains(&pass_l.as_str()) {
        return true;
    }
    matches!(
        (user_l.as_str(), pass_l.as_str()),
        (
            "user" | "username" | "name" | "me" | "someone",
            "pass" | "password" | "pw" | "secret"
        )
    )
}

/// Detects URLs with embedded `user:pass@host` credentials (`rtsp://`, `rtsps://`, `http://`,
/// `https://`), skipping obvious documentation and RFC 5737 test placeholders.
#[must_use]
pub fn credential_url_in(line: &str) -> Option<&'static str> {
    let lower = line.to_ascii_lowercase();
    for scheme in ["rtsp://", "rtsps://", "http://", "https://"] {
        for (at, _) in lower.match_indices(scheme) {
            let after_scheme = &line[at + scheme.len()..];
            let authority_end = after_scheme
                .find(|c: char| {
                    c.is_whitespace()
                        || matches!(
                            c,
                            '/' | '?' | '#' | '"' | '\'' | ')' | '>' | ']' | ',' | ';' | '`'
                        )
                })
                .unwrap_or(after_scheme.len());
            let authority = &after_scheme[..authority_end];
            let Some((userinfo, host)) = authority.rsplit_once('@') else {
                continue;
            };
            let Some((user, pass)) = userinfo.split_once(':') else {
                continue;
            };
            if !user.is_empty()
                && !pass.is_empty()
                && !host.is_empty()
                && !is_placeholder_credential(user, pass, host)
            {
                return Some("a URL with embedded credentials");
            }
        }
    }
    None
}

/// The start of a camera's own Wi-Fi name: the families lumap joins, which end the name with
/// the camera's hardware address.
const CAMERA_SSIDS: &[&str] = &["ActionCam_", "Sightline_", "ZC_"];

/// Whether six octets cannot be a real device's burned-in address, or are an address the
/// docs are allowed to show.
///
/// A device's own address is globally unique and unicast: the lowest two bits of the first
/// octet are clear (its second hex digit is 0, 4, 8 or C). Anything else is made up by
/// definition: locally administered (2, 6, A, E) or a group address (odd), which no camera
/// answers to. The documentation range of RFC 7042 is allowed too, and so is an obvious run
/// in the device's half (`33:44:55`, `01:02:03`, `00:00:00`), which is what people write when
/// they invent one; a real address looks like that about five times in 65,536.
#[must_use]
fn made_up(o: [u8; 6]) -> bool {
    let not_burned_in = o[0] & 0b11 != 0;
    let documentation = o[..5] == [0x00, 0x00, 0x5e, 0x00, 0x53];
    let step = o[4].wrapping_sub(o[3]);
    let run = step == o[5].wrapping_sub(o[4]) && matches!(step, 0 | 1 | 0x11 | 0xff | 0xef);
    not_burned_in || documentation || run
}

/// Whether twelve hex digits climb or fall one at a time (`0123456789ab`, `ba9876543210`).
fn digit_run(digits: &[u8]) -> bool {
    let steps: Vec<i16> = digits
        .windows(2)
        .map(|w| i16::from(w[1]) - i16::from(w[0]))
        .collect();
    steps.iter().all(|s| *s == 1) || steps.iter().all(|s| *s == -1)
}

/// The value of one hex digit.
fn nibble(c: u8) -> Option<u8> {
    char::from(c)
        .to_digit(16)
        .and_then(|d| u8::try_from(d).ok())
}

/// The six octets of twelve hex digits, or `None` when they are not twelve hex digits.
fn octets(digits: &[u8]) -> Option<[u8; 6]> {
    if digits.len() != 12 {
        return None;
    }
    let mut out = [0; 6];
    for (i, pair) in digits.chunks(2).enumerate() {
        out[i] = (nibble(pair[0])? << 4) | nibble(pair[1])?;
    }
    Some(out)
}

/// A hardware address written as six pairs of hex digits joined by `:` or `-`, starting at
/// byte `at` of `line`, as its twelve digits. Not when it is part of a longer chain of pairs
/// (a fingerprint, an EUI-64).
fn address_at(line: &[u8], at: usize) -> Option<Vec<u8>> {
    let text = line.get(at..at + 17)?;
    let sep = text[2];
    if sep != b':' && sep != b'-' {
        return None;
    }
    let mut digits = Vec::with_capacity(12);
    for (i, &c) in text.iter().enumerate() {
        if i % 3 == 2 {
            if c != sep {
                return None;
            }
        } else if c.is_ascii_hexdigit() {
            digits.push(c.to_ascii_lowercase());
        } else {
            return None;
        }
    }
    let joined = |c: Option<&u8>| c.is_some_and(|c| c.is_ascii_hexdigit() || *c == sep);
    let before = at.checked_sub(1).and_then(|b| line.get(b));
    if joined(before) || joined(line.get(at + 17)) {
        return None;
    }
    Some(digits)
}

/// What real camera identity `line` holds, if any: a burned-in hardware address on its own,
/// or at the end of a camera's Wi-Fi name.
#[must_use]
pub fn identity_in(line: &str) -> Option<&'static str> {
    let bytes = line.as_bytes();
    for at in 0..bytes.len() {
        if let Some(digits) = address_at(bytes, at) {
            if octets(&digits).is_some_and(|o| !made_up(o)) && !digit_run(&digits) {
                return Some("a device's hardware address");
            }
        }
    }
    for prefix in CAMERA_SSIDS {
        for (at, _) in line.match_indices(prefix) {
            let begins = !line[..at]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
            let name: Vec<u8> = line.as_bytes()[at + prefix.len()..]
                .iter()
                .take_while(|c| c.is_ascii_alphanumeric() || **c == b'_' || **c == b'-')
                .map(u8::to_ascii_lowercase)
                .collect();
            let hex = name
                .iter()
                .rev()
                .take_while(|c| c.is_ascii_hexdigit())
                .count();
            if !begins || hex < 12 {
                continue;
            }
            let digits = &name[name.len() - 12..];
            if octets(digits).is_some_and(|o| !made_up(o)) && !digit_run(digits) {
                return Some("a camera's Wi-Fi name with its hardware address");
            }
        }
    }
    None
}

/// Placeholder and CI account names permitted inside example OS home paths.
const ALLOWED_HOME_USERS: &[&str] = &[
    "someone",
    "user",
    "me",
    "owner",
    "alice",
    "alex",
    "ada",
    "lovelace",
    "grace",
    "alan",
    "linus",
    "jane",
    "adam",
    "zoe",
    "rex",
    "x",
    "aliceowner",
    "runner",
    "ubuntu",
    "vsts",
    "runneradmin",
    "github",
    "public",
    "bob",
];

fn is_home_user_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.'
}

fn check_home_user(rest: &str) -> bool {
    let name: String = rest.chars().take_while(|c| is_home_user_char(*c)).collect();
    if name.is_empty() || name.starts_with('.') {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    !ALLOWED_HOME_USERS.contains(&lower.as_str())
}

/// Whether `line` contains a personal OS home directory path (`X:\Users\<name>`, `/Users/<name>`,
/// or `/home/<name>`) outside [`ALLOWED_HOME_USERS`].
#[must_use]
pub fn home_path_in(line: &str) -> Option<&'static str> {
    let lower = line.to_ascii_lowercase();
    let bytes = lower.as_bytes();

    // Windows: <drive>:\Users\<name>, <drive>:\\Users\\<name>, <drive>:/Users/<name> (any ASCII drive letter).
    for prefix in [r":\users\", r":\\users\\", ":/users/"] {
        for (at, _) in lower.match_indices(prefix) {
            let Some(drive_pos) = at.checked_sub(1) else {
                continue;
            };
            if !bytes[drive_pos].is_ascii_alphabetic() {
                continue;
            }
            let begins = !lower[..drive_pos]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
            if begins && check_home_user(&line[at + prefix.len()..]) {
                return Some("a personal home directory path");
            }
        }
    }

    // macOS / Linux: /Users/<name> or /home/<name>.
    for prefix in ["/users/", "/home/"] {
        for (at, _) in lower.match_indices(prefix) {
            let before = bytes.get(at.wrapping_sub(1)).copied();
            let is_file_url = lower[..at].ends_with("file://");
            let begins = at == 0
                || is_file_url
                || before.is_some_and(|b| {
                    !(b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.' || b == b'/')
                });
            if begins && check_home_user(&line[at + prefix.len()..]) {
                return Some("a personal home directory path");
            }
        }
    }
    None
}

/// Every secret in `text`, as `line number: kind`. The secret itself is never repeated.
#[must_use]
pub fn secrets_in(text: &str) -> Vec<(usize, &'static str)> {
    text.lines()
        .enumerate()
        .filter_map(|(idx, line)| {
            secret_in(line)
                .or_else(|| credential_url_in(line))
                .or_else(|| identity_in(line))
                .or_else(|| home_path_in(line))
                .map(|kind| (idx + 1, kind))
        })
        .collect()
}

/// The files git tracks under `dir`, as paths from `dir`.
fn tracked(dir: &Path) -> anyhow::Result<Vec<String>> {
    let out = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(dir)
        .output()
        .context("running git ls-files")?;
    if !out.status.success() {
        bail!("git ls-files failed in {}", dir.display());
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect())
}

/// The largest file that is read: a key sits in a source or settings file, not in a picture.
const LARGEST: u64 = 2 * 1024 * 1024;

/// Every secret in the tracked text files under `dir`, as `path:line: kind`.
pub fn check(dir: &Path) -> anyhow::Result<Vec<String>> {
    let mut found = Vec::new();
    for name in tracked(dir)? {
        let path = dir.join(&name);
        let Ok(meta) = std::fs::metadata(&path) else {
            // Deleted in the working tree and not committed yet.
            continue;
        };
        if !meta.is_file() || meta.len() > LARGEST {
            continue;
        }
        // A file that is not text (a picture, a font) holds no key a person pasted.
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        for (line, kind) in secrets_in(&text) {
            found.push(format!("{name}:{line}: {kind}"));
        }
    }
    found.sort();
    Ok(found)
}

/// Fails when a tracked file holds something shaped like a real key.
pub fn run(dir: &Path) -> anyhow::Result<()> {
    let bad = check(dir)?;
    if !bad.is_empty() {
        bail!(
            "something shaped like a real key, a URL with embedded credentials, a real camera's \
             identity, or a personal home directory path is in the repository. Take it out, and \
             if a key or credential was ever committed or pushed, cancel or rotate it where it was \
             issued: it is public now. A camera's address becomes a made-up one (locally \
             administered, such as 02:00:00:00:00:01), and example paths use a placeholder user \
             (such as someone or alice). A test that needs such a string builds it at run time \
             (see xtask/src/secrets.rs):\n{}",
            bad.join("\n")
        );
    }
    println!("==> no keys or camera identities in the repository");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key-shaped string, made here so that no line of this file holds one.
    fn made(prefix: &str, body: char, n: usize) -> String {
        format!("{prefix}{}", body.to_string().repeat(n))
    }

    #[test]
    fn the_shapes_of_real_keys_are_found_wherever_they_sit_in_a_line() {
        let cases = [
            (made("sk-ant-", 'a', 40), "an Anthropic API key"),
            (made("sk-proj-", 'b', 40), "an OpenAI project key"),
            (made("sk-", 'c', 48), "an API key"),
            (made("github_pat_", 'd', 30), "a GitHub token"),
            (made("ghp_", 'e', 36), "a GitHub token"),
            (made("AKIA", 'F', 16), "an AWS access key"),
            (made("ASIA", 'G', 16), "an AWS temporary access key"),
            (made("hf_", 'h', 34), "a Hugging Face token"),
            (made("AIza", 'g', 35), "a Google API key"),
            (made("xoxb-", '1', 12), "a Slack token"),
        ];
        for (key, kind) in cases {
            assert_eq!(secret_in(&key), Some(kind), "{kind}");
            assert_eq!(secret_in(&format!("key = \"{key}\"")), Some(kind), "{kind}");
            assert_eq!(
                secret_in(&format!("  ANTHROPIC_API_KEY={key} # mine")),
                Some(kind),
                "{kind}"
            );
        }
        let pem = format!("{}RSA {}", PEM.0, PEM.1);
        assert_eq!(secret_in(&pem), Some("a private key"));
        let pkcs8 = format!("{}PKCS8 {}", PEM.0, PEM.1);
        assert_eq!(secret_in(&pkcs8), Some("a private key"));
        let pgp = format!("{}PGP {}", PEM.0, PEM_BLOCK);
        assert_eq!(secret_in(&pgp), Some("a private key"));
        let plain = format!("{}{}", PEM.0, PEM.1);
        assert_eq!(secret_in(&plain), Some("a private key"));
    }

    #[test]
    fn embedded_credential_urls_are_refused_and_doc_placeholders_are_allowed() {
        let kind = Some("a URL with embedded credentials");
        let leaked = [
            format!(
                "{}//{}:{}@192.168.1.50:554/stream1",
                "rtsp:", "admin", "R3alP4ss99"
            ),
            format!(
                "{}//{}:{}@10.0.0.8/snapshot",
                "http:", "cam", "Sup3rLivePass"
            ),
            format!(
                "{}//{}:{}@api.vendor.invalid/v1",
                "https:", "service", "tok_9f8e7d6c"
            ),
        ];
        for url in leaked {
            assert_eq!(credential_url_in(&url), kind, "{url}");
        }
        let allowed = [
            format!(
                "{}//{}:{}@192.168.1.50:554/stream1",
                "rtsp:", "user", "pass"
            ),
            format!(
                "{}//{}:{}@192.168.1.50:554/stream1",
                "http:", "name", "password"
            ),
            format!(
                "{}//{}:{}@example.com/stream",
                "https:", "alice", "realish99"
            ),
            format!(
                "{}//{}:{}@127.0.0.1:8080/live",
                "http:", "admin", "realish99"
            ),
            "https://example.com/no-creds".to_string(),
        ];
        for url in allowed {
            assert_eq!(credential_url_in(&url), None, "{url}");
        }
    }

    #[test]
    fn a_name_a_placeholder_and_a_word_that_only_looks_alike_are_left_alone() {
        // Too short to be real: what the docs write when they show where a key goes.
        assert_eq!(secret_in("ANTHROPIC_API_KEY=sk-ant-..."), None);
        assert_eq!(secret_in(&made("sk-ant-", 'a', 19)), None);
        assert_eq!(
            secret_in("put your key (it starts sk-ant-) in settings"),
            None
        );
        // A field called token, with a made-up value.
        assert_eq!(secret_in("token = \"test-token-0123456789abcdef\""), None);
        // The prefix inside a longer word.
        assert_eq!(secret_in(&made("task-", 'c', 48)), None);
        assert_eq!(secret_in(&made("risk-", 'c', 48)), None);
        assert_eq!(secret_in(&made("my_ghp_", 'e', 36)), None);
        // A checksum is long and hexadecimal, and is not a key.
        assert_eq!(secret_in(&made("checksum = \"", '9', 64)), None);
        // A public key or a certificate is not a private key.
        assert_eq!(secret_in(&format!("{}PUBLIC KEY-----", PEM.0)), None);
        // The two halves named apart in code are not a key.
        assert_eq!(secret_in(&format!("({:?}, {:?})", PEM.0, PEM.1)), None);
    }

    /// Six octets written as a hardware address, made here so that no line of this file holds
    /// a burned-in one.
    fn addr(o: [u8; 6], sep: char) -> String {
        o.iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .join(&sep.to_string())
    }

    /// An address that looks burned in: second hex digit 0, 4, 8 or C, no run in its last half.
    const BURNED: [[u8; 6]; 4] = [
        [0x00, 0x1a, 0x2b, 0x3c, 0x9f, 0x07],
        [0x44, 0x10, 0x93, 0x5d, 0xe2, 0x18],
        [0x88, 0x7e, 0x0c, 0x21, 0xb4, 0x6a],
        [0xcc, 0x02, 0xd7, 0x48, 0x31, 0xf9],
    ];

    #[test]
    fn a_burned_in_hardware_address_is_refused_with_either_separator_and_any_case() {
        for o in BURNED {
            for sep in [':', '-'] {
                let a = addr(o, sep);
                let kind = Some("a device's hardware address");
                assert_eq!(identity_in(&a), kind, "{a}");
                assert_eq!(identity_in(&a.to_uppercase()), kind, "{a}");
                assert_eq!(identity_in(&format!("    BSSID 1      : {a}")), kind, "{a}");
                assert_eq!(identity_in(&format!("HWaddr {a}\\n")), kind, "{a}");
            }
        }
        // And it is reported by line like a key, never repeated.
        let text = format!("first\nBSSID 1 : {}\n", addr(BURNED[0], ':'));
        assert_eq!(secrets_in(&text), vec![(2, "a device's hardware address")]);
    }

    #[test]
    fn a_made_up_hardware_address_is_left_alone() {
        let allowed = [
            // Locally administered: second hex digit 2, 6, A or E.
            "02:00:00:00:00:01",
            "aa:bb:cc:dd:ee:01",
            "aa:bb:cc:dd:ee:ff",
            "16:9e:4f:a0:31:c7",
            "ba:98:76:54:32:10",
            // A group address: no device answers to it.
            "11:22:33:44:55:66",
            "01:00:5e:7f:a2:c3",
            // The documentation range of RFC 7042.
            "00-00-5E-00-53-2A",
            // An obvious run in the device's half.
            "00:11:22:33:44:55",
            "a0:b1:c2:d3:e4:f5",
            "a0-ab-51-01-02-03",
            "40:80:c0:00:00:00",
        ];
        for a in allowed {
            assert_eq!(identity_in(a), None, "{a}");
            assert_eq!(identity_in(&format!("BSSID 1 : {a}")), None, "{a}");
        }
    }

    #[test]
    fn what_only_looks_like_an_address_is_left_alone() {
        let real = addr(BURNED[1], ':');
        // Part of a longer chain of pairs: a fingerprint or an EUI-64.
        assert_eq!(identity_in(&format!("{real}:7f:01")), None);
        assert_eq!(identity_in(&format!("9c:{real}")), None);
        // Mixed separators, too few pairs, a clock and a GUID.
        assert_eq!(identity_in("00:1a-2b:3c:9f:07"), None);
        assert_eq!(identity_in("00:1a:2b:3c:9f"), None);
        assert_eq!(identity_in("at 12:34:56 on 2026-12-21"), None);
        assert_eq!(
            identity_in("Guid(\"C8ADBD64-E71E-48a0-A4DE-185C395CD317\")"),
            None
        );
    }

    #[test]
    fn a_camera_wifi_name_ending_in_a_burned_in_address_is_refused() {
        let digits = addr(BURNED[2], ':').replace(':', "");
        let kind = Some("a camera's Wi-Fi name with its hardware address");
        for prefix in CAMERA_SSIDS {
            let name = format!("{prefix}{digits}");
            assert_eq!(identity_in(&name), kind, "{name}");
            assert_eq!(identity_in(&format!("SSID 1 : {name}")), kind, "{name}");
            assert_eq!(identity_in(&format!("\"{name}\".into()")), kind, "{name}");
            let upper = format!("{prefix}{}", digits.to_uppercase());
            assert_eq!(identity_in(&upper), kind, "{upper}");
        }
        // A model between the family and the address, as the ZC cameras do.
        assert_eq!(identity_in(&format!("ZC_M11_{digits}")), kind);
    }

    #[test]
    fn a_made_up_or_short_camera_wifi_name_is_left_alone() {
        let allowed = [
            // Twelve digits climbing or falling one at a time.
            "ActionCam_ba9876543210",
            "ZC_M11_0123456789ab",
            // A locally administered address.
            "Sightline_02000000000a",
            // An obvious run in the device's half.
            "ActionCam_001122334455",
            // Short suffixes and bare families.
            "ActionCam_4F1A",
            "ActionCam_7B12",
            "Sightline_0A1B",
            "ZC_M11_1065",
            "ZC_M11_",
            "the camera's name starts ActionCam_ and then its address",
        ];
        for name in allowed {
            assert_eq!(identity_in(name), None, "{name}");
        }
        // The family inside a longer word is not a camera's name.
        let digits = addr(BURNED[3], ':').replace(':', "");
        assert_eq!(identity_in(&format!("MyZC_{digits}")), None);
        assert_eq!(identity_in(&format!("my_ZC_{digits}")), None);
    }

    #[test]
    fn every_line_that_holds_one_is_named_by_its_number_and_never_repeated() {
        let key = made("sk-ant-", 'z', 40);
        let text = format!("first line\nkey = \"{key}\"\nthird\n{key}\n");
        let found = secrets_in(&text);
        assert_eq!(
            found,
            vec![(2, "an Anthropic API key"), (4, "an Anthropic API key")]
        );
        // What is reported names the kind and the line; the key itself is not in it.
        assert!(found.iter().all(|(_, kind)| !kind.contains("zzzz")));
    }

    #[test]
    fn personal_home_paths_are_refused_and_placeholders_are_allowed() {
        let kind = Some("a personal home directory path");
        let leaked = [
            format!(r"C:\Users\{}\Documents\show.toml", "realperson"),
            format!(r"D:\Users\{}\Documents\show.toml", "realperson"),
            format!(r"C:\\Users\\{}\Desktop\a.png", "realperson"),
            format!("E:/Users/{}/Videos/b.mp4", "realperson"),
            format!("C:/Users/{}/Videos/b.mp4", "realperson"),
            format!("/Users/{}/Movies/c.mov", "realperson"),
            format!("/home/{}/projects/d.toml", "realperson"),
            format!("file:///home/{}/pic.png", "realperson"),
        ];
        for path in leaked {
            assert_eq!(home_path_in(&path), kind, "{path}");
        }

        let allowed = [
            r"C:\Users\someone\a.png",
            r"C:\Users\AliceOwner\Shows\friday.lumap.toml",
            r"C:\Users\Public",
            r"C:\Users\runner\work\lumap",
            "/Users/alice/Movies/clip.mp4",
            "/Users/jane/Shows/x.toml",
            "/home/alex/Documents/todo.txt",
            "/home/ubuntu/lumap",
            "/home/user/lumap",
            "/home/...",
            "/source/home/tile/0",
            "https://example.com/home/page",
        ];
        for path in allowed {
            assert_eq!(home_path_in(path), None, "{path}");
        }
    }
}
