//! Lightweight mapping thumbnails for recent projects, loaded off the UI thread.

use eframe::egui;
use lumap_core::geom::Vec2;
use lumap_core::project::Project;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

type Previews = HashMap<PathBuf, MappingPreview>;

pub(super) struct MappingPreview {
    aspect: f32,
    outlines: Vec<Vec<Vec2>>,
}

#[derive(Clone)]
struct Cache {
    paths: Vec<PathBuf>,
    previews: Arc<Mutex<Arc<Previews>>>,
}

pub(super) fn load(ctx: &egui::Context, paths: &[PathBuf]) -> Arc<Previews> {
    let key = egui::Id::unique("recent-mapping-previews");
    if let Some(cache) = ctx.data(|data| data.get_temp::<Cache>(key)) {
        if cache.paths == paths {
            return cache
                .previews
                .lock()
                .map_or_else(|_| Arc::default(), |value| Arc::clone(&value));
        }
    }
    let previews = Arc::new(Mutex::new(Arc::default()));
    ctx.data_mut(|data| {
        data.insert_temp(
            key,
            Cache {
                paths: paths.to_vec(),
                previews: Arc::clone(&previews),
            },
        )
    });
    if !paths.is_empty() {
        let paths = paths.to_vec();
        let ctx = ctx.clone();
        let _ = std::thread::Builder::new()
            .name("recent-show-previews".into())
            .spawn(move || {
                let batch = paths
                    .into_iter()
                    .filter_map(|path| {
                        let preview = read(&path)?;
                        Some((path, preview))
                    })
                    .collect();
                if let Ok(mut previews) = previews.lock() {
                    *previews = Arc::new(batch);
                }
                ctx.request_repaint();
            });
    }
    Arc::default()
}

fn read(path: &Path) -> Option<MappingPreview> {
    // A preview should stay cheap even for shows with long cue lists or huge meshes.
    const PREVIEW_LIMIT: u64 = 2 * 1024 * 1024;
    let mut text = String::new();
    let file = std::fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() > PREVIEW_LIMIT {
        return None;
    }
    file.take(PREVIEW_LIMIT).read_to_string(&mut text).ok()?;
    let project = Project::from_toml(&text).ok()?;
    let output = project.outputs.first()?;
    let aspect = output.width as f32 / output.height.max(1) as f32;
    let corners = [
        Vec2::new(0.0, 0.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(0.0, 1.0),
    ];
    let outlines = project
        .surfaces_for_output(&output.id)
        .into_iter()
        .filter(|surface| surface.visible)
        .take(32)
        .map(|surface| {
            let mut points = Vec::with_capacity(24);
            for i in 0..4 {
                let start = corners[i];
                let end = corners[(i + 1) % 4];
                for sample in 0..6 {
                    points.push(
                        surface
                            .warp
                            .uv_to_output(start + (end - start) * (f64::from(sample) / 6.0)),
                    );
                }
            }
            points
        })
        .collect();
    Some(MappingPreview { aspect, outlines })
}

pub(super) fn paint(ui: &mut egui::Ui, preview: Option<&MappingPreview>) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(52.0, 32.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, crate::theme::INK);
    let inner = rect.shrink(4.0);
    let aspect = preview.map_or(16.0 / 9.0, |preview| preview.aspect.clamp(0.25, 4.0));
    let width = inner.width().min(inner.height() * aspect);
    let output = egui::Rect::from_center_size(inner.center(), egui::vec2(width, width / aspect));
    painter.rect_stroke(
        output,
        1.0,
        egui::Stroke::new(1.0, crate::theme::LINE),
        egui::StrokeKind::Inside,
    );
    if let Some(preview) = preview {
        let painter = painter.with_clip_rect(output);
        for (index, points) in preview.outlines.iter().enumerate() {
            let color = crate::theme::TOKENS.surface_accents
                [index % crate::theme::TOKENS.surface_accents.len()];
            let points = points
                .iter()
                .map(|point| {
                    output.min
                        + egui::vec2(
                            point.x as f32 * output.width(),
                            point.y as f32 * output.height(),
                        )
                })
                .collect();
            painter.add(egui::Shape::closed_line(
                points,
                egui::Stroke::new(1.0, color),
            ));
        }
    }
}
