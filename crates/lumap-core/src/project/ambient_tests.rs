#![allow(clippy::float_cmp, clippy::unwrap_used)]

use super::*;
use crate::params::{ParamAddress, ParamPatch};
use crate::project::demo_project;
use crate::Project;

fn with_pieces() -> Project {
    let mut p = demo_project();
    let (a, b) = (p.surfaces[0].id.clone(), p.surfaces[1].id.clone());
    let src = p.sources[0].id.clone();
    p.ambient.enabled = true;
    p.ambient.put(Piece::new("one", &a, &src));
    p.ambient.put(Piece::new("two", &b, &src));
    p
}

fn patch(address: &str, value: ParamValue) -> ParamPatch {
    ParamPatch {
        address: ParamAddress::parse(address).unwrap(),
        value,
    }
}

#[test]
fn an_untouched_ambient_scene_is_left_out_of_the_file() {
    let p = demo_project();
    assert!(p.ambient.is_empty());
    assert!(!p.to_toml().unwrap().contains("ambient"));
}

#[test]
fn it_survives_the_file() {
    let mut p = with_pieces();
    p.ambient.level = 0.6;
    p.ambient.pieces[1].blend_mode = BlendMode::Add;
    p.ambient.pieces[1].opacity = 0.5;
    p.ambient.check_position = true;
    let back = Project::from_toml(&p.to_toml().unwrap()).unwrap();
    assert_eq!(back.ambient, p.ambient);
}

#[test]
fn a_file_names_only_what_it_changes() {
    let text = format!(
        "{}\n[ambient]\nenabled = true\n[[ambient.pieces]]\nid = \"c\"\nsurface = \"s\"\nsource = \"x\"\n",
        demo_project().to_toml().unwrap()
    );
    let p = Project::from_toml(&text).unwrap();
    assert!(p.ambient.enabled);
    assert_eq!(p.ambient.after_seconds, 20.0);
    assert_eq!(p.ambient.fade_seconds, 3.0);
    assert_eq!(p.ambient.level, 1.0);
    // A show from before the switch never lights the wall white by itself.
    assert!(!p.ambient.check_position);
    assert_eq!(p.ambient.pieces[0], Piece::new("c", "s", "x"));
}

#[test]
fn putting_a_piece_leaves_the_others_as_they_were() {
    let mut p = with_pieces();
    let before = p.ambient.pieces[0].clone();
    let src = p.sources[1].id.clone();
    let on = p.surfaces[1].id.clone();
    assert!(!p.ambient.put(Piece::new("three", &on, &src)));
    assert_eq!(p.ambient.pieces.len(), 3);
    // the same id replaces in place
    let mut again = Piece::new("two", &on, &src);
    again.opacity = 0.25;
    assert!(p.ambient.put(again.clone()));
    assert_eq!(p.ambient.pieces.len(), 3);
    assert_eq!(p.ambient.pieces[1], again);
    assert_eq!(p.ambient.pieces[0], before);
    assert!(p.ambient.remove("two"));
    assert!(!p.ambient.remove("two"));
    assert_eq!(p.ambient.pieces[0], before);
}

#[test]
fn fresh_ids_do_not_collide() {
    let mut a = Ambient::default();
    assert_eq!(a.fresh_id("lamp clock!"), "lampclock");
    assert_eq!(a.fresh_id("!!"), "piece");
    a.put(Piece::new("clock", "s", "x"));
    a.put(Piece::new("clock-2", "s", "x"));
    assert_eq!(a.fresh_id("clock"), "clock-3");
}

#[test]
fn it_leaves_quickly_however_slowly_it_arrives() {
    let mut a = Ambient::default();
    assert_eq!(a.leave_seconds(), FASTEST_LEAVE);
    a.fade_seconds = 0.2;
    assert_eq!(a.leave_seconds(), 0.2);
    a.fade_seconds = -1.0;
    assert_eq!(a.leave_seconds(), 0.0);
}

#[test]
fn addresses_read_and_write() {
    let mut p = with_pieces();
    for (address, value) in [
        ("/ambient/enabled", ParamValue::Bool(false)),
        ("/ambient/level", ParamValue::Number(0.4)),
        ("/ambient/piece/one/opacity", ParamValue::Number(0.3)),
        ("/ambient/piece/one/visible", ParamValue::Bool(false)),
    ] {
        p.apply_patch(&patch(address, value.clone())).unwrap();
        assert_eq!(
            p.get_param(&ParamAddress::parse(address).unwrap()),
            Some(value),
            "{address}"
        );
    }
    // clamped, and the other piece untouched
    p.apply_patch(&patch("/ambient/level", ParamValue::Number(7.0)))
        .unwrap();
    assert_eq!(p.ambient.level, 1.0);
    assert_eq!(p.ambient.pieces[1].opacity, 1.0);
}

#[test]
fn bad_addresses_and_values_are_refused() {
    let mut p = with_pieces();
    let before = p.clone();
    for (address, value) in [
        ("/ambient/nothing", ParamValue::Bool(true)),
        ("/ambient/piece/missing/opacity", ParamValue::Number(1.0)),
        ("/ambient/piece/one/colour", ParamValue::Number(1.0)),
        ("/ambient/level", ParamValue::Text("loud".into())),
        ("/ambient/enabled", ParamValue::Text("maybe".into())),
        ("/ambient/level", ParamValue::Number(f64::NAN)),
        (
            "/ambient/piece/one/opacity",
            ParamValue::Number(f64::INFINITY),
        ),
    ] {
        assert!(p.apply_patch(&patch(address, value)).is_err(), "{address}");
    }
    assert_eq!(p, before);
    assert_eq!(
        p.get_param(&ParamAddress::parse("/ambient/piece/missing/opacity").unwrap()),
        None
    );
    assert_eq!(
        p.get_param(&ParamAddress::parse("/ambient/piece/one/colour").unwrap()),
        None
    );
}

#[test]
fn cues_never_store_the_ambient_scene() {
    let p = with_pieces();
    assert!(crate::cues::live_addresses(&p)
        .iter()
        .all(|a| !a.starts_with("/ambient")));
}

#[test]
fn only_pieces_that_can_be_drawn_count() {
    let mut p = with_pieces();
    assert_eq!(p.ambient_pieces().len(), 2);
    assert!(p.ambient_drawable());
    p.ambient.pieces[0].visible = false;
    p.ambient.pieces[1].opacity = 0.0;
    assert!(!p.ambient_drawable());
    p.ambient.pieces[0].visible = true;
    p.ambient.pieces[0].surface = "gone".into();
    assert!(!p.ambient_drawable());
    p.ambient.pieces[0].surface = p.surfaces[0].id.clone();
    p.ambient.pieces[0].source = "gone".into();
    assert!(!p.ambient_drawable());
    p.ambient.pieces[0].source = p.sources[0].id.clone();
    assert!(p.ambient_drawable());
    p.ambient.level = 0.0;
    assert!(!p.ambient_drawable());
    p.ambient.level = 1.0;
    let out = p.surfaces[0].output.clone();
    p.output_mut(&out).unwrap().enabled = false;
    p.ambient.pieces[1].surface = p.surfaces[0].id.clone();
    p.ambient.pieces[1].opacity = 1.0;
    assert!(!p.ambient_drawable(), "an output that is off shows nothing");
}

#[test]
fn the_mix_fades_the_show_out_and_the_pieces_in() {
    let mut p = with_pieces();
    p.master = 0.0; // a show that ended with the master down
    p.ambient.level = 0.5;
    p.surfaces[0].level = 0.8;
    p.ambient.pieces[0].opacity = 0.6;
    p.ambient.pieces[0].blend_mode = BlendMode::Screen;
    let n = p.surfaces.len();

    let off = p.with_ambient(0.0);
    assert_eq!(off.master, 0.0);
    assert_eq!(off.surfaces[0].opacity, p.surfaces[0].opacity);
    assert!(off.surfaces[n..].iter().all(|s| s.opacity == 0.0));

    let on = p.with_ambient(1.0);
    assert_eq!(on.master, 1.0);
    assert!(on.surfaces[..n].iter().all(|s| s.opacity == 0.0));
    let piece = &on.surfaces[n];
    assert_eq!(piece.opacity, 0.6);
    assert_eq!(piece.blend_mode, BlendMode::Screen);
    assert_eq!(piece.source, p.ambient.pieces[0].source);
    assert_eq!(piece.warp, p.surfaces[0].warp, "the surface's own shape");
    assert_eq!(piece.masks, p.surfaces[0].masks);
    assert_eq!(piece.output, p.surfaces[0].output);
    assert!(
        (piece.level - 0.4).abs() < 1e-12,
        "surface level x ambient level"
    );
    assert!(on.surfaces[n..]
        .iter()
        .all(|s| s.z > p.surfaces.iter().map(|s| s.z).max().unwrap()));
    assert!(on.surfaces[n + 1].z > piece.z, "pieces keep their order");
    assert!(on.is_valid(), "{:?}", on.validate());

    let half = p.with_ambient(0.5);
    assert_eq!(half.master, 0.5);
    assert_eq!(half.surfaces[0].opacity, p.surfaces[0].opacity * 0.5);
    assert_eq!(half.surfaces[n].opacity, 0.3);
    assert!(half.cues.is_empty() && half.ambient.is_empty());
}

/// What of `p` puts light on the wall: the ids of the surfaces drawn at all.
fn lit(p: &Project) -> Vec<&str> {
    p.surfaces
        .iter()
        .filter(|s| s.visible && s.opacity * s.level * p.master > 0.0)
        .map(|s| s.id.as_str())
        .collect()
}

#[test]
fn between_shows_is_black_and_never_the_last_show() {
    use crate::ambient::Look;
    let rest = crate::presence::PresenceOutput::default();
    let mut p = with_pieces();
    assert!(p.ambient_has_pieces());
    let evening = day_part("evening").unwrap().hours;
    for piece in &mut p.ambient.pieces {
        piece.hours = Some(evening);
    }
    let at =
        |p: &Project, look: &Look, hour: f64| p.with_ambient_look(look, Some(hour), None, &rest);
    // An Evening only scene: lit in the evening, black at half past eleven.
    assert_eq!(lit(&at(&p, &Look::SCENE, 21.0)).len(), 2);
    assert!(lit(&at(&p, &Look::SCENE, 23.5)).is_empty(), "black");
    // Ambient brightness pulled to nothing is black too, not the show.
    p.ambient.level = 0.0;
    assert!(lit(&at(&p, &Look::SCENE, 21.0)).is_empty(), "black");
    // Saving energy at 60 % dims the scene and lets none of the show in.
    p.ambient.level = 1.0;
    let full = at(&p, &Look::SCENE, 21.0);
    let saving = at(
        &p,
        &Look {
            light: 0.6,
            ..Look::SCENE
        },
        21.0,
    );
    assert_eq!(lit(&saving), lit(&full));
    let n = p.surfaces.len();
    for (dim, bright) in saving.surfaces[n..].iter().zip(&full.surfaces[n..]) {
        assert!((dim.level - bright.level * 0.6).abs() < 1e-12);
        assert_eq!(dim.opacity, bright.opacity);
    }
    assert!(saving.surfaces[..n].iter().all(|s| s.opacity == 0.0));
    // Coming up out of black: the scene half in, the show not at all.
    let rising = at(
        &p,
        &Look {
            mix: 0.5,
            show: 0.0,
            light: 1.0,
        },
        21.0,
    );
    assert!(rising.surfaces[..n].iter().all(|s| s.opacity == 0.0));
    assert!(!lit(&rising).is_empty());
    // Hiding every piece leaves the scene its room; deleting them, or a projector that is off,
    // gives it back.
    for piece in &mut p.ambient.pieces {
        piece.visible = false;
    }
    assert!(p.ambient_has_pieces() && !p.ambient_drawable());
    for o in &mut p.outputs {
        o.enabled = false;
    }
    assert!(!p.ambient_has_pieces(), "nothing to show it with");
    p.ambient.pieces.clear();
    assert!(!p.ambient_has_pieces());
}

#[test]
fn blackout_stays_and_a_wild_mix_is_tamed() {
    let mut p = with_pieces();
    p.blackout = true;
    assert!(p.with_ambient(1.0).blackout);
    assert_eq!(p.with_ambient(f64::NAN).master, p.master);
    assert_eq!(p.with_ambient(9.0).master, 1.0);
    assert_eq!(
        p.with_ambient(-3.0).surfaces[0].opacity,
        p.surfaces[0].opacity
    );
}

#[test]
fn renaming_keeps_the_pieces() {
    let mut p = with_pieces();
    let (surface, source) = (p.surfaces[0].id.clone(), p.sources[0].id.clone());
    p.rename_surface(&surface, "front-door").unwrap();
    p.rename_source(&source, "glow").unwrap();
    assert_eq!(p.ambient.pieces[0].surface, "front-door");
    assert!(p.ambient.pieces.iter().all(|x| x.source == "glow"));
    assert_eq!(p.ambient_pieces().len(), 2);
}

#[test]
fn tidying_drops_what_is_broken_and_only_that() {
    use crate::project::{Source, SourceKind};
    let mut p = with_pieces();
    let own = |id: &str| Source {
        id: id.into(),
        kind: SourceKind::Solid { color: [1.0; 4] },
    };
    p.sources.push(own("ambient-clock"));
    p.sources.push(own("ambient-orphan"));
    p.sources.push(own("ambient-on-a-surface"));
    p.sources.push(own("spare"));
    p.surfaces[0].source = "ambient-on-a-surface".into();
    let on = p.surfaces[1].id.clone();
    p.ambient.put(Piece::new("clock", &on, "ambient-clock"));
    assert!(p.ambient_uses_source("ambient-clock"));
    assert!(!p.ambient_uses_source("spare"));
    let sound = p.clone();
    assert_eq!(p.tidy_ambient(), 1, "only the orphan");
    assert!(p.source("ambient-orphan").is_none());
    assert_eq!(p.ambient, sound.ambient);
    assert!(p.source("spare").is_some(), "the show's own sources stay");
    assert!(p.source("ambient-on-a-surface").is_some());
    // the surface under two pieces is deleted: they go, and the clock's own source with it
    p.surfaces.retain(|s| s.id != on);
    assert_eq!(p.tidy_ambient(), 3);
    assert_eq!(p.ambient.pieces.len(), 1);
    assert_eq!(p.ambient.pieces[0].id, "one");
    assert!(p.source("ambient-clock").is_none());
    assert_eq!(p.tidy_ambient(), 0);
    assert!(p.validate().is_empty(), "{:?}", p.validate());
}

#[test]
fn validation_warns_about_broken_pieces_and_refuses_bad_ones() {
    let mut p = with_pieces();
    assert!(p.validate().is_empty(), "{:?}", p.validate());
    p.ambient.pieces[0].surface = "gone".into();
    p.ambient.pieces[1].source = "gone".into();
    let issues = p.validate();
    assert!(p.is_valid(), "a broken piece never blocks the show");
    let text: Vec<String> = issues.iter().map(ToString::to_string).collect();
    assert!(
        text.iter().any(|t| t.contains("unknown surface \"gone\"")),
        "{text:?}"
    );
    assert!(
        text.iter().any(|t| t.contains("unknown source \"gone\"")),
        "{text:?}"
    );
    assert!(
        text.iter().any(|t| t.contains("nothing it can show")),
        "{text:?}"
    );

    let mut p = with_pieces();
    p.ambient.pieces[1].id = "one".into();
    assert!(!p.is_valid());
    let mut p = with_pieces();
    p.ambient.pieces[0].id = "no spaces".into();
    assert!(!p.is_valid());
    let mut p = with_pieces();
    p.ambient.pieces[0].opacity = f64::NAN;
    assert!(!p.is_valid());
    for set in [
        (|a: &mut Ambient| a.after_seconds = -1.0) as fn(&mut Ambient),
        |a| a.fade_seconds = f64::NAN,
        |a| a.level = f64::INFINITY,
    ] {
        let mut p = with_pieces();
        set(&mut p.ambient);
        assert!(!p.is_valid());
    }
}

#[test]
fn hours_hold_their_part_of_the_day() {
    let day = Hours {
        from: 7.0,
        until: 19.0,
    };
    assert!(day.holds(7.0) && day.holds(12.0) && day.holds(18.99));
    assert!(!day.holds(19.0) && !day.holds(23.5) && !day.holds(0.0) && !day.holds(6.99));
    assert!(
        day.holds(24.0 + 12.0) && !day.holds(f64::NAN),
        "no hour reads as midnight"
    );
    // Over midnight, and the same hour twice (the whole day).
    let night = Hours {
        from: 23.0,
        until: 5.0,
    };
    assert!(night.holds(23.0) && night.holds(0.0) && night.holds(4.99));
    assert!(!night.holds(5.0) && !night.holds(12.0) && !night.holds(22.99));
    let always = Hours {
        from: 9.0,
        until: 9.0,
    };
    assert!(always.holds(9.0) && always.holds(8.99) && always.holds(21.0));
    let odd = Hours {
        from: f64::NAN,
        until: 30.0,
    };
    assert!(
        odd.holds(3.0) && !odd.holds(7.0),
        "tamed to 0:00 until 6:00"
    );

    // The eight parts follow one another round the clock with no gap and no overlap.
    for (i, p) in DAY_PARTS.iter().enumerate() {
        let next = &DAY_PARTS[(i + 1) % DAY_PARTS.len()];
        assert!((p.hours.until - next.hours.from).abs() < 1e-9, "{}", p.name);
        assert_eq!(day_part(p.name), Some(p));
        assert_eq!(p.hours.part(), Some(p));
        assert_eq!(p.hours.label(), p.label);
    }
    for quarter in 0..96 {
        let hour = f64::from(quarter) / 4.0;
        let holding = DAY_PARTS.iter().filter(|p| p.hours.holds(hour)).count();
        assert_eq!(holding, 1, "{hour}");
    }
    assert_eq!(day_part("teatime"), None);
    let own = Hours {
        from: 6.5,
        until: 9.0,
    };
    assert_eq!(own.part(), None);
    assert_eq!(own.label(), "6:30 to 9:00");
    assert_eq!(odd.label(), "0:00 to 6:00");
}

#[test]
fn a_scene_holds_a_piece_for_each_part_of_the_day() {
    let mut p = demo_project();
    let (surface, source) = (p.surfaces[0].id.clone(), p.sources[0].id.clone());
    assert!(!p.ambient.follows_the_clock());
    for part in &DAY_PARTS {
        p.ambient.put(Piece {
            hours: Some(part.hours),
            ..Piece::new(part.name, &surface, &source)
        });
    }
    p.ambient.put(Piece::new("clock", &surface, &source));
    assert!(p.ambient.follows_the_clock());
    let ids = |p: &Project, hour| -> Vec<String> {
        p.ambient_pieces_at(hour)
            .iter()
            .map(|(piece, _)| piece.id.clone())
            .collect()
    };
    assert_eq!(
        ids(&p, None).len(),
        9,
        "every piece when the hour is not asked"
    );
    assert_eq!(ids(&p, Some(5.5)), ["dawn", "clock"]);
    assert_eq!(ids(&p, Some(17.0)), ["golden", "clock"]);
    assert_eq!(ids(&p, Some(2.0)), ["night", "clock"]);
    assert!(p.ambient_drawable_at(Some(23.5)));
    let drawn = p.with_ambient_at(1.0, Some(23.5));
    assert!(drawn.surface("ambient-piece-night").is_some());
    assert!(drawn.surface("ambient-piece-midday").is_none());
    assert!(drawn.surface("ambient-piece-clock").is_some());
    // Nothing for the morning: then only what is on all day shows, and with that gone
    // too there is nothing to draw: the wall is dark until the afternoon.
    p.ambient.remove("morning");
    assert_eq!(ids(&p, Some(8.0)), ["clock"]);
    p.ambient.remove("clock");
    assert!(!p.ambient_drawable_at(Some(8.0)) && p.ambient_drawable());

    // A piece's hours are saved only when it has some.
    let text = p.to_toml().unwrap();
    assert!(
        text.contains("from = 23.0") && text.contains("until = 5.0"),
        "{text}"
    );
    let back = Project::from_toml(&text).unwrap();
    assert_eq!(back.ambient, p.ambient);
    for piece in &mut p.ambient.pieces {
        piece.hours = None;
    }
    assert!(!p.ambient.follows_the_clock());
    let text = p.to_toml().unwrap();
    assert!(
        !text.contains("hours") && !text.contains("until ="),
        "{text}"
    );
}

#[test]
fn backdrop_flag_round_trips_and_omits_default_false() {
    let mut p = with_pieces();
    let plain = p.to_toml().unwrap();
    assert!(!plain.contains("backdrop"), "{plain}");

    p.apply_patch(&patch(
        "/ambient/piece/one/backdrop",
        ParamValue::Bool(true),
    ))
    .unwrap();
    assert_eq!(
        p.get_param(&ParamAddress::parse("/ambient/piece/one/backdrop").unwrap()),
        Some(ParamValue::Bool(true))
    );
    let saved = p.to_toml().unwrap();
    assert!(saved.contains("backdrop = true"), "{saved}");
    let reloaded = Project::from_toml(&saved).unwrap();
    assert!(reloaded.ambient.pieces[0].backdrop);
    assert!(!reloaded.ambient.pieces[1].backdrop);
}

#[test]
fn backdrop_piece_dims_under_text_pieces_regardless_of_order() {
    use crate::geom::Vec2;
    use crate::project::{ClockFace, Source, SourceKind, Surface};
    use crate::warp::{Quad, WarpKind};

    let mut p = demo_project();
    let template = p.surfaces[0].clone();
    let out_a = p.outputs[0].id.clone();
    let out_b = p.outputs[1].id.clone();
    p.sources.push(Source {
        id: "wall-bg".into(),
        kind: SourceKind::Solid {
            color: [1.0, 1.0, 1.0, 1.0],
        },
    });
    p.sources.push(Source {
        id: "wall-clock".into(),
        kind: SourceKind::Clock {
            face: ClockFace::default(),
            seconds: true,
            hours24: true,
            color: [1.0; 4],
            glow: 0.0,
            wide: false,
        },
    });
    p.sources.push(Source {
        id: "wall-banner".into(),
        kind: toml::from_str::<SourceKind>("kind = \"notifications\"").unwrap(),
    });
    p.surfaces.push(Surface {
        id: "bg-surf".into(),
        output: out_a.clone(),
        source: "wall-bg".into(),
        warp: WarpKind::Quad(Quad::full_frame()),
        ..template.clone()
    });
    p.surfaces.push(Surface {
        id: "clock-surf".into(),
        output: out_a.clone(),
        source: "wall-clock".into(),
        warp: WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.25, 0.25),
                Vec2::new(0.55, 0.25),
                Vec2::new(0.55, 0.55),
                Vec2::new(0.25, 0.55),
            ],
        }),
        ..template.clone()
    });
    p.surfaces.push(Surface {
        id: "banner-surf".into(),
        output: out_a,
        source: "wall-banner".into(),
        warp: WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.1, 0.8),
                Vec2::new(0.9, 0.8),
                Vec2::new(0.9, 0.9),
                Vec2::new(0.1, 0.9),
            ],
        }),
        ..template.clone()
    });
    // A clock on a DIFFERENT output must not carve holes out of out_a's backdrop.
    p.surfaces.push(Surface {
        id: "other-clock-surf".into(),
        output: out_b,
        source: "wall-clock".into(),
        warp: WarpKind::Quad(Quad::full_frame()),
        ..template
    });

    p.ambient.enabled = true;
    // Place text pieces BEFORE the backdrop piece: even when backdrop is drawn last, it stays clear.
    p.ambient
        .put(Piece::new("clock", "clock-surf", "wall-clock"));
    p.ambient
        .put(Piece::new("banner", "banner-surf", "wall-banner"));
    p.ambient
        .put(Piece::new("other-clock", "other-clock-surf", "wall-clock"));
    p.ambient.put(Piece::new(
        "other-solid",
        &p.surfaces[0].id,
        &p.sources[0].id,
    ));
    let mut bg = Piece::new("backdrop", "bg-surf", "wall-bg");
    bg.backdrop = true;
    p.ambient.put(bg);

    let drawn = p.with_ambient(1.0);
    let bg_drawn = drawn.surface("ambient-piece-backdrop").unwrap();
    // Two same-output text pieces (clock + banner); ignores other-output clock & non-text solid.
    assert_eq!(bg_drawn.masks.len(), 2, "{:?}", bg_drawn.masks);
    // Centers of both text surfaces are completely dimmed (coverage == 0.0).
    let cov_clock = crate::mask::combined_coverage(&bg_drawn.masks, Vec2::new(0.4, 0.4));
    let cov_banner = crate::mask::combined_coverage(&bg_drawn.masks, Vec2::new(0.5, 0.85));
    let cov_outside = crate::mask::combined_coverage(&bg_drawn.masks, Vec2::new(0.05, 0.05));
    assert_eq!(cov_clock, 0.0);
    assert_eq!(cov_banner, 0.0);
    assert_eq!(cov_outside, 1.0);
}

#[test]
fn ambient_piece_layers_adjust_live_via_params_and_stack_in_with_ambient() {
    use crate::params::{ParamAddress, ParamPatch, ParamValue};
    let mut p = demo_project();
    let sid = p.surfaces[0].id.clone();
    let src_base = p.sources[0].id.clone();
    let src_layer = p.sources[1].id.clone();

    let mut piece = Piece::new("scene", &sid, &src_base);
    piece.opacity = 0.8;
    let mut layer = PieceLayer::new("fireflies", &src_layer);
    layer.opacity = 0.5;
    layer.blend_mode = BlendMode::Add;
    piece.layers.push(layer);
    p.ambient.put(piece);

    let toml_text = p.to_toml().unwrap();
    let reparsed = Project::from_toml(&toml_text).unwrap();
    assert_eq!(reparsed.ambient.pieces[0].layers.len(), 1);

    let patch = ParamPatch {
        address: ParamAddress::parse("/ambient/piece/scene/layer/fireflies/opacity").unwrap(),
        value: ParamValue::Number(0.25),
    };
    p.apply_patch(&patch).unwrap();
    assert_eq!(p.get_param(&patch.address), Some(ParamValue::Number(0.25)));

    let drawn = p.with_ambient(1.0);
    let ls = drawn
        .surface("ambient-piece-scene-layer-fireflies")
        .unwrap();
    assert!((ls.opacity - 0.2).abs() < 1e-9);
    assert_eq!(ls.blend_mode, BlendMode::Add);

    let hide = ParamPatch {
        address: ParamAddress::parse("/ambient/piece/scene/layer/fireflies/visible").unwrap(),
        value: ParamValue::Bool(false),
    };
    p.apply_patch(&hide).unwrap();
    assert!(p
        .with_ambient(1.0)
        .surface("ambient-piece-scene-layer-fireflies")
        .is_none());
}
