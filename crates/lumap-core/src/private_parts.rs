//! What a show must not carry in its file: a smart home's access token, an address that says
//! which home it is, and the list of apps whose notifications count as safety alerts. They
//! belong to one computer, so sending a show never sends them, and a show someone sent never
//! brings its own.
//!
//! An access token and the list are never written by any serialiser (`skip_serializing` on their
//! fields). [`Project::to_toml`] calls [`Project::take_private`] on what it writes as well, so a
//! project that never met an editor (the command line, a draft) leaves them out too. An older
//! show that still holds them is read as before: opening it takes them out of the project and
//! asks the person once.

use crate::focus::FOCUS_EXTRA_KEY;
use crate::project::Project;
use crate::smart_home::{SmartHomeTarget, REDACTED};
use std::collections::BTreeMap;
use std::fmt;
use std::net::IpAddr;

/// An access token an older show's file still held.
#[derive(Clone, PartialEq, Eq)]
pub struct FoundToken {
    /// The target's name, for the question.
    pub name: String,
    /// The address the file gave it for. The token is good for no other.
    pub url: String,
    /// The token itself.
    pub token: String,
}

impl fmt::Debug for FoundToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FoundToken")
            .field("name", &self.name)
            .field("token", &REDACTED)
            .finish_non_exhaustive()
    }
}

/// Where in `text` the TOML reader stopped, as a 1-based `(line, column)`. A UTF-8 byte order
/// mark that Windows programs put first is not counted as a character.
#[must_use]
pub fn toml_place(text: &str, why: &toml::de::Error) -> Option<(usize, usize)> {
    let before = text.get(..why.span()?.start)?;
    let before = before.trim_start_matches('\u{feff}');
    let line = before.matches('\n').count() + 1;
    let column = before.chars().rev().take_while(|c| *c != '\n').count() + 1;
    Some((line, column))
}

/// Removes literal values from a TOML/serde error message so a secret (a token, webhook key, or
/// bare number) is never printed. Keeps the kind of value, what was expected, and the field name.
#[must_use]
pub fn toml_without_value(words: &str) -> String {
    let words = words.trim_end();
    let (said, field) = words
        .rsplit_once("\nin `")
        .map_or((words, String::new()), |(said, field)| {
            (said, format!(", in `{field}"))
        });
    if said.starts_with("missing field `") {
        return format!("{said}{field}");
    }
    let quotes_first = said.starts_with("invalid ") || said.starts_with("unknown ");
    let (found, wanted) = said
        .rsplit_once(", expected ")
        .filter(|_| quotes_first)
        .map_or((said, String::new()), |(found, wanted)| {
            (found, format!(", expected {wanted}"))
        });
    let quote = ['"', '`', '\''];
    let stripped = match (found.find(quote), found.rfind(quote)) {
        (Some(from), Some(to)) => format!("{}{}", found[..from].trim_end(), &found[to + 1..]),
        _ => found.to_string(),
    };
    let stripped = scrub_bare_numbers(&stripped);
    let stripped = stripped
        .strip_suffix(", expected")
        .unwrap_or(&stripped)
        .trim_end();
    format!("{stripped}{wanted}{field}")
}

/// Strips runs of digits (including signs, decimals, and exponents) from an error fragment so an
/// unquoted value such as `integer 123456789` or an overflow number cannot leak a secret.
fn scrub_bare_numbers(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        let starts_num = ch.is_ascii_digit()
            || ((ch == '-' || ch == '+') && chars.get(i + 1).is_some_and(char::is_ascii_digit));
        if starts_num {
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric() || matches!(chars[i], '.' | '_' | '-' | '+'))
            {
                i += 1;
            }
            if !out.ends_with(' ') && !out.is_empty() {
                out.push(' ');
            }
            // Trim trailing space when nothing follows or punctuation comes next.
            if chars
                .get(i)
                .is_none_or(|c| matches!(c, ',' | ')' | ':' | '.'))
            {
                while out.ends_with(' ') {
                    out.pop();
                }
            }
        } else {
            out.push(ch);
            i += 1;
        }
    }
    out.trim_end().to_string()
}

/// Why `text` is not valid TOML, told by line number and sanitized message only (never quoting
/// the broken line or any value in it, because any show or config file may hold a secret).
#[must_use]
pub fn toml_error_words(text: &str, why: &toml::de::Error) -> String {
    let reason = toml_without_value(why.message());
    match toml_place(text, why) {
        Some((line, _)) => format!("line {line}: {reason}"),
        None => reason,
    }
}

/// Formats a TOML deserialization error (e.g. from `toml::Table::try_into`) without quoting the
/// source line or any literal value.
#[must_use]
pub fn toml_value_error_words(why: &toml::de::Error) -> String {
    let mut clean = why.clone();
    clean.set_input(None);
    toml_without_value(&clean.to_string())
}

/// Why a file that is TOML is not a show: a value of the wrong kind, and where. The value itself
/// is not said, as it may be a token typed without its quotes or a password in the wrong place.
#[must_use]
pub fn misfit_words(why: &toml::de::Error) -> String {
    let message = why.message();
    let without = ["invalid type: ", "invalid value: ", "unknown variant "]
        .into_iter()
        .find_map(|what| {
            let (value, expected) = message.strip_prefix(what)?.rsplit_once(", expected ")?;
            // "string \"secret\"" and "integer `1234`": only the kind stays.
            let kind = value.split(['"', '`']).next().unwrap_or_default();
            let said = format!("{what}{kind}");
            Some(format!("{}, expected {expected}", said.trim_end()))
        });
    match without {
        Some(without) => why.to_string().replace(message, &without),
        None => why.to_string(),
    }
}

/// What [`Project::take_private`] took out.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct PrivateParts {
    /// The access tokens, in the file's order.
    pub tokens: Vec<FoundToken>,
    /// The home's own addresses, by target id.
    pub homes: BTreeMap<String, String>,
    /// The apps the file marked as safety alerts.
    pub safety_sources: Vec<String>,
    /// Room shortcut secret keys found in an older show's file, by shortcut id.
    pub shortcut_keys: BTreeMap<String, String>,
    /// Inbound webhook secrets found in an older show's file, by hook id.
    pub hook_secrets: BTreeMap<String, String>,
}

impl fmt::Debug for PrivateParts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PrivateParts")
            .field("tokens", &self.tokens)
            .field("homes", &self.homes.keys())
            .field("safety_sources", &self.safety_sources)
            .field("shortcut_keys", &self.shortcut_keys.keys())
            .field("hook_secrets", &self.hook_secrets.keys())
            .finish()
    }
}

impl PrivateParts {
    /// True when nothing was found.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty()
            && self.homes.is_empty()
            && self.safety_sources.is_empty()
            && self.shortcut_keys.is_empty()
            && self.hook_secrets.is_empty()
    }

    /// What `lumap migrate` says it leaves out of the file it writes, a sentence each. No token,
    /// address or app is named.
    #[must_use]
    pub fn left_out(&self) -> Vec<String> {
        let mut said = Vec::new();
        if !self.tokens.is_empty() {
            said.push(
                "Left out the smart home access token: lumap keeps it on each computer now, \
                 never in a show. The old file and every copy of it still hold it, so make a new \
                 one in Home Assistant and delete the old one."
                    .to_string(),
            );
        }
        if !self.homes.is_empty() {
            said.push(
                "Left out your Home Assistant's own address: type it again in Smart Home & \
                 Webhooks on the computer that runs this show."
                    .to_string(),
            );
        }
        if !self.safety_sources.is_empty() {
            said.push(
                "Left out the safety alert sources: type them again on the Focus card of the \
                 computer that runs this show."
                    .to_string(),
            );
        }
        if !self.shortcut_keys.is_empty() {
            said.push(
                "Left out room shortcut keys: lumap keeps them on each computer now, never in a \
                 show. Make a new link for each shortcut on the computer that runs this show."
                    .to_string(),
            );
        }
        if !self.hook_secrets.is_empty() {
            said.push(
                "Left out inbound webhook secrets: lumap keeps them on each computer now, never \
                 in a show. Make a new secret for each webhook on the computer that runs this show."
                    .to_string(),
            );
        }
        said
    }
}

/// True when `url` says which home it is: anything but a private network address or a name that
/// only means something inside a home (`homeassistant`, `homeassistant.local`). An address with
/// a user name or a query in it counts too, as those may hold a password.
#[must_use]
pub fn identifies_home(url: &str) -> bool {
    let url = url.trim();
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    if rest.contains(['@', '?', '#']) {
        return true;
    }
    let authority = rest.split('/').next().unwrap_or("");
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(""),
        None => authority.split(':').next().unwrap_or(""),
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => !(ip.is_private() || ip.is_loopback() || ip.is_link_local()),
        Ok(IpAddr::V6(ip)) => {
            let first = ip.segments()[0];
            !(ip.is_loopback() || first & 0xfe00 == 0xfc00 || first & 0xffc0 == 0xfe80)
        }
        Err(_) => {
            host.contains('.')
                && ![
                    ".local",
                    ".localhost",
                    ".lan",
                    ".home",
                    ".internal",
                    ".home.arpa",
                ]
                .iter()
                .any(|end| host.ends_with(end))
        }
    }
}

/// True when `target`'s address belongs on this computer, not in the show.
#[must_use]
pub fn keeps_address_here(target: &SmartHomeTarget) -> bool {
    target.is_home_assistant && identifies_home(&target.url)
}

impl Project {
    /// Takes out of this show what belongs to one computer, leaving it as its file is written.
    pub fn take_private(&mut self) -> PrivateParts {
        let mut found = PrivateParts::default();
        for target in &mut self.smart_home.targets {
            let token = std::mem::take(&mut target.bearer_token);
            if !token.trim().is_empty() {
                found.tokens.push(FoundToken {
                    name: target.display_name().to_string(),
                    url: target.url.clone(),
                    token: token.trim().to_string(),
                });
            }
            if keeps_address_here(target) {
                let url = std::mem::take(&mut target.url);
                // Of two targets with one id only the first is ever called.
                found.homes.entry(target.id.trim().into()).or_insert(url);
            }
        }
        for hook in &mut self.smart_home.inbound_hooks {
            let secret = std::mem::take(&mut hook.secret);
            if !secret.trim().is_empty() {
                found
                    .hook_secrets
                    .entry(hook.id.trim().to_string())
                    .or_insert_with(|| secret.trim().to_string());
            }
        }
        found.shortcut_keys = take_shortcut_keys(&mut self.extra);
        if let Some(list) = take_safety_list(&mut self.extra) {
            let names: Vec<String> = list
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str())
                .map(str::to_string)
                .collect();
            found.safety_sources =
                crate::focus::FocusConfig::parse_safety_sources(&names.join(","));
        }
        found
    }
}

/// Takes `secret_token` out of every entry of `room_shortcuts` in `top` (returns `id -> key`).
/// Shared by [`Project::take_private`] and [`crate::project::parts_lost`] so shortcut keys never
/// stay in a show file and never trigger the newer-file guard.
pub(crate) fn take_shortcut_keys(top: &mut toml::Table) -> BTreeMap<String, String> {
    let mut keys = BTreeMap::new();
    let Some(toml::Value::Array(list)) = top.get_mut(crate::shortcuts::ROOM_SHORTCUTS_KEY) else {
        return keys;
    };
    for item in list {
        if let toml::Value::Table(table) = item {
            if let Some(toml::Value::String(secret)) = table.remove("secret_token") {
                let id = table
                    .get("id")
                    .and_then(toml::Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if !id.is_empty() && !secret.trim().is_empty() {
                    keys.entry(id).or_insert_with(|| secret.trim().to_string());
                }
            }
        }
    }
    keys
}

/// Takes the list of safety sources out of the Focus settings of a show's file, or of the
/// fields of one that are kept as they stood (`Project::extra`). It is the one private part that
/// is not a field of its own, so a save leaves it out by taking it from there; whoever asks what
/// a save drops ([`crate::project::parts_lost`]) leaves it out the same way.
pub(crate) fn take_safety_list(top: &mut toml::Table) -> Option<toml::Value> {
    match top.get_mut(FOCUS_EXTRA_KEY) {
        Some(toml::Value::Table(focus)) => focus.remove("safety_sources"),
        _ => None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A show as an older lumap wrote it.
    const OLD: &str = r#"
schema_version = 2
name = "old"

[[smart_home.targets]]
id = "ha"
name = "Home"
url = "http://homeassistant.local:8123"
bearer_token = "SECRET-TOKEN"
is_home_assistant = true

[[smart_home.targets]]
id = "away"
name = "Away"
url = "http://smith.example.org:8123"
bearer_token = "OTHER-SECRET"
is_home_assistant = true

[[smart_home.targets]]
id = "hook"
url = "http://hooks.example.org/a"
is_home_assistant = false

[focus]
enabled = true
safety_sources = ["Smoke alarm", "Messages"]
"#;

    #[test]
    fn a_line_that_may_be_private_is_not_quoted() {
        let words = |text: &str| {
            let why = toml::from_str::<toml::Table>(text).unwrap_err();
            toml_error_words(text, &why)
        };
        for private in [
            "name = \"a\"\nurl = \"http://me:secret@smith.example.org\n",
            "name = \"a\"\nurl = \"secret.example.org\n",
            "safety_sources = [\"secret alarm\"]\nname = \"a secret\n",
        ] {
            let said = words(private);
            assert!(said.starts_with("line 2: "), "{said}");
            assert!(!said.contains("secret"), "{said}");
        }
        let plain = words("name = \"a\"\nwall = [left\n");
        assert!(plain.starts_with("line 2: "), "{plain}");
        assert!(plain.contains("unclosed array"), "{plain}");
        assert!(!plain.contains("wall = [left"), "{plain}");
    }

    #[test]
    fn a_value_of_the_wrong_kind_is_not_quoted() {
        let target = "schema_version = 2\n[[smart_home.targets]]\nid = \"ha\"\n";
        for (line, said) in [
            (
                "bearer_token = 48151623\n",
                "invalid type: integer, expected",
            ),
            (
                "is_home_assistant = \"48151623, expected \\\"x\"\n",
                "invalid type: string, expected",
            ),
        ] {
            let why = Project::from_toml(&format!("{target}{line}")).unwrap_err();
            let why = why.to_string();
            assert!(why.contains(said), "{why}");
            assert!(!why.contains("48151623"), "{why}");
        }
    }

    #[test]
    fn an_old_show_is_read_and_written_without_what_is_private() {
        let old = Project::from_toml(OLD).unwrap();
        assert_eq!(
            old.smart_home.target("ha").unwrap().bearer_token,
            "SECRET-TOKEN"
        );
        // Written straight away, by something that never took anything out.
        let written = old.to_toml().unwrap();
        for gone in ["SECRET", "smith.example.org", "Smoke alarm", "Messages"] {
            assert!(!written.contains(gone), "{gone}: {written}");
        }
        assert!(written.contains("homeassistant.local"));
        assert!(written.contains("hooks.example.org/a"));
        let back = Project::from_toml(&written).unwrap();
        assert!(crate::focus::read_focus_config(&back).enabled);
        assert_eq!(back.smart_home.targets.len(), 3);
        // No other serialiser writes the token either.
        assert!(!serde_json::to_string(&old).unwrap().contains("SECRET"));
        assert!(!toml::to_string(&old).unwrap().contains("SECRET"));
        assert!(!format!("{old:?}").contains("SECRET"));
    }

    #[test]
    fn what_is_taken_out_is_handed_over_once_and_never_printed() {
        let mut p = Project::from_toml(OLD).unwrap();
        let found = p.take_private();
        assert_eq!(found.tokens.len(), 2);
        assert_eq!(found.tokens[0].url, "http://homeassistant.local:8123");
        assert_eq!(found.tokens[1].token, "OTHER-SECRET");
        assert_eq!(found.homes["away"], "http://smith.example.org:8123");
        assert_eq!(found.safety_sources, ["Smoke alarm", "Messages"]);
        let printed = format!("{found:?}");
        assert!(!printed.contains("SECRET") && !printed.contains("smith"));
        let said = found.left_out();
        assert_eq!(said.len(), 3);
        assert!(!said.join(" ").contains("SECRET"));
        assert!(p.take_private().is_empty());
        assert!(PrivateParts::default().left_out().is_empty());
    }

    #[test]
    fn only_an_address_that_names_the_home_is_kept_out() {
        for plain in [
            "http://homeassistant.local:8123",
            "http://homeassistant:8123/",
            "http://192.168.1.4:8123",
            "http://127.0.0.1",
            "http://[fd00::1]:8123",
            "http://ha.home.arpa",
            "",
        ] {
            assert!(!identifies_home(plain), "{plain}");
        }
        for home in [
            "http://smith.duckdns.org:8123",
            "https://abc.ui.nabu.casa",
            "smith.duckdns.org",
            "http://81.2.3.4:8123",
            "http://[2a00::1]:8123",
            "http://homeassistant.local:8123/?api_password=x",
            "http://me:secret@homeassistant.local",
        ] {
            assert!(identifies_home(home), "{home}");
        }
    }

    #[test]
    fn toml_error_words_never_quotes_broken_lines_wrong_kinds_or_bare_numbers() {
        let broken = "schema_version = 2\nsecret = \"SUPER-SECRET\n";
        let err = toml::from_str::<toml::Table>(broken).unwrap_err();
        let said = toml_error_words(broken, &err);
        assert!(
            said.contains("line 2") && !said.contains("SUPER-SECRET"),
            "{said}"
        );

        let bad_show = "schema_version = 2\nname = \"s\"\n\n[[smart_home.targets]]\nid = \"ha\"\nname = \"Home\"\nurl = \"http://homeassistant.local:8123\"\nbearer_token = 987654321\n";
        let err = Project::from_toml_repaired(bad_show)
            .unwrap_err()
            .to_string();
        assert!(
            !err.contains("987654321") && err.contains("integer"),
            "{err}"
        );

        let overflow = "foo = 99999999999999999999999999999\n";
        let err = toml::from_str::<toml::Table>(overflow).unwrap_err();
        let said = toml_error_words(overflow, &err);
        assert!(!said.contains("999999999999"), "{said}");
    }
}
