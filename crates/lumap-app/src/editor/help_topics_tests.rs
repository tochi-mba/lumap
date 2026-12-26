use super::*;
use lumap_core::terms::split_target;
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Deserialize)]
struct NavDoc {
    sections: Vec<NavSection>,
}

#[derive(Deserialize)]
struct NavSection {
    pages: Vec<NavPage>,
}

#[derive(Deserialize)]
struct NavPage {
    file: String,
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap()
        .to_path_buf()
}

fn heading_slug(text: &str) -> String {
    text.trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            '-' | '_' => Some(c),
            c if c.is_alphanumeric() => Some(c),
            _ => None,
        })
        .collect()
}

fn md_headings(md: &str) -> BTreeSet<String> {
    let mut counts = std::collections::BTreeMap::<String, usize>::new();
    let mut ids = BTreeSet::new();
    let mut in_code = false;
    for line in md.lines() {
        let t = line.trim();
        if t.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code || !t.starts_with('#') {
            continue;
        }
        let hashes = t.bytes().take_while(|&b| b == b'#').count();
        if !(1..=6).contains(&hashes) {
            continue;
        }
        let raw = t[hashes..].trim().trim_end_matches(" (Studio only)");
        let base = heading_slug(raw);
        let n = counts.entry(base.clone()).or_insert(0);
        let id = if *n == 0 { base } else { format!("{base}-{n}") };
        *n += 1;
        ids.insert(id);
    }
    ids
}

fn assert_valid_target(root: &Path, nav_pages: &BTreeSet<String>, label: &str, target: &str) {
    let (page, frag) = split_target(target);
    assert!(
        nav_pages.contains(page),
        "{label}: target {target:?} page {page:?} missing from docs/nav.json"
    );
    let md_path = root.join("docs").join(page);
    let md = std::fs::read_to_string(&md_path)
        .unwrap_or_else(|e| panic!("{label}: cannot read {}: {e}", md_path.display()));
    let html_rel = page.strip_suffix(".md").unwrap_or(page);
    let html_path = root.join("site/docs").join(format!("{html_rel}.html"));
    let html = std::fs::read_to_string(&html_path)
        .unwrap_or_else(|e| panic!("{label}: cannot read {}: {e}", html_path.display()));
    if let Some(heading) = frag {
        let ids = md_headings(&md);
        assert!(
            ids.contains(heading),
            "{label}: anchor #{heading} missing in {} (available: {ids:?})",
            md_path.display()
        );
        assert!(
            html.contains(&format!("id=\"{heading}\"")),
            "{label}: id=\"{heading}\" missing in generated {}",
            html_path.display()
        );
    }
}

#[test]
fn every_help_topic_and_term_resolves_to_valid_page_and_heading() {
    let root = repo_root();
    let nav_raw = std::fs::read_to_string(root.join("docs/nav.json")).unwrap();
    let nav: NavDoc = serde_json::from_str(&nav_raw).unwrap();
    let nav_pages: BTreeSet<String> = nav
        .sections
        .into_iter()
        .flat_map(|s| s.pages.into_iter().map(|p| p.file))
        .collect();

    for term in lumap_core::terms::all() {
        assert_valid_target(&root, &nav_pages, &term.name, &term.goes_to);
    }
    assert_valid_target(&root, &nav_pages, "Documentation", DOCUMENTATION_TARGET);
    assert_valid_target(&root, &nav_pages, "First show", FIRST_SHOW_TARGET);
    let guide = crate::editor::panels::first_light::GUIDE;
    assert_valid_target(&root, &nav_pages, "Light up my wall", guide);
    assert_valid_target(&root, &nav_pages, "Troubleshooting", TROUBLESHOOTING_TARGET);
}

#[test]
fn card_workspace_param_and_go_live_help_links_all_resolve_cleanly() {
    let root = repo_root();
    let nav_raw = std::fs::read_to_string(root.join("docs/nav.json")).unwrap();
    let nav: NavDoc = serde_json::from_str(&nav_raw).unwrap();
    let nav_pages: BTreeSet<String> = nav
        .sections
        .into_iter()
        .flat_map(|s| s.pages.into_iter().map(|p| p.file))
        .collect();

    for ws in Workspace::ALL {
        assert_valid_target(&root, &nav_pages, ws.label(), workspace_target(ws));
    }
    for card in CardHelp::ALL {
        assert!(
            goes_to(card.term_name()).is_some(),
            "CardHelp::{card:?} must resolve from docs/terms.json"
        );
        assert_valid_target(&root, &nav_pages, card.title(), card_target(card));
    }

    for check in [
        "No projectors yet",
        "Every projector is off in show mode",
        "P1 has no display yet",
        "No surfaces yet",
        "1 surface still shows a test pattern",
        "Video needs ffmpeg, and lumap cannot find it",
        "Not saved yet: lumap keeps a draft until you save",
        "No cues: GO has nothing to fade to",
        "The music has lost a file: song.mp3",
        "The music needs ffplay beside ffmpeg, and lumap cannot find it",
        "Not checked with the camera since the scan",
        "Moved since the scan: P1 (12 px)",
        "The camera moved since the scan",
        "Projector position not checked since opening",
        "Something stands in the light of P1",
        "The show will not be recorded: camera off",
        "Blackout is on: the wall stays dark until it is lifted",
        "The master is at 0: nothing will be seen",
        "Missing on the disk: clip.mp4",
        "Cannot be shown: clip.mp4 (clip): it is not a film",
        "An ambient sound has lost its file: rain.wav",
        "OSC is not listening: port 9000",
        "The MIDI port did not open: Launchpad",
        "The laptop is on battery: plug it in before the show",
        "Eco is on (dimmed controller)",
        "Camera trouble: busy",
        "The computer is busy (running at 14 fps)",
        "Film on Wall: uncovered, guests will see it",
    ] {
        let target = go_live_topic(check);
        assert_valid_target(&root, &nav_pages, check, target);
    }

    assert_eq!(
        go_live_topic("Film on Wall: uncovered, guests will see it"),
        "reference/troubleshooting.md#the-go-live-check"
    );

    for addr in [
        "/output/left/blend/width",
        "/output/left/blend_gamma",
        "/output/left/color/gamma",
        "/output/left/color/contrast",
        "/output/left/color/gain/r",
        "/output/left/color/temperature",
        "/surface/wall/opacity",
        "/surface/wall/blend_mode",
        "/surface/wall/crop/left",
        "/surface/wall/fit",
        "/surface/wall/focus/x",
        "/show/master",
        "/show/blackout",
        "/music/crossfade",
        "/ambient/sound_level",
        "/ambient/level",
        "/room/snow/intensity",
        "/source/look/speed",
    ] {
        let Some((name, target)) = param_topic(addr) else {
            panic!("missing param topic for {addr}");
        };
        assert!(!name.is_empty());
        assert_valid_target(&root, &nav_pages, addr, target);
    }
}

#[test]
fn local_docs_resolution_and_online_url_work() {
    let dir = tempfile::tempdir().unwrap();
    let rig = dir.path().join("rig");
    std::fs::create_dir_all(&rig).unwrap();
    let edge = rig.join("edge-blending.html");
    std::fs::write(&edge, "<html></html>").unwrap();

    assert_eq!(
        resolve_local_in(dir.path(), "rig/edge-blending.md#overlap"),
        Some((edge, Some("overlap".into())))
    );
    assert_eq!(resolve_local_in(dir.path(), "rig/missing.md"), None);
    assert_eq!(
        online_url("perform/control.md#midi-learn"),
        "https://tochi-mba.github.io/lumap/docs/perform/control.html#midi-learn"
    );
}

#[test]
fn projector_safe_help_disables_in_show_mode_and_opens_qr_sheet_when_projector_open() {
    use egui_kittest::kittest::{NodeT, Queryable};
    let mut applied = false;
    let mut h = egui_kittest::Harness::new_ui(move |ui| {
        if !applied {
            crate::theme::apply(ui.ctx());
            applied = true;
        }
        help_link_button(
            ui,
            "Open edge blending help",
            "Edge blending",
            card_target(CardHelp::EdgeBlending),
            true,
            true,
        );
        sheet(ui.ctx());
    });
    h.run_steps(2);
    assert!(h
        .get_by_label("Open edge blending help")
        .accesskit_node()
        .is_disabled());
    assert!(!is_sheet_open(&h.ctx));
    drop(h);

    let mut applied2 = false;
    let mut h2 = egui_kittest::Harness::new_ui(move |ui| {
        if !applied2 {
            crate::theme::apply(ui.ctx());
            applied2 = true;
        }
        help_link_button(
            ui,
            "Open edge blending help",
            "Edge blending",
            card_target(CardHelp::EdgeBlending),
            false,
            true,
        );
        sheet(ui.ctx());
    });
    h2.run_steps(2);
    h2.get_by_label("Open edge blending help").click();
    h2.run_steps(2);
    assert!(is_sheet_open(&h2.ctx));
    assert!(h2.query_by_label("Copy link").is_some());
    assert!(h2
        .query_by_label_contains("rig/edge-blending.html")
        .is_some());
    assert!(h2.query_by_label_contains(NEWER_DOCS_ONLINE).is_some());
    h2.get_by_label("Close").click();
    h2.run_steps(2);
    assert!(!is_sheet_open(&h2.ctx));
}

/// The page a new person is sent to, written out so that a changed constant is noticed.
const FIRST_LIGHT_PAGE: &str = "docs/get-started/first-light.html";

/// A new person has no projector window open, so the link asks for the web page itself. The
/// harness keeps what the app asked for and opens nothing. A click is three events and
/// `step` runs a frame for each, so what is read is the frame of the release.
#[test]
fn the_newcomers_link_asks_for_the_first_light_page() {
    use crate::editor::ui_tests::app;
    use egui_kittest::kittest::Queryable;
    use lumap_core::project::demo_project;

    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 900.0))
        .build_ui_state(
            |ui, app: &mut crate::editor::LumapApp| app.frame(ui),
            app(Editor::new(demo_project(), None)),
        );
    crate::theme::apply(&h.ctx);
    h.state_mut().panels.home = true;
    h.run_steps(3);
    h.get_by_label("New here? Follow the first show")
        .scroll_to_me();
    h.run_steps(6);
    h.get_by_label("New here? Follow the first show").click();
    h.step();
    let asked: Vec<String> = h
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|c| match c {
            egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(asked, [format!("{DOCS_SITE_ROOT}{FIRST_LIGHT_PAGE}")]);
    assert!(!is_sheet_open(&h.ctx));
}

#[test]
fn palette_start_and_settings_help_entries_obey_projector_safety() {
    use crate::editor::ui_tests::app;
    use egui_kittest::kittest::Queryable;
    use lumap_core::project::demo_project;

    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 900.0))
        .build_ui_state(
            |ui, app: &mut crate::editor::LumapApp| app.frame(ui),
            app(Editor::new(demo_project(), None)),
        );
    crate::theme::apply(&h.ctx);
    h.state_mut().editor.open_outputs.push("left".into());
    h.state_mut().panels.home = true;
    h.run_steps(3);

    // The welcome page is longer than the window since Party now and First light joined
    // it: the link is under the fold until the page is scrolled to it.
    h.get_by_label("New here? Follow the first show")
        .scroll_to_me();
    h.run_steps(20);
    h.get_by_label("New here? Follow the first show").click();
    h.run_steps(2);
    assert!(is_sheet_open(&h.ctx));
    assert!(
        h.query_all_by_label_contains(FIRST_LIGHT_PAGE)
            .next()
            .is_some(),
        "the welcome link leads to the page about lighting up the wall"
    );
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(!is_sheet_open(&h.ctx));

    h.state_mut().panels.home = false;
    h.state_mut().panels.settings_open = true;
    h.run_steps(3);
    assert!(h.query_by_label("Latest releases").is_some());
    assert!(h.query_by_label("Newer docs online").is_some());
    h.get_by_label("Documentation").focus();
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert!(is_sheet_open(&h.ctx));
    h.get_by_label("Close").click();
    h.run_steps(2);
    h.state_mut().panels.settings_open = false;

    for (query, page) in [
        ("Open the documentation", "docs/get-started/window.html"),
        ("Open the first-show tutorial", FIRST_LIGHT_PAGE),
        ("Troubleshooting", "docs/reference/troubleshooting.html"),
    ] {
        h.state_mut().panels.palette.open_fresh();
        h.state_mut().panels.palette.query = query.into();
        h.run_steps(2);
        assert!(h.query_by_label(query).is_some(), "missing {query}");
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
        assert!(is_sheet_open(&h.ctx), "{query} should open QR sheet");
        assert!(
            h.query_all_by_label_contains(page).next().is_some(),
            "{query} should lead to {page}"
        );
        h.get_by_label("Close").click();
        h.run_steps(2);
    }
}

#[test]
fn error_topics_all_resolve_to_valid_troubleshooting_anchors() {
    let root = repo_root();
    let nav_raw = std::fs::read_to_string(root.join("docs/nav.json")).unwrap();
    let nav: NavDoc = serde_json::from_str(&nav_raw).unwrap();
    let nav_pages: BTreeSet<String> = nav
        .sections
        .into_iter()
        .flat_map(|s| s.pages.into_iter().map(|p| p.file))
        .collect();
    let md_ids = md_headings(include_str!(
        "../../../../docs/reference/troubleshooting.md"
    ));

    for &(phrase, target) in ERROR_TOPICS {
        assert_eq!(
            error_topic(phrase),
            target,
            "error_topic({phrase:?}) did not map to its ERROR_TOPICS target"
        );
        assert_valid_target(&root, &nav_pages, phrase, target);
        let (_, frag) = split_target(target);
        let Some(anchor) = frag else {
            panic!("ERROR_TOPICS entry {target:?} must include a heading anchor");
        };
        assert!(
            md_ids.contains(anchor),
            "anchor #{anchor} missing from embedded docs/reference/troubleshooting.md"
        );
        let heading = error_heading(target);
        assert_ne!(
            heading, "Troubleshooting",
            "missing error_heading() match arm for {target}"
        );
        assert_eq!(
            heading_slug(heading),
            anchor,
            "error_heading({target:?}) = {heading:?} does not match anchor #{anchor}"
        );
    }
    assert_eq!(
        error_topic("an unknown unexpected message"),
        TROUBLESHOOTING_TARGET
    );
    assert_eq!(error_heading(TROUBLESHOOTING_TARGET), "Troubleshooting");
}

#[test]
fn status_bar_why_button_opens_troubleshooting_and_disables_in_show_mode() {
    use crate::editor::panels::status_bar::{status_bar, StatusBarCtx};
    use crate::editor::Selection;
    use egui_kittest::kittest::{NodeT, Queryable};
    use lumap_core::project::demo_project;

    struct WhyRig {
        editor: Editor,
        canvas: crate::editor::canvas::CanvasState,
        pace: crate::editor::pace::Pace,
        banner: crate::update::flow::Banner,
        moved: crate::editor::moved::Watch,
        actions: crate::editor::panels::Actions,
    }

    let mut editor = Editor::new(demo_project(), None);
    editor.open_outputs.push("left".into());
    let rig = WhyRig {
        editor,
        canvas: crate::editor::canvas::CanvasState::default(),
        pace: crate::editor::pace::Pace::default(),
        banner: crate::update::flow::Banner::None,
        moved: crate::editor::moved::Watch::default(),
        actions: crate::editor::panels::Actions::default(),
    };
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1280.0, 640.0))
        .build_ui_state(
            |ui, r: &mut WhyRig| {
                if ui.ctx().cumulative_frame_nr() == 0 {
                    crate::theme::apply(ui.ctx());
                    ui.ctx().request_repaint();
                    return;
                }
                let sctx = StatusBarCtx {
                    editor: &r.editor,
                    canvas: &r.canvas,
                    pace: &r.pace,
                    now: std::time::Instant::now(),
                    banner: &r.banner,
                    moved: &r.moved,
                    keeping_room: false,
                    workspace: Workspace::Design,
                    selection: &Selection::None,
                    info_hint: None,
                    cpu: Some("Software rendering active"),
                };
                status_bar(ui, &sctx, &mut r.actions);
                sheet(ui.ctx());
            },
            rig,
        );
    h.run_steps(2);
    let why = h.get_by_label("Why? Opens: The show stutters");
    assert!(!why.accesskit_node().is_disabled());
    why.click();
    h.run_steps(2);
    assert!(is_sheet_open(&h.ctx));
    assert!(
        h.query_all_by_label_contains("reference/troubleshooting.html#the-show-stutters")
            .next()
            .is_some(),
        "Why? should open the troubleshooting anchor for The show stutters"
    );
    h.get_by_label("Close").click();
    h.run_steps(2);
    assert!(!is_sheet_open(&h.ctx));

    h.state_mut().editor.show_mode = true;
    h.run_steps(2);
    assert!(
        h.get_by_label("Why? Opens: The show stutters")
            .accesskit_node()
            .is_disabled(),
        "Why? must be disabled during show_mode"
    );
}
