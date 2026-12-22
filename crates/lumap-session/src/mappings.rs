//! Per-user saved room spots (`mappings/`) and portable `.lumap-map.toml` bundle export/import.
//!
//! Each saved spot lives under `<config>/lumap/mappings/` as `<slug>.lumap-map.toml` alongside an
//! optional `<slug>.scan/<projector>/` folder holding a whole copy of that spot's camera scan
//! (every file and folder of it: the maps, the photos, `room.toml`, the error map and the extra
//! cameras' `views/`). Moving a projector to another room or desk, mapping there, and returning
//! later is then a single click.

use crate::scan::folders;
use lumap_core::mapping::{ApplyReport, Mapping, MAPPING_EXTENSION};
use lumap_core::Project;
use std::path::{Path, PathBuf};

/// Summary entry shown in UI menus, the start page, CLI lists, and `/lab/state`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedMapping {
    /// Filename stem inside the mappings folder (e.g. `"desk-shelf"`).
    pub slug: String,
    /// Full path to `<slug>.lumap-map.toml`.
    pub path: PathBuf,
    /// Human display name.
    pub name: String,
    /// Optional projector placement reminder.
    pub note: String,
    /// Unix seconds when saved.
    pub saved_at: u64,
    /// Number of projectors in the mapping.
    pub outputs: usize,
    /// Number of surfaces in the mapping.
    pub surfaces: usize,
    /// True if at least one projector inside the mapping includes a camera scan folder.
    pub has_scan: bool,
}

/// Current wall-clock time as Unix seconds.
#[must_use]
pub fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Directory holding the user's saved room spots (`LUMAP_CONFIG_DIR` when set, else platform config).
#[must_use]
pub fn mappings_dir() -> Option<PathBuf> {
    mappings_dir_in(std::env::var_os("LUMAP_CONFIG_DIR"))
}

/// [`mappings_dir`] with an explicit config override directory (used in tests).
#[must_use]
pub fn mappings_dir_in(override_dir: Option<std::ffi::OsString>) -> Option<PathBuf> {
    Some(crate::folders::config_dir_in(override_dir)?.join("mappings"))
}

/// Normalises a human spot name into a safe filesystem slug (`"Living Room"` -> `"living-room"`).
#[must_use]
pub fn slugify(name: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "room-spot".into()
    } else {
        out
    }
}

/// True when `path` uses the `.lumap-map.toml` extension (case-insensitive).
#[must_use]
pub fn is_mapping_file(path: &Path) -> bool {
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    name.ends_with(".lumap-map.toml")
}

/// Ensures an export destination ends in `.lumap-map.toml` when no `.toml` extension was supplied.
#[must_use]
pub fn ensure_mapping_extension(path: &Path) -> PathBuf {
    let s = path.to_string_lossy();
    if s.to_ascii_lowercase().ends_with(".toml") {
        path.to_path_buf()
    } else {
        PathBuf::from(format!("{s}.{MAPPING_EXTENSION}"))
    }
}

/// Strips `.lumap-map.toml` or `.toml` to produce a companion `.scan` stem.
fn bundle_stem(map_path: &Path) -> String {
    let name = map_path
        .file_name()
        .map_or_else(|| "mapping".into(), |s| s.to_string_lossy().into_owned());
    for suffix in [".lumap-map.toml", ".toml"] {
        if let Some(prefix) = name
            .to_ascii_lowercase()
            .strip_suffix(suffix)
            .and_then(|_| name.get(..name.len() - suffix.len()))
        {
            if !prefix.is_empty() {
                return prefix.to_string();
            }
        }
    }
    name
}

/// Resolves an output's configured scan directory against `project_base`.
#[must_use]
pub fn resolve_scan_dir(project_base: &Path, scan_ref: &str) -> PathBuf {
    // Through the one resolver: a scan folder a show or a map bundle names on a network share
    // resolves to a folder that is not there, so nothing connects out.
    lumap_sources::resolve(scan_ref, project_base)
}

/// Copies the scan folder `src` whole into `dst`, in place of whatever is there: every file
/// and folder in it (the error map, the extra cameras' `views/`), never mixed with what `dst`
/// held. `Ok(false)` when `src` holds no scan.
pub fn copy_scan_dir(src: &Path, dst: &Path) -> Result<bool, String> {
    if !src.join("scan.toml").is_file() {
        return Ok(false);
    }
    if src == dst {
        return Ok(true);
    }
    let within = dst
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    crate::scan::home::copy_folder(src, dst, within)
        .map_err(|e| format!("copy {}: {e}", src.display()))?;
    Ok(true)
}

/// Lists all saved mappings in `dir`, most recently saved first.
#[must_use]
pub fn list_in(dir: &Path) -> Vec<SavedMapping> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() || !is_mapping_file(&path) {
            continue;
        }
        let Ok(m) = Mapping::load(&path) else {
            continue;
        };
        let slug = bundle_stem(&path);
        let map_dir = path.parent().unwrap_or(dir);
        let has_scan = m.outputs.iter().any(|o| {
            o.scan
                .as_deref()
                .is_some_and(|s| resolve_scan_dir(map_dir, s).join("scan.toml").is_file())
        });
        out.push(SavedMapping {
            slug,
            path,
            name: if m.name.trim().is_empty() {
                bundle_stem(&entry.path())
            } else {
                m.name
            },
            note: m.note,
            saved_at: m.saved_at,
            outputs: m.outputs.len(),
            surfaces: m.surfaces.len(),
            has_scan,
        });
    }
    out.sort_by(|a, b| {
        b.saved_at
            .cmp(&a.saved_at)
            .then_with(|| a.name.cmp(&b.name))
    });
    out
}

/// Said when a room would be saved over the folder that holds the scans it saves.
pub const SCANS_INSIDE: &str = "This room's scans are in the folder it would be saved over, so \
     nothing was saved. Save it under another name, or save the show first.";

/// Said when a room would be saved over the open show's own scan folder (its scans, the spots
/// walked around and the photos of every projector).
pub const SHOW_SCANS: &str = "The room would be saved over this show's own scan folder, so \
     nothing was saved. Save it under another name or in another folder.";

/// Saves or exports `project`'s room mapping to `dest_toml`, optionally bundling scans beside it.
pub fn export_to(
    project: &Project,
    project_path: Option<&Path>,
    dest_toml: &Path,
    name: &str,
    note: &str,
    include_scans: bool,
) -> Result<SavedMapping, String> {
    let target = ensure_mapping_extension(dest_toml);
    let stem = bundle_stem(&target);
    let clean_name = if name.trim().is_empty() {
        stem.clone()
    } else {
        name.trim().to_string()
    };
    let saved_at = now_unix();
    let mut mapping = Mapping::from_project(project, &clean_name, note.trim(), saved_at);

    let project_base = project_path
        .and_then(Path::parent)
        .unwrap_or(Path::new("."));
    let target_dir = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let scan_root_rel = format!("{stem}.scan");
    let scan_root_abs = target_dir.join(&scan_root_rel);
    // The scans it is about to copy may be in the folder it replaces: a show started from this
    // spot, or the show's own scans when the map is saved beside it. Then nothing is touched.
    let holds = |s: &str| folders::holds(&scan_root_abs, &resolve_scan_dir(project_base, s));
    if mapping
        .outputs
        .iter()
        .filter_map(|o| o.scan.as_deref())
        .any(holds)
    {
        return Err(SCANS_INSIDE.into());
    }
    // Under the show's own name beside it, the bundle's folder is the show's scan root: never
    // replace or remove that, whatever scans are included.
    if project_path
        .is_some_and(|show| folders::overlap(&scan_root_abs, &crate::scan::scan_root(show)))
    {
        return Err(SHOW_SCANS.into());
    }
    std::fs::create_dir_all(target_dir).map_err(|e| format!("{}: {e}", target_dir.display()))?;
    // Built whole beside the old folder, then put in its place.
    let coming = folders::beside(&scan_root_abs, ".coming");
    let gone = |e: std::io::Error| format!("{}: {e}", scan_root_abs.display());
    folders::remove_inside(&coming, target_dir).map_err(gone)?;

    let mut any_scan = false;
    for out in &mut mapping.outputs {
        let Some(src_rel) = out.scan.clone() else {
            continue;
        };
        if !include_scans {
            out.scan = None;
            continue;
        }
        let src_dir = resolve_scan_dir(project_base, &src_rel);
        let safe_id = slugify(&out.id);
        let copied = copy_scan_dir(&src_dir, &coming.join(&safe_id)).inspect_err(|_| {
            let _ = folders::remove_inside(&coming, target_dir);
        })?;
        if copied {
            out.scan = Some(format!("{scan_root_rel}/{safe_id}"));
            any_scan = true;
        } else {
            out.scan = None;
        }
    }
    if any_scan {
        folders::swap_in(&coming, &scan_root_abs, target_dir).map_err(gone)?;
    } else {
        let _ = folders::remove_inside(&coming, target_dir);
        folders::remove_inside(&scan_root_abs, target_dir).map_err(gone)?;
    }

    mapping.save(&target).map_err(|e| e.to_string())?;
    Ok(SavedMapping {
        slug: stem,
        path: target,
        name: clean_name,
        note: mapping.note,
        saved_at,
        outputs: mapping.outputs.len(),
        surfaces: mapping.surfaces.len(),
        has_scan: any_scan,
    })
}

/// Saves a named spot into `dir` (`<dir>/<slug>.lumap-map.toml`).
pub fn save_in(
    dir: &Path,
    project: &Project,
    project_path: Option<&Path>,
    name: &str,
    note: &str,
    include_scans: bool,
) -> Result<SavedMapping, String> {
    let slug = slugify(name);
    let dest = dir.join(format!("{slug}.{MAPPING_EXTENSION}"));
    export_to(project, project_path, &dest, name, note, include_scans)
}

/// Days a deleted room is kept in the `deleted` folder beside the others.
pub const DELETED_DAYS: u64 = 30;

/// The map file and the scan folder of the room `slug` in `dir`.
fn files_of(dir: &Path, slug: &str) -> [PathBuf; 2] {
    [
        dir.join(format!("{slug}.{MAPPING_EXTENSION}")),
        dir.join(format!("{slug}.scan")),
    ]
}

/// Moves what there is of the room `slug` from one folder to another: both parts or neither.
fn move_room(from: &Path, to: &Path, slug: &str) -> Result<(), String> {
    let [map, scan] = files_of(from, slug);
    let [map_to, scan_to] = files_of(to, slug);
    let has_map = map.is_file();
    if has_map {
        std::fs::rename(&map, &map_to).map_err(|e| e.to_string())?;
    }
    if scan.is_dir() {
        if let Err(e) = std::fs::rename(&scan, &scan_to) {
            if has_map {
                let _ = std::fs::rename(&map_to, &map);
            }
            return Err(e.to_string());
        }
    }
    Ok(())
}

/// Takes a saved spot (and any bundled companion scan folder) out of `dir`. It is kept in
/// `deleted/<slug>-<seconds>` for [`DELETED_DAYS`], where [`bring_back_in`] finds it.
pub fn delete_in(dir: &Path, slug: &str) -> Result<(), String> {
    let clean = slugify(slug);
    let now = now_unix();
    let deleted = dir.join("deleted");
    empty_deleted(&deleted, now);
    if !files_of(dir, &clean).iter().any(|p| p.exists()) {
        return Ok(());
    }
    let Some(hold) = (now..now + 100)
        .map(|at| deleted.join(format!("{clean}-{at}")))
        .find(|hold| !hold.exists())
    else {
        return Err("The room could not be moved away.".into());
    };
    std::fs::create_dir_all(&hold).map_err(|e| e.to_string())?;
    move_room(dir, &hold, &clean).inspect_err(|_| {
        let _ = std::fs::remove_dir(&hold);
    })
}

/// When the room in the `deleted` folder `hold` was deleted, and its slug.
fn deleted_at(hold: &Path) -> Option<(String, u64)> {
    let name = hold.file_name()?.to_str()?;
    let (slug, at) = name.rsplit_once('-')?;
    Some((slug.to_string(), at.parse().ok()?))
}

/// The folders in `deleted` that hold a room.
fn holds(deleted: &Path) -> Vec<(PathBuf, String, u64)> {
    let Ok(entries) = std::fs::read_dir(deleted) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .filter_map(|p| deleted_at(&p).map(|(slug, at)| (p, slug, at)))
        .collect()
}

/// Removes the rooms deleted more than [`DELETED_DAYS`] before `now`.
fn empty_deleted(deleted: &Path, now: u64) {
    for (hold, _, at) in holds(deleted) {
        if now.saturating_sub(at) > DELETED_DAYS * 86_400 {
            if let Err(e) = std::fs::remove_dir_all(&hold) {
                log::warn!("an old deleted room stays: {e}");
            }
        }
    }
}

/// Puts the room deleted last under `slug` back into `dir`.
pub fn bring_back_in(dir: &Path, slug: &str) -> Result<(), String> {
    let clean = slugify(slug);
    let hold = holds(&dir.join("deleted"))
        .into_iter()
        .filter(|(_, of, _)| *of == clean)
        .max_by_key(|(_, _, at)| *at)
        .map(|(hold, _, _)| hold)
        .ok_or("The deleted room is no longer there.")?;
    if files_of(dir, &clean).iter().any(|p| p.exists()) {
        return Err("There is another room with that name now. Delete or rename it first.".into());
    }
    move_room(&hold, dir, &clean)?;
    let _ = std::fs::remove_dir(&hold);
    Ok(())
}

/// Loads a mapping file and resolves any valid companion scan directories to absolute paths.
pub fn load_for_apply(map_path: &Path) -> Result<(Mapping, Vec<(String, PathBuf)>), String> {
    let mapping = Mapping::load(map_path).map_err(|e| e.to_string())?;
    let issues = mapping.validate();
    if !issues.is_empty() {
        return Err(issues.join("; "));
    }
    let map_dir = map_path.parent().unwrap_or(Path::new("."));
    let mut scans = Vec::new();
    for out in &mapping.outputs {
        if let Some(scan_rel) = &out.scan {
            let resolved = resolve_scan_dir(map_dir, scan_rel);
            if resolved.join("scan.toml").is_file() {
                scans.push((out.id.clone(), resolved));
            }
        }
    }
    Ok((mapping, scans))
}

/// Said when a saved room's scan could not be copied into the show it is applied to.
fn not_copied(id: &str, why: &str) -> String {
    format!(
        "The saved room's scan of {id} could not be copied into this show ({why}), so {id} has \
         no scan. Check there is room on the disk, then load the spot again or scan {id}."
    )
}

/// Copies the saved room's scan `src` of projector `id` into a show with no file yet: whole,
/// into `root` (a waiting folder of the show's own, see `scan::home`), never pointing the show
/// at the room's folder, so nothing the show does to its scans changes the saved room.
fn copy_into_unsaved(src: &Path, root: &Path, id: &str) -> Result<PathBuf, String> {
    let home = folders::folder_of(root, id).ok_or_else(|| folders::NOT_A_FOLDER.to_string())?;
    crate::scan::home::copy_folder(src, &home, root).map_err(|e| e.to_string())?;
    Ok(home)
}

/// Copies the saved room's scan `src` of projector `id` whole into a new folder of its own in
/// the saved show's scan folder `root` (see `scan::takes`): the scans the show had, which its
/// undo history may name, stay as they were, and nothing of them mixes in. Returns the folder.
fn copy_into_show(src: &Path, root: &Path, id: &str) -> Result<PathBuf, String> {
    let home = folders::folder_of(root, id).ok_or_else(|| folders::NOT_A_FOLDER.to_string())?;
    let at = folders::take(&home);
    crate::scan::home::copy_folder(src, &at, root).map_err(|e| e.to_string())?;
    Ok(at)
}

/// Applies `map_path` onto `project`, copying companion scans into the show's own folders.
///
/// A show saved at `project_path` gets each scan copied whole into a new folder of its own in
/// its scan folder (`<show>.scan/<id>.take-...`), so applying a spot again, or undoing it,
/// finds each scan as it was. A show with no file yet gets them copied whole into a new waiting
/// folder of its own (`scan::home::new_unsaved_home`), which `Editor::scan_root` then answers
/// and the first save brings beside the show. Either way the show never names the saved room's
/// own folder: a camera shift, a turn or a close-up in the show changes the show's copy, never
/// the room. A scan that cannot be copied leaves its projector with none, and is said in the
/// error.
pub fn apply_to_project(
    project: &mut Project,
    project_path: Option<&Path>,
    map_path: &Path,
) -> Result<(Mapping, ApplyReport), String> {
    let (mapping, resolved_scans) = load_for_apply(map_path)?;
    let mut report = mapping.apply_to(project);

    let project_base = project_path
        .and_then(Path::parent)
        .unwrap_or(Path::new("."));
    // A fresh folder each time: undo goes back to the scans the show had, untouched.
    let root = project_path.map_or_else(crate::scan::home::new_unsaved_home, |show| {
        crate::scan::scan_root(show)
    });
    let mut restored_scans = 0usize;
    let mut troubles = Vec::new();
    for out in &mut project.outputs {
        let Some((_, src_scan)) = resolved_scans.iter().find(|(id, _)| id == &out.id) else {
            out.scan = None;
            continue;
        };
        let copied = if project_path.is_some() {
            copy_into_show(src_scan, &root, &out.id).map(|at| {
                at.strip_prefix(project_base).map_or_else(
                    |_| at.to_string_lossy().into_owned(),
                    |rel| rel.to_string_lossy().replace('\\', "/"),
                )
            })
        } else {
            copy_into_unsaved(src_scan, &root, &out.id)
                .map(|home| home.to_string_lossy().into_owned())
        };
        out.scan = match copied {
            Ok(name) => Some(name),
            Err(e) => {
                troubles.push(not_copied(&out.id, &e));
                None
            }
        };
        restored_scans += usize::from(out.scan.is_some());
    }
    if !troubles.is_empty() {
        return Err(troubles.join(" "));
    }
    report.scans = restored_scans;
    Ok((mapping, report))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    /// A scan folder at `at` whose photo says `what`.
    fn scan_at(at: &Path, what: &str) {
        std::fs::create_dir_all(at).unwrap();
        std::fs::write(at.join("scan.toml"), "camera = \"cam\"\n").unwrap();
        std::fs::write(at.join("photo.png"), what).unwrap();
    }

    /// What the photo of each scan the saved room `map` names says.
    fn photos_of(map: &Path) -> Vec<String> {
        let (_, scans) = load_for_apply(map).unwrap();
        let photo = |dir: &PathBuf| std::fs::read_to_string(dir.join("photo.png")).unwrap();
        scans.iter().map(|(_, dir)| photo(dir)).collect()
    }

    #[test]
    fn saving_a_room_again_never_deletes_the_scans_it_saves() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = tmp.path().join("mappings");
        let show_dir = tmp.path().join("show");
        let show = show_dir.join("gala.lumap.toml");
        let mut p = demo_project();
        p.outputs[0].scan = Some("gala.scan/left".into());
        scan_at(&show_dir.join("gala.scan").join("left"), "first");
        std::fs::write(show_dir.join("gala.scan").join("spots.txt"), "kept").unwrap();
        let saved = save_in(&lib, &p, Some(&show), "Desk", "", true).unwrap();
        assert_eq!(photos_of(&saved.path), ["first"]);

        // Saved again from the show after a new scan: the room's copy is replaced whole.
        scan_at(&show_dir.join("gala.scan").join("left"), "second");
        let again = save_in(&lib, &p, Some(&show), "Desk", "", true).unwrap();
        assert_eq!(photos_of(&again.path), ["second"]);
        assert!(!lib.join("desk.scan.coming").exists() && !lib.join("desk.scan.going").exists());

        // "Start from spot" on a new show copies the room's scans into a waiting folder of the
        // show's own, never naming the room's. Saving the room under its name again replaces
        // the room's copy from the show's, and the show keeps its own.
        let mut fresh = Project::default();
        apply_to_project(&mut fresh, None, &saved.path).unwrap();
        let own = PathBuf::from(fresh.outputs[0].scan.clone().unwrap());
        assert!(!own.starts_with(&lib), "{}", own.display());
        assert!(crate::scan::home::is_unsaved(&own), "{}", own.display());
        assert_eq!(
            std::fs::read_to_string(own.join("photo.png")).unwrap(),
            "second"
        );
        save_in(&lib, &fresh, None, "Desk", "", true).unwrap();
        assert_eq!(photos_of(&saved.path), ["second"]);
        assert!(own.join("scan.toml").is_file());
        // A room whose scans are inside the folder it would be saved over is still refused.
        let mut inside = p.clone();
        inside.outputs[0].scan = Some(lib.join("desk.scan").join("left").display().to_string());
        let err = save_in(&lib, &inside, None, "Desk", "", true).unwrap_err();
        assert_eq!(err, SCANS_INSIDE);
        assert_eq!(photos_of(&saved.path), ["second"]);

        // The map exported beside the show, under the show's name, would replace the show's
        // whole scan folder: refused, every projector's scan and the rest stay.
        let beside = show_dir.join("gala.lumap-map.toml");
        let err = export_to(&p, Some(&show), &beside, "Gala", "", true).unwrap_err();
        assert_eq!(err, SCANS_INSIDE);
        let kept = std::fs::read_to_string(show_dir.join("gala.scan").join("spots.txt"));
        assert_eq!(kept.unwrap(), "kept");
        assert!(show_dir.join("gala.scan/left/scan.toml").is_file());
        assert!(!beside.exists());
    }

    #[test]
    fn a_map_exported_beside_its_show_under_its_name_never_touches_the_shows_scan_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let show_dir = tmp.path().join("show");
        let show = show_dir.join("gala.lumap.toml");
        let root = show_dir.join("gala.scan");
        let walked = root.join("walkaround");
        std::fs::create_dir_all(&walked).unwrap();
        std::fs::write(walked.join("spot.toml"), "kept").unwrap();
        scan_at(&root.join("right"), "other projector");
        // This projector's scan lies elsewhere, outside the show's scan folder.
        let mut p = demo_project();
        p.outputs[0].scan = Some("elsewhere/left".into());
        scan_at(&show_dir.join("elsewhere").join("left"), "left");
        let beside = show_dir.join("gala.lumap-map.toml");
        for include_scans in [false, true] {
            let err = export_to(&p, Some(&show), &beside, "Gala", "", include_scans).unwrap_err();
            assert_eq!(err, SHOW_SCANS, "include_scans {include_scans}");
            assert_eq!(
                std::fs::read_to_string(walked.join("spot.toml")).unwrap(),
                "kept"
            );
            assert!(root.join("right").join("scan.toml").is_file());
            assert!(!beside.exists());
            assert!(!show_dir.join("gala.scan.coming").exists());
        }
        // No scan at all: still refused, the folder stays.
        let bare = demo_project();
        let err = export_to(&bare, Some(&show), &beside, "Gala", "", false).unwrap_err();
        assert_eq!(err, SHOW_SCANS);
        assert!(walked.join("spot.toml").is_file());
        // Under another name beside the show it saves.
        let other = show_dir.join("gala-desk.lumap-map.toml");
        assert!(
            export_to(&p, Some(&show), &other, "Desk", "", true)
                .unwrap()
                .has_scan
        );
        assert!(walked.join("spot.toml").is_file());
    }

    /// A room somebody sent names its scan by a path that could as easily be another machine:
    /// it is there under that name, and is not looked at.
    #[test]
    fn a_saved_room_that_names_its_scan_on_another_machine_comes_without_it() {
        let tmp = tempfile::tempdir().unwrap();
        let scan = tmp.path().join("wall");
        std::fs::create_dir_all(&scan).unwrap();
        std::fs::write(scan.join("scan.toml"), "camera = \"cam\"\n").unwrap();
        let plain = tmp.path().display().to_string().replace('\\', "/");
        let lead = if plain.starts_with('/') { "/" } else { "//./" };
        let named = format!("{lead}{plain}/wall/../wall");
        assert!(Path::new(&named).join("scan.toml").is_file(), "{named}");

        let file = tmp.path().join("sent.lumap-map.toml");
        let write = |scan: &str| {
            let exported = export_to(&demo_project(), None, &file, "Sent", "", false).unwrap();
            let mut map = Mapping::load(&exported.path).unwrap();
            map.outputs[0].scan = Some(scan.into());
            map.save(&exported.path).unwrap();
            exported.path
        };
        let path = write(&named);
        assert!(load_for_apply(&path).unwrap().1.is_empty());
        let listed = list_in(tmp.path());
        assert!(listed.len() == 1 && !listed[0].has_scan, "{listed:?}");
        // Named plainly, the same folder is taken up.
        let path = write("wall");
        assert_eq!(load_for_apply(&path).unwrap().1.len(), 1);
    }

    #[test]
    fn save_list_export_apply_and_delete_with_scans() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = tmp.path().join("mappings");
        let show_dir = tmp.path().join("showA");
        std::fs::create_dir_all(&show_dir).unwrap();
        let show_path = show_dir.join("a.lumap.toml");

        let mut p = demo_project();
        p.outputs[0].scan = Some("wall.scan".into());
        let scan_dir = show_dir.join("wall.scan");
        std::fs::create_dir_all(&scan_dir).unwrap();
        std::fs::write(scan_dir.join("scan.toml"), "camera = \"cam\"\n").unwrap();
        std::fs::write(scan_dir.join("photo.png"), b"png").unwrap();
        std::fs::write(
            scan_dir.join("room.toml"),
            "version = 1\nscan_id = \"wall\"\n",
        )
        .unwrap();

        let saved = save_in(
            &lib,
            &p,
            Some(&show_path),
            "Main Wall",
            "Tripod near closet",
            true,
        )
        .unwrap();
        assert_eq!(saved.slug, "main-wall");
        assert!(saved.has_scan);

        let listed = list_in(&lib);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].note, "Tripod near closet");

        // Export to a standalone path and apply into a completely different show folder.
        let export_file = tmp.path().join("shared").join("desk-spot");
        let exported =
            export_to(&p, Some(&show_path), &export_file, "Desk Spot", "", true).unwrap();
        assert!(exported.path.ends_with("desk-spot.lumap-map.toml"));
        assert!(exported.has_scan);

        let mut other = Project::default();
        let other_show = tmp.path().join("showB").join("b.lumap.toml");
        std::fs::create_dir_all(other_show.parent().unwrap()).unwrap();
        let (_, rep) = apply_to_project(&mut other, Some(&other_show), &exported.path).unwrap();
        assert_eq!(rep.outputs, p.outputs.len());
        assert_eq!(rep.surfaces, p.surfaces.len());
        assert_eq!(rep.scans, 1);
        // Copied whole into a folder of its own in the show's scan folder.
        let named = other.outputs[0].scan.clone().unwrap();
        assert!(named.starts_with("b.scan/left.take-"), "{named}");
        let copy = tmp.path().join("showB").join(&named);
        assert!(copy.join("scan.toml").is_file());
        assert!(copy.join("room.toml").is_file());

        delete_in(&lib, &saved.slug).unwrap();
        assert!(list_in(&lib).is_empty());
        // Deleted is not gone: it comes back with its scan, and only then.
        bring_back_in(&lib, &saved.slug).unwrap();
        let back = list_in(&lib);
        assert!(back.len() == 1 && back[0].has_scan);
        assert!(bring_back_in(&lib, &saved.slug).is_err());

        // After a month it is.
        delete_in(&lib, &saved.slug).unwrap();
        let deleted = lib.join("deleted");
        let month = DELETED_DAYS * 86_400;
        empty_deleted(&deleted, now_unix() + month - 60);
        assert_eq!(holds(&deleted).len(), 1);
        empty_deleted(&deleted, now_unix() + month + 60);
        assert!(holds(&deleted).is_empty());
    }
}
