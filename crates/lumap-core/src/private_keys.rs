//! The keys a show's links open with: the secret of each inbound webhook (`/api/hook/<id>`) and
//! the key of each room shortcut (`/go/<id>`). Whoever has one can fire the link with nothing
//! else asked, so they belong to one computer like an access token ([`crate::private_parts`]):
//! sending a show never sends them, and the friend it is sent to makes links of their own.
//!
//! Unlike a token they stay in the open show, where the links are checked against them.
//! [`Project::to_toml`] takes them out of what it writes, so no file lumap writes holds one;
//! the editor keeps them in this computer's settings and puts them back on opening
//! ([`Project::put_keys`]). An older show that still holds them is read as before.

use crate::project::Project;
use crate::shortcuts::{read_room_shortcuts, write_room_shortcuts};
use std::collections::BTreeMap;
use std::fmt;

/// The keys of a show's links, by the id of the webhook or shortcut each opens.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Keys {
    /// Inbound webhook secrets, by hook id.
    pub hooks: BTreeMap<String, String>,
    /// Room shortcut keys, by shortcut id.
    pub shortcuts: BTreeMap<String, String>,
}

impl fmt::Debug for Keys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Keys")
            .field("hooks", &self.hooks.keys())
            .field("shortcuts", &self.shortcuts.keys())
            .finish()
    }
}

impl Keys {
    /// True when there is no key.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.hooks.is_empty() && self.shortcuts.is_empty()
    }
}

impl Project {
    /// The keys this show holds now. Of two links with one id the first counts, as it does when
    /// a link is used.
    #[must_use]
    pub fn keys(&self) -> Keys {
        let mut keys = Keys::default();
        for hook in &self.smart_home.inbound_hooks {
            let secret = hook.secret.trim();
            if !secret.is_empty() {
                let id = hook.id.trim().to_string();
                keys.hooks.entry(id).or_insert_with(|| secret.to_string());
            }
        }
        for shortcut in read_room_shortcuts(self) {
            let key = shortcut.secret_token.trim();
            if !key.is_empty() {
                let id = shortcut.id.trim().to_string();
                keys.shortcuts.entry(id).or_insert_with(|| key.to_string());
            }
        }
        keys
    }

    /// Takes every key out of this show, leaving it as its file is written.
    pub fn take_keys(&mut self) -> Keys {
        let keys = self.keys();
        for hook in &mut self.smart_home.inbound_hooks {
            hook.secret.clear();
        }
        let mut shortcuts = read_room_shortcuts(self);
        if shortcuts.iter().any(|s| !s.secret_token.is_empty()) {
            for shortcut in &mut shortcuts {
                shortcut.secret_token.clear();
            }
            write_room_shortcuts(self, &shortcuts);
        }
        keys
    }

    /// Gives each link that has no key the one `keys` holds for its id. A link that has a key
    /// keeps it. Returns how many were given.
    pub fn put_keys(&mut self, keys: &Keys) -> usize {
        let mut given = 0;
        for hook in &mut self.smart_home.inbound_hooks {
            if let Some(secret) = keys.hooks.get(hook.id.trim()).filter(|_| !hook.has_secret()) {
                hook.secret.clone_from(secret);
                given += 1;
            }
        }
        let mut shortcuts = read_room_shortcuts(self);
        let before = given;
        for shortcut in &mut shortcuts {
            let key = keys.shortcuts.get(shortcut.id.trim());
            if let Some(key) = key.filter(|_| shortcut.secret_token.trim().is_empty()) {
                shortcut.secret_token.clone_from(key);
                given += 1;
            }
        }
        if given > before {
            write_room_shortcuts(self, &shortcuts);
        }
        given
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::shortcuts::RoomShortcut;
    use crate::smart_home::InboundHookConfig;

    /// A show as an older lumap wrote it, with the keys of its links in the file.
    const OLD: &str = r#"
schema_version = 2
name = "old"

[[smart_home.inbound_hooks]]
id = "doorbell"
name = "Front door"
secret = "HOOK-SECRET-1"

[[smart_home.inbound_hooks]]
id = "open"

[[room_shortcuts]]
id = "bedtime"
label = "Bedtime"
secret_token = "SHORTCUT-KEY-1"
enabled = true
rate_limit_ms = 1500

[room_shortcuts.target]
kind = "toggle_focus"
"#;

    fn with_keys() -> Project {
        let mut p = crate::project::demo_project();
        p.smart_home.inbound_hooks.push(InboundHookConfig {
            id: "doorbell".into(),
            name: "Front door".into(),
            secret: "HOOK-SECRET-1".into(),
        });
        p.smart_home.inbound_hooks.push(InboundHookConfig {
            id: "open".into(),
            ..InboundHookConfig::default()
        });
        let shortcut = RoomShortcut {
            id: "bedtime".into(),
            label: "Bedtime".into(),
            secret_token: "SHORTCUT-KEY-1".into(),
            ..RoomShortcut::default()
        };
        write_room_shortcuts(&mut p, &[shortcut]);
        p
    }

    #[test]
    fn no_file_lumap_writes_holds_a_key() {
        let p = with_keys();
        let written = p.to_toml().unwrap();
        for gone in ["HOOK-SECRET-1", "SHORTCUT-KEY-1", "secret"] {
            assert!(!written.contains(gone), "{gone}: {written}");
        }
        // The links themselves are still in the show, and the open show keeps its keys.
        let back = Project::from_toml(&written).unwrap();
        assert_eq!(back.smart_home.inbound_hooks.len(), 2);
        assert_eq!(read_room_shortcuts(&back)[0].label, "Bedtime");
        assert!(back.keys().is_empty());
        assert_eq!(p.keys().hooks["doorbell"], "HOOK-SECRET-1");
        assert!(!format!("{:?}", p.keys()).contains("SECRET"));
    }

    #[test]
    fn keys_are_taken_out_once_and_put_back_only_where_one_is_missing() {
        let mut p = with_keys();
        let keys = p.take_keys();
        assert_eq!(keys.hooks.len(), 1, "a hook with no secret has no key");
        assert_eq!(keys.shortcuts["bedtime"], "SHORTCUT-KEY-1");
        assert!(p.take_keys().is_empty() && Keys::default().is_empty());
        assert!(!p.smart_home.inbound_hooks[0].has_secret());

        assert_eq!(p.put_keys(&keys), 2);
        assert_eq!(p.keys(), keys);
        // A key made since is not replaced by the one that was kept.
        p.smart_home.inbound_hooks[0].secret = "NEWER".into();
        let mut older = keys.clone();
        older.hooks.insert("gone".into(), "X".into());
        assert_eq!(p.put_keys(&older), 0);
        assert_eq!(p.keys().hooks["doorbell"], "NEWER");
    }

    #[test]
    fn an_old_show_that_holds_keys_is_read_and_written_without_them() {
        let old = Project::from_toml(OLD).unwrap();
        let keys = old.keys();
        assert_eq!(keys.hooks["doorbell"], "HOOK-SECRET-1");
        assert_eq!(keys.shortcuts["bedtime"], "SHORTCUT-KEY-1");
        let written = old.to_toml().unwrap();
        assert!(!written.contains("SECRET") && !written.contains("KEY-1"), "{written}");
        assert!(written.contains("doorbell") && written.contains("bedtime"));
    }

    #[test]
    fn a_file_that_cannot_be_read_never_quotes_a_key() {
        let broken = "name = \"x\"\n[[smart_home.inbound_hooks]]\nid = \"a\"\nsecret = \"HOOK-SECRET-1\n";
        let why = toml::from_str::<toml::Table>(broken).unwrap_err();
        let said = crate::private_parts::parse_words(broken, &why);
        assert!(!said.contains("HOOK-SECRET-1"), "{said}");
        assert!(said.starts_with("line 4"), "{said}");
    }
}
