//! Packing a show together with its media into a portable folder or uncompressed ZIP archive.
//!
//! All copied media paths are rewritten to forward-slash paths relative to the packed show file
//! (`media/...`, `scans/...`), leaving the original show untouched. Existing destinations are
//! never overwritten: a free ` (2)`, ` (3)`, ... suffix is chosen automatically, and a half-made
//! pack is deleted on error or cancellation.

use lumap_core::project::{Project, SourceKind};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Options controlling how [`pack_show`] writes a portable copy of a show.
#[derive(Debug, Clone, Copy, Default)]
pub struct PackOptions<'a> {
    /// Write a single `.zip` file (uncompressed STORE entries) instead of a folder.
    pub zip: bool,
    /// Include room scan folders named by outputs (off by default because scans are large).
    pub with_scan: bool,
    /// Optional cancellation flag checked between files; cleans up partial output if set.
    pub cancel: Option<&'a AtomicBool>,
}

/// Summary of a packed show produced by [`pack_show`] (or previewed by [`survey_pack`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackSummary {
    /// Show name (or file stem when unnamed).
    pub show_name: String,
    /// Destination folder or `.zip` path actually written (empty when only surveyed).
    pub dest: PathBuf,
    /// Total number of media/scan files copied (excluding the show file itself).
    pub file_count: usize,
    /// Total bytes across all copied media/scan files.
    pub total_bytes: u64,
    /// Display names of referenced files or folders that were missing and left out.
    pub missing: Vec<String>,
}

impl PackSummary {
    /// Plain-English summary line matching the pack dialog and `lumap pack` stdout.
    #[must_use]
    pub fn line(&self) -> String {
        let files_word = if self.file_count == 1 {
            "file"
        } else {
            "files"
        };
        let size = format_bytes(self.total_bytes);
        if self.missing.is_empty() {
            format!(
                "{}: {} {files_word}, {size}.",
                self.show_name, self.file_count
            )
        } else {
            let miss_word = if self.missing.len() == 1 {
                "file is"
            } else {
                "files are"
            };
            format!(
                "{}: {} {files_word}, {size}. {} {miss_word} missing and will be left out: {}.",
                self.show_name,
                self.file_count,
                self.missing.len(),
                self.missing.join(", ")
            )
        }
    }
}

/// One planned copy from an absolute source path on disk to a relative path inside the pack.
#[derive(Debug, Clone)]
struct CopyItem {
    src: PathBuf,
    rel: String,
}

/// Plan produced from loading a show and inspecting every referenced file or folder.
struct PackPlan {
    show_name: String,
    show_file_name: String,
    project: Project,
    items: Vec<CopyItem>,
    missing: Vec<String>,
    total_bytes: u64,
}

/// Surveys what [`pack_show`] would copy and which files are missing, without writing anything.
pub fn survey_pack(show_path: &Path, with_scan: bool) -> Result<PackSummary, String> {
    let plan = build_plan(show_path, with_scan)?;
    Ok(PackSummary {
        show_name: plan.show_name,
        dest: PathBuf::new(),
        file_count: plan.items.len(),
        total_bytes: plan.total_bytes,
        missing: plan.missing,
    })
}

/// Packs `show_path` and its available media into `out` (never overwriting an existing path).
/// Returns the final [`PackSummary`] including the exact destination path written.
pub fn pack_show(
    show_path: &Path,
    out: &Path,
    opts: PackOptions<'_>,
) -> Result<PackSummary, String> {
    let plan = build_plan(show_path, opts.with_scan)?;
    let dest = unique_output_path(out, opts.zip);
    let mut created_dest = false;
    let result = if opts.zip {
        write_zip_pack(&plan, &dest, opts.cancel, &mut created_dest)
    } else {
        write_folder_pack(&plan, &dest, opts.cancel, &mut created_dest)
    };
    if let Err(err) = result {
        if created_dest {
            if opts.zip {
                let _ = fs::remove_file(&dest);
            } else {
                let _ = fs::remove_dir_all(&dest);
            }
        }
        return Err(err);
    }
    Ok(PackSummary {
        show_name: plan.show_name,
        dest,
        file_count: plan.items.len(),
        total_bytes: plan.total_bytes,
        missing: plan.missing,
    })
}

/// Returns a non-existing path based on `requested`, appending ` (2)`, ` (3)`, ... if taken.
#[must_use]
pub fn unique_output_path(requested: &Path, zip: bool) -> PathBuf {
    let target = if zip && requested.extension().and_then(|e| e.to_str()) != Some("zip") {
        let mut os = requested.as_os_str().to_os_string();
        os.push(".zip");
        PathBuf::from(os)
    } else {
        requested.to_path_buf()
    };
    if !target.exists() {
        return target;
    }
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    let file_name = target
        .file_name()
        .map_or_else(|| "pack".to_string(), |n| n.to_string_lossy().into_owned());
    let (stem, ext) = if zip {
        file_name
            .strip_suffix(".zip")
            .map_or((file_name.as_str(), ".zip"), |s| (s, ".zip"))
    } else {
        (file_name.as_str(), "")
    };
    for n in 2u32.. {
        let candidate = parent.join(format!("{stem} ({n}){ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    target
}

fn build_plan(show_path: &Path, with_scan: bool) -> Result<PackPlan, String> {
    let mut project = Project::load(show_path)
        .map_err(|e| format!("could not open {}: {e}", show_path.display()))?;
    let base_dir = show_path.parent().unwrap_or_else(|| Path::new("."));
    let show_file_name: String = show_path
        .file_name()
        .map_or_else(|| "show.lumap.toml".into(), |n| n.to_string_lossy().into());
    let show_name = if project.name.trim().is_empty() {
        show_file_name
            .trim_end_matches(".lumap.toml")
            .trim_end_matches(".toml")
            .to_string()
    } else {
        project.name.trim().to_string()
    };

    let mut planner = Planner::default();
    for source in &mut project.sources {
        let path_ref = match &mut source.kind {
            SourceKind::Image { path }
            | SourceKind::Video { path, .. }
            | SourceKind::Sequence { path, .. } => Some(path),
            _ => None,
        };
        if let Some(p) = path_ref {
            if let Some(rel) = planner.add_path(base_dir, p, "media") {
                *p = rel;
            }
        }
    }
    for track in &mut project.soundtrack.tracks {
        if let Some(rel) = planner.add_path(base_dir, &track.path, "media") {
            track.path = rel;
        }
    }
    if with_scan {
        for output in &mut project.outputs {
            if let Some(scan_path) = output.scan.as_mut() {
                if let Some(rel) = planner.add_path(base_dir, scan_path, "scans") {
                    *scan_path = rel;
                }
            }
        }
    }

    Ok(PackPlan {
        show_name,
        show_file_name,
        project,
        items: planner.items,
        missing: planner.missing,
        total_bytes: planner.total_bytes,
    })
}

#[derive(Default)]
struct Planner {
    items: Vec<CopyItem>,
    missing: Vec<String>,
    missing_seen: HashSet<String>,
    mapped: BTreeMap<PathBuf, String>,
    used_names: HashSet<String>,
    total_bytes: u64,
}

impl Planner {
    fn add_path(&mut self, base_dir: &Path, raw: &str, bucket: &str) -> Option<String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        if lumap_sources::local_path::remote(trimmed).is_some() {
            return None;
        }
        let candidate = resolve_path(base_dir, trimmed);
        let key = fs::canonicalize(&candidate).unwrap_or_else(|_| candidate.clone());
        if let Some(existing) = self.mapped.get(&key) {
            return Some(existing.clone());
        }
        let display_name = candidate
            .file_name()
            .map_or_else(|| trimmed.to_string(), |n| n.to_string_lossy().into());
        let Ok(meta) = fs::symlink_metadata(&candidate) else {
            if self.missing_seen.insert(display_name.clone()) {
                self.missing.push(display_name);
            }
            return None;
        };
        if meta.file_type().is_symlink() {
            return None;
        }
        let entry_name = self.unique_rel_name(bucket, &display_name);
        if meta.is_dir() {
            self.collect_dir(&candidate, &entry_name);
        } else if meta.is_file() {
            let bytes = meta.len();
            self.total_bytes = self.total_bytes.saturating_add(bytes);
            self.items.push(CopyItem {
                src: candidate,
                rel: entry_name.clone(),
            });
        } else {
            return None;
        }
        self.mapped.insert(key, entry_name.clone());
        Some(entry_name)
    }

    fn unique_rel_name(&mut self, bucket: &str, file_name: &str) -> String {
        let clean = sanitize_entry(file_name);
        let first = format!("{bucket}/{clean}");
        if self.used_names.insert(first.clone()) {
            return first;
        }
        let (stem, ext) = match clean.rsplit_once('.') {
            Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
            _ => (clean.as_str(), String::new()),
        };
        for n in 2u32.. {
            let candidate = format!("{bucket}/{stem}-{n}{ext}");
            if self.used_names.insert(candidate.clone()) {
                return candidate;
            }
        }
        first
    }

    fn collect_dir(&mut self, dir: &Path, rel_prefix: &str) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let mut children: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        children.sort();
        for child in children {
            let Ok(meta) = fs::symlink_metadata(&child) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            let name = child
                .file_name()
                .map_or_else(String::new, |n| sanitize_entry(&n.to_string_lossy()));
            if name.is_empty() {
                continue;
            }
            let rel = format!("{rel_prefix}/{name}");
            if meta.is_dir() {
                self.collect_dir(&child, &rel);
            } else if meta.is_file() {
                let bytes = meta.len();
                self.total_bytes = self.total_bytes.saturating_add(bytes);
                self.items.push(CopyItem { src: child, rel });
            }
        }
    }
}

fn resolve_path(base_dir: &Path, raw: &str) -> PathBuf {
    let p = Path::new(raw);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        base_dir.join(p)
    }
}

fn sanitize_entry(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '\0' => '_',
            other => other,
        })
        .collect();
    let trimmed = cleaned.trim_matches('.').trim();
    if trimmed.is_empty() {
        "file".into()
    } else {
        trimmed.to_string()
    }
}

fn check_cancelled(cancel: Option<&AtomicBool>) -> Result<(), String> {
    if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
        return Err("Packing stopped.".into());
    }
    Ok(())
}

fn write_folder_pack(
    plan: &PackPlan,
    dest: &Path,
    cancel: Option<&AtomicBool>,
    created_dest: &mut bool,
) -> Result<(), String> {
    if let Some(parent) = dest.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("could not create {}: {e}", parent.display()))?;
    }
    fs::create_dir(dest).map_err(|e| format!("could not create {}: {e}", dest.display()))?;
    *created_dest = true;
    for item in &plan.items {
        check_cancelled(cancel)?;
        let out_path = dest.join(&item.rel);
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("could not create {}: {e}", parent.display()))?;
        }
        fs::copy(&item.src, &out_path).map_err(|e| {
            format!(
                "could not copy {} to {}: {e}",
                item.src.display(),
                out_path.display()
            )
        })?;
    }
    check_cancelled(cancel)?;
    let show_dest = dest.join(&plan.show_file_name);
    plan.project
        .save(&show_dest)
        .map_err(|e| format!("could not write {}: {e}", show_dest.display()))?;
    Ok(())
}

fn write_zip_pack(
    plan: &PackPlan,
    dest: &Path,
    cancel: Option<&AtomicBool>,
    created_dest: &mut bool,
) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("could not create {}: {e}", parent.display()))?;
        }
    }
    let file = File::options()
        .write(true)
        .create_new(true)
        .open(dest)
        .map_err(|e| format!("could not create {}: {e}", dest.display()))?;
    *created_dest = true;
    let mut zip = ZipStore::new(io::BufWriter::new(file));
    for item in &plan.items {
        check_cancelled(cancel)?;
        let bytes = fs::read(&item.src)
            .map_err(|e| format!("could not read {}: {e}", item.src.display()))?;
        zip.add_file(&item.rel, &bytes)
            .map_err(|e| format!("could not write {} into zip: {e}", item.rel))?;
    }
    check_cancelled(cancel)?;
    let toml_text = toml::to_string_pretty(&plan.project)
        .map_err(|e| format!("could not save show text: {e}"))?;
    zip.add_file(&plan.show_file_name, toml_text.as_bytes())
        .map_err(|e| format!("could not write show file into zip: {e}"))?;
    zip.finish()
        .map_err(|e| format!("could not finish zip {}: {e}", dest.display()))
}

struct ZipEntry {
    name: String,
    crc: u32,
    size: u32,
    offset: u32,
}

/// Minimal pure-Rust ZIP writer using method 0 (STORE) and IEEE 802.3 CRC-32.
struct ZipStore<W: Write> {
    out: W,
    pos: u64,
    entries: Vec<ZipEntry>,
}

impl<W: Write> ZipStore<W> {
    fn new(out: W) -> Self {
        Self {
            out,
            pos: 0,
            entries: Vec::new(),
        }
    }

    fn add_file(&mut self, name: &str, data: &[u8]) -> io::Result<()> {
        let size = u32::try_from(data.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "file exceeds 4 GiB"))?;
        let offset = u32::try_from(self.pos)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "zip exceeds 4 GiB"))?;
        let name_len = u16::try_from(name.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "entry name too long"))?;
        let crc = crc32(data);
        let mut header = [0u8; 30];
        header[0..4].copy_from_slice(&0x0403_4b50_u32.to_le_bytes());
        header[4..6].copy_from_slice(&20u16.to_le_bytes());
        header[14..18].copy_from_slice(&crc.to_le_bytes());
        header[18..22].copy_from_slice(&size.to_le_bytes());
        header[22..26].copy_from_slice(&size.to_le_bytes());
        header[26..28].copy_from_slice(&name_len.to_le_bytes());
        self.out.write_all(&header)?;
        self.out.write_all(name.as_bytes())?;
        self.out.write_all(data)?;
        self.pos = self
            .pos
            .saturating_add(30)
            .saturating_add(name.len() as u64)
            .saturating_add(data.len() as u64);
        self.entries.push(ZipEntry {
            name: name.to_string(),
            crc,
            size,
            offset,
        });
        Ok(())
    }

    fn finish(mut self) -> io::Result<()> {
        let cd_offset = u32::try_from(self.pos)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "zip exceeds 4 GiB"))?;
        let mut cd_size = 0u64;
        for entry in &self.entries {
            let name_len = u16::try_from(entry.name.len())
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "entry name too long"))?;
            let mut h = [0u8; 46];
            h[0..4].copy_from_slice(&0x0201_4b50_u32.to_le_bytes());
            h[4..6].copy_from_slice(&20u16.to_le_bytes());
            h[6..8].copy_from_slice(&20u16.to_le_bytes());
            h[16..20].copy_from_slice(&entry.crc.to_le_bytes());
            h[20..24].copy_from_slice(&entry.size.to_le_bytes());
            h[24..28].copy_from_slice(&entry.size.to_le_bytes());
            h[28..30].copy_from_slice(&name_len.to_le_bytes());
            h[42..46].copy_from_slice(&entry.offset.to_le_bytes());
            self.out.write_all(&h)?;
            self.out.write_all(entry.name.as_bytes())?;
            cd_size = cd_size
                .saturating_add(46)
                .saturating_add(entry.name.len() as u64);
        }
        let count = u16::try_from(self.entries.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "too many zip entries"))?;
        let cd_size_u32 = u32::try_from(cd_size)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "zip index too large"))?;
        let mut eocd = [0u8; 22];
        eocd[0..4].copy_from_slice(&0x0605_4b50_u32.to_le_bytes());
        eocd[8..10].copy_from_slice(&count.to_le_bytes());
        eocd[10..12].copy_from_slice(&count.to_le_bytes());
        eocd[12..16].copy_from_slice(&cd_size_u32.to_le_bytes());
        eocd[16..20].copy_from_slice(&cd_offset.to_le_bytes());
        self.out.write_all(&eocd)?;
        self.out.flush()
    }
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffff_u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = 0u32.wrapping_sub(crc & 1);
            crc = (crc >> 1) ^ (0xedb8_8320_u32 & mask);
        }
    }
    !crc
}

/// Human-friendly byte count (`0 B`, `4 KB`, `380 MB`, `1.2 GB`).
#[must_use]
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if bytes >= 1_073_741_824 {
        format!("{:.1} GB", b / GB)
    } else if bytes >= 1_048_576 {
        format!("{:.0} MB", b / MB)
    } else if bytes >= 1024 {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "pack_tests.rs"]
mod tests;
