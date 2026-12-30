//! Regression tests covering end-to-end live-sync pixel diffs across clocks, library lights,
//! notifications, widgets, generators, pets, and ambient zone shaping.

use crate::banner::{BannerSource, Look as BannerCfg};
use crate::generator::{GeneratorSource, LookPicture};
use crate::live_input::notices::Notice;
use crate::live_input::now_playing::{Direct, FakeMedia, MediaReading, Track};
use crate::live_input::telemetry::{FakeTelemetry, Reading};
use crate::solid_soft::SoftSolidSource;
use crate::source_set::core::SourceCore;
use crate::timepiece::{ClockSource, FixedClock, Look as ClockLook};
use crate::widget::{render_widget_frame, WidgetSource, WidgetTime};
use crate::{AudioPulse, Frame, FrameSource, ShownPlace};
use lumap_core::ambient::zones::Zone;
use lumap_core::lamps::{LightSettings, LightShape};
use lumap_core::pet::{PetConfig, PetLook};
use lumap_core::project::{
    BannerLook, BannerStyle, ClockFace, GeneratorKind, Piece, Project, Source, SourceKind,
    WidgetConfig, WidgetKind, WidgetStyle,
};
use std::collections::HashMap;
use std::sync::Arc;

fn pixel_diff(a: &Frame, b: &Frame) -> usize {
    if (a.width, a.height) != (b.width, b.height) {
        return usize::MAX;
    }
    a.rgba
        .chunks_exact(4)
        .zip(b.rgba.chunks_exact(4))
        .filter(|(pa, pb)| pa != pb)
        .count()
}

#[test]
fn clock_glow_changes_pixels_on_all_eight_faces_when_placed_and_wide_widens() {
    let place = ShownPlace {
        aspect: 1.0,
        short: 288.0,
    };
    let noon = 12.0 * 3600.0 + 15.0 * 60.0 + 30.0;
    for face in ClockFace::ALL {
        let base_look = ClockLook {
            face,
            seconds: true,
            hours24: true,
            color: [1.0, 0.85, 0.55, 1.0],
            glow: 0.0,
            wide: false,
        };
        let mut src = ClockSource::new(base_look, Box::new(FixedClock(noon)));
        src.set_shown_place(Some(place));
        let off = src.frame(0.0).unwrap();

        src.configure(&SourceKind::Clock {
            face,
            seconds: true,
            hours24: true,
            color: [1.0, 0.85, 0.55, 1.0],
            glow: 1.0,
            wide: false,
        });
        let on = src.frame(0.0).unwrap();
        assert!(
            pixel_diff(&off, &on) > 0,
            "{face:?} placed glow 0.0 -> 1.0 changed no pixels"
        );

        if face.can_go_wide() {
            src.configure(&SourceKind::Clock {
                face,
                seconds: true,
                hours24: true,
                color: [1.0, 0.85, 0.55, 1.0],
                glow: 0.0,
                wide: true,
            });
            let wide = src.frame(0.0).unwrap();
            assert!(
                wide.width > wide.height * 2,
                "{face:?} wide=true stayed {}x{}",
                wide.width,
                wide.height
            );
            assert_ne!((wide.width, wide.height), (off.width, off.height));
        }
    }
}

#[test]
fn library_lights_report_live_when_animated_and_sync_one_updates_static_cache() {
    for shape in [
        LightShape::CandleGlow,
        LightShape::Lamplight,
        LightShape::TableLamp,
        LightShape::SoftWash,
    ] {
        let mut project = Project::default();
        project.sources.push(Source {
            id: "lamp".into(),
            kind: SourceKind::Solid { color: [1.0; 4] },
        });
        LightSettings {
            shape,
            warmth_k: 2700.0,
            ..LightSettings::default()
        }
        .write(&mut project, "lamp");
        let mut src = SoftSolidSource::new("lamp".into(), [1.0; 4]);
        src.configure_project(&project);
        assert!(src.is_live(), "{shape:?} must report is_live()");
    }

    // Static PictureLight: editing project extra updates cached frame via SourceCore::sync_one.
    let mut project = Project::default();
    project.sources.push(Source {
        id: "pic".into(),
        kind: SourceKind::Solid { color: [1.0; 4] },
    });
    LightSettings {
        shape: LightShape::PictureLight,
        warmth_k: 2200.0,
        brightness: 0.6,
        ..LightSettings::default()
    }
    .write(&mut project, "pic");
    let mut src: Box<dyn FrameSource> = Box::new(SoftSolidSource::new("pic".into(), [1.0; 4]));
    let mut opened = HashMap::new();
    let mut cache = HashMap::new();
    SourceCore::sync_one("pic", &mut src, &project, &mut opened, &mut cache, 0.0);
    let before = cache.get("pic").unwrap().clone();

    LightSettings {
        shape: LightShape::PictureLight,
        warmth_k: 6000.0,
        brightness: 0.9,
        ..LightSettings::default()
    }
    .write(&mut project, "pic");
    SourceCore::sync_one("pic", &mut src, &project, &mut opened, &mut cache, 0.0);
    let after = cache.get("pic").unwrap().clone();
    assert!(
        pixel_diff(&before, &after) > 0,
        "sync_one must re-render static PictureLight after project extra edit"
    );
}

#[test]
fn notifications_mid_scroll_edit_immediately_updates_rendered_strip() {
    let base = BannerCfg {
        speed: 2.5,
        color: [1.0, 1.0, 1.0, 1.0],
        passes: 2,
        wide: 4.0,
        images: true,
        image_peak: lumap_core::project::NOTICE_IMAGE_PEAK,
        picture: lumap_core::project::PictureFrame::default(),
        banner: BannerLook {
            style: BannerStyle::Rich,
            ..BannerLook::default()
        },
    };
    let mut src = BannerSource::new(base);
    src.show_next(Notice {
        seq: 1,
        app: "Chat".into(),
        title: "Hello".into(),
        body: "Live edit test".into(),
        picture: None,
    });
    let _ = src.frame(0.0);
    let f1 = src.frame(0.8).unwrap();

    src.configure(&SourceKind::Notifications {
        speed: base.speed,
        color: [0.2, 0.9, 1.0, 1.0],
        passes: 1,
        wide: base.wide,
        images: base.images,
        image_peak: base.image_peak,
        picture: base.picture,
        banner: BannerLook {
            style: BannerStyle::Plain,
            ..base.banner
        },
    });
    let f2 = src.frame(0.8).unwrap();
    assert!(
        pixel_diff(&f1, &f2) > 0,
        "mid-scroll banner configure must re-lay out immediately"
    );
}

#[test]
fn widget_alpha_editorial_empty_title_wide_placed_radial_media_and_habit_text() {
    let time = WidgetTime::sample();
    let font = crate::banner::font();

    // 1. Alpha scaling via color[3].
    let mut cfg = WidgetConfig::preset(WidgetKind::MessageBoard);
    cfg.text = "Visible".into();
    cfg.color = [1.0, 0.7, 0.3, 1.0];
    let full = render_widget_frame(&cfg, 320, 200, &time, None, font.as_ref());
    cfg.color[3] = 0.5;
    let half = render_widget_frame(&cfg, 320, 200, &time, None, font.as_ref());
    cfg.color[3] = 0.0;
    let zero = render_widget_frame(&cfg, 320, 200, &time, None, font.as_ref());
    assert!(pixel_diff(&full, &half) > 0);
    assert!(zero.rgba.chunks_exact(4).all(|p| p[3] == 0));

    // 2. Editorial hairline renders even when title is empty.
    let mut ed = WidgetConfig::preset(WidgetKind::MessageBoard);
    ed.title.clear();
    ed.text.clear();
    ed.style = WidgetStyle::Minimal;
    let min_f = render_widget_frame(&ed, 320, 200, &time, None, None);
    ed.style = WidgetStyle::Editorial;
    let ed_f = render_widget_frame(&ed, 320, 200, &time, None, None);
    assert!(pixel_diff(&min_f, &ed_f) > 0);

    // 3. wide=true widens widget even when placed on a square surface.
    let mut wcfg = WidgetConfig::preset(WidgetKind::MessageBoard);
    wcfg.wide = false;
    let mut wsrc = WidgetSource::new(wcfg.clone());
    wsrc.set_shown_place(Some(ShownPlace {
        aspect: 1.0,
        short: 288.0,
    }));
    let sq = wsrc.frame(0.0).unwrap();
    wcfg.wide = true;
    wsrc.configure(&SourceKind::Widget(wcfg));
    let wide = wsrc.frame(0.0).unwrap();
    assert!(
        wide.width > sq.width * 2,
        "expected wide {} > {}",
        wide.width,
        sq.width
    );

    // 4. AudioScope radial polls MediaFeed for track info.
    let mut rcfg = WidgetConfig::preset(WidgetKind::AudioScope);
    rcfg.mode = "radial".into();
    let media = Arc::new(FakeMedia::new(MediaReading {
        track: Some(Track {
            title: "Radial Song".into(),
            artist: "Tester".into(),
            app: "Player".into(),
            playing: true,
            position_s: 12.0,
            length_s: 180.0,
            art: None,
        }),
        ..MediaReading::default()
    }));
    let telemetry = FakeTelemetry::new(Reading::default());
    let mut rsrc =
        WidgetSource::with_feeds(rcfg, Box::new(Direct::new(media)), Box::new(telemetry));
    let _ = rsrc.frame(0.5);
    assert_eq!(
        rsrc.live().track.as_ref().map(|t| t.title.as_str()),
        Some("Radial Song")
    );

    // 5. HabitGrid renders cfg.text even with zero checkins.
    let mut hcfg = WidgetConfig::preset(WidgetKind::HabitGrid);
    hcfg.checkins.clear();
    hcfg.text.clear();
    let no_text = render_widget_frame(&hcfg, 360, 240, &time, None, font.as_ref());
    hcfg.text = "Read every evening".into();
    let with_text = render_widget_frame(&hcfg, 360, 240, &time, None, font.as_ref());
    assert!(pixel_diff(&no_text, &with_text) > 0);
}

#[test]
fn generators_react_to_loud_audio_pulse_and_cpu_only_kinds_skip_look_picture() {
    let between = AudioPulse {
        env: 0.95,
        bass: 0.9,
        beat_phase: 0.5,
        beat_hit: 0.0,
    };
    let loud = AudioPulse {
        env: 0.95,
        bass: 0.9,
        beat_phase: 0.25,
        beat_hit: 1.0,
    };
    for kind in GeneratorKind::ALL {
        let mut src = GeneratorSource::new(kind, 1.0, [1.0; 4]).with_audio_reactive(true);
        let expect_none = matches!(
            kind,
            GeneratorKind::SingToTheDoor
                | GeneratorKind::FlameOrgan
                | GeneratorKind::WinterWindow
                | GeneratorKind::ChristmasTree
                | GeneratorKind::ChristmasFireside
        );
        let pic: Option<LookPicture> = src.look_picture(1.0, 256, 256);
        if expect_none {
            assert!(pic.is_none(), "{kind:?} must return None from look_picture");
        }
        if kind == GeneratorKind::ColoursYouMadeUp {
            continue;
        }
        let mut quiet_src = GeneratorSource::new(kind, 1.0, [1.0; 4]).with_audio_reactive(true);
        quiet_src.set_audio_pulse(AudioPulse::QUIET);
        let mut between_src = GeneratorSource::new(kind, 1.0, [1.0; 4]).with_audio_reactive(true);
        between_src.set_audio_pulse(between);
        let mut loud_src = GeneratorSource::new(kind, 1.0, [1.0; 4]).with_audio_reactive(true);
        loud_src.set_audio_pulse(loud);
        let mut reacted = false;
        for t in [1.0, 0.1, 0.25, 3.0] {
            let q = quiet_src.frame(t).unwrap();
            let b = between_src.frame(t).unwrap();
            let l = loud_src.frame(t).unwrap();
            if pixel_diff(&q, &b) > 0 || pixel_diff(&q, &l) > 0 {
                reacted = true;
                break;
            }
        }
        assert!(reacted, "{kind:?} did not react to loud AudioPulse");
    }
}

#[test]
fn pet_sync_one_resizes_for_ambient_piece_zone_aspect() {
    let mut project = lumap_core::project::demo_project();
    let base_surface = project.surfaces[0].id.clone();
    project.sources.push(Source {
        id: "pet".into(),
        kind: SourceKind::Pet(PetConfig {
            look: Some(PetLook::default()),
            ..PetConfig::default()
        }),
    });
    project.ambient.pieces.push(Piece {
        id: "pet-piece".into(),
        surface: base_surface,
        source: "pet".into(),
        opacity: 1.0,
        blend_mode: lumap_core::project::BlendMode::Normal,
        visible: true,
        hours: None,
        sound: None,
        backdrop: false,
        style_pack: None,
        layers: Vec::new(),
        zone: Some(Zone {
            x: 0.0,
            y: 0.0,
            w: 0.5,
            h: 1.0,
        }),
        fit: lumap_core::project::Fit::default(),
        more_hours: Vec::new(),
        audio: lumap_core::piece_audio::PieceAudioConfig::default(),
        people_policy: None,
    });
    let mut src: Box<dyn FrameSource> = Box::new(crate::pet::PetSource::new(PetConfig {
        look: Some(PetLook::default()),
        ..PetConfig::default()
    }));
    let initial = src.frame(0.0).unwrap();
    let mut opened = HashMap::new();
    let mut cache = HashMap::new();
    SourceCore::sync_one("pet", &mut src, &project, &mut opened, &mut cache, 0.0);
    let resized = src.frame(0.0).unwrap();
    let full_place = {
        let mut full_project = project.clone();
        full_project.ambient.pieces[0].zone = None;
        crate::shown_place(&full_project, "pet").unwrap()
    };
    let place = crate::shown_place(&project, "pet").unwrap();
    assert!(
        place.aspect < full_place.aspect * 0.6,
        "zone aspect should narrow: {place:?} vs full {full_place:?}"
    );
    assert_ne!(
        (initial.width, initial.height),
        (resized.width, resized.height)
    );
}
