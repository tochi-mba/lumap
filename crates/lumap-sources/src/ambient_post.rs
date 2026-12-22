//! The style pack and room light laid over the ambient widget families after they draw.
//!
//! Which families take which, and a memo so a source that hands back the same frame (most
//! widgets redraw once a second) gets back the same restyled `Arc` too: the GPU renderer only
//! re-uploads a source's texture when its frame `Arc` changes, so restyling an unchanged frame
//! afresh every poll would upload every widget every frame.

use crate::room_light::LightAdaptation;
use crate::{style_pack, Frame};
use lumap_core::project::{SourceKind, WidgetKind};
use lumap_core::style_pack::PackStyle;
use std::sync::Arc;

/// True for the families a style pack recolours. A photo frame keeps its photo's colours and a
/// now-playing panel that shows album art keeps the art's.
#[must_use]
pub fn restyled(kind: &SourceKind) -> bool {
    match kind {
        SourceKind::Clock { .. }
        | SourceKind::Notifications { .. }
        | SourceKind::NoticeGlow { .. }
        | SourceKind::DeviceStatus(_) => true,
        SourceKind::NowPlaying(np) => !np.show_art,
        SourceKind::Widget(cfg) => cfg.kind != WidgetKind::PhotoFrame,
        _ => false,
    }
}

/// True for the families the room light adapts here. A clock adapts itself as it draws.
#[must_use]
pub fn adapted(kind: &SourceKind) -> bool {
    matches!(
        kind,
        SourceKind::Notifications { .. }
            | SourceKind::NoticeGlow { .. }
            | SourceKind::DeviceStatus(_)
            | SourceKind::NowPlaying(_)
            | SourceKind::Widget(_)
    )
}

/// True for content the room light changes at all: the families above, and a clock. A photo, a
/// film or a pattern looks the same in any light, so a kept picture of one stays good.
#[must_use]
pub fn changes_with_the_light(kind: &SourceKind) -> bool {
    adapted(kind) || matches!(kind, SourceKind::Clock { .. })
}

/// What one source's last restyle was made from, and what it made.
pub struct PostMemo {
    raw: Arc<Frame>,
    pack: Option<PackStyle>,
    light: Option<LightAdaptation>,
    tick: i64,
    out: Arc<Frame>,
}

/// The shimmer of a pack moves with time; a pack without shimmer looks the same at any time.
/// Shimmer is redrawn at most thirty times a second.
#[allow(clippy::cast_possible_truncation)]
fn tick(pack: Option<&PackStyle>, time: f64) -> i64 {
    match pack {
        Some(p) if p.shimmer_amp > 0.0 => (time * 30.0).floor() as i64,
        _ => 0,
    }
}

/// `raw` with the style `pack` and room `light` that apply to `kind` laid over it, reusing the
/// last result while nothing it was made from has changed. Returns `raw` itself when neither
/// applies.
pub fn post_process(
    kind: Option<&SourceKind>,
    raw: Arc<Frame>,
    pack: Option<&PackStyle>,
    light: Option<LightAdaptation>,
    time: f64,
    memo: &mut Option<PostMemo>,
) -> Arc<Frame> {
    let pack = pack.filter(|_| kind.is_some_and(restyled));
    let light = light.filter(|_| kind.is_some_and(adapted));
    if pack.is_none() && light.is_none() {
        *memo = None;
        return raw;
    }
    let tick = tick(pack, time);
    if let Some(m) = memo.as_ref() {
        if Arc::ptr_eq(&m.raw, &raw)
            && m.pack.as_ref() == pack
            && m.light == light
            && m.tick == tick
        {
            return Arc::clone(&m.out);
        }
    }
    let mut frame = (*raw).clone();
    if let Some(p) = pack {
        style_pack::apply_pack_to_frame(&mut frame, p, time);
    }
    if let Some(l) = light {
        l.apply_to_frame(&mut frame);
    }
    let out = Arc::new(frame);
    *memo = Some(PostMemo {
        raw,
        pack: pack.copied(),
        light,
        tick,
        out: Arc::clone(&out),
    });
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::{DeviceStatus, WidgetConfig};
    use lumap_core::style_pack::StylePack;

    fn lit_frame() -> Arc<Frame> {
        Arc::new(Frame::from_fn(4, 4, |x, _| {
            if x < 2 {
                [0, 0, 0, 0]
            } else {
                [230, 235, 250, 255]
            }
        }))
    }

    #[test]
    fn an_unchanged_frame_keeps_its_restyled_arc() {
        let kind = SourceKind::DeviceStatus(DeviceStatus::default());
        let pack = PackStyle::resolve(StylePack::Minimal, None);
        let raw = lit_frame();
        let mut memo = None;
        let a = post_process(
            Some(&kind),
            Arc::clone(&raw),
            Some(&pack),
            None,
            1.0,
            &mut memo,
        );
        let b = post_process(
            Some(&kind),
            Arc::clone(&raw),
            Some(&pack),
            None,
            1.5,
            &mut memo,
        );
        assert!(!Arc::ptr_eq(&a, &raw), "the pack restyled the frame");
        assert!(Arc::ptr_eq(&a, &b), "an unchanged frame was restyled again");
        // A new frame, a new pack or a new room light makes a new one.
        let c = post_process(Some(&kind), lit_frame(), Some(&pack), None, 1.5, &mut memo);
        assert!(!Arc::ptr_eq(&b, &c));
        let neon = PackStyle::resolve(StylePack::Gallery, None);
        let raw = lit_frame();
        let d = post_process(
            Some(&kind),
            Arc::clone(&raw),
            Some(&neon),
            None,
            1.5,
            &mut memo,
        );
        let light = Some(LightAdaptation::for_luma(0.9));
        let e = post_process(
            Some(&kind),
            Arc::clone(&raw),
            Some(&neon),
            light,
            1.5,
            &mut memo,
        );
        assert!(!Arc::ptr_eq(&d, &e));
    }

    #[test]
    fn nothing_to_lay_over_hands_back_the_same_frame() {
        let raw = lit_frame();
        let mut memo = None;
        let kind = SourceKind::Widget(WidgetConfig::preset(WidgetKind::PhotoFrame));
        let pack = PackStyle::resolve(StylePack::Neon, None);
        let out = post_process(
            Some(&kind),
            Arc::clone(&raw),
            Some(&pack),
            None,
            0.0,
            &mut memo,
        );
        assert!(
            Arc::ptr_eq(&out, &raw),
            "a photo frame keeps its photo's colours"
        );
        let out = post_process(None, Arc::clone(&raw), Some(&pack), None, 0.0, &mut memo);
        assert!(Arc::ptr_eq(&out, &raw));
        let quote = SourceKind::Widget(WidgetConfig::preset(WidgetKind::QuoteOfDay));
        assert!(restyled(&quote) && adapted(&quote));
    }

    #[test]
    fn a_source_set_keeps_an_unchanged_restyled_widget_frame() {
        use crate::live_input::camera::{CameraBackend, FakeCamera};
        let mut p = lumap_core::project::Project::default();
        p.sources.push(lumap_core::project::Source {
            id: "w".into(),
            kind: SourceKind::Widget(WidgetConfig::preset(WidgetKind::TimerPomodoro)),
        });
        let cam: Arc<dyn CameraBackend> =
            Arc::new(FakeCamera::solid("fake", 16, 16, [0, 0, 0, 255]));
        let (mut set, errs) = crate::SourceSet::open_with(&p, std::path::Path::new("."), &cam);
        assert!(errs.is_empty(), "{errs:?}");
        let minimal = PackStyle::resolve(StylePack::Minimal, None);
        set.set_style_pack(Some(minimal), std::collections::HashMap::new());
        set.set_room_light(Some(LightAdaptation::for_luma(0.9)));
        set.poll_at(1.0);
        let first = Arc::clone(set.frame("w").unwrap());
        // The widget redraws once a second: asked again within it, nothing changed.
        set.poll_one("w");
        assert!(Arc::ptr_eq(&first, set.frame("w").unwrap()));
    }

    #[test]
    fn shimmer_redraws_with_time_but_a_still_pack_does_not() {
        let kind = SourceKind::DeviceStatus(DeviceStatus::default());
        let neon = PackStyle::resolve(StylePack::Neon, None);
        assert!(neon.shimmer_amp > 0.0);
        let raw = lit_frame();
        let mut memo = None;
        let a = post_process(
            Some(&kind),
            Arc::clone(&raw),
            Some(&neon),
            None,
            1.0,
            &mut memo,
        );
        let b = post_process(
            Some(&kind),
            Arc::clone(&raw),
            Some(&neon),
            None,
            1.01,
            &mut memo,
        );
        let c = post_process(
            Some(&kind),
            Arc::clone(&raw),
            Some(&neon),
            None,
            1.2,
            &mut memo,
        );
        assert!(Arc::ptr_eq(&a, &b), "the same thirtieth of a second");
        assert!(!Arc::ptr_eq(&b, &c), "shimmer moved on");
    }
}
