//! The one saved form of a thing somebody made: a look, a room effect, a mask, a game or a
//! Wall app, whichever way it was made.
//!
//! It is a small TOML text of its own, not part of the show file. [`MadeThing::from_toml`]
//! refuses what it does not know and says every fault at once in plain words, because the text
//! may come from a stranger or be written by hand. What a thing needs from the room is worked
//! out from the inputs it names ([`MadeThing::needs`]), so the two can never disagree.
//!
//! `recipe` is what the maker's own step wrote (sliders, blocks, a shader's name). It is carried
//! as it is and NOT checked here: whoever draws it reads and refuses it.
//!
//! Anything added to the form (a key, a kind, an input) raises [`FORM_VERSION`], so an older
//! lumap says "made with a newer lumap" and not "unknown".

mod inputs;
pub mod one_door;
pub mod safety;
pub mod sandbox;
pub mod sentence_app;
#[cfg(test)]
mod tests;

pub use inputs::{FieldType, InputField, RoomInput, RoomNeed};

use crate::project::is_valid_id;
use serde::Serialize;
use std::collections::BTreeMap;

/// The form this lumap writes, and the newest it reads.
pub const FORM_VERSION: u32 = 1;

/// The longest name of a thing or its maker, in characters. Chosen to fit a tile, not measured.
pub const MAX_NAME: usize = 60;

/// The longest one-line description, in characters. Chosen for two lines under a tile.
pub const MAX_LINE: usize = 140;

/// Why a made thing's text was refused, in words for the person who opened it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MadeError {
    /// The text is not TOML at all.
    #[error("This file cannot be read. Line {line}: {why}.")]
    Unreadable {
        /// The line at fault, from 1.
        line: usize,
        /// What the reader stumbled on.
        why: String,
    },
    /// A newer lumap wrote it.
    #[error("This was made with a newer lumap. Update lumap to use it.")]
    TooNew,
    /// It can be read, but these things are wrong with it, a sentence each.
    #[error("{}", .0.join(" "))]
    Wrong(Vec<String>),
}

/// What kind of thing it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MadeKind {
    /// A look.
    Look,
    /// A room effect.
    RoomEffect,
    /// A mask, a face mask included.
    Mask,
    /// A game.
    Game,
    /// A Wall app.
    WallApp,
}

impl MadeKind {
    /// Every kind.
    pub const ALL: [Self; 5] = [
        Self::Look,
        Self::RoomEffect,
        Self::Mask,
        Self::Game,
        Self::WallApp,
    ];

    /// The name a file writes.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Look => "look",
            Self::RoomEffect => "room_effect",
            Self::Mask => "mask",
            Self::Game => "game",
            Self::WallApp => "wall_app",
        }
    }

    /// What the screen calls it.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Look => "Look",
            Self::RoomEffect => "Room effect",
            Self::Mask => "Mask",
            Self::Game => "Game",
            Self::WallApp => "Wall app",
        }
    }

    /// The kind a file means by `name`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.name() == name)
    }
}

/// What others may do with it: the short list, all free to use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Licence {
    /// Creative Commons Zero.
    Cc0,
    /// Creative Commons Attribution.
    CcBy,
    /// Creative Commons Attribution, not for sale.
    CcByNc,
    /// The licence lumap itself is under.
    Lumap,
}

impl Licence {
    /// Every licence, the freest first.
    pub const ALL: [Self; 4] = [Self::Cc0, Self::CcBy, Self::CcByNc, Self::Lumap];

    /// The SPDX name, which is what a file writes.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Cc0 => "CC0-1.0",
            Self::CcBy => "CC-BY-4.0",
            Self::CcByNc => "CC-BY-NC-4.0",
            Self::Lumap => "PolyForm-Noncommercial-1.0.0",
        }
    }

    /// The licence in one plain line.
    #[must_use]
    pub const fn line(self) -> &'static str {
        match self {
            Self::Cc0 => "Anyone may use and change it.",
            Self::CcBy => "Anyone may use and change it and must name the maker.",
            Self::CcByNc => {
                "Anyone may use and change it and must name the maker. Nobody may sell it."
            }
            Self::Lumap => "Anyone may use and change it, but not for business: lumap's own terms.",
        }
    }

    /// The licence a file means by `name`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.name() == name)
    }
}

/// How a made thing uses one [`RoomInput`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct InputUse {
    /// It is no good without this. Otherwise it still draws something, and this adds to it.
    pub needed: bool,
    /// What happens without it, in one line; empty when the maker did not say.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub without: String,
}

/// One thing somebody made.
#[derive(Debug, Clone, PartialEq)]
pub struct MadeThing {
    /// What files and addresses call it.
    pub id: String,
    /// What people call it.
    pub name: String,
    /// What kind of thing it is.
    pub kind: MadeKind,
    /// What it is, in one line; may be empty until it is shared.
    pub line: String,
    /// Which version of it this is, from 1.
    pub version: u32,
    /// Who made it, as they typed it; may be empty until it is shared.
    pub maker: String,
    /// What others may do with it; `None` until the maker chose.
    pub licence: Option<Licence>,
    /// What it takes from the room.
    pub inputs: BTreeMap<RoomInput, InputUse>,
    /// What the step that made it wrote, unchecked (see the module's words).
    pub recipe: toml::Table,
}

/// [`MadeThing`] as its file is written.
#[derive(Serialize)]
struct Written<'a> {
    form: u32,
    id: &'a str,
    name: &'a str,
    kind: &'static str,
    #[serde(skip_serializing_if = "str::is_empty")]
    line: &'a str,
    version: u32,
    #[serde(skip_serializing_if = "str::is_empty")]
    maker: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    licence: Option<&'static str>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    inputs: BTreeMap<&'static str, &'a InputUse>,
    #[serde(skip_serializing_if = "toml::Table::is_empty")]
    recipe: &'a toml::Table,
}

impl MadeThing {
    /// Reads a made thing's text, or says everything that is wrong with it.
    pub fn from_toml(text: &str) -> Result<Self, MadeError> {
        let mut doc: toml::Table = toml::from_str(text).map_err(|e| unreadable(text, &e))?;
        let mut wrong = Vec::new();
        match doc.remove("form").and_then(|v| v.as_integer()) {
            Some(form) if form > i64::from(FORM_VERSION) => return Err(MadeError::TooNew),
            Some(form) if form == i64::from(FORM_VERSION) => {}
            _ => wrong.push(format!("It should say \"form = {FORM_VERSION}\".")),
        }
        if !doc.contains_key("kind") {
            wrong.push("It does not say its \"kind\".".into());
        }
        let kinds = MadeKind::ALL.map(MadeKind::name).join(", ");
        let kind = one_of(&mut doc, "kind", MadeKind::parse, &kinds, &mut wrong);
        let licences = Licence::ALL.map(Licence::name).join(", ");
        let licence = one_of(&mut doc, "licence", Licence::parse, &licences, &mut wrong);
        let version = match doc.remove("version") {
            None => Some(1),
            Some(v) => v.as_integer().and_then(|n| u32::try_from(n).ok()),
        };
        let thing = Self {
            id: words(&mut doc, "id", &mut wrong),
            name: words(&mut doc, "name", &mut wrong),
            // Only a stand-in: without a kind `wrong` is not empty and nothing is returned.
            kind: kind.unwrap_or(MadeKind::Look),
            line: words(&mut doc, "line", &mut wrong),
            version: version.unwrap_or(0),
            maker: words(&mut doc, "maker", &mut wrong),
            licence,
            inputs: read_inputs(&mut doc, &mut wrong),
            recipe: section(&mut doc, "recipe", &mut wrong),
        };
        unknown_keys(&doc, "It", &mut wrong);
        wrong.extend(thing.problems());
        if wrong.is_empty() {
            Ok(thing)
        } else {
            Err(MadeError::Wrong(wrong))
        }
    }

    /// The text [`from_toml`](Self::from_toml) reads back as the same thing. Refused when
    /// there are [`problems`](Self::problems).
    pub fn to_toml(&self) -> Result<String, MadeError> {
        let wrong = self.problems();
        if !wrong.is_empty() {
            return Err(MadeError::Wrong(wrong));
        }
        let written = Written {
            form: FORM_VERSION,
            id: &self.id,
            name: &self.name,
            kind: self.kind.name(),
            line: &self.line,
            version: self.version,
            maker: &self.maker,
            licence: self.licence.map(Licence::name),
            inputs: self.inputs.iter().map(|(i, u)| (i.name(), u)).collect(),
            recipe: &self.recipe,
        };
        toml::to_string_pretty(&written).map_err(|e| MadeError::Wrong(vec![e.to_string()]))
    }

    /// What is wrong with it, a plain sentence each; empty when it may be kept.
    #[must_use]
    pub fn problems(&self) -> Vec<String> {
        let mut wrong = Vec::new();
        if !is_valid_id(&self.id) {
            wrong
                .push("Its \"id\" should be plain letters, digits, - or _, with no spaces.".into());
        }
        if self.name.trim().is_empty() {
            wrong.push("It has no \"name\".".into());
        }
        if self.version == 0 {
            wrong.push("Its \"version\" should be a whole number, 1 or more.".into());
        }
        one_line("Its \"name\"", &self.name, MAX_NAME, &mut wrong);
        one_line("Its \"line\"", &self.line, MAX_LINE, &mut wrong);
        one_line("Its \"maker\"", &self.maker, MAX_NAME, &mut wrong);
        for (input, used) in &self.inputs {
            let what = format!("What it says about being without {}", input.name());
            one_line(&what, &used.without, MAX_LINE, &mut wrong);
        }
        wrong
    }

    /// What is still missing before it can be given to others, a plain sentence each. Keeping
    /// a thing for yourself asks only for a name.
    #[must_use]
    pub fn missing_to_share(&self) -> Vec<&'static str> {
        let mut missing = Vec::new();
        if self.line.trim().is_empty() {
            missing.push("Say what it is in one line.");
        }
        if self.maker.trim().is_empty() {
            missing.push("Say who made it.");
        }
        if self.licence.is_none() {
            missing.push("Choose what others may do with it.");
        }
        missing
    }

    /// What the room must have for it to work.
    #[must_use]
    pub fn needs(&self) -> Vec<RoomNeed> {
        let mut needs: Vec<_> = self
            .inputs
            .iter()
            .filter(|(_, used)| used.needed)
            .filter_map(|(input, _)| input.needs())
            .collect();
        needs.sort_unstable();
        needs.dedup();
        needs
    }

    /// What it works without but is better with.
    #[must_use]
    pub fn better_with(&self) -> Vec<RoomNeed> {
        let needs = self.needs();
        let mut better: Vec<_> = self
            .inputs
            .keys()
            .filter_map(|input| input.needs())
            .filter(|need| !needs.contains(need))
            .collect();
        better.sort_unstable();
        better.dedup();
        better
    }
}

/// Where and why `text` is not TOML, without quoting the line or any value.
fn unreadable(text: &str, why: &toml::de::Error) -> MadeError {
    MadeError::Unreadable {
        line: crate::private_parts::toml_place(text, why).map_or(1, |(line, _)| line),
        why: crate::private_parts::toml_without_value(why.message()),
    }
}

/// `text` in quotes, cut short and with nothing unprintable in it: it may be a stranger's.
fn quoted(text: &str) -> String {
    format!("{:?}", text.chars().take(40).collect::<String>())
}

/// Takes the words under `key`; empty when there are none.
fn words(doc: &mut toml::Table, key: &str, wrong: &mut Vec<String>) -> String {
    match doc.remove(key) {
        None => String::new(),
        Some(toml::Value::String(text)) => text,
        Some(_) => {
            wrong.push(format!("\"{key}\" should be words in quotes."));
            String::new()
        }
    }
}

/// Takes the choice under `key`, saying the choices when it is none of them.
fn one_of<T>(
    doc: &mut toml::Table,
    key: &str,
    parse: fn(&str) -> Option<T>,
    choices: &str,
    wrong: &mut Vec<String>,
) -> Option<T> {
    let value = doc.remove(key)?;
    let found = value.as_str().and_then(parse);
    if found.is_none() {
        let said = value.as_str().map_or_else(|| "that".into(), quoted);
        wrong.push(format!(
            "Its \"{key}\" cannot be {said}. It can be: {choices}."
        ));
    }
    found
}

/// Takes the section `[key]`; empty when there is none.
fn section(doc: &mut toml::Table, key: &str, wrong: &mut Vec<String>) -> toml::Table {
    match doc.remove(key) {
        None => toml::Table::new(),
        Some(toml::Value::Table(table)) => table,
        Some(_) => {
            wrong.push(format!("\"{key}\" should be a section, [{key}]."));
            toml::Table::new()
        }
    }
}

fn unknown_keys(rest: &toml::Table, whose: &str, wrong: &mut Vec<String>) {
    for key in rest.keys() {
        wrong.push(format!(
            "{whose} has {}, which lumap does not know.",
            quoted(key)
        ));
    }
}

fn read_inputs(doc: &mut toml::Table, wrong: &mut Vec<String>) -> BTreeMap<RoomInput, InputUse> {
    let mut inputs = BTreeMap::new();
    for (name, value) in section(doc, "inputs", wrong) {
        let Some(input) = RoomInput::parse(&name) else {
            wrong.push(format!(
                "The room has nothing called {}. It has: {}.",
                quoted(&name),
                RoomInput::ALL.map(RoomInput::name).join(", ")
            ));
            continue;
        };
        let toml::Value::Table(mut used) = value else {
            wrong.push(format!("\"{name}\" should be a section, [inputs.{name}]."));
            continue;
        };
        let needed = match used.remove("needed") {
            None => false,
            Some(toml::Value::Boolean(needed)) => needed,
            Some(_) => {
                wrong.push(format!("\"needed\" under {name} should be true or false."));
                false
            }
        };
        let without = words(&mut used, "without", wrong);
        unknown_keys(&used, &format!("[inputs.{name}]"), wrong);
        inputs.insert(input, InputUse { needed, without });
    }
    inputs
}

fn one_line(what: &str, text: &str, longest: usize, wrong: &mut Vec<String>) {
    if text.chars().count() > longest {
        wrong.push(format!("{what} is too long: {longest} letters at most."));
    }
    if text.chars().any(char::is_control) {
        wrong.push(format!("{what} should be one line of plain words."));
    }
}
