//! How large the editor's window opens, and where: whole on its display whatever that display
//! is scaled to, clear of the taskbar, and the size it was last given. The windowing library
//! tells the size of a display and not how much of it the taskbar leaves, so room is kept for
//! the usual one.

use super::LumapApp;
use crate::settings::{TextSize, WindowSize};
use eframe::egui;
use lumap_session::displays::MonitorInfo;
use std::time::{Duration, Instant};

/// The window's size the first time, in points.
pub const FIRST: [f32; 2] = [1280.0, 760.0];
/// The smallest it can be made, in points, on a display with room for that.
pub const SMALLEST: [f32; 2] = [640.0, 400.0];
/// What the taskbar takes of a display's height, in points.
const TASKBAR: f64 = 48.0;
/// What the window's title bar adds to its height, in points.
const TITLE_BAR: f64 = 32.0;
/// A size is remembered once it has been left alone for this long.
const SETTLED: Duration = Duration::from_secs(1);

/// How to open the window, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opening {
    /// The size of its inside.
    pub size: [u32; 2],
    /// Its top left corner, title bar included.
    pub at: [i32; 2],
    /// Fill the display: it was left so, or its size does not fit there.
    pub maximised: bool,
    /// The smallest its inside can be made there.
    pub least: [u32; 2],
}

/// The smallest the window can be made on a display of `points`, when the editor's text is
/// `zoom` times its usual size: a display with less room than [`SMALLEST`] takes a smaller one,
/// or a maximised window would hang over its edge.
fn smallest(points: [f64; 2], zoom: f64) -> [f64; 2] {
    let room = room(points, zoom);
    [0, 1].map(|i| f64::from(SMALLEST[i]).min(room[i].max(200.0)))
}

/// What a display of `points` leaves for the inside of a window.
fn room(points: [f64; 2], zoom: f64) -> [f64; 2] {
    [points[0], points[1] - (TASKBAR + TITLE_BAR) / zoom]
}

/// How to open the window on `display`, given the size it was last given there or elsewhere.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // sizes and places on a screen
pub fn opening(last: Option<WindowSize>, display: &MonitorInfo) -> Opening {
    let scale = if display.scale > 0.0 {
        display.scale
    } else {
        1.0
    };
    let wanted = last.map_or([f64::from(FIRST[0]), f64::from(FIRST[1])], |l| {
        [f64::from(l.width), f64::from(l.height)]
    });
    let points = [display.width, display.height].map(|side| f64::from(side) / scale);
    let room = room(points, 1.0);
    let least = smallest(points, 1.0);
    let wanted = [0, 1].map(|i| wanted[i].max(least[i]));
    let fits = wanted[0] <= room[0] && wanted[1] <= room[1];
    let size = [0, 1].map(|i| wanted[i].min(room[i]).max(least[i]));
    let at = [0, 1].map(|i| (room[i] - size[i]).max(0.0) / 2.0 * scale);
    Opening {
        size: size.map(|s| (s * scale).round() as u32),
        at: [
            display.x + at[0].round() as i32,
            display.y + at[1].round() as i32,
        ],
        maximised: !fits || last.is_some_and(|l| l.maximised),
        least: least.map(|s| (s * scale).round() as u32),
    }
}

/// Opens the main window of `cc` whole on the display it is on, at the size it was last given.
pub fn fit(cc: &eframe::CreationContext<'_>, last: Option<WindowSize>) {
    let Some(window) = cc.winit_window() else {
        return;
    };
    let Some(display) = window
        .current_monitor()
        .or_else(|| window.primary_monitor())
    else {
        return;
    };
    let open = opening(
        last,
        &MonitorInfo {
            name: String::new(),
            x: display.position().x,
            y: display.position().y,
            width: display.size().width,
            height: display.size().height,
            scale: display.scale_factor(),
        },
    );
    log::info!("the editor's window opens as {open:?}");
    // Before it is maximised: Windows never makes a window smaller than this, maximised or not.
    window.set_min_inner_size(Some(winit::dpi::PhysicalSize::new(
        open.least[0],
        open.least[1],
    )));
    let _ = window.request_inner_size(winit::dpi::PhysicalSize::new(open.size[0], open.size[1]));
    window.set_outer_position(winit::dpi::PhysicalPosition::new(open.at[0], open.at[1]));
    if open.maximised {
        cc.egui_ctx
            .send_viewport_cmd(egui::ViewportCommand::Maximized(true));
    }
}

/// Watches the window's size, to remember the one it was last given.
#[derive(Debug, Default)]
pub struct SizeWatch {
    /// The size it has now, and since when.
    now: Option<(WindowSize, Instant)>,
    /// The text size the windows were last given.
    text: TextSize,
    /// How much larger the text was in the last frame.
    zoom: f32,
    /// The smallest size the window was last given, in pixels.
    least: [u32; 2],
}

/// A size in whole pixels.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a window's size
fn whole(size: [f64; 2]) -> [u32; 2] {
    size.map(|s| s.round() as u32)
}

impl SizeWatch {
    /// The window is `size` at `now`. True once it has stayed so for a moment.
    pub fn settled(&mut self, size: WindowSize, now: Instant) -> bool {
        match self.now {
            Some((was, since)) if was == size => now.saturating_duration_since(since) >= SETTLED,
            _ => {
                self.now = Some((size, now));
                false
            }
        }
    }
}

/// The main window's size in points of its display, unless it is minimised or full screen. A
/// maximised window keeps the size it goes back to from `last`.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a window's size
fn size_now(ctx: &egui::Context, last: Option<WindowSize>) -> Option<WindowSize> {
    let zoom = ctx.zoom_factor();
    ctx.input(|i| {
        let v = i.viewport();
        let aside = v.minimized == Some(true) || v.fullscreen == Some(true);
        let inside = v.inner_rect.filter(|_| !aside)?.size() * zoom;
        let last = last.unwrap_or(WindowSize {
            width: FIRST[0] as u32,
            height: FIRST[1] as u32,
            maximised: false,
        });
        Some(if v.maximized == Some(true) {
            WindowSize {
                maximised: true,
                ..last
            }
        } else {
            WindowSize {
                width: inside.x.round() as u32,
                height: inside.y.round() as u32,
                maximised: false,
            }
        })
    })
}

impl LumapApp {
    /// Makes the editor's text the size the settings say, and keeps the room the panels need in
    /// points, which are larger then: as much of it as the window's display has.
    #[allow(clippy::cast_possible_truncation)] // a window's size
    pub(super) fn size_the_text(&mut self, ctx: &egui::Context) {
        let size = self.settings.text_size;
        if self.window_size.text != size {
            self.window_size.text = size;
            ctx.set_zoom_factor(size.zoom());
        }
        // The new text size counts from the next frame on, and the display's size in points
        // follows a frame after that: told sooner, the window could be made wider than it.
        let zoom = ctx.zoom_factor();
        if (self.window_size.zoom - zoom).abs() > f32::EPSILON {
            self.window_size.zoom = zoom;
            ctx.request_repaint();
            return;
        }
        let display = ctx.input(|i| i.viewport().monitor_size);
        let least = display.map_or(SMALLEST.map(f64::from), |d| {
            smallest([d.x, d.y].map(f64::from), f64::from(zoom))
        });
        // In pixels, which are other ones on a display scaled otherwise.
        let now = whole(least.map(|side| side * f64::from(ctx.pixels_per_point())));
        if self.window_size.least != now {
            self.window_size.least = now;
            let [width, height] = least.map(|side| side as f32);
            let size = egui::vec2(width, height);
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(size));
        }
    }

    /// Remembers the size the window was given, once it is left alone, or at once when it is
    /// `closing`.
    pub(super) fn remember_window_size(
        &mut self,
        ctx: &egui::Context,
        now: Instant,
        closing: bool,
    ) {
        let last = self.settings.window;
        let Some(size) = size_now(ctx, last).filter(|s| Some(*s) != last) else {
            return;
        };
        if self.window_size.settled(size, now) || closing {
            self.settings.window = Some(size);
            self.settings.save();
        } else {
            ctx.request_repaint_after(SETTLED);
        }
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)] // whole points
mod tests {
    use super::*;

    fn display(width: u32, height: u32, scale: f64) -> MonitorInfo {
        MonitorInfo {
            name: "Display".into(),
            x: 0,
            y: 0,
            width,
            height,
            scale,
        }
    }

    /// The window's bottom edge and right edge on `d`, title bar included, in points.
    #[allow(clippy::cast_precision_loss)]
    fn far_corner(o: &Opening, d: &MonitorInfo) -> [f64; 2] {
        [
            (f64::from(o.at[0] - d.x) + f64::from(o.size[0])) / d.scale,
            (f64::from(o.at[1] - d.y) + f64::from(o.size[1])) / d.scale + TITLE_BAR,
        ]
    }

    #[test]
    fn the_first_window_is_whole_above_the_taskbar_at_125_and_at_100_percent() {
        let mut beside = display(1920, 1080, 1.0);
        beside.x = 1920;
        for d in [display(1920, 1080, 1.25), beside] {
            let o = opening(None, &d);
            assert!(!o.maximised, "{o:?} on {d:?}");
            assert_eq!(
                o.size.map(|s| (f64::from(s) / d.scale).round()),
                FIRST.map(f64::from)
            );
            assert!(o.at[0] >= d.x && o.at[1] >= d.y, "{o:?} on {d:?}");
            let [right, bottom] = far_corner(&o, &d);
            assert!(right <= f64::from(d.width) / d.scale);
            assert!(
                bottom <= f64::from(d.height) / d.scale - TASKBAR,
                "{bottom}"
            );
        }
    }

    #[test]
    fn a_window_too_large_for_its_display_opens_maximised() {
        // At 150 % there are 1280x720 points, and at 125 % on a small laptop fewer.
        for d in [display(1920, 1080, 1.5), display(1366, 768, 1.25)] {
            let o = opening(None, &d);
            assert!(o.maximised, "{o:?} on {d:?}");
            // Made smaller again it is whole, as far as it can be made small.
            assert!(o.size[0] <= d.width, "{o:?} on {d:?}");
        }
        // Given a large size on another display, it does not hang over the edge of this one.
        let last = WindowSize {
            width: 1800,
            height: 900,
            maximised: false,
        };
        assert!(opening(Some(last), &display(1920, 1080, 1.25)).maximised);
        assert!(!opening(Some(last), &display(1920, 1080, 1.0)).maximised);
    }

    #[test]
    fn a_small_laptop_never_gets_a_window_larger_than_its_display() {
        // 910x512 points at 150 %, with room for the smallest window under its title bar.
        let d = display(1366, 768, 1.5);
        let o = opening(None, &d);
        assert!(o.maximised, "{o:?}");
        assert_eq!(o.least, [960, 600]);
        assert!(far_corner(&o, &d)[1] <= 512.0 - TASKBAR, "{o:?}");
        // 683x384 points at 200 %: less than the smallest window, which gives way.
        let d = display(1366, 768, 2.0);
        let o = opening(None, &d);
        assert!(o.maximised, "{o:?}");
        assert_eq!(o.least, [1280, 608]);
        let [right, bottom] = far_corner(&o, &d);
        assert!(right <= 683.0 && bottom <= 384.0 - TASKBAR, "{o:?}");
        // Larger text needs more of a display, and gets what there is.
        assert_eq!(smallest([1920.0, 1080.0], 1.0), [640.0, 400.0]);
        let large = smallest([683.0 / 1.3, 384.0 / 1.3], 1.3);
        assert!((large[0] - 683.0 / 1.3).abs() < 1e-9 && (large[1] - 304.0 / 1.3).abs() < 1e-9);
    }

    #[test]
    fn it_opens_at_the_size_it_was_last_given() {
        let last = WindowSize {
            width: 1000,
            height: 600,
            maximised: false,
        };
        let d = display(1920, 1080, 1.25);
        let o = opening(Some(last), &d);
        assert_eq!((o.size, o.maximised), ([1250, 750], false));
        let full = opening(
            Some(WindowSize {
                maximised: true,
                ..last
            }),
            &d,
        );
        assert_eq!((full.size, full.maximised), ([1250, 750], true));
        // A size nobody could have given it is made one that can be used.
        let tiny = WindowSize {
            width: 3,
            height: 0,
            maximised: false,
        };
        assert_eq!(opening(Some(tiny), &d).size, [800, 500]);
    }

    #[test]
    fn a_size_is_settled_when_it_is_left_alone() {
        let t = Instant::now();
        let size = |width| WindowSize {
            width,
            height: 700,
            maximised: false,
        };
        let mut watch = SizeWatch::default();
        assert!(!watch.settled(size(1000), t));
        assert!(
            !watch.settled(size(1100), t + SETTLED),
            "still being dragged"
        );
        assert!(!watch.settled(size(1100), t + SETTLED + SETTLED / 2));
        assert!(watch.settled(size(1100), t + SETTLED * 2));
    }
}
