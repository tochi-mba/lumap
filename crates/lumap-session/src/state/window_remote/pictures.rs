//! What phones are told and shown of the shared windows. A picture is only made while a phone
//! with a yes for that window looks, off the frame, and never of a screen that is covered or
//! kept off phones.

use super::{Editor, Shown, Who, WindowRemote};
use crate::assistant_loop::encode_base64;
use crate::state::companion_view::encode_png;
use lumap_control::web::window_remote::{WindowPhone, WindowPicture, WindowScreen, WindowState};
use lumap_core::project::SourceKind;
use lumap_core::screens_privacy::PictureDestination;
use lumap_sources::live_input::screens::{ScreenTarget, HINT_PROTECTED_BLACK};
use lumap_sources::Frame;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

/// Seconds a picture is still made for after a phone last asked for it.
const LOOKED_FOR: f64 = 4.0;
/// Seconds between two pictures of a screen.
const APART: f64 = 0.3;
/// The most a picture is wide or high.
const LARGEST: u32 = 960;

/// Said of a covered screen.
pub const HIDDEN_COVERED: &str = "This screen is covered.";
/// Said while screens are kept off phones.
pub const HIDDEN_OFF: &str = "Shared screens are kept off phones. Turn their picture on first.";

#[derive(Default)]
struct Looked {
    at: f64,
    /// The window the pictures below are of.
    window: Option<Shown>,
    made: Option<f64>,
    coming: Option<Receiver<Option<Arc<str>>>>,
    size: (u32, u32),
    latest: Option<(u64, (u32, u32), Arc<str>)>,
}

#[derive(Default)]
pub(super) struct Pictures {
    looked: BTreeMap<String, Looked>,
    count: u64,
}

impl WindowRemote {
    pub(super) fn look_at(&mut self, screen: &str) {
        let clock = self.clock;
        self.pictures
            .looked
            .entry(screen.to_string())
            .or_default()
            .at = clock;
    }
}

/// `frame`, no wider or higher than [`LARGEST`], as text a page can show.
fn picture_text(frame: &Frame) -> Option<Arc<str>> {
    let whole = image::RgbaImage::from_raw(frame.width, frame.height, frame.rgba.clone())?;
    let (w, h) = smaller(frame.width, frame.height);
    let small = if (w, h) == (frame.width, frame.height) {
        whole
    } else {
        image::imageops::thumbnail(&whole, w, h)
    };
    let png = encode_png(&small).ok()?;
    Some(format!("data:image/png;base64,{}", encode_base64(&png)).into())
}

fn smaller(w: u32, h: u32) -> (u32, u32) {
    let most = w.max(h);
    if most <= LARGEST {
        return (w, h);
    }
    ((w * LARGEST / most).max(1), (h * LARGEST / most).max(1))
}

impl Editor {
    fn phone_picture_hidden(&self, screen: &str) -> Option<&'static str> {
        if self.cover_screens.is_covered(screen) {
            return Some(HIDDEN_COVERED);
        }
        let to = PictureDestination::PhoneMiniWall {
            is_full_remote: true,
        };
        self.cover_screens
            .should_redact_screen(screen, to)
            .then_some(HIDDEN_OFF)
    }

    pub(super) fn tick_window_pictures(&mut self) {
        let now = self.window_remote.clock;
        let on_wall = |id: &str| self.project.surfaces.iter().any(|s| s.source == id);
        self.window_remote
            .pictures
            .looked
            .retain(|id, l| now - l.at < LOOKED_FOR && on_wall(id));
        let ids: Vec<String> = self.window_remote.pictures.looked.keys().cloned().collect();
        for id in ids {
            let hidden = self.phone_picture_hidden(&id).is_some();
            let window = self.shared_window(&id).ok();
            let frame = self.sources.frame(&id).map(Arc::clone);
            let pictures = &mut self.window_remote.pictures;
            let Some(l) = pictures.looked.get_mut(&id) else {
                continue;
            };
            if hidden || window.is_none() || l.window != window {
                // Also what was being made: it is from before the cover, or of the window that
                // was there before, which is another yes.
                l.window = window;
                l.coming = None;
                l.latest = None;
                continue;
            }
            match l.coming.as_ref().map(Receiver::try_recv) {
                Some(Err(TryRecvError::Empty)) => continue,
                Some(Ok(Some(text))) => {
                    pictures.count += 1;
                    l.latest = Some((pictures.count, l.size, text));
                    self.remote_dirty = true;
                }
                _ => {}
            }
            l.coming = None;
            if l.made.is_some_and(|at| (0.0..APART).contains(&(now - at))) {
                continue;
            }
            let Some(frame) = frame else {
                continue;
            };
            let (tx, rx) = std::sync::mpsc::channel();
            l.size = smaller(frame.width, frame.height);
            l.made = Some(now);
            l.coming = Some(rx);
            let _ = std::thread::Builder::new()
                .name("lumap-window-picture".into())
                .spawn(move || {
                    let _ = tx.send(picture_text(&frame));
                });
        }
    }

    /// What the phones are told ([`WindowState`]).
    pub(in crate::state) fn window_remote_state(&self) -> WindowState {
        let w = &self.window_remote;
        let paired: BTreeSet<String> = self.phones_view().0.into_iter().map(|p| p.id).collect();
        let known = |who: &Who| who.as_ref().is_some_and(|id| paired.contains(id));
        let mut phones: BTreeMap<Who, WindowPhone> = BTreeMap::new();
        let who = w.grants.keys().cloned();
        let kept = w.always.iter().cloned().map(Some);
        for who in who.chain(kept).chain(w.said.keys().cloned()) {
            let phone = WindowPhone {
                may_open: known(&who) && w.may_open(&who),
                may_work: Vec::new(),
                said: w.said.get(&who).cloned(),
            };
            phones.insert(who, phone);
        }
        let mut screens = Vec::new();
        for src in &self.project.sources {
            let SourceKind::Screen(share) = &src.kind else {
                continue;
            };
            let surfaces: Vec<String> = self
                .project
                .surfaces
                .iter()
                .filter(|s| s.source == src.id)
                .map(|s| s.id.clone())
                .collect();
            if surfaces.is_empty() {
                continue;
            }
            let info = self.sources.screens().info(&src.id);
            let window = match info.target {
                Some(ScreenTarget::Window { hwnd, pid }) => Some((hwnd, pid)),
                _ => None,
            };
            let hwnd = window.map(|w| w.0);
            if let Some(window) = window {
                for (who, phone) in &mut phones {
                    if known(who) && w.may_work(who, &src.id, window) {
                        phone.may_work.push(src.id.clone());
                    }
                }
            }
            screens.push(WindowScreen {
                name: share.called.clone(),
                surfaces,
                page: hwnd.is_some_and(|h| w.pages.is_page(&src.id, h)),
                buttons: hwnd.map_or_else(Vec::new, |h| self.player(&src.id, h).buttons()),
                trouble: self.workable(&src.id).err(),
                note: w
                    .pages
                    .note(&src.id)
                    .or_else(|| info.black_hint.then(|| HINT_PROTECTED_BLACK.into())),
                id: src.id.clone(),
            });
        }
        let pictures = screens
            .iter()
            .filter_map(|s| {
                let picture = match self.phone_picture_hidden(&s.id) {
                    Some(why) => WindowPicture::Hidden(why.into()),
                    None => {
                        let (n, size, data) = w.pictures.looked.get(&s.id)?.latest.clone()?;
                        WindowPicture::Png { n, size, data }
                    }
                };
                Some((s.id.clone(), picture))
            })
            .collect();
        WindowState {
            why_not: self.page_refusal().err(),
            opening: w.pages.opening().map(str::to_string),
            asking: w.question.as_ref().map(|q| q.who.clone()),
            screens,
            phones,
            paired,
            pictures,
        }
    }
}
