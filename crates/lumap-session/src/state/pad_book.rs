//! What this computer remembers about each controller: its number and the name its owner gave
//! it. Every place that speaks of a controller (its card, the wall view, the simulator, the
//! status line) asks here, so the same one is called the same everywhere.
//!
//! The book is kept in the settings file, like the stick rests, because a name belongs to the
//! controller and not to a show. "Pad 3" stays "Pad 3" tomorrow, whatever order they are
//! switched on in. A controller known only by the place Windows gave it (`slot:1`) is another
//! one next time as likely as not, so its number is let go when it leaves unless it was named.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The longest name kept, in characters.
pub const MAX_PAD_NAME: usize = 24;
/// How many controllers are remembered. Past it, one that was never named makes room.
const REMEMBERED: usize = 64;

/// One controller in the book.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PadNote {
    /// Its number ("Pad 3"), from 1.
    pub number: u16,
    /// The name its owner gave it; empty for none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
}

/// Every controller this computer has met, by id.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PadBook(BTreeMap<String, PadNote>);

/// Whether `id` says which controller it is (its own address), not just where it sits.
#[must_use]
pub fn known_by_itself(id: &str) -> bool {
    id.starts_with("mac:")
}

impl PadBook {
    /// Whether nothing is remembered (left out of the settings file).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// What the controller `id` is called: its name, else "Pad" and its number. `None` for one
    /// this computer has never seen.
    #[must_use]
    pub fn name(&self, id: &str) -> Option<String> {
        self.0.get(id).map(|n| {
            if n.name.is_empty() {
                format!("Pad {}", n.number)
            } else {
                n.name.clone()
            }
        })
    }

    /// Its number ("Pad 3"), from 1; the last of all for one never seen.
    #[must_use]
    pub fn number(&self, id: &str) -> u16 {
        self.0.get(id).map_or(u16::MAX, |n| n.number)
    }

    /// The name its owner gave it, if any.
    #[must_use]
    pub fn given_name(&self, id: &str) -> Option<&str> {
        self.0
            .get(id)
            .map(|n| n.name.as_str())
            .filter(|n| !n.is_empty())
    }

    /// Takes the controllers connected now: one that is new gets the lowest free number.
    pub fn meet(&mut self, here: &[String]) {
        self.0.retain(|id, note| {
            known_by_itself(id) || !note.name.is_empty() || here.iter().any(|h| h == id)
        });
        for id in here {
            if self.0.contains_key(id) {
                continue;
            }
            if self.0.len() >= REMEMBERED {
                let unnamed = |(k, n): &(&String, &PadNote)| n.name.is_empty() && !here.contains(k);
                if let Some(oldest) = self.0.iter().find(unnamed).map(|(k, _)| k.clone()) {
                    self.0.remove(&oldest);
                }
            }
            let number = (1..=u16::MAX)
                .find(|n| self.0.values().all(|v| v.number != *n))
                .unwrap_or(u16::MAX);
            self.0.insert(
                id.clone(),
                PadNote {
                    number,
                    name: String::new(),
                },
            );
        }
    }

    /// The controller known only by its place `place` until now turned out to be `id`, which
    /// keeps the number and the name unless it has its own.
    pub fn same(&mut self, place: &str, id: &str) {
        if let Some(note) = self.0.remove(place) {
            self.0.entry(id.to_string()).or_insert(note);
        }
    }

    /// Names the controller `id`; an empty name gives it its number back. Refused, with what
    /// to say, when another controller is already called that.
    pub fn rename(&mut self, id: &str, name: &str) -> Result<String, String> {
        let name: String = name.trim().chars().take(MAX_PAD_NAME).collect();
        let name = name.trim_end().to_string();
        let taken = |other: &String| {
            other != id
                && self
                    .name(other)
                    .is_some_and(|n| n.to_lowercase() == name.to_lowercase())
        };
        if !name.is_empty() && self.0.keys().any(taken) {
            return Err(format!("Another controller is already called {name}."));
        }
        let Some(note) = self.0.get_mut(id) else {
            return Err("That controller is not here.".into());
        };
        note.name = name;
        Ok(self.name(id).unwrap_or_default())
    }

    /// Two controllers turned out to be each other: their names and numbers change places.
    pub fn swap(&mut self, a: &str, b: &str) {
        let (was_a, was_b) = (self.0.remove(a), self.0.remove(b));
        if let Some(n) = was_b {
            self.0.insert(a.to_string(), n);
        }
        if let Some(n) = was_a {
            self.0.insert(b.to_string(), n);
        }
    }

    /// Forgets the controller `id`.
    pub fn forget(&mut self, id: &str) {
        self.0.remove(id);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn a_pad_keeps_its_number_whatever_order_they_come_in() {
        let mut book = PadBook::default();
        book.meet(&ids(&["mac:a", "mac:b", "mac:c"]));
        assert_eq!(book.name("mac:c").unwrap(), "Pad 3");
        book.meet(&ids(&["mac:c"]));
        book.meet(&ids(&["mac:c", "mac:a", "mac:d", "mac:b"]));
        assert_eq!(book.name("mac:c").unwrap(), "Pad 3");
        assert_eq!(book.name("mac:a").unwrap(), "Pad 1");
        assert_eq!(book.name("mac:d").unwrap(), "Pad 4");
        assert_eq!(book.name("mac:nobody"), None);
        book.forget("mac:a");
        book.meet(&ids(&["mac:e"]));
        assert_eq!(book.name("mac:e").unwrap(), "Pad 1", "the lowest free one");
    }

    #[test]
    fn a_pad_known_only_by_its_place_lets_its_number_go() {
        let mut book = PadBook::default();
        // For a moment a Sony pad is only a place; then its address is read.
        book.meet(&ids(&["slot:0"]));
        assert_eq!(book.name("slot:0").unwrap(), "Pad 1");
        book.meet(&ids(&["mac:a"]));
        assert_eq!(book.name("mac:a").unwrap(), "Pad 1");
        assert_eq!(book.name("slot:0"), None);
        // One that was named stays.
        book.meet(&ids(&["slot:1"]));
        book.rename("slot:1", "Shelf").unwrap();
        book.meet(&[]);
        assert_eq!(book.name("slot:1").unwrap(), "Shelf");
    }

    #[test]
    fn names_are_short_and_never_shared() {
        let mut book = PadBook::default();
        book.meet(&ids(&["mac:a", "mac:b"]));
        assert_eq!(
            book.rename("mac:a", "  Left shelf "),
            Ok("Left shelf".into())
        );
        assert_eq!(book.given_name("mac:a"), Some("Left shelf"));
        assert!(book.rename("mac:b", "left SHELF").is_err());
        assert!(book.rename("mac:b", "Left shelf ").is_err());
        assert!(book.rename("mac:a", "Pad 2").is_err(), "that is the other");
        assert!(book.rename("mac:nobody", "x").is_err());
        let long = book.rename("mac:b", &"n".repeat(90)).unwrap();
        assert_eq!(long.chars().count(), MAX_PAD_NAME);
        assert_eq!(book.rename("mac:a", " "), Ok("Pad 1".into()));
        assert_eq!(book.given_name("mac:a"), None);
        book.swap("mac:a", "mac:b");
        assert_eq!(book.name("mac:b").unwrap(), "Pad 1");
    }

    #[test]
    fn the_book_does_not_grow_for_ever_and_reads_back() {
        let mut book = PadBook::default();
        book.meet(&ids(&["mac:keep"]));
        book.rename("mac:keep", "Mine").unwrap();
        for i in 0..200 {
            book.meet(&[format!("mac:{i:03}")]);
        }
        assert!(book.0.len() <= REMEMBERED, "{}", book.0.len());
        assert_eq!(book.name("mac:keep").unwrap(), "Mine");
        let text = serde_json::to_string(&book).unwrap();
        assert_eq!(serde_json::from_str::<PadBook>(&text).unwrap(), book);
    }
}
