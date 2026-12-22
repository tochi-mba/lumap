//! Pure diagnosis, camera-expectation comparison, and ranking for "It looks wrong".

use crate::editor::moved::Watch;
use crate::editor::panels::scan::{preflight, studio};
use crate::editor::scan::{DriftReport, ScanData, CAMERA_MOVED};
use crate::editor::state::{CameraFreeFix, CameraFreeIssue, Fix, PlacedReport};
use crate::editor::Editor;
use lumap_sources::camera_hub::Health;
use lumap_sources::Frame;
use lumap_vision::glare::{GlareKind, GlareReport};
use lumap_vision::Gray;
use std::collections::HashMap;

/// What the user sees wrong on the wall: the six small drawings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Symptom {
    /// No image at all on the wall.
    NothingThere,
    /// Projected picture shifted off its surfaces or objects.
    SlidOff,
    /// Picture is dim or washed out.
    TooDark,
    /// Picture or text looks soft or out of focus.
    Blurred,
    /// Shiny glare patch or stray spill on/around a surface.
    BrightSpot,
    /// Picture, video, or camera feed stopped moving.
    Frozen,
}

impl Symptom {
    /// The six drawings in display order.
    pub const ALL: [Self; 6] = [
        Self::NothingThere,
        Self::SlidOff,
        Self::TooDark,
        Self::Blurred,
        Self::BrightSpot,
        Self::Frozen,
    ];

    /// Short plain-English card title.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::NothingThere => "Nothing there",
            Self::SlidOff => "Slid off",
            Self::TooDark => "Too dark",
            Self::Blurred => "Blurred",
            Self::BrightSpot => "A bright spot",
            Self::Frozen => "Frozen",
        }
    }

    /// Plain-English tooltip for this drawing card.
    #[must_use]
    pub const fn hint(self) -> &'static str {
        match self {
            Self::NothingThere => "The wall is blank where a picture should be",
            Self::SlidOff => "The picture moved off its surfaces or edges",
            Self::TooDark => "The picture is too dim or washed out by room light",
            Self::Blurred => "Edges, text, or details look soft or doubled",
            Self::BrightSpot => "A shiny patch or stray light stands out too brightly",
            Self::Frozen => "Motion, video, or the camera picture stopped moving",
        }
    }
}

/// One primary 1-click action offered at the end of a diagnosis.
#[derive(Debug, Clone, PartialEq)]
pub enum LooksWrongFix {
    /// Apply a camera-free check fix directly.
    Free(CameraFreeFix),
    /// Bring Master to full brightness.
    TurnUpMaster,
    /// Flash projector names on the walls.
    IdentifyProjectors,
    /// Run the white/black projector position check.
    CheckPosition,
    /// Run the 2-second drift check.
    CheckDrift,
    /// Shift scans to match a bumped camera `(dx, dy)`.
    FollowCamera((f64, f64)),
    /// Re-align surfaces to moved projectors.
    Realign,
    /// Check surface outlines against real room edges.
    CheckAlignment,
    /// Run a fresh room scan.
    Rescan,
    /// Run a slower careful scan suited to daylight.
    ScanCareful,
    /// Run a glare / stray-light check for this projector.
    CheckGlare(String),
    /// Dim a surface by a quarter to tame glare.
    DimSurface(String),
    /// Mask out a bright glare patch `(projector, optional surface, norm rect)`.
    MaskGlare((String, Option<String>, [f64; 4])),
    /// Run a close-up pass on unsure spots.
    SharpenUnsure,
    /// Reopen a stuck or quiet camera.
    RetryCamera(String),
    /// Open Rig workspace.
    OpenRig,
    /// Open Design workspace.
    OpenDesign,
    /// Open Ambient workspace.
    OpenAmbient,
    /// Open Perform workspace.
    OpenPerform,
    /// Open Settings window.
    OpenSettings,
}

impl LooksWrongFix {
    /// Button text for this fix.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Self::Free(f) => free_fix_label(f),
            Self::TurnUpMaster => "Turn up Master".into(),
            Self::IdentifyProjectors => "Identify projectors".into(),
            Self::CheckPosition => Fix::CheckPosition.label().into(),
            Self::CheckDrift => "Check projector drift".into(),
            Self::FollowCamera(_) | Self::Realign => Fix::Realign.label().into(),
            Self::CheckAlignment => "Check alignment of all surfaces".into(),
            Self::Rescan => Fix::Rescan.label().into(),
            Self::ScanCareful => "Scan carefully".into(),
            Self::CheckGlare(_) => "Check glare".into(),
            Self::DimSurface(id) => studio::dim_words(id),
            Self::MaskGlare((_, sid, _)) => studio::cut_words(sid.as_deref()),
            Self::SharpenUnsure => studio::SHARPEN.into(),
            Self::RetryCamera(_) => preflight::RETRY_CAMERA.into(),
            Self::OpenRig => Fix::Setup.label().into(),
            Self::OpenDesign => Fix::Map.label().into(),
            Self::OpenAmbient => Fix::Ambient.label().into(),
            Self::OpenPerform => "Open Perform".into(),
            Self::OpenSettings => Fix::Settings.label().into(),
        }
    }
}

fn free_fix_label(fix: &CameraFreeFix) -> String {
    match fix {
        CameraFreeFix::Readiness(Fix::MasterFull) => "Turn up Master".into(),
        CameraFreeFix::Readiness(f) => f.label().into(),
        CameraFreeFix::OpenProjectors => "Open projectors".into(),
        CameraFreeFix::ResumeWall => "Let it follow again".into(),
        CameraFreeFix::TakeOffPatterns => "Take the pattern off".into(),
        CameraFreeFix::TakeOffTool => "Take it off".into(),
        CameraFreeFix::RelinkSource(_) => "Find missing file...".into(),
        CameraFreeFix::OpenPracticeWall => "Open Practice wall".into(),
        CameraFreeFix::LightenContent => Fix::Map.label().into(),
    }
}

/// One ranked explanation: one sentence plus one primary fix button.
#[derive(Debug, Clone, PartialEq)]
pub struct DiagnosisCandidate {
    /// Machine tag for test assertions / deduplication.
    pub code: &'static str,
    /// One plain-English sentence telling the user what is wrong.
    pub sentence: String,
    /// Primary 1-click fix button.
    pub fix: LooksWrongFix,
}

/// Result of comparing a live camera picture against what lumap expects the projector to draw.
#[derive(Debug, Clone, PartialEq)]
pub struct CameraExpectationComparison {
    /// Projector id this comparison was computed for.
    pub projector: String,
    /// Mean expected brightness (`0..=1`) inside scanned projector reach.
    pub expected_mean: f32,
    /// Mean observed camera brightness (`0..=1`) inside scanned projector reach.
    pub observed_mean: f32,
    /// Mean observed lift above the scan's black baseline (`0..=1`).
    pub observed_lift: f32,
    /// Mean brightness observed outside scanned reach (`0..=1`), if any unmapped pixels exist.
    pub outside_lift: Option<f32>,
    /// Share of pixels inside reach clipped near full white (`>= 245`) while expected is lower.
    pub hotspot_share: f32,
    /// Spatial correlation / cosine match (`-1..=1`) between expected and observed lift.
    pub spatial_match: f32,
}

/// Compares `observed` live camera frame with `scan` and `expected_proj` (`160x90` luma).
#[must_use]
pub fn compare_camera_expectation(
    observed: &Frame,
    scan: &ScanData,
    expected_proj: Option<&Gray>,
) -> Option<CameraExpectationComparison> {
    if observed.width == 0 || observed.height == 0 || !observed.is_consistent() {
        return None;
    }
    let (cw, ch) = (scan.corr.cam_w, scan.corr.cam_h);
    if cw == 0 || ch == 0 {
        return None;
    }
    let step_x = (cw / 48).max(1);
    let step_y = (ch / 27).max(1);
    let pw = f64::from(scan.corr.proj_w.max(1));
    let ph = f64::from(scan.corr.proj_h.max(1));

    let mut exp_vals = Vec::new();
    let mut obs_lifts = Vec::new();
    let mut obs_sum = 0.0f64;
    let mut exp_sum = 0.0f64;
    let mut lift_sum = 0.0f64;
    let mut hotspots = 0usize;
    let mut in_count = 0usize;
    let mut out_lift_sum = 0.0f64;
    let mut out_count = 0usize;

    for cy in (0..ch).step_by(step_y as usize) {
        let v = (f64::from(cy) + 0.5) / f64::from(ch);
        let oy = ((v * f64::from(observed.height)) as u32).min(observed.height - 1);
        for cx in (0..cw).step_by(step_x as usize) {
            let u = (f64::from(cx) + 0.5) / f64::from(cw);
            let ox = ((u * f64::from(observed.width)) as u32).min(observed.width - 1);
            let px = observed.pixel(i64::from(ox), i64::from(oy));
            let obs_luma =
                0.2126 * f64::from(px[0]) + 0.7152 * f64::from(px[1]) + 0.0722 * f64::from(px[2]);
            let black_luma = f64::from(scan.black.get(cx, cy));
            let white_luma = f64::from(scan.white.get(cx, cy));
            let lift = (obs_luma - black_luma).max(0.0) / 255.0;

            let Some(p) = scan.corr.get(cx, cy) else {
                out_lift_sum += lift;
                out_count += 1;
                continue;
            };
            let nx = (p.x / pw).clamp(0.0, 1.0);
            let ny = (p.y / ph).clamp(0.0, 1.0);
            let proj_expected = expected_proj.map_or(1.0, |g| {
                let gx = ((nx * f64::from(g.width)) as u32).min(g.width.saturating_sub(1));
                let gy = ((ny * f64::from(g.height)) as u32).min(g.height.saturating_sub(1));
                f64::from(g.get(gx, gy)) / 255.0
            });
            let cam_expected_lift = ((white_luma - black_luma).max(0.0) / 255.0) * proj_expected;

            in_count += 1;
            obs_sum += obs_luma / 255.0;
            exp_sum += proj_expected;
            lift_sum += lift;
            if obs_luma >= 245.0 && proj_expected < 0.78 {
                hotspots += 1;
            }
            exp_vals.push(cam_expected_lift);
            obs_lifts.push(lift);
        }
    }
    if in_count == 0 {
        return None;
    }
    let spatial_match = cosine_similarity(&exp_vals, &obs_lifts);
    Some(CameraExpectationComparison {
        projector: scan.projector.clone(),
        expected_mean: (exp_sum / in_count as f64) as f32,
        observed_mean: (obs_sum / in_count as f64) as f32,
        observed_lift: (lift_sum / in_count as f64) as f32,
        outside_lift: (out_count > 0).then(|| (out_lift_sum / out_count as f64) as f32),
        hotspot_share: hotspots as f32 / in_count as f32,
        spatial_match,
    })
}

fn cosine_similarity(a: &[f64], b: &[f64]) -> f32 {
    let mut dot = 0.0f64;
    let mut na = 0.0f64;
    let mut nb = 0.0f64;
    for (&x, &y) in a.iter().zip(b) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    let denom = (na * nb).sqrt();
    if denom <= 1e-6 {
        0.0
    } else {
        (dot / denom).clamp(-1.0, 1.0) as f32
    }
}

/// Summary of focus quality across a ready scan.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ScanFocusSummary {
    /// Percentage of measured pixels that are sharp (`0..=100`).
    pub sharp_pct: f64,
    /// Percentage of measured pixels that are soft (`0..=100`).
    pub soft_pct: f64,
    /// Percentage of measured pixels that are blurred (`0..=100`).
    pub blurred_pct: f64,
    /// True if any pixel was measured.
    pub has_data: bool,
}

/// Summarizes focus sharpness across `scan`.
#[must_use]
pub fn summarize_scan_focus(scan: &ScanData) -> ScanFocusSummary {
    if scan.sharp.width == 0 || scan.sharp.height == 0 {
        return ScanFocusSummary::default();
    }
    let field = lumap_vision::focus::field(&scan.sharp, &scan.map, 48);
    if !field.any() {
        return ScanFocusSummary::default();
    }
    let (mut sharp, mut soft, mut blurred, mut total) = (0usize, 0usize, 0usize, 0usize);
    for &p in &field.px {
        if let Some(px) = p {
            total += 1;
            match lumap_vision::focus::Band::of(f64::from(px)) {
                lumap_vision::focus::Band::Sharp => sharp += 1,
                lumap_vision::focus::Band::Soft => soft += 1,
                lumap_vision::focus::Band::Blurred => blurred += 1,
            }
        }
    }
    if total == 0 {
        return ScanFocusSummary::default();
    }
    let d = total as f64;
    ScanFocusSummary {
        sharp_pct: sharp as f64 / d * 100.0,
        soft_pct: soft as f64 / d * 100.0,
        blurred_pct: blurred as f64 / d * 100.0,
        has_data: true,
    }
}

/// Snapshot of live editor/camera/pace inputs used to rank diagnoses cleanly and testably.
pub struct DiagInput<'a> {
    /// Current editor state.
    pub editor: &'a Editor,
    /// Camera-free issues already computed.
    pub free_issues: &'a [CameraFreeIssue],
    /// Latest projector position check reports.
    pub placed_reports: &'a [PlacedReport],
    /// Latest drift check reports.
    pub drift: Option<&'a [DriftReport]>,
    /// Camera moved watch state.
    pub moved: &'a Watch,
    /// Latest glare reports per projector.
    pub glare_reports: &'a HashMap<String, GlareReport>,
    /// Main camera device key (if any).
    pub camera_device: Option<&'a str>,
    /// Main camera health (if any).
    pub camera_health: Option<&'a Health>,
    /// Optional live camera expectation comparison.
    pub cam_cmp: Option<&'a CameraExpectationComparison>,
}

fn push_unique(
    out: &mut Vec<DiagnosisCandidate>,
    code: &'static str,
    sentence: impl Into<String>,
    fix: LooksWrongFix,
) {
    if !out.iter().any(|c| c.code == code) {
        out.push(DiagnosisCandidate {
            code,
            sentence: sentence.into(),
            fix,
        });
    }
}

/// Ranks candidate causes for `symptom` from `input`, starting with the likeliest.
#[must_use]
pub fn diagnose_symptom(input: &DiagInput<'_>, symptom: Symptom) -> Vec<DiagnosisCandidate> {
    let mut out = Vec::new();
    match symptom {
        Symptom::NothingThere => rank_nothing_there(input, &mut out),
        Symptom::SlidOff => rank_slid_off(input, &mut out),
        Symptom::TooDark => rank_too_dark(input, &mut out),
        Symptom::Blurred => rank_blurred(input, &mut out),
        Symptom::BrightSpot => rank_bright_spot(input, &mut out),
        Symptom::Frozen => rank_frozen(input, &mut out),
    }
    out
}

fn rank_nothing_there(input: &DiagInput<'_>, out: &mut Vec<DiagnosisCandidate>) {
    for issue in input.free_issues {
        if matches!(
            issue.code,
            "no_open_outputs"
                | "unplugged"
                | "blackout"
                | "master_zero"
                | "wall_held"
                | "no_lit_surface"
                | "missing_file"
                | "broken_file"
                | "missing_source"
                | "ambient_dark"
                | "overlay"
        ) {
            push_unique(
                out,
                issue.code,
                issue.sentence.clone(),
                LooksWrongFix::Free(issue.fix.clone()),
            );
        }
    }
    if let Some(cmp) = input.cam_cmp {
        if cmp.expected_mean > 0.12 && cmp.observed_lift < 0.04 {
            push_unique(
                out,
                "cam_no_light",
                format!(
                    "Lumap is drawing on {}, but the camera sees no light on the wall; check projector power, cable, and lens cap.",
                    cmp.projector
                ),
                LooksWrongFix::IdentifyProjectors,
            );
        }
    }
    if let Some(moved) = input.placed_reports.iter().find(|r| r.moved == Some(true)) {
        push_unique(out, "moved_off", moved.say.clone(), LooksWrongFix::Realign);
    }
    if !input.editor.scans.ready().is_empty() {
        push_unique(
            out,
            "check_position",
            "Check whether the projector moved off the scanned wall.",
            LooksWrongFix::CheckPosition,
        );
    }
    push_unique(
        out,
        "identify",
        "Flash each projector's name on the wall to see which display it is on.",
        LooksWrongFix::IdentifyProjectors,
    );
    push_unique(
        out,
        "open_rig",
        "Check that the projector is placed on the right display in Rig.",
        LooksWrongFix::OpenRig,
    );
}

fn rank_slid_off(input: &DiagInput<'_>, out: &mut Vec<DiagnosisCandidate>) {
    if let Some((dx, dy)) = input.moved.can_realign() {
        let msg = input.moved.notice().unwrap_or_else(|| {
            "The camera moved since the scan, so everything looks shifted.".into()
        });
        push_unique(
            out,
            "camera_moved",
            msg,
            LooksWrongFix::FollowCamera((dx, dy)),
        );
    }
    if let Some(moved) = input.placed_reports.iter().find(|r| r.moved == Some(true)) {
        push_unique(
            out,
            "projector_moved",
            moved.say.clone(),
            LooksWrongFix::Realign,
        );
    }
    if let Some(drift) = input.drift {
        // With the camera elsewhere a re-align would move every surface wrongly.
        if drift.iter().any(|d| d.camera_moved > CAMERA_MOVED) {
            push_unique(
                out,
                "camera_moved_far",
                "The camera moved too far since the scan; scan the room again.",
                LooksWrongFix::Rescan,
            );
        } else if let Some(d) = drift.iter().find(|d| d.mean >= 2.0) {
            push_unique(
                out,
                "drift_moved",
                format!(
                    "Projector {} slid {:.0} px since the scan.",
                    d.projector, d.mean
                ),
                LooksWrongFix::Realign,
            );
        }
    }
    if let Some(cmp) = input.cam_cmp {
        let spilled = cmp
            .outside_lift
            .is_some_and(|out_l| out_l > cmp.observed_lift * 1.15 && out_l > 0.04);
        if cmp.expected_mean > 0.12 && (cmp.spatial_match < 0.25 || spilled) {
            push_unique(
                out,
                "cam_mismatch_shift",
                format!(
                    "The live camera sees {}'s picture away from where the scan expects it.",
                    cmp.projector
                ),
                LooksWrongFix::CheckPosition,
            );
        }
    }
    let has_scan = !input.editor.scans.ready().is_empty();
    if has_scan {
        push_unique(
            out,
            "check_position",
            "Run the position check to see whether the projector or camera moved.",
            LooksWrongFix::CheckPosition,
        );
        push_unique(
            out,
            "check_drift",
            "Run the quick 2-second drift check to see if any projector shifted.",
            LooksWrongFix::CheckDrift,
        );
        push_unique(
            out,
            "check_alignment",
            "Measure each surface's outline against the real wall edges.",
            LooksWrongFix::CheckAlignment,
        );
        push_unique(
            out,
            "rescan",
            "Scan the room again if the projector or camera was moved.",
            LooksWrongFix::Rescan,
        );
    } else {
        push_unique(
            out,
            "open_design",
            "No room scan is loaded; drag the surface corners back onto the object in Design.",
            LooksWrongFix::OpenDesign,
        );
    }
}

fn rank_too_dark(input: &DiagInput<'_>, out: &mut Vec<DiagnosisCandidate>) {
    for issue in input.free_issues {
        if matches!(issue.code, "blackout" | "master_zero" | "ambient_dark") {
            push_unique(
                out,
                issue.code,
                issue.sentence.clone(),
                LooksWrongFix::Free(issue.fix.clone()),
            );
        }
    }
    if input.editor.project.master < 0.9 {
        let pct = (input.editor.project.master * 100.0).round();
        push_unique(
            out,
            "master_low",
            format!("Master is at {pct:.0}%, holding the whole show down."),
            LooksWrongFix::TurnUpMaster,
        );
    }
    let daylight_luma = input.editor.room_light.is_some_and(|rl| rl.luma > 0.35);
    let scan_washed = input
        .editor
        .scans
        .ready()
        .iter()
        .any(|s| s.stats.troubles.iter().any(|t| t.kind == "washed"));
    let cam_washed = input
        .cam_cmp
        .is_some_and(|c| c.observed_mean > 0.45 && c.observed_lift < 0.08);
    if daylight_luma || scan_washed || cam_washed {
        push_unique(
            out,
            "daylight_washout",
            "Room light or daylight is washing out the projector; dim the room lights or draw the curtains.",
            LooksWrongFix::ScanCareful,
        );
    }
    if let Some(dim_sf) = input
        .editor
        .project
        .surfaces
        .iter()
        .find(|s| s.visible && (s.level < 0.65 || s.opacity < 0.65))
    {
        let pct = ((dim_sf.level * dim_sf.opacity) * 100.0).round();
        push_unique(
            out,
            "surface_dim",
            format!("Surface {} is turned down to {pct:.0}%.", dim_sf.id),
            LooksWrongFix::OpenDesign,
        );
    }
    if input.editor.project.ambient.level < 0.65 {
        push_unique(
            out,
            "ambient_low",
            "Ambient scene brightness is turned down.",
            LooksWrongFix::OpenAmbient,
        );
    }
    push_unique(
        out,
        "room_light_adapt",
        "Turn on room-light adaptation in Ambient or brighten the surface content.",
        LooksWrongFix::OpenAmbient,
    );
}

fn rank_blurred(input: &DiagInput<'_>, out: &mut Vec<DiagnosisCandidate>) {
    for scan in input.editor.scans.ready() {
        let focus = summarize_scan_focus(&scan);
        let soft_or_blur = focus.soft_pct + focus.blurred_pct;
        let has_blur_trouble = scan.stats.troubles.iter().any(|t| t.kind == "blurred");
        if (focus.has_data && soft_or_blur >= 25.0) || has_blur_trouble {
            push_unique(
                out,
                "scan_blur",
                format!(
                    "The scan measured soft or blurred areas on {} ({soft_or_blur:.0}% of the wall); focus the projector lens or sharpen unsure spots.",
                    scan.projector
                ),
                LooksWrongFix::SharpenUnsure,
            );
            break;
        }
    }
    push_unique(
        out,
        "focus_ring",
        "Turn the projector's focus ring on the wall, or move small text onto a sharper surface.",
        LooksWrongFix::OpenDesign,
    );
    if !input.editor.scans.ready().is_empty() {
        push_unique(
            out,
            "check_alignment",
            "If edges look doubled across overlapping projectors, check alignment of all surfaces.",
            LooksWrongFix::CheckAlignment,
        );
        push_unique(
            out,
            "rescan",
            "After refocussing the lens, scan the room again.",
            LooksWrongFix::Rescan,
        );
    }
}

fn rank_bright_spot(input: &DiagInput<'_>, out: &mut Vec<DiagnosisCandidate>) {
    for (proj, report) in input.glare_reports {
        if let Some(spot) = report.spots.first() {
            let pct = (spot.peak_luma * 100.0).round();
            let sentence = match (spot.kind, spot.surface_id.as_deref()) {
                (GlareKind::StrayLight, _) => {
                    format!(
                        "Light is spilling outside your surfaces on {proj} ({pct:.0}% brightness)."
                    )
                }
                (GlareKind::GlareHotspot, Some(sid)) => {
                    format!("A shiny glare patch stands out on {sid} ({pct:.0}% brightness).")
                }
                (GlareKind::GlareHotspot, None) => {
                    format!("A shiny glare patch stands out on {proj} ({pct:.0}% brightness).")
                }
                (GlareKind::PaleOverdrive, Some(sid)) => {
                    format!("Pale paint on {sid} is lit too brightly ({pct:.0}% brightness).")
                }
                (GlareKind::PaleOverdrive, None) => {
                    format!("A pale patch on {proj} is lit too brightly ({pct:.0}% brightness).")
                }
            };
            let fix = if let Some(sid) = &spot.surface_id {
                LooksWrongFix::DimSurface(sid.clone())
            } else if let Some(norm) = spot.projector_norm_rect {
                LooksWrongFix::MaskGlare((proj.clone(), None, norm))
            } else {
                LooksWrongFix::OpenDesign
            };
            push_unique(out, "glare_spot", sentence, fix);
            if let Some(norm) = spot.projector_norm_rect {
                push_unique(
                    out,
                    "glare_mask",
                    "Cut that bright spot out with a mask.",
                    LooksWrongFix::MaskGlare((proj.clone(), spot.surface_id.clone(), norm)),
                );
            }
        }
    }
    if input.cam_cmp.is_some_and(|c| c.hotspot_share > 0.02) {
        if let Some(proj) = input.cam_cmp.map(|c| c.projector.clone()) {
            push_unique(
                out,
                "cam_hotspot",
                format!("The camera sees a bright glare patch on {proj} right now."),
                LooksWrongFix::CheckGlare(proj),
            );
        }
    }
    if let Some(proj) = input
        .editor
        .scans
        .ready()
        .first()
        .map(|s| s.projector.clone())
    {
        push_unique(
            out,
            "check_glare",
            "Run a glare check to locate shiny patches or stray light and dim them.",
            LooksWrongFix::CheckGlare(proj),
        );
    }
    push_unique(
        out,
        "lower_surface",
        "Lower the bright surface's level or add a cut-out mask in Design.",
        LooksWrongFix::OpenDesign,
    );
}

fn rank_frozen(input: &DiagInput<'_>, out: &mut Vec<DiagnosisCandidate>) {
    for issue in input.free_issues {
        if matches!(
            issue.code,
            "wall_held" | "slow_drawing" | "lagging_video" | "camera_borrowing"
        ) {
            push_unique(
                out,
                issue.code,
                issue.sentence.clone(),
                LooksWrongFix::Free(issue.fix.clone()),
            );
        }
    }
    if input.editor.cues.paused.is_some() {
        push_unique(
            out,
            "cues_paused",
            "Show cue playback is paused.",
            LooksWrongFix::OpenPerform,
        );
    }
    if let Some(health) = input.camera_health {
        if health.reason.is_trouble() {
            let dev = input.camera_device.unwrap_or("").to_string();
            push_unique(
                out,
                "camera_frozen",
                health.say(),
                LooksWrongFix::RetryCamera(dev),
            );
        }
    }
    if input.editor.power.pause_previews && !input.editor.show_mode {
        push_unique(
            out,
            "eco_pause",
            "Power saving is pausing live previews while on battery.",
            LooksWrongFix::OpenSettings,
        );
    }
    push_unique(
        out,
        "open_design_frozen",
        "Check whether the surface's video or generator is paused in Design.",
        LooksWrongFix::OpenDesign,
    );
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;
    use lumap_sources::camera_hub::Reason;
    use lumap_sources::Frame;
    use lumap_vision::glare::GlareSpot;

    fn base_input<'a>(
        editor: &'a Editor,
        free_issues: &'a [CameraFreeIssue],
        placed_reports: &'a [PlacedReport],
        moved: &'a Watch,
        glare_reports: &'a HashMap<String, GlareReport>,
    ) -> DiagInput<'a> {
        DiagInput {
            editor,
            free_issues,
            placed_reports,
            drift: None,
            moved,
            glare_reports,
            camera_device: None,
            camera_health: None,
            cam_cmp: None,
        }
    }

    #[test]
    fn moved_projector_ranks_realign_first_and_did_not_help_steps_cleanly() {
        let mut e = Editor::new(demo_project(), None);
        e.scans
            .put(crate::editor::wall::tests::leaning_scan("left"));
        let free = Vec::new();
        let moved_watch = Watch::default();
        let glare = HashMap::new();
        let reports = vec![PlacedReport {
            projector: "left".into(),
            moved: Some(true),
            say: "left has moved since its scan.".into(),
        }];
        let input = base_input(&e, &free, &reports, &moved_watch, &glare);
        let ranked = diagnose_symptom(&input, Symptom::SlidOff);
        assert_eq!(ranked[0].code, "projector_moved");
        assert_eq!(ranked[0].fix, LooksWrongFix::Realign);
        assert!(ranked.len() >= 3);
        assert_ne!(ranked[1].code, ranked[0].code);
    }

    #[test]
    fn a_camera_that_moved_far_is_answered_with_a_scan_and_never_a_realign() {
        let mut e = Editor::new(demo_project(), None);
        e.scans
            .put(crate::editor::wall::tests::leaning_scan("left"));
        let (free, watch, glare) = (Vec::new(), Watch::default(), HashMap::new());
        let fixes = |camera_moved: f64| -> Vec<LooksWrongFix> {
            let drift = [crate::editor::scan::DriftReport {
                projector: "left".into(),
                mean: 9.0,
                max: 12.0,
                camera_moved,
            }];
            let mut input = base_input(&e, &free, &[], &watch, &glare);
            input.drift = Some(&drift);
            let ranked = diagnose_symptom(&input, Symptom::SlidOff);
            ranked.into_iter().map(|c| c.fix).collect()
        };
        let far = fixes(CAMERA_MOVED * 2.0);
        assert!(far.contains(&LooksWrongFix::Rescan));
        assert!(!far.contains(&LooksWrongFix::Realign));
        assert!(fixes(0.0).contains(&LooksWrongFix::Realign));
    }

    #[test]
    fn bright_spot_and_frozen_camera_pick_exact_top_fixes() {
        let mut e = Editor::new(demo_project(), None);
        e.scans
            .put(crate::editor::wall::tests::leaning_scan("left"));
        let free = Vec::new();
        let moved_watch = Watch::default();
        let mut glare = HashMap::new();
        glare.insert(
            "left".into(),
            GlareReport {
                projector: "left".into(),
                spots: vec![GlareSpot {
                    kind: GlareKind::GlareHotspot,
                    camera_rect: [0, 0, 80, 80],
                    projector_rect: None,
                    projector_norm_rect: Some([0.1, 0.1, 0.2, 0.2]),
                    mean_luma: 0.5,
                    peak_luma: 0.92,
                    surface_id: Some("wall-left".into()),
                }],
                max_window_luma: 0.92,
                stray_fraction: 0.01,
            },
        );
        let input = base_input(&e, &free, &[], &moved_watch, &glare);
        let bright = diagnose_symptom(&input, Symptom::BrightSpot);
        assert_eq!(bright[0].code, "glare_spot");
        assert_eq!(bright[0].fix, LooksWrongFix::DimSurface("wall-left".into()));
        assert_eq!(bright[1].code, "glare_mask");

        let health = Health {
            reason: Reason::Frozen,
            detail: String::new(),
        };
        let mut input2 = base_input(&e, &free, &[], &moved_watch, &glare);
        input2.camera_device = Some("cam0");
        input2.camera_health = Some(&health);
        let frozen = diagnose_symptom(&input2, Symptom::Frozen);
        assert_eq!(frozen[0].code, "camera_frozen");
        assert_eq!(frozen[0].fix, LooksWrongFix::RetryCamera("cam0".into()));
    }

    #[test]
    fn camera_expectation_comparison_flags_dark_wall_and_hotspot() {
        let scan = crate::editor::wall::tests::leaning_scan("left");
        let expected = Gray::from_fn(160, 90, |_, _| 200);
        let dark_cam = Frame::solid(scan.corr.cam_w, scan.corr.cam_h, [0, 0, 0, 255]);
        let cmp = compare_camera_expectation(&dark_cam, &scan, Some(&expected)).unwrap();
        assert!(cmp.expected_mean > 0.7);
        assert!(cmp.observed_lift < 0.02);

        let dim_expected = Gray::from_fn(160, 90, |_, _| 40);
        let hot_cam = Frame::solid(scan.corr.cam_w, scan.corr.cam_h, [255, 255, 255, 255]);
        let hot = compare_camera_expectation(&hot_cam, &scan, Some(&dim_expected)).unwrap();
        assert!(hot.hotspot_share > 0.5);
    }
}
