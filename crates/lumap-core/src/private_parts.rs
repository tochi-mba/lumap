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

/// Why a show's `text` is not TOML. The parser quotes the line, and the sentence reaches the
/// status line and the log, so a file that holds a token or safety alert sources, and a line
/// with an address in it (it may name the home or hold a password), is told by line number only.
#[must_use]
pub fn parse_words(text: &str, why: &toml::de::Error) -> String {
    let said = why.to_string();
    let held = ["bearer_token", "safety_sources"];
    let quoted = ["://", "url"];
    if !held.iter().any(|h| text.contains(h)) && !quoted.iter().any(|q| said.contains(q)) {
        return said;
    }
    let at = why.span().map_or(0, |span| span.start);
    let line = text.bytes().take(at).filter(|b| *b == b'\n').count() + 1;
    format!("line {line}: {}", why.message())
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
}

impl fmt::Debug for PrivateParts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PrivateParts")
            .field("tokens", &self.tokens)
            .field("homes", &self.homes.keys())
            .field("safety_sources", &self.safety_sources)
            .finish()
    }
}

impl PrivateParts {
    /// True when nothing was found.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty() && self.homes.is_empty() && self.safety_sources.is_empty()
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
        if let Some(toml::Value::Table(focus)) = self.extra.get_mut(FOCUS_EXTRA_KEY) {
            if let Some(list) = focus.remove("safety_sources") {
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
        }
        found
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
            parse_words(text, &why)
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
        assert!(plain.contains("wall = [left"), "{plain}");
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
}
