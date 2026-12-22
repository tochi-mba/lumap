#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod film_kit_tests {
    use super::super::*;
    use lumap_core::beatmap::SongBeat;
    use lumap_core::companion::{SafeMap, SafeSpot};
    use lumap_core::cues::Cue;
    use lumap_core::geom::Vec2;
    use lumap_core::mask::Mask;
    use lumap_core::project::{
        demo_project, BlendMode, Output, Project, Source, SourceKind, Surface, WidgetConfig,
        WidgetKind,
    };
    use lumap_core::soundtrack::Track;
    use lumap_core::warp::{BezierMesh, Quad, WarpKind};
    use std::collections::BTreeMap;

    #[allow(clippy::too_many_lines)]
    fn sample_film_project() -> Project {
        let mut p = demo_project();
        p.name = "Alley Story".into();
        p.outputs = vec![Output {
            id: "main".into(),
            width: 1920,
            height: 1080,
            enabled: true,
            blend: lumap_core::blend::EdgeBlend::none(),
            color: lumap_core::project::ColorAdjust::default(),
            placement: None,
            overlay: None,
            scan: None,
            display: None,
        }];
        let door_surf = Surface {
            id: "door_upper".into(),
            output: "main".into(),
            source: p.surfaces[0].source.clone(),
            z: 0,
            visible: true,
            opacity: 1.0,
            level: 1.0,
            source_quad: None,
            blend_mode: BlendMode::Normal,
            crop: lumap_core::project::Crop::default(),
            fit: lumap_core::project::Fit::default(),
            warp: WarpKind::Quad(Quad {
                corners: [
                    Vec2::new(0.40, 0.12),
                    Vec2::new(0.56, 0.15),
                    Vec2::new(0.55, 0.78),
                    Vec2::new(0.39, 0.76),
                ],
            }),
            masks: vec![Mask::hole(vec![
                Vec2::new(0.35, 0.35),
                Vec2::new(0.65, 0.35),
                Vec2::new(0.65, 0.65),
                Vec2::new(0.35, 0.65),
            ])],
            locked: false,
            pins: Vec::new(),
            face_anchor: None,
            nicknames: vec!["Upper doorway".into()],
            room_edge: None,
            made_from: None,
            guessed: None,
        };
        let mut wall_surf = door_surf.clone();
        wall_surf.id = "left_wall".into();
        wall_surf.masks.clear();
        wall_surf.nicknames.clear();
        wall_surf.warp = WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.05, 0.10),
                Vec2::new(0.34, 0.13),
                Vec2::new(0.34, 0.85),
                Vec2::new(0.05, 0.88),
            ],
        });

        let mut bz = BezierMesh::flat(1, 1).unwrap();
        for pt in &mut bz.control_points {
            pt.x = 0.62 + pt.x * 0.30;
            pt.y = 0.25 + pt.y * 0.50;
        }
        bz.set_point(1, 0, Vec2::new(0.72, 0.20));
        let mut arch_surf = door_surf.clone();
        arch_surf.id = "curved_arch".into();
        arch_surf.masks.clear();
        arch_surf.nicknames.clear();
        arch_surf.blend_mode = BlendMode::Add;
        arch_surf.warp = WarpKind::Bezier(bz);

        p.surfaces = vec![wall_surf, door_surf, arch_surf];
        p.game.set_surface_role("door_upper", Some("door"));

        p.soundtrack.tracks = vec![Track {
            path: "C:\\Private\\Music\\night_theme.mp3".into(),
            title: "Night Theme".into(),
            seconds: 12.0,
        }];
        p.beatmap.set(SongBeat {
            path: "C:\\Private\\Music\\night_theme.mp3".into(),
            bpm: 120.0,
            bars: vec![0.0, 2.0, 4.0, 6.0],
            energy: vec![0.4, 0.7, 0.9, 0.6],
            ..Default::default()
        });
        p.cues = vec![
            Cue {
                id: "intro".into(),
                name: "Intro".into(),
                fade_seconds: 1.0,
                follow_seconds: Some(4.0),
                wait_for_go: false,
                role: None,
                values: BTreeMap::new(),
            },
            Cue {
                id: "drop".into(),
                name: "Door Flash".into(),
                fade_seconds: 0.2,
                follow_seconds: Some(4.0),
                wait_for_go: false,
                role: Some(lumap_core::cues::CueRole::Hit),
                values: BTreeMap::new(),
            },
        ];

        let mut lyrics_cfg = WidgetConfig::preset(WidgetKind::KineticType);
        lyrics_cfg.text = "[00:02.50]Open the door".into();
        p.sources.push(Source {
            id: "lyrics_1".into(),
            kind: SourceKind::Widget(lyrics_cfg),
        });
        p
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn export_film_kit_writes_manifest_masks_guides_blender_and_redacts_cameras() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = sample_film_project();
        p.camera.device = "SecretUSBWebcam99".into();
        p.sources.push(Source {
            id: "cam_src".into(),
            kind: SourceKind::Camera {
                device: "SecretDeckLinkCam".into(),
            },
        });

        let mut e = Editor::new(p, None);
        // Inject a synthetic scan containing a camera device name and bright photo pixels.
        let mut photo = lumap_vision::Rgba {
            width: 32,
            height: 18,
            data: vec![0u8; 32 * 18 * 4],
        };
        for px in photo.data.chunks_exact_mut(4) {
            px.copy_from_slice(&[200, 180, 160, 255]);
        }
        let scan_dir = tempfile::tempdir().unwrap();
        let corr = lumap_vision::correspondence::Correspondence {
            cam_w: 32,
            cam_h: 18,
            proj_w: 1920,
            proj_h: 1080,
            proj: vec![[f32::NAN, f32::NAN]; 32 * 18],
            confidence: vec![0; 32 * 18],
            band: Vec::new(),
        };
        let mut scan = ScanData::build(
            "main",
            scan_dir.path().to_path_buf(),
            "SecretLogitechC920Pro",
            corr,
            lumap_vision::Gray::new(32, 18),
            lumap_vision::Gray::new(32, 18),
            &photo,
            &lumap_vision::graycode::ScanStats {
                valid_fraction: 0.9,
                mean_contrast: 0.8,
                bits_x: 11,
                bits_y: 11,
            },
        );
        scan.photo = photo;
        scan.features
            .push(lumap_vision::room_features::RoomFeature::from_outline(
                "ledge-1",
                lumap_vision::room_features::FeatureKind::Ledge,
                vec![
                    Vec2::new(0.40, 0.50),
                    Vec2::new(0.56, 0.50),
                    Vec2::new(0.56, 0.55),
                    Vec2::new(0.40, 0.55),
                ],
            ));
        e.scans.put(scan);
        e.companion.safe_map = Some(SafeMap::build_with_clutter(
            &lumap_core::companion::CompanionConfig::default(),
            &[("left_wall".into(), [0.05, 0.10, 0.29, 0.78])],
            None,
            None,
            &[],
        ));
        e.companion.safe_spots = vec![SafeSpot {
            x: 0.20,
            y: 0.25,
            surface: Some("left_wall".into()),
            blur_px: Some(0.5),
            light: 1.0,
            legibility: 0.91,
        }];

        let report = e.export_film_kit(dir.path()).unwrap();

        for rel in [
            "film-kit.json",
            "uv-guide.png",
            "room-backdrop.png",
            "open_in_blender.py",
            "README.txt",
            "masks/left_wall.png",
            "masks/door_upper.png",
            "masks/curved_arch.png",
        ] {
            assert!(dir.path().join(rel).is_file(), "{rel} missing");
        }

        // Validate film-kit.json schema & contents.
        let back: FilmKitManifest = serde_json::from_str(&report.json).unwrap();
        assert_eq!(back.version, FILM_KIT_VERSION);
        assert_eq!(back.fps, 30);
        assert_eq!(back.outputs.len(), 1);
        assert_eq!(back.surfaces.len(), 3);
        assert_eq!(back.room_features.len(), 1);
        assert!(back.safe_map.is_some());

        let door = back.surfaces.iter().find(|s| s.id == "door_upper").unwrap();
        assert_eq!(door.role, "door");
        assert!(
            door.recommended_tex_size[1] > door.recommended_tex_size[0],
            "tall door rectified texture should be portrait: {:?}",
            door.recommended_tex_size
        );
        assert!(!door.masks.is_empty());

        let arch = back
            .surfaces
            .iter()
            .find(|s| s.id == "curved_arch")
            .unwrap();
        assert_eq!(arch.blend_mode, "add");
        assert!(arch.bezier.is_some());
        assert_eq!(arch.bezier.as_ref().unwrap().control_points_norm.len(), 16);

        let st = back.soundtrack.as_ref().unwrap();
        assert_eq!(st.bpm, Some(120.0));
        assert!(!st.beats_seconds.is_empty());
        assert_eq!(st.sections.len(), 2);
        assert!(st
            .markers
            .iter()
            .any(|m| m.kind == "lyric" && m.label == "Open the door"));
        assert!(!st.tracks[0].filename.contains('\\'));

        // Validate mask PNG exact dimensions & hole subtraction.
        let door_mask = image::open(dir.path().join("masks/door_upper.png"))
            .unwrap()
            .to_luma8();
        assert_eq!(door_mask.dimensions(), (1920, 1080));
        // Outside surface is black:
        assert_eq!(door_mask.get_pixel(10, 10)[0], 0);
        // Inside surface near top (u=0.5, v=0.15) is white:
        let inside_top = door_mask.get_pixel((0.48 * 1920.0) as u32, (0.22 * 1080.0) as u32)[0];
        assert!(inside_top > 200, "inside door top={inside_top}");
        // Inside center hole mask (u=0.5, v=0.5) is black:
        let inside_hole = door_mask.get_pixel((0.475 * 1920.0) as u32, (0.45 * 1080.0) as u32)[0];
        assert_eq!(inside_hole, 0, "subtract hole must stay black");

        // Validate uv-guide.png and darkened room-backdrop.png.
        let uv_img = image::open(dir.path().join("uv-guide.png"))
            .unwrap()
            .to_rgba8();
        assert_eq!(uv_img.dimensions(), (1920, 1080));
        let bg_img = image::open(dir.path().join("room-backdrop.png"))
            .unwrap()
            .to_rgba8();
        assert_eq!(bg_img.dimensions(), (1920, 1080));
        // Darkened scan photo pixel should be ~200 * 0.38 = 76, never blown out:
        let sample_px = bg_img.get_pixel(100, 100);
        assert!(sample_px[0] > 40 && sample_px[0] < 120, "{sample_px:?}");

        // Validate Python syntax & Blender 4.x/5.x essentials.
        let py_path = dir.path().join("open_in_blender.py");
        let py_text = std::fs::read_to_string(&py_path).unwrap();
        for needle in [
            "ORTHO",
            "ShaderNodeBackground",
            "(0.0, 0.0, 0.0, 1.0)",
            "(0.0, 1.0)",
            "timeline_markers.new",
            "hide_render = True",
            "scene.render.fps = fps",
        ] {
            assert!(
                py_text.contains(needle),
                "open_in_blender.py missing {needle}"
            );
        }
        if let Ok(out) = std::process::Command::new("python")
            .arg("-m")
            .arg("py_compile")
            .arg(&py_path)
            .output()
        {
            assert!(
                out.status.success(),
                "python py_compile failed: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }

        // Privacy redaction: NO camera device names anywhere in exported artifacts!
        for secret in [
            "SecretLogitechC920Pro",
            "SecretUSBWebcam99",
            "SecretDeckLinkCam",
        ] {
            for rel in [
                "film-kit.json",
                "open_in_blender.py",
                "README.txt",
                "uv-guide.png",
                "room-backdrop.png",
                "masks/door_upper.png",
            ] {
                let raw = std::fs::read(dir.path().join(rel)).unwrap();
                assert!(
                    !raw.windows(secret.len()).any(|w| w == secret.as_bytes()),
                    "Camera name {secret} leaked into {rel}"
                );
            }
        }
    }

    #[test]
    fn round_trip_folder_and_master_import_apply_in_one_undo_step() {
        let mut e = Editor::new(sample_film_project(), None);
        let before_project = e.project.clone();

        // 1. Folder import with per-surface files + sequence folder + markers.json
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("door_upper.mp4"), b"mp4").unwrap();
        std::fs::write(folder.path().join("left_wall_add.png"), b"png").unwrap();
        let seq_dir = folder.path().join("curved_arch");
        std::fs::create_dir_all(&seq_dir).unwrap();
        std::fs::write(seq_dir.join("0001.png"), b"png").unwrap();
        // Kit guides in the same folder must be ignored cleanly.
        std::fs::write(folder.path().join("uv-guide.png"), b"png").unwrap();
        std::fs::write(
            folder.path().join("markers.json"),
            r#"[{"time": 1.5, "label": "Flash", "kind": "hit"}, {"time": 5.0, "label": "Finale"}]"#,
        )
        .unwrap();

        let report = e.import_creator_film(folder.path()).unwrap();
        assert_eq!(report.mode, import::ImportMode::PerSurfaceFolder);
        assert_eq!(report.matched.len(), 3);
        assert_eq!(report.markers_imported, 2);
        assert!(report.summary_line().contains("Matched 3 surfaces"));
        assert_eq!(
            e.project.surface("left_wall").unwrap().blend_mode,
            BlendMode::Add
        );
        assert!(matches!(
            e.project
                .source(&e.project.surface("door_upper").unwrap().source)
                .unwrap()
                .kind,
            SourceKind::Video { .. }
        ));
        assert!(matches!(
            e.project
                .source(&e.project.surface("curved_arch").unwrap().source)
                .unwrap()
                .kind,
            SourceKind::Sequence { .. }
        ));
        assert_eq!(e.project.cues.len(), 4);

        // Single undo reverts all surfaces, sources, and imported markers at once!
        assert!(e.undo());
        assert_eq!(e.project.surfaces, before_project.surfaces);
        assert_eq!(e.project.cues.len(), before_project.cues.len());

        // 2. Single 1920x1080 master video import maps across all surfaces via source_quad.
        let master = folder.path().join("master_1920x1080.mp4");
        std::fs::write(&master, b"mp4").unwrap();
        let master_report = e.import_creator_film(&master).unwrap();
        assert_eq!(master_report.mode, import::ImportMode::MasterComposite);
        assert_eq!(master_report.matched.len(), 3);
        for s in &e.project.surfaces {
            assert!(s.source_quad.is_some(), "{} should have source_quad", s.id);
        }
        assert!(e.undo());
        assert_eq!(e.project.surfaces, before_project.surfaces);
    }
}
