//! A web page on a surface, and a shared window worked from the phone: the contract.
//!
//! Everything here is for **Full** links only; any other link gets 403 on every route. JSON in
//! and out. A command may carry `X-Lumap-Action-Id` (or `action_id` in the body) like every
//! other: the reply is then `202 {"id":..}` and the outcome comes on the event stream as
//! `done`, with the sentence to show when it was refused. **Always send one here**: whether a
//! tap landed is only known after the computer looked. Without one the reply is `200` and the
//! outcome is only in `said` below.
//!
//! # Who may
//!
//! Every yes is given at the computer, and there are two kinds. **Pages**: this phone may open
//! web pages. **A window**: this phone may see, tap and type in that one window, also when it is
//! a page lumap opened. A yes for pages is never one for a window; the computer can give both
//! at once for the page it is asked about. Each ends when lumap closes, when another show is
//! opened and when the computer stops it; only *always* for pages is kept.
//!
//! Working or seeing a window needs a **paired** phone (one lumap remembers). A phone that only
//! has the full link gets [`ERR_PAIR_FIRST`]: `pair_first` holds that sentence for it, so show
//! it in place of the controls. `POST /api/pair {"pin":".."}` with the PIN made for the Full
//! remote pairs it. An unpaired phone may still ask to open a page, and is asked about each one.
//!
//! # Commands (`POST`)
//!
//! | Route | Body |
//! |---|---|
//! | `/api/page/open` | `{"url":"https://..","surface":"<surface id>"}` |
//! | `/api/page/close` | `{"screen":"<screen id>"}`: takes a page lumap opened off the wall and closes its window; for the phone that opened it, or one with a yes for pages or for that window |
//! | `/api/window/ask` | `{"screen":".."}`: asks the computer whether this phone may work the window |
//! | `/api/window/tap` | `{"screen":"..","x":0.5,"y":0.5,"button":"left"\|"right","double":false}` |
//! | `/api/window/scroll` | `{"screen":"..","x":0.5,"y":0.5,"dx":0,"dy":-3}`: notches, -20 to 20; positive `dy` goes up the page |
//! | `/api/window/type` | `{"screen":"..","text":".."}` or `{"screen":"..","key":"enter"}` (the couch keyboard's key names: `enter backspace tab esc space left right up down`); at most 512 bytes |
//! | `/api/window/button` | `{"screen":"..","button":"play"}`: one of the names in that screen's `buttons` |
//!
//! `x` and `y` run 0 to 1 across the **whole picture** `/api/window/picture` gives, black edges
//! and all, whatever part of it a surface is cropped to.
//!
//! A body that cannot be used is answered at once with `400 {"error":"<sentence>"}`. An address
//! that may not be opened is one of those (the sentences are in `lumap_core::web_page`).
//!
//! `/api/page/open` with no yes yet does not fail: the computer asks, `asking` says so, and the
//! page opens by itself when somebody there says yes. Its `done` comes as soon as the question
//! is up or the browser is on its way. Follow `opening` and `said` for the rest.
//!
//! When a page could not be opened, offer the link as a QR code on the surface with the cast
//! that exists already: `POST /api/cast` with `{"kind":"url","surface":"..","payload":"https://.."}`.
//!
//! # State (`GET /api/window`, and `window` in the event stream once `wire.rs` sends it)
//!
//! ```json
//! {
//!   "can_open": true,
//!   "why_not": null,
//!   "may_open": false,
//!   "pair_first": null,
//!   "asking": null,
//!   "opening": null,
//!   "screens": [{
//!     "id": "screen", "name": "youtube.com", "surfaces": ["wall"], "page": true,
//!     "may_work": true, "buttons": ["play","back","forward","next","full","quieter","louder","mute"],
//!     "trouble": null, "note": null
//!   }],
//!   "said": {"n": 4, "ok": false, "text": "That window was closed."}
//! }
//! ```
//!
//! - `can_open` / `why_not`: whether a page can be opened now, and the sentence when not.
//! - `may_open`: this phone has the computer's yes to open pages.
//! - `pair_first`: the sentence to show when this phone has to be paired before it can work a
//!   window; `null` for a paired one.
//! - `asking`: `"you"` while the computer asks about this phone, `"another"` about another.
//! - `opening`: the site on its way, up to half a minute.
//! - `screens`: every window and display on a surface. Only a window can be worked:
//!   `may_work` is this phone's yes; `buttons` is empty for a display. `page`: lumap opened it.
//!   `trouble`: why it cannot be worked now (covered, closed, minimised, ...). `note`: something
//!   to tell once, such as that copy-protected films come out black.
//! - `said`: the last outcome for this phone; `n` grows with each. Absent when there is none.
//!
//! In the event stream `may_open`, `pair_first`, `asking`, `may_work` and `said` are left out: that stream is
//! one text for every phone. Read `GET /api/window` when `n` (sent as `window.n`) changes.
//!
//! # The picture (`GET /api/window/picture?screen=<id>`)
//!
//! `{"n":12,"png":"data:image/png;base64,..","wide":640,"high":360}`, or
//! `{"hidden":"<sentence>"}` when it may not be shown: this phone needs the computer's yes for
//! that window (`may_work`), screens are kept off phones until
//! `POST /api/screens/remote-preview {"enabled":true}` (the existing switch), and a covered
//! screen always is. `{"wait":true}` means the first one is being made. Ask again about twice a
//! second while it is looked at: lumap only makes pictures while somebody asks.
//!
//! # Sentences a `done` can carry
//!
//! The computer's own refusals are in `lumap_sources::live_input::web_page`; the ones about a
//! yes, two phones, a cover, blackout and a running show in `lumap_session`'s `window_remote`.
//! Each is a whole sentence to show as it is.

use super::routes::ParsedWebRequest;
use super::{RemoteCommand, RemoteRole, RemoteState};
use lumap_core::couch_input::{CouchKeyName, MAX_KEY_BATCH_BYTES};
use lumap_core::web_page::PageAddress;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Who asks: a remembered phone's id, or `None` for somebody with the full link and no name.
pub type Who = Option<String>;

/// Said to a phone that has to be paired first, with where that is done.
pub const ERR_PAIR_FIRST: &str = "Pair this phone first. On the computer, open Perform, then \
     Control, then Phone remote, choose Full remote and press Make 10-minute PIN. Then enter \
     that PIN on this phone.";
/// Said of the picture of a window this phone has no yes for.
pub const HIDDEN_NO_YES: &str =
    "The computer has not said yes to this phone for this window yet. Ask it first.";

/// The most notches one scroll turns.
const MOST_NOTCHES: i32 = 20;

/// A button for a film or a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowButton {
    /// Play or pause.
    Play,
    /// Ten seconds back.
    Back,
    /// Ten seconds forward.
    Forward,
    /// The next film.
    Next,
    /// Full screen, or back.
    Full,
    /// The computer's sound down.
    Quieter,
    /// The computer's sound up.
    Louder,
    /// The computer's sound off, or on.
    Mute,
}

/// Text somebody typed. Its debug text never shows it.
#[derive(Clone, PartialEq, Eq)]
pub struct Typed(pub String);

impl std::fmt::Debug for Typed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Typed({} bytes)", self.0.len())
    }
}

/// What is done to a shared window.
#[derive(Debug, Clone, PartialEq)]
pub enum WindowAct {
    /// Press at a place in the picture.
    Tap {
        /// 0 to 1 across.
        x: f64,
        /// 0 to 1 down.
        y: f64,
        /// The right button.
        right: bool,
        /// Twice.
        double: bool,
    },
    /// Turn the wheel at a place in the picture.
    Scroll {
        /// 0 to 1 across.
        x: f64,
        /// 0 to 1 down.
        y: f64,
        /// Notches right.
        dx: i32,
        /// Notches up.
        dy: i32,
    },
    /// Type text.
    Type(Typed),
    /// Press one key.
    Key(CouchKeyName),
    /// Press a button.
    Button(WindowButton),
}

/// What a phone asks.
#[derive(Debug, Clone, PartialEq)]
pub enum WindowCommand {
    /// Open a page on a surface.
    Open {
        /// Which page.
        page: PageAddress,
        /// Which surface.
        surface: String,
    },
    /// Take a page off and close its window.
    Close {
        /// Which screen.
        screen: String,
    },
    /// Ask the computer for a yes to work a window.
    Ask {
        /// Which screen.
        screen: String,
    },
    /// Work a window.
    Act {
        /// Which screen.
        screen: String,
        /// How.
        act: WindowAct,
    },
    /// Somebody is looking at the picture of a screen.
    Look {
        /// Which screen.
        screen: String,
    },
}

/// A command and who sent it.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowRequest {
    /// Who sent it.
    pub who: Who,
    /// What it asks.
    pub command: WindowCommand,
}

/// One window or display on a surface.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct WindowScreen {
    /// Its source.
    pub id: String,
    /// What it is called.
    pub name: String,
    /// Where it is shown.
    pub surfaces: Vec<String>,
    /// lumap opened it.
    pub page: bool,
    /// What it can be told.
    pub buttons: Vec<WindowButton>,
    /// Why it cannot be worked now.
    pub trouble: Option<String>,
    /// Something to tell once.
    pub note: Option<String>,
}

/// What one phone may do, and what it was last told.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowPhone {
    /// It may open pages.
    pub may_open: bool,
    /// The screens it may work.
    pub may_work: Vec<String>,
    /// How its last request went, counted.
    pub said: Option<(u64, Result<String, String>)>,
}

/// The picture of a screen, for phones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowPicture {
    /// It may not be shown, and why.
    Hidden(String),
    /// The latest one.
    Png {
        /// Grows with each.
        n: u64,
        /// Width and height.
        size: (u32, u32),
        /// `data:image/png;base64,..`
        data: Arc<str>,
    },
}

/// Everything the page shows about windows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowState {
    /// Why no page can be opened now, if so.
    pub why_not: Option<String>,
    /// The site on its way.
    pub opening: Option<String>,
    /// Whom the computer asks about.
    pub asking: Option<Who>,
    /// The shared screens.
    pub screens: Vec<WindowScreen>,
    /// What each phone may do. Whoever is not in it may do nothing.
    pub phones: BTreeMap<Who, WindowPhone>,
    /// The phones lumap remembers, by id.
    pub paired: BTreeSet<String>,
    /// The pictures somebody looks at.
    pub pictures: BTreeMap<String, WindowPicture>,
}

impl WindowState {
    /// What every phone with a full link is told. No other link is told anything.
    #[must_use]
    pub fn wire(&self, role: RemoteRole) -> serde_json::Value {
        if role != RemoteRole::Full {
            return serde_json::Value::Null;
        }
        serde_json::json!({
            "can_open": self.why_not.is_none(),
            "why_not": self.why_not,
            "opening": self.opening,
            "screens": self.screens,
            "n": self.phones.values().filter_map(|p| p.said.as_ref()).map(|s| s.0).max(),
        })
    }

    /// What the phone `who` is told.
    #[must_use]
    pub fn for_phone(&self, who: &Who) -> serde_json::Value {
        let me = self.phones.get(who).cloned().unwrap_or_default();
        let screens: Vec<serde_json::Value> = self
            .screens
            .iter()
            .map(|s| {
                let mut v = serde_json::json!(s);
                v["may_work"] = me.may_work.contains(&s.id).into();
                v
            })
            .collect();
        let asking = self
            .asking
            .as_ref()
            .map(|asked| if asked == who { "you" } else { "another" });
        let mut out = serde_json::json!({
            "can_open": self.why_not.is_none(),
            "why_not": self.why_not,
            "may_open": me.may_open,
            "pair_first": (!self.is_paired(who)).then_some(ERR_PAIR_FIRST),
            "asking": asking,
            "opening": self.opening,
            "screens": screens,
        });
        if let Some((n, how)) = me.said {
            let (ok, text) = match how {
                Ok(text) => (true, text),
                Err(text) => (false, text),
            };
            out["said"] = serde_json::json!({"n": n, "ok": ok, "text": text});
        }
        out
    }

    fn is_paired(&self, who: &Who) -> bool {
        who.as_ref().is_some_and(|id| self.paired.contains(id))
    }

    /// Why `who` may not see `screen`, whatever switch is on.
    fn no_picture_for(&self, who: &Who, screen: &str) -> Option<&'static str> {
        if !self.is_paired(who) {
            return Some(ERR_PAIR_FIRST);
        }
        let may = self
            .phones
            .get(who)
            .is_some_and(|p| p.may_work.iter().any(|s| s == screen));
        (!may).then_some(HIDDEN_NO_YES)
    }

    fn picture(&self, screen: &str) -> serde_json::Value {
        match self.pictures.get(screen) {
            None => serde_json::json!({"wait": true}),
            Some(WindowPicture::Hidden(why)) => serde_json::json!({"hidden": why}),
            Some(WindowPicture::Png { n, size, data }) => serde_json::json!({
                "n": n, "png": &**data, "wide": size.0, "high": size.1
            }),
        }
    }
}

#[derive(Deserialize)]
struct OpenBody {
    url: String,
    surface: String,
}

#[derive(Deserialize)]
struct ScreenBody {
    screen: String,
}

#[derive(Deserialize)]
struct TapBody {
    screen: String,
    x: f64,
    y: f64,
    #[serde(default)]
    button: Option<String>,
    #[serde(default)]
    double: bool,
}

#[derive(Deserialize)]
struct ScrollBody {
    screen: String,
    x: f64,
    y: f64,
    #[serde(default)]
    dx: i32,
    #[serde(default)]
    dy: i32,
}

#[derive(Deserialize)]
struct TypeBody {
    screen: String,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    key: Option<String>,
}

#[derive(Deserialize)]
struct ButtonBody {
    screen: String,
    button: WindowButton,
}

/// The reply to a window route, or `None` when `path` is not one.
pub(super) fn parse_window_route(
    role: RemoteRole,
    phone_id: Option<&str>,
    method: &str,
    url: &str,
    body: &str,
    state: &RemoteState,
) -> Option<ParsedWebRequest> {
    let path = url.split('?').next().unwrap_or("");
    let ours = matches!(path, "/api/window" | "/api/page/open" | "/api/page/close")
        || path.starts_with("/api/window/");
    if !ours {
        return None;
    }
    if role != RemoteRole::Full {
        return Some(reply(403, super::FORBIDDEN.into(), None));
    }
    let who: Who = phone_id.map(str::to_string);
    let send = |command| {
        Some(WindowRequest {
            who: who.clone(),
            command,
        })
    };
    if method == "GET" {
        return Some(match path {
            "/api/window" => reply(200, state.window.for_phone(&who).to_string(), None),
            "/api/window/picture" => match super::auth::query_value(url, "screen") {
                Some(screen) if state.window.screens.iter().any(|s| s.id == screen) => {
                    match state.window.no_picture_for(&who, screen) {
                        // No picture is made for it either.
                        Some(why) => {
                            reply(200, serde_json::json!({ "hidden": why }).to_string(), None)
                        }
                        None => reply(
                            200,
                            state.window.picture(screen).to_string(),
                            send(WindowCommand::Look {
                                screen: screen.to_string(),
                            }),
                        ),
                    }
                }
                _ => bad("That screen is not on the wall any more."),
            },
            _ => reply(404, r#"{"error":"not found"}"#.into(), None),
        });
    }
    if method != "POST" {
        return Some(reply(405, r#"{"error":"use GET or POST"}"#.into(), None));
    }
    Some(match read_command(path, body) {
        Some(Ok(command)) => reply(200, r#"{"ok":true}"#.into(), send(command)),
        Some(Err(why)) => bad(&why),
        None => reply(404, r#"{"error":"not found"}"#.into(), None),
    })
}

fn reply(status: u16, body: String, command: Option<WindowRequest>) -> ParsedWebRequest {
    ParsedWebRequest {
        status,
        mime: "application/json",
        body,
        commands: command.map(RemoteCommand::Window).into_iter().collect(),
    }
}

fn bad(why: &str) -> ParsedWebRequest {
    reply(400, serde_json::json!({ "error": why }).to_string(), None)
}

/// The body as `T`. The parser's own words could quote what was typed, so they are not used.
fn read<T: serde::de::DeserializeOwned>(body: &str) -> Result<T, String> {
    serde_json::from_str(body).map_err(|_| "lumap could not read that request.".to_string())
}

fn place(x: f64, y: f64) -> Result<(), String> {
    let inside = |v: f64| (0.0..=1.0).contains(&v);
    if inside(x) && inside(y) {
        Ok(())
    } else {
        Err("That spot is not on the picture.".into())
    }
}

fn read_command(path: &str, body: &str) -> Option<Result<WindowCommand, String>> {
    Some(match path {
        "/api/page/open" => read::<OpenBody>(body).and_then(|b| {
            Ok(WindowCommand::Open {
                page: PageAddress::read(&b.url)?,
                surface: b.surface,
            })
        }),
        "/api/page/close" => {
            read::<ScreenBody>(body).map(|b| WindowCommand::Close { screen: b.screen })
        }
        "/api/window/ask" => {
            read::<ScreenBody>(body).map(|b| WindowCommand::Ask { screen: b.screen })
        }
        "/api/window/tap" => read::<TapBody>(body).and_then(|b| {
            place(b.x, b.y)?;
            let right = match b.button.as_deref() {
                None | Some("left") => false,
                Some("right") => true,
                Some(_) => return Err("The button is left or right.".into()),
            };
            Ok(WindowCommand::Act {
                screen: b.screen,
                act: WindowAct::Tap {
                    x: b.x,
                    y: b.y,
                    right,
                    double: b.double,
                },
            })
        }),
        "/api/window/scroll" => read::<ScrollBody>(body).and_then(|b| {
            place(b.x, b.y)?;
            Ok(WindowCommand::Act {
                screen: b.screen,
                act: WindowAct::Scroll {
                    x: b.x,
                    y: b.y,
                    dx: b.dx.clamp(-MOST_NOTCHES, MOST_NOTCHES),
                    dy: b.dy.clamp(-MOST_NOTCHES, MOST_NOTCHES),
                },
            })
        }),
        "/api/window/type" => read::<TypeBody>(body).and_then(|b| {
            Ok(WindowCommand::Act {
                act: typed(b.text, b.key.as_deref())?,
                screen: b.screen,
            })
        }),
        "/api/window/button" => read::<ButtonBody>(body).map(|b| WindowCommand::Act {
            screen: b.screen,
            act: WindowAct::Button(b.button),
        }),
        _ => return None,
    })
}

fn typed(text: Option<String>, key: Option<&str>) -> Result<WindowAct, String> {
    match (text, key) {
        (None, Some(key)) => CouchKeyName::ALL
            .into_iter()
            .find(|k| k.slug() == key)
            .map(WindowAct::Key)
            .ok_or_else(|| "lumap does not know that key.".to_string()),
        (Some(text), None) => {
            if text.len() > MAX_KEY_BATCH_BYTES {
                return Err("That is too much text for one go. Send it in parts.".into());
            }
            // Enter and Tab have keys of their own; nothing else unseen is typed.
            let seen: String = text.chars().filter(|c| !c.is_control()).collect();
            if seen.is_empty() {
                return Err("There is nothing to type.".into());
            }
            Ok(WindowAct::Type(Typed(seen)))
        }
        _ => Err("Send either text or a key.".into()),
    }
}

#[cfg(test)]
#[path = "window_remote_tests.rs"]
mod tests;
