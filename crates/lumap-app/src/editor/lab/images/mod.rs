//! What the lab reports: the show as JSON, PNGs of camera photos, scans and what the camera's
//! vision sees, drawn so a person (or an AI looking at the picture) can judge them at a glance.

use super::super::state::room_edges::EdgeRow;
use super::super::LumapApp;
use eframe::egui;
use lumap_control::lab::{Reply, ScanImage};
use lumap_core::geom::Vec2;
use lumap_session::scan::map_room::{places, Doubt, Standing};
use lumap_vision::{Gray, Rgba};
use serde_json::{json, Value};
use std::time::Instant;

/// A sortable timestamp for folder names.
pub fn stamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    format!("{secs}")
}

/// An RGBA buffer as a fast-compressed PNG reply.
#[allow(clippy::needless_pass_by_value)]
pub fn png_reply(width: u32, height: u32, rgba: Vec<u8>) -> Reply {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    use image::{ExtendedColorType, ImageEncoder};
    let expected = width as usize * height as usize * 4;
    if rgba.len() != expected || width == 0 || height == 0 {
        return Reply::Error(500, "image has the wrong size".into());
    }
    let mut bytes = Vec::with_capacity(expected / 4 + 128);
    match PngEncoder::new_with_quality(&mut bytes, CompressionType::Fast, FilterType::Sub)
        .write_image(&rgba, width, height, ExtendedColorType::Rgba8)
    {
        Ok(()) => Reply::Png(bytes),
        Err(e) => Reply::Error(500, e.to_string()),
    }
}

/// A screenshot as a PNG reply.
pub fn color_image_png(img: &egui::ColorImage) -> Reply {
    let rgba: Vec<u8> = img
        .pixels
        .iter()
        .flat_map(egui::Color32::to_array)
        .collect();
    png_reply(img.size[0] as u32, img.size[1] as u32, rgba)
}

/// The show, the editor and the camera, as the lab's `/lab/state`.
#[allow(clippy::too_many_lines)]
pub fn state(app: &mut LumapApp) -> Value {
    let e = &app.editor;
    let r = e.readiness();
    let checks: Vec<Value> = e
        .preflight_beside(
            &app.monitors,
            app.editor_monitor.as_deref(),
            app.panels.ffmpeg_ok,
        )
        .into_iter()
        .map(|c| json!({ "ok": c.ok, "text": c.text, "fix": c.fix.map(lumap_session::state::Fix::label) }))
        .collect();
    let projectors: Vec<Value> = e
        .project
        .outputs
        .iter()
        .map(|o| {
            let scan = e.scans.get(&o.id).map(|s| {
                json!({
                    "coverage": s.stats.coverage,
                    "valid_fraction": s.stats.valid_fraction,
                    // The share of the seen projector pixels filled in rather than read.
                    "filled_fraction": s.map.filled_fraction(),
                    "found": s.found.len(),
                    "taken": s.stats.taken,
                    "troubles": s.stats.troubles.iter().map(|t| json!({
                        "kind": t.kind, "area": t.area, "clipped": t.clipped,
                        "unread": t.unread, "text": t.text,
                    })).collect::<Vec<_>>(),
                })
            });
            // A scan the show names and does not have says why, where it used to read as none.
            let scan = scan.or_else(|| {
                if e.scans.loading(&o.id) {
                    Some(json!({ "loading": true }))
                } else {
                    e.scans.error(&o.id).map(|why| json!({ "error": why }))
                }
            });
            json!({
                "id": o.id,
                "size": [o.width, o.height],
                "enabled": o.enabled,
                "placement": o.placement.as_ref().map(|p| json!({ "display": p.monitor, "x": p.x, "y": p.y })),
                "window_open": e.open_outputs.contains(&o.id),
                "overlay": o.overlay.map(lumap_core::project::Overlay::label),
                "scan": scan,
            })
        })
        .collect();
    let surfaces: Vec<Value> = e
        .project
        .surfaces
        .iter()
        .map(|s| {
            json!({
                "id": s.id,
                "projector": s.output,
                "content": s.source,
                "visible": s.visible,
                "opacity": s.opacity,
                "level": s.level,
                "blend": s.blend_mode,
                "locked": s.locked,
                "points": s.warp.points().iter().map(|p| [p.x, p.y]).collect::<Vec<_>>(),
                "cutouts": s.masks.len(),
                "seen": seen_json(e, s),
                "occlusion": occlusion_note_json(e, s),
                "usable_area": usable_area_json(e, s),
            })
        })
        .collect();
    let content: Vec<Value> = e
        .project
        .sources
        .iter()
        .map(|s| json!({ "id": s.id, "kind": s.kind.label(), "live": e.sources.frame(&s.id).is_some(), "behind": e.sources.behind(&s.id), "trouble": e.trouble_with(&s.id).map(|t| t.said()) }))
        .collect();
    let cues: Vec<Value> = e
        .project
        .cues
        .iter()
        .enumerate()
        .map(|(i, c)| json!({ "id": c.id, "name": c.name, "fade": c.fade_seconds, "follow": c.follow_seconds, "waits_for_go": !e.cue_goes_on(i), "running": e.cues.current == Some(i) }))
        .collect();
    let run = e.transport(e.sources.time());
    let songs: Vec<Value> = e
        .project
        .soundtrack
        .tracks
        .iter()
        .map(|t| json!({ "name": t.label(), "path": t.path, "seconds": t.seconds }))
        .collect();
    let music = json!({
        "songs": songs,
        "seconds": e.project.soundtrack.seconds(),
        "crossfade": e.project.soundtrack.crossfade,
        "playing": e.jukebox.playing(),
        "making": e.maker.doing,
        "ready_and_waiting": e.new_show_note(),
        "made": e.has_made_show(),
    });
    let step = app.panels.workspace;
    let counting = e.countdown_remaining(e.sources.time());
    let counting_down = counting.map(|(left, _, _)| left);
    let mut state = json!({
        "version": env!("CARGO_PKG_VERSION"),
        "home": app.panels.home,
        "step": { "number": step.number(), "label": step.label() },
        "show": { "name": e.project.name, "path": e.path.as_ref().map(|p| p.display().to_string()), "dirty": e.dirty },
        "live": e.show_mode,
        "blackout": e.project.blackout,
        "master": e.project.master,
        "selection": format!("{:?}", e.selection),
        "status": e.status,
        "readiness": { "projectors": r.projectors, "projectors_open": r.projectors_open, "surfaces": r.surfaces, "surfaces_with_content": r.surfaces_with_content, "cues": r.cues },
        "preflight": checks,
        "displays_held_on": app.displays_held(),
        "projectors": projectors,
        "surfaces": surfaces,
        "content": content,
        "cues": cues,
        "music": music,
        "ambient": super::ambient::state(e),
        "game": super::game::state(app),
        "automations": super::game::automations_state(app),
        "companion": e.companion_api_json(),
        "run": run.map(|t| json!({ "elapsed": t.elapsed, "total": t.total, "song": t.song, "next_in": t.next_in })),
        "camera": camera_info(app),
        "camera_busy": app.live.camera_busy,
        "camera_moved": camera_moved(app),
        "recording": app.record_state(),
        "focus_view": app.canvas.focus.state(),
        "scan": app.scan.as_ref().map(|s| format!("{:?}", s.progress())),
        // A scan that ended stays on the sheet until it is closed: this says whether one is
        // still going, and how the last one ended.
        "scan_running": app.scan_running(),
        "scan_outcome": app.scan.as_ref().filter(|s| s.finished()).map(|s| match s.phase() {
            crate::editor::scan::Phase::Done => "done".to_string(),
            crate::editor::scan::Phase::Cancelled => "cancelled".to_string(),
            crate::editor::scan::Phase::Failed(e) => format!("failed: {e}"),
            _ => String::new(),
        }),
        "scan_story": app.scan.as_ref().map(scan_story),
        "mappings": app.panels.saved_mappings.iter().map(|m| json!({
            "slug": m.slug,
            "name": m.name,
            "note": m.note,
            "outputs": m.outputs,
            "surfaces": m.surfaces,
            "has_scan": m.has_scan,
            "path": m.path.display().to_string(),
        })).collect::<Vec<_>>(),
        "fps": app.fps(),
        "busy": app.pace.is_busy(),
        "pace": app.pace.costs().map(|c| pace_story(c, &app.editor.sources)),
        "perf": app.pace.percentiles().map(|p| json!({ "p50_ms": p.p50_ms, "p95_ms": p.p95_ms, "p99_ms": p.p99_ms, "frames": p.frames })),
        "paused": app.panels.lab.paused,
        "client": app.panels.lab.client_name,
        "activity": app.panels.lab.entries.iter().rev().take(20).rev().collect::<Vec<_>>(),
    });
    // Seconds until the countdown before the show fires its first cue. Put in here because one
    // key more in the `json!` above passes the macro's recursion limit.
    state["counting_down"] = json!(counting_down);
    state["missed"] = crate::editor::flight::missed_json(&app.pace, Instant::now());
    state
}

/// Where the frames of the last two seconds went, in milliseconds a frame.
/// Explains when a nearer object blocks projector light right beside a surface's edge, or `null`.
fn occlusion_note_json(e: &crate::editor::Editor, s: &lumap_core::project::Surface) -> Value {
    let note = e
        .scans
        .get(&s.output)
        .and_then(|scan| crate::editor::scan::surface::occlusion_note(&scan, s));
    json!(note)
}

/// What its projector's scan says about a surface: how sharp the picture is on it and how dark
/// it stays with the projector black. `null` without a scan.
fn seen_json(e: &crate::editor::Editor, s: &lumap_core::project::Surface) -> Value {
    let Some(seen) = e
        .scans
        .get(&s.output)
        .and_then(|scan| crate::editor::scan::surface::seen(&scan, s))
    else {
        return Value::Null;
    };
    let kept: serde_json::Map<String, Value> = lumap_vision::focus::WIDTHS
        .iter()
        .zip(seen.focus.kept)
        .map(|(w, k)| {
            (
                format!("{w}px"),
                json!(k.map(|k| (k * 100.0).round() / 100.0)),
            )
        })
        .collect();
    json!({
        "sharpest_px": seen.focus.sharpest_px,
        "sharp": seen.focus.sharp(),
        "kept": kept,
        "black": seen.black,
        "lift": seen.lift,
        "dark": seen.dark(),
        "say": seen.say(&s.id),
    })
}

fn usable_area_json(e: &crate::editor::Editor, s: &lumap_core::project::Surface) -> Value {
    let Some(output) = e.project.output(&s.output) else {
        return Value::Null;
    };
    let scan = e.scans.get(&s.output);
    let u = crate::editor::scan::surface::usable_area(output, s, scan.as_deref());
    json!({
        "clear_fraction": (u.clear_fraction * 1000.0).round() / 1000.0,
        "clear_px": u.clear_px,
        "sharpest_px": u.sharpest_px,
        "sharp": u.sharp,
        "black": u.black,
        "lift": u.lift,
        "dark": u.dark,
    })
}

/// The camera's agreed shift since the scans, in plain words for what it puts off.
fn camera_moved(app: &LumapApp) -> Value {
    let Some(m) = &app.live.moved.moved else {
        return Value::Null;
    };
    json!({
        "projector": m.projector, "dx": m.dx, "dy": m.dy, "sure": m.sure,
        "say": format!(
            "The camera has moved by ({}, {}) camera pixels since {}'s scan. Content drawn \
             through the scan is unaffected (the projector has not moved); anything kept in \
             camera pixels from before (close-up boxes, outlines found in the camera's picture, \
             reference photos) is off by that much. Re-align the scans to the camera, or scan \
             again.",
            m.dx, m.dy, m.projector
        ),
    })
}

fn pace_story(costs: crate::editor::pace::Costs, sources: &lumap_sources::SourceSet) -> Value {
    use crate::editor::pace::Part;
    let (bottleneck, bottleneck_ms) = costs.bottleneck();
    let heaviest_sources: Vec<Value> = sources
        .heaviest_sources(3)
        .into_iter()
        .map(|(id, ms)| json!({ "id": id, "ms": ms }))
        .collect();
    json!({
        "fps": costs.fps,
        "frame_ms": costs.frame_ms,
        "show_ms": costs.part_ms(Part::Show),
        "camera_ms": costs.part_ms(Part::Camera),
        "upkeep_ms": costs.part_ms(Part::Upkeep),
        "panels_ms": costs.part_ms(Part::Panels),
        "windows_ms": costs.part_ms(Part::Windows),
        "waiting_ms": costs.waiting_ms(),
        "worst_ms": costs.worst_ms,
        "slowest_part": bottleneck,
        "slowest_ms": bottleneck_ms,
        "heaviest_sources": heaviest_sources,
    })
}

/// How a scan in progress is going, as the sheet tells it: what it is doing with the pattern
/// that is up, how exactly pixels are placed so far, and how clearly each stripe pair read.
fn scan_story(scan: &crate::editor::scan::ScanSession) -> Value {
    let precision = scan
        .preview()
        .and_then(lumap_session::scan::preview::Preview::precision);
    let pairs: Vec<Value> = scan
        .pairs()
        .iter()
        .map(|p| {
            json!({
                "axis": format!("{:?}", p.axis),
                "bit": p.bit,
                "contrast": p.contrast,
                "reshot": p.reshot,
                "reshot_because": p.repeat_reason.map(lumap_session::scan::RepeatReason::words),
            })
        })
        .collect();
    json!({
        "stage": format!("{:?}", scan.stage()),
        "stripes": scan.stripes(),
        "precision": precision.map(|(across, down)| json!({ "across": across, "down": down })),
        "pairs": pairs,
        "reshoots": scan.reshoots(),
        "retaking": scan.retaking().map(lumap_session::scan::RepeatReason::words),
        "lag_ms": scan.lag().map(|l| l.as_millis()),
        "aiming": scan.aim_view().map(lumap_vision::framing::Framing::good),
        "dimmed": scan.dimmed(),
        "camera_setting": scan.camera_setting(),
        "camera": scan.camera_told(),
    })
}

/// The cameras and the one in use.
pub fn camera_info(app: &mut LumapApp) -> Value {
    let devices: Vec<Value> = app
        .camera
        .devices()
        .iter()
        .map(|d| json!({ "name": d.name, "id": d.id }))
        .collect();
    let status = match app.camera.status() {
        super::super::camera::CameraStatus::Off => json!({ "state": "off" }),
        super::super::camera::CameraStatus::Starting => json!({ "state": "starting" }),
        super::super::camera::CameraStatus::On { name, size } => {
            json!({ "state": "on", "name": name, "size": [size.0, size.1] })
        }
        super::super::camera::CameraStatus::Frozen { name, same_frames } => {
            json!({ "state": "frozen", "name": name, "same_frames": same_frames })
        }
        super::super::camera::CameraStatus::Failed(e) => json!({ "state": "failed", "error": e }),
        super::super::camera::CameraStatus::NeedsRestart(e) => {
            json!({ "state": "needs_restart", "error": e })
        }
    };
    json!({
        "chosen": app.editor.project.camera.main_camera(),
        "devices": devices,
        "looking": app.camera.looking(),
        "status": status,
        "vision_fps": app.vision.as_ref().map(|v| v.seen().fps),
        "lag_ms": app.live.camera_lag.map(|d| d.as_millis() as u64),
    })
}

/// All configured cameras with their roles, device/address, live status, and busy flags (`GET /lab/cameras.json`).
pub fn cameras_json(app: &mut LumapApp) -> Value {
    let mut rows = Vec::new();
    for slot in app.editor.project.camera.all_slots() {
        let key = slot.hub_key();
        let st = match app.camera.status_for(&key) {
            super::super::camera::CameraStatus::Off => json!({ "state": "off" }),
            super::super::camera::CameraStatus::Starting => json!({ "state": "starting" }),
            super::super::camera::CameraStatus::On { name, size } => {
                json!({ "state": "on", "name": name, "size": [size.0, size.1] })
            }
            super::super::camera::CameraStatus::Frozen { name, same_frames } => {
                json!({ "state": "frozen", "name": name, "same_frames": same_frames })
            }
            super::super::camera::CameraStatus::Failed(e) => {
                json!({ "state": "failed", "error": e })
            }
            super::super::camera::CameraStatus::NeedsRestart(e) => {
                json!({ "state": "needs_restart", "error": e })
            }
        };
        let busy = app.camera_is_busy(&slot.id) || app.camera_is_busy(&key);
        rows.push(json!({
            "id": slot.id,
            "name": slot.name,
            "role": slot.role,
            "role_label": slot.role.label(),
            "device": slot.kind.device_name(),
            "busy": busy,
            "status": st,
        }));
    }
    json!({
        "chosen": app.editor.project.camera.main_camera(),
        "cameras": rows,
        "available": app.camera.devices().iter().map(|d| json!({ "name": d.name, "id": d.id })).collect::<Vec<_>>(),
    })
}

/// Rig ownership, active holds, and camera stream readiness/freshness (`GET /lab/rig`).
pub fn rig_status(app: &mut LumapApp, now: Instant) -> Value {
    let scan_running = app.scan_running();
    let align_running = app.live.align.busy();
    let closer_running = app.live.closer.progress().is_some();
    let beacon_running = app.live.beacon.is_some();
    let recording = app.record.active();
    let auto_placed = app.live.auto_placed.is_some();
    let camera_hold = app.live.camera_hold.is_some_and(|until| until > now);
    let hold_remaining_secs = app
        .live
        .camera_hold
        .filter(|&until| until > now)
        .map(|until| (until.duration_since(now).as_secs_f64() * 100.0).round() / 100.0);

    let holder = if scan_running {
        Some("scan")
    } else if align_running {
        Some("align")
    } else if closer_running {
        Some("closeup")
    } else if beacon_running {
        Some("beacon")
    } else if auto_placed {
        Some("placed_check")
    } else if recording {
        Some("recording")
    } else if app.live.camera_busy {
        Some("camera_busy")
    } else if camera_hold {
        Some("camera_hold")
    } else {
        None
    };

    let dev = app.camera_device();
    let starting = dev.as_deref().is_some_and(|d| app.camera.starting(d));
    let problem = dev.as_deref().and_then(|d| app.camera.problem(d));
    let stream = app.camera.current();
    let streaming = stream.is_some();
    let frames_seen = stream.as_ref().map_or(0, |s| s.frames_seen());
    let has_frame = stream.as_ref().is_some_and(|s| s.latest().is_some());
    let cam_state = match app.camera.status() {
        super::super::camera::CameraStatus::Off => "off",
        super::super::camera::CameraStatus::Starting => "starting",
        super::super::camera::CameraStatus::On { .. } => "on",
        super::super::camera::CameraStatus::Frozen { .. } => "frozen",
        super::super::camera::CameraStatus::Failed(_) => "failed",
        super::super::camera::CameraStatus::NeedsRestart(_) => "needs_restart",
    };

    json!({
        "busy": holder.is_some(),
        "holder": holder,
        "holds": {
            "scan_running": scan_running,
            "align_running": align_running,
            "closeup_running": closer_running,
            "beacon_running": beacon_running,
            "placed_check": auto_placed,
            "recording": recording,
            "camera_busy": app.live.camera_busy,
            "camera_hold": camera_hold,
            "hold_remaining_secs": hold_remaining_secs,
        },
        "camera": {
            "configured": dev.is_some(),
            "state": cam_state,
            "streaming": streaming,
            "starting": starting,
            "frames_seen": frames_seen,
            "has_frame": has_frame,
            "problem": problem,
            "lag_ms": app.live.camera_lag.map(|d| d.as_millis() as u64),
        },
    })
}

/// One of a projector's scan pictures.
pub fn scan_image(app: &LumapApp, projector: &str, which: ScanImage) -> Reply {
    let Some(scan) = app.editor.scans.get(projector) else {
        return Reply::Error(404, format!("{projector} has no scan."));
    };
    match which {
        ScanImage::Photo => {
            let mut photo = scan.photo.clone();
            outline_found(&mut photo, &scan.found);
            png_reply(photo.width, photo.height, photo.data)
        }
        ScanImage::Map => {
            let c = &scan.corr;
            let img = Rgba::from_fn(c.cam_w, c.cam_h, |x, y| match c.get(x, y) {
                Some(p) => [
                    (p.x / f64::from(c.proj_w) * 255.0) as u8,
                    (p.y / f64::from(c.proj_h) * 255.0) as u8,
                    96,
                    255,
                ],
                None => [0, 0, 0, 255],
            });
            png_reply(img.width, img.height, img.data)
        }
        ScanImage::Footprint => {
            let mut img = Rgba::from_gray(&scan.white);
            let hull = scan.map.footprint();
            polyline(&mut img, &hull, true, [215, 255, 63, 255]);
            png_reply(img.width, img.height, img.data)
        }
        ScanImage::Steps => gray_png(&scan.steps.picture(scan.corr.cam_w, scan.corr.cam_h)),
        ScanImage::Unreached => {
            let img = lumap_vision::unreached::preview_rgba(&scan.white, &scan.unreached);
            png_reply(img.width, img.height, img.data)
        }
    }
}

/// The room's edges a projector's scan found, with the light on each, as the library lists them.
pub fn features(app: &LumapApp, projector: &str) -> Reply {
    if app.editor.scans.get(projector).is_none() {
        return Reply::Error(404, format!("{projector} has no scan."));
    }
    let list: Vec<Value> = app
        .editor
        .room_edges()
        .iter()
        .filter(|r| r.projector == projector)
        .map(EdgeRow::json)
        .collect();
    Reply::Json(json!({ "projector": projector, "features": list }))
}

/// The surfaces a scan found, as JSON.
pub fn found(app: &LumapApp, projector: &str) -> Reply {
    let Some(scan) = app.editor.scans.get(projector) else {
        return Reply::Error(404, format!("{projector} has no scan."));
    };
    let (w, h) = (f64::from(scan.photo.width), f64::from(scan.photo.height));
    // How each stands when the room is mapped: the same list "Use these" goes by.
    let places = places(&app.editor, projector);
    let list: Vec<Value> = scan
        .found
        .iter()
        .zip(&places)
        .enumerate()
        .map(|(i, (s, place))| {
            let stretch = scan.stretch.get(i).copied().flatten();
            // How much of its outline runs along a step back in the room: high for a thing
            // that stands in front of what is behind it, whose shape should stop there.
            let seen: Vec<_> = s
                .points
                .iter()
                .filter_map(|p| scan.map.sample(*p))
                .collect();
            json!({
                "kind": format!("{:?}", s.kind),
                "label": s.label,
                "name": place.name,
                "map": match &place.standing {
                    Standing::On => "on",
                    Standing::Off => "off",
                    Standing::InShow(_) => "in_show",
                },
                "surface": match &place.standing {
                    Standing::InShow(id) => Some(id),
                    _ => None,
                },
                "left_out_because": place.doubt.map(Doubt::words),
                "score": s.score,
                "depth_step": scan.steps.along(&seen),
                // How much more the projector's pixels stretch on it than on the wall; over
                // the limit it is too shallow to map (the light grazes it).
                "stretch": stretch,
                "shallow": stretch.is_some_and(|v| v > lumap_vision::square::SHALLOW),
                "points_px": s.points.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>(),
                "points": s.points.iter().map(|p| [p.x / w, p.y / h]).collect::<Vec<_>>(),
            })
        })
        .collect();
    Reply::Json(json!({ "projector": projector, "found": list }))
}

/// Debug pictures of what the camera's vision sees: `camera`, `edges-<projector>`,
/// `shadow-<projector>`, `spot`.
pub fn vision(app: &mut LumapApp, name: &str, now: Instant) -> Reply {
    if let Some(p) = name.strip_prefix("edges-") {
        return match app.editor.scans.get(p) {
            Some(s) => gray_png(&s.edges),
            None => Reply::Error(404, format!("{p} has no scan.")),
        };
    }
    let seen = app.vision.as_ref().map(super::super::vision::Vision::seen);
    if let Some(p) = name.strip_prefix("shadow-") {
        return match seen.and_then(|s| s.shadows.get(p).cloned()) {
            Some(mask) => gray_png(&mask),
            None => Reply::Error(
                404,
                format!("No shadow picture for {p} (no shadow effect running)."),
            ),
        };
    }
    let Some(device) = app.camera_device() else {
        return Reply::Error(409, app.no_camera());
    };
    let Some(frame) = app.camera.latest(&device, now) else {
        return Reply::Error(503, "The camera has no picture yet.".into());
    };
    let mut img = Rgba {
        width: frame.width,
        height: frame.height,
        data: frame.rgba.clone(),
    };
    match name {
        "camera" => {}
        "spot" => {
            if let Some((p, _)) = seen.and_then(|s| s.spot) {
                ring(&mut img, p, 12.0, [215, 255, 63, 255]);
            }
        }
        _ => return Reply::Error(404, format!("No vision picture called {name}.")),
    }
    png_reply(img.width, img.height, img.data)
}

fn gray_png(g: &Gray) -> Reply {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    use image::{ExtendedColorType, ImageEncoder};
    let expected = g.width as usize * g.height as usize;
    if g.data.len() != expected || g.width == 0 || g.height == 0 {
        return Reply::Error(500, "image has the wrong size".into());
    }
    let mut bytes = Vec::with_capacity(expected / 2 + 128);
    match PngEncoder::new_with_quality(&mut bytes, CompressionType::Fast, FilterType::Sub)
        .write_image(&g.data, g.width, g.height, ExtendedColorType::L8)
    {
        Ok(()) => Reply::Png(bytes),
        Err(e) => Reply::Error(500, e.to_string()),
    }
}

/// Draws each found surface's outline on a photo.
fn outline_found(img: &mut Rgba, found: &[lumap_vision::find::Suggestion]) {
    for s in found {
        polyline(img, &s.points, true, [215, 255, 63, 255]);
    }
}

/// A one-pixel polyline.
fn polyline(img: &mut Rgba, points: &[Vec2], closed: bool, c: [u8; 4]) {
    let n = points.len();
    if n < 2 {
        return;
    }
    let segments = if closed { n } else { n - 1 };
    for i in 0..segments {
        let (a, b) = (points[i], points[(i + 1) % n]);
        let steps = (a.distance(b).ceil() as usize).max(1);
        for k in 0..=steps {
            let p = a.lerp(b, k as f64 / steps as f64);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1)] {
                let (x, y) = (p.x as i64 + dx, p.y as i64 + dy);
                if x >= 0 && y >= 0 && (x as u32) < img.width && (y as u32) < img.height {
                    img.set(x as u32, y as u32, c);
                }
            }
        }
    }
}

/// Renders what the AI companion sees (clean, simulated blur/shadow/washout, or masked view)
/// for `GET /lab/companion/view.png`.
pub fn companion_view(
    app: &mut LumapApp,
    patch: &lumap_core::companion::CompanionVisionPatch,
    now: Instant,
) -> Reply {
    let mut cfg = app.editor.project.companion.vision.clone();
    if app.editor.project.companion.allow_ai_vision_override {
        cfg.apply_patch(patch);
    }
    let through_camera = cfg.mode == lumap_core::companion::CompanionViewMode::LiveCamera
        && app.editor.project.companion.allow_camera_view;
    if through_camera && app.panels.lab.paused {
        return Reply::Error(423, "Paused at the editor".into());
    }
    let cam_frame = through_camera
        .then(|| {
            app.camera_device()
                .and_then(|d| app.camera.latest(&d, now))
                .map(|f| Rgba {
                    width: f.width,
                    height: f.height,
                    data: f.rgba.clone(),
                })
        })
        .flatten();
    match crate::editor::state::companion_view::render_companion_view(
        &mut app.editor,
        cam_frame.as_ref(),
        &cfg,
    ) {
        Ok(img) => png_reply(img.width(), img.height(), img.into_raw()),
        Err(msg) => Reply::Error(403, msg),
    }
}

/// Returns spatial legibility stats, blurry/shadow rect clusters, and surface policy for
/// `GET /lab/companion/zones.json`.
pub fn companion_zones(app: &mut LumapApp) -> Reply {
    if app.editor.companion.safe_map.is_none() {
        app.editor.rebuild_companion_safe_map();
    }
    Reply::Json(crate::editor::state::companion_view::companion_zones_json(
        &app.editor,
    ))
}

/// Returns incremental companion room/lifecycle events for `GET /lab/companion/events.json`.
pub fn companion_events(app: &LumapApp, since: u64) -> Reply {
    Reply::Json(app.editor.companion_events_json(since))
}

/// Maps camera `(x, y)` points into a scanned projector's pixel and normalised space for
/// `POST /lab/vision/to_projector`.
pub fn vision_to_projector(
    app: &LumapApp,
    projector: &str,
    points: &[[f64; 2]],
    normalized: bool,
) -> Reply {
    let Some(scan) = app.editor.scans.get(projector) else {
        return Reply::Error(404, format!("{projector} has no scan."));
    };
    let (cw, ch) = (
        f64::from(scan.corr.cam_w.max(1)),
        f64::from(scan.corr.cam_h.max(1)),
    );
    let (pw, ph) = (
        f64::from(scan.corr.proj_w.max(1)),
        f64::from(scan.corr.proj_h.max(1)),
    );
    let mapped: Vec<Value> = points
        .iter()
        .map(|&[x, y]| {
            let cam = if normalized {
                Vec2::new(x * cw, y * ch)
            } else {
                Vec2::new(x, y)
            };
            let proj = scan.corr.sample(cam);
            json!({
                "camera": [cam.x, cam.y],
                "projector": proj.map(|p| [p.x, p.y]),
                "normalized": proj.map(|p| [(p.x / pw).clamp(0.0, 1.0), (p.y / ph).clamp(0.0, 1.0)]),
            })
        })
        .collect();
    Reply::Json(json!({
        "projector": projector,
        "camera_size": [scan.corr.cam_w, scan.corr.cam_h],
        "projector_size": [scan.corr.proj_w, scan.corr.proj_h],
        "points": mapped,
    }))
}

/// Snaps a rough projector-pixel outline to room edges in `scan.photo` for `POST /lab/vision/snap`.
pub fn vision_snap(
    app: &LumapApp,
    projector: &str,
    points: &[[f64; 2]],
    reach: Option<f64>,
    step: &str,
) -> Reply {
    let Some(scan) = app.editor.scans.get(projector) else {
        return Reply::Error(404, format!("{projector} has no scan."));
    };
    let step_kind = match step {
        "darker" => lumap_vision::outline::Step::Darker,
        "brighter" => lumap_vision::outline::Step::Brighter,
        _ => lumap_vision::outline::Step::Either,
    };
    let outline: Vec<Vec2> = points.iter().map(|&[x, y]| Vec2::new(x, y)).collect();
    let snapped =
        lumap_vision::outline::snap_outline(&scan.photo, &outline, reach.unwrap_or(8.0), step_kind);
    let out_points: Vec<[f64; 2]> = snapped.points.iter().map(|p| [p.x, p.y]).collect();
    Reply::Json(json!({
        "projector": projector,
        "points": out_points,
        "found": snapped.found,
        "moved": snapped.moved,
    }))
}

/// A lab photo: the median of `got` as a PNG, with how far its framing is from each scan's
/// photo of the room (camera pixels) in the `X-Lumap-Framing` header.
pub(super) fn photo_reply(
    got: &[std::sync::Arc<lumap_sources::Frame>],
    scans: &[std::sync::Arc<super::super::scan::ScanData>],
    frame_seq: u64,
) -> Reply {
    let Some(img) = super::super::camera::median(got) else {
        return Reply::Error(500, "No camera frame.".into());
    };
    let frame = super::super::camera::to_frame(img);
    let framing: serde_json::Map<String, Value> = super::super::moved::compare(scans, &frame)
        .into_iter()
        .map(|s| {
            let v = json!({
                "dx": s.dx, "dy": s.dy, "moved": s.moved, "score": s.score, "sure": s.sure,
            });
            (s.projector, v)
        })
        .collect();
    let captured_at_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    match png_reply(frame.width, frame.height, frame.rgba) {
        Reply::Png(png) => Reply::Photo {
            png,
            framing: Value::Object(framing),
            captured_at_ms,
            frame_seq,
        },
        other => other,
    }
}

/// A ring around a point.
fn ring(img: &mut Rgba, c: Vec2, r: f64, colour: [u8; 4]) {
    let points: Vec<Vec2> = (0..48)
        .map(|i| {
            let a = f64::from(i) / 48.0 * std::f64::consts::TAU;
            Vec2::new(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect();
    polyline(img, &points, true, colour);
}

#[cfg(test)]
mod tests;
