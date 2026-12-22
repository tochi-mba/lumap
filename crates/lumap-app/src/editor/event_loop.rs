//! The editor's event loop: eframe's own, with one thing put right on the way in.
//!
//! Windows tells a window that the pointer has left it, and when the pointer comes back it
//! tells the windowing library, which passes a movement on only when the place is a new one. A
//! pointer that comes back to the very pixel it left from (a script clicking one button twice,
//! a touch pad tap after another app took the pointer away and put it back) has entered
//! without having moved. egui forgot where the pointer was when it left, and drops every click
//! until it moves again: the button under it looks dead. So the last place is kept here for
//! each window, and said again before a click or a scroll that would otherwise be lost.

use crate::watchdog::Heartbeat;
use eframe::egui_wgpu::WgpuSetup;
use eframe::UserEvent;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::Hash;
use std::rc::Rc;
use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::WindowId;

/// Where the pointer was last seen in each window, in that window's physical pixels.
#[derive(Debug)]
pub struct PointerMemory<W> {
    windows: HashMap<W, Seen>,
}

#[derive(Debug, Clone, Copy)]
struct Seen {
    at: PhysicalPosition<f64>,
    /// It has left since, and nothing has said where it is now.
    gone: bool,
}

impl<W> Default for PointerMemory<W> {
    fn default() -> Self {
        Self {
            windows: HashMap::new(),
        }
    }
}

impl<W: Eq + Hash> PointerMemory<W> {
    /// The pointer moved to `at` in `window`.
    pub fn moved(&mut self, window: W, at: PhysicalPosition<f64>) {
        self.windows.insert(window, Seen { at, gone: false });
    }

    /// The pointer left `window`.
    pub fn left(&mut self, window: &W) {
        if let Some(seen) = self.windows.get_mut(window) {
            seen.gone = true;
        }
    }

    /// A button or the wheel was used in `window`: where the pointer must be said to be first,
    /// when it came back without a movement being told.
    pub fn used(&mut self, window: &W) -> Option<PhysicalPosition<f64>> {
        let seen = self.windows.get_mut(window)?;
        std::mem::take(&mut seen.gone).then_some(seen.at)
    }

    /// `window` is gone.
    pub fn closed(&mut self, window: &W) {
        self.windows.remove(window);
    }
}

/// What the app and its loop tell each other.
#[derive(Debug)]
pub struct Told {
    /// Names what a frame that hangs is stuck in. The app leaves it at showing the picture
    /// when its part of a frame is over; the loop clears it once that is done.
    pub heartbeat: Heartbeat,
    /// The app leaves this frame to be closed, as somebody asked.
    pub closing: Rc<Cell<bool>>,
}

/// eframe's handler, told where the pointer is before a click it would drop.
struct Loop<'a> {
    inner: eframe::EframeWinitApplication<'a>,
    pointer: PointerMemory<WindowId>,
    told: Rc<RefCell<Option<Told>>>,
}

impl Loop<'_> {
    /// Whatever was asked of the app is done: it rests.
    fn rests(&self) {
        if let Some(told) = self.told.borrow().as_ref() {
            told.heartbeat.doing("");
        }
    }

    /// The movement to pass on before `event`, if it needs one.
    fn missing_move(&mut self, window: WindowId, event: &WindowEvent) -> Option<WindowEvent> {
        let used = |pointer: &mut PointerMemory<WindowId>, device_id: DeviceId| {
            pointer
                .used(&window)
                .map(|position| WindowEvent::CursorMoved {
                    device_id,
                    position,
                })
        };
        match event {
            WindowEvent::CursorMoved { position, .. } => self.pointer.moved(window, *position),
            WindowEvent::CursorLeft { .. } => self.pointer.left(&window),
            WindowEvent::Destroyed => self.pointer.closed(&window),
            WindowEvent::MouseInput { device_id, .. }
            | WindowEvent::MouseWheel { device_id, .. } => {
                return used(&mut self.pointer, *device_id);
            }
            _ => {}
        }
        None
    }
}

impl ApplicationHandler<UserEvent> for Loop<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.inner.resumed(event_loop);
        self.rests();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, window: WindowId, event: WindowEvent) {
        if let Some(moved) = self.missing_move(window, &event) {
            log::debug!("the pointer came back without moving: its place is said again");
            self.inner.window_event(event_loop, window, moved);
        }
        self.inner.window_event(event_loop, window, event);
        self.rests();
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        self.inner.new_events(event_loop, cause);
        self.rests();
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        self.inner.user_event(event_loop, event);
        self.rests();
    }

    fn device_event(&mut self, event_loop: &ActiveEventLoop, device: DeviceId, event: DeviceEvent) {
        self.inner.device_event(event_loop, device, event);
        self.rests();
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.inner.about_to_wait(event_loop);
        self.rests();
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        self.inner.suspended(event_loop);
        self.rests();
    }

    fn exiting(&mut self, event_loop: &ActiveEventLoop) {
        self.inner.exiting(event_loop);
    }

    fn memory_warning(&mut self, event_loop: &ActiveEventLoop) {
        self.inner.memory_warning(event_loop);
    }
}

/// How long closing lumap waits for the phones' file to be written.
const PHONE_WRITES_AT_CLOSE: std::time::Duration = std::time::Duration::from_secs(2);
/// How long it waits for a camera to get its own settings back from a scan that still ran. What
/// takes longer is done when lumap next starts.
const CAMERA_BACK_AT_CLOSE: std::time::Duration = std::time::Duration::from_secs(3);

/// What is finished once the app and its windows are gone, however it was closed: nobody waits
/// for a window that does not answer.
pub(super) fn finish_after_the_app() {
    // A phone removed (or allowed) a moment before closing is written before lumap goes.
    if !lumap_session::state::Editor::finish_phone_writes(PHONE_WRITES_AT_CLOSE) {
        log::warn!("phones: closing before the list of phones was saved");
    }
    // The scan went with the app, which is when it hands the camera back.
    if !lumap_session::camera::keep::finish(CAMERA_BACK_AT_CLOSE) {
        log::warn!("a camera has not got its own settings back; the next start does that");
    }
}

/// `options` whose graphics device can also time a pass, where the adapter has the clock for it
/// (see `lumap_render::gpu::optional_features`); on any other it asks for what it did before.
fn with_the_card_s_clock(mut options: eframe::NativeOptions) -> eframe::NativeOptions {
    if let WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
        let before = Arc::clone(&setup.device_descriptor);
        setup.device_descriptor = Arc::new(move |adapter: &wgpu::Adapter| {
            let mut asked = (*before)(adapter);
            asked.required_features |= lumap_render::gpu::optional_features(adapter);
            asked
        });
    }
    options
}

/// Runs the app `create` makes in a window of its own until it closes.
pub fn run(
    options: eframe::NativeOptions,
    told: &Rc<RefCell<Option<Told>>>,
    create: eframe::AppCreator<'_>,
) -> anyhow::Result<()> {
    let event_loop = EventLoop::<UserEvent>::with_user_event().build()?;
    // eframe keeps its result to itself when the loop is not its own: what the app's making
    // came to is noted here, so a window that never opened is still an error.
    let made: Rc<RefCell<Option<Result<(), String>>>> = Rc::default();
    let note = Rc::clone(&made);
    let create: eframe::AppCreator<'_> = Box::new(move |cc| {
        let app = create(cc);
        *note.borrow_mut() = Some(match &app {
            Ok(_) => Ok(()),
            Err(e) => Err(e.to_string()),
        });
        app
    });
    let mut app = Loop {
        inner: eframe::create_native("lumap", with_the_card_s_clock(options), create, &event_loop),
        pointer: PointerMemory::default(),
        told: Rc::clone(told),
    };
    let ran = event_loop.run_app(&mut app);
    drop(app);
    finish_after_the_app();
    ran?;
    let made = made.borrow_mut().take();
    let asked = told.borrow().as_ref().is_some_and(|t| t.closing.get());
    how_it_ended(made, asked).map_err(|why| {
        log::error!("{why}");
        anyhow::anyhow!(why)
    })
}

/// What the end of the loop means: `made` is what the app's making came to, `asked` whether
/// its last frame left it to be closed. Any other end is an error, so whatever starts lumap
/// again by its exit code does.
fn how_it_ended(made: Option<Result<(), String>>, asked: bool) -> Result<(), String> {
    match made {
        Some(Ok(())) if asked => Ok(()),
        Some(Ok(())) => Err("lumap lost its window and had to stop; the log says why".into()),
        Some(Err(e)) => Err(e),
        None => Err("lumap's window could not be opened; the log says why".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_after_the_pointer_came_back_to_the_same_pixel_says_where_it_is() {
        // The laptop at 125 % (physical pixels, as the windowing library gives them) and the
        // projector at 100 %, each with a place of its own.
        let (editor, projector) = ("editor", "projector");
        let mut p = PointerMemory::default();
        let button = PhysicalPosition::new(1262.0, 431.0);
        p.moved(editor, button);
        assert_eq!(p.used(&editor), None, "it is there: nothing to say");
        // Away, and back to the same pixel: no movement is told, so the click must say it.
        p.left(&editor);
        p.moved(projector, PhysicalPosition::new(400.0, 300.0));
        assert_eq!(p.used(&editor), Some(button));
        assert_eq!(p.used(&editor), None, "said once, until it leaves again");
        assert_eq!(p.used(&projector), None);
        // Back somewhere else: the movement told that already.
        p.left(&editor);
        p.moved(editor, PhysicalPosition::new(10.0, 10.0));
        assert_eq!(p.used(&editor), None);
    }

    #[test]
    #[allow(clippy::unwrap_used, clippy::print_stderr)]
    fn the_window_s_device_is_asked_only_for_what_its_adapter_has() {
        let ctx = match lumap_render::gpu::GpuContext::headless() {
            Ok(ctx) => ctx,
            Err(e) => {
                let require =
                    std::env::var("LUMAP_REQUIRE_GPU").is_ok_and(|v| !v.trim().is_empty());
                assert!(!require, "LUMAP_REQUIRE_GPU is set but: {e}");
                eprintln!("skipping the window's device: {e}");
                return;
            }
        };
        let describe = |options: &eframe::NativeOptions| {
            let WgpuSetup::CreateNew(setup) = &options.wgpu_options.wgpu_setup else {
                panic!("eframe makes the device");
            };
            (*setup.device_descriptor)(&ctx.adapter)
        };
        let before = describe(&eframe::NativeOptions::default());
        let asked = describe(&with_the_card_s_clock(eframe::NativeOptions::default()));
        let clock = wgpu::Features::TIMESTAMP_QUERY;
        assert_eq!(
            asked.required_features.contains(clock),
            ctx.adapter.features().contains(clock)
        );
        assert_eq!(
            asked.required_features - clock,
            before.required_features - clock,
            "nothing else is asked for"
        );
        assert_eq!(asked.required_limits, before.required_limits);
    }

    #[test]
    fn only_a_close_somebody_asked_for_ends_well() {
        assert_eq!(how_it_ended(Some(Ok(())), true), Ok(()));
        let lost = how_it_ended(Some(Ok(())), false);
        assert!(lost.is_err_and(|why| why.contains("lost its window")));
        for asked in [true, false] {
            assert_eq!(
                how_it_ended(Some(Err("no card".into())), asked),
                Err("no card".into())
            );
            assert!(how_it_ended(None, asked).is_err());
        }
    }

    #[test]
    fn a_window_the_pointer_was_never_in_says_nothing() {
        let mut p = PointerMemory::default();
        p.left(&1);
        assert_eq!(p.used(&1), None);
        p.moved(1, PhysicalPosition::new(5.0, 5.0));
        p.left(&1);
        p.closed(&1);
        assert_eq!(p.used(&1), None);
    }
}
