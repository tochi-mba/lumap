//! `cargo xtask shelf`: the website's Shelf, made from the things in `shelf/`.
//!
//! GitHub Pages has no build step, so what this writes under `site/shelf/` is committed: the
//! page, a page for each thing with its still and film, a sitemap of its own (the docs make the other one), and
//! `index.json`, the same list for lumap to read. `cargo xtask check-shelf` (part of
//! `cargo xtask ci`) makes the same files in memory and fails when one on disk differs or a
//! thing is not fit to be listed. Everything in `site/shelf/` is made; the script and the
//! styles are `site/shelf.js` and `site/shelf.css`.

mod page;
pub mod thing;
mod thing_page;

use crate::site_docs::{version, ADDRESS};
use anyhow::{bail, Context as _};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use thing::Listed;

/// The shape of `index.json`. Raise it when a reader of the old shape would go wrong; a new key
/// is no such change.
const INDEX_VERSION: u32 = 1;

/// One thing as lumap reads it. Addresses are whole, so the file can be read from anywhere.
#[derive(serde::Serialize)]
#[allow(clippy::struct_excessive_bools)]
struct Entry<'a> {
    id: &'a str,
    name: &'a str,
    kind: &'a str,
    line: &'a str,
    needs: &'a [String],
    heavy: bool,
    flashes: bool,
    made_by: &'a str,
    licence: &'a str,
    version: u32,
    needs_lumap: &'a str,
    added: &'a str,
    words: &'a [String],
    picked: bool,
    remix: bool,
    page: String,
    poster: String,
    /// Left out for a thing that does not move.
    #[serde(skip_serializing_if = "Option::is_none")]
    clip: Option<String>,
    file: String,
    size: usize,
    sha256: &'a str,
}

fn entry(listed: &Listed) -> Entry<'_> {
    let thing = &listed.thing;
    let [file, poster, clip] = page::addresses(listed);
    Entry {
        id: &listed.id,
        name: &thing.name,
        kind: &thing.kind,
        line: &thing.line,
        needs: &thing.needs,
        heavy: thing.heavy,
        flashes: thing.flashes,
        made_by: &thing.made_by,
        licence: &thing.licence,
        version: thing.version,
        needs_lumap: &thing.needs_lumap,
        added: &thing.added,
        words: &thing.words,
        picked: thing.picked,
        remix: thing.remix,
        page: thing_page::address(&listed.id),
        poster: format!("{ADDRESS}shelf/{poster}"),
        clip: (!thing.still).then(|| format!("{ADDRESS}shelf/{clip}")),
        file,
        size: listed.size,
        sha256: &thing.sha256,
    }
}

/// `index.json`, a thing to a line so that a change to one is a change to one line.
fn index(things: &[Listed]) -> serde_json::Result<String> {
    let lines = things.iter().map(|t| serde_json::to_string(&entry(t)));
    Ok(format!(
        "{{\"version\":{INDEX_VERSION},\"things\":[\n{}\n]}}\n",
        lines.collect::<Result<Vec<_>, _>>()?.join(",\n")
    ))
}

/// The Shelf's page and the page of each of `ids`.
fn sitemap<'a>(ids: impl Iterator<Item = &'a str>) -> String {
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n  <url><loc>{ADDRESS}shelf/</loc></url>\n"
    );
    for id in ids {
        let _ = writeln!(out, "  <url><loc>{}</loc></url>", thing_page::address(id));
    }
    out + "</urlset>\n"
}

/// Everything in `site/shelf/`, by its path from there. Fails when a thing is not fit to be
/// listed, naming every reason.
fn build(root: &Path) -> anyhow::Result<BTreeMap<String, Vec<u8>>> {
    let cargo =
        std::fs::read_to_string(root.join("Cargo.toml")).context("reading the root Cargo.toml")?;
    let lumap = version::of_workspace(&cargo).context("no version in the root Cargo.toml")?;
    let thing::Shelf {
        things,
        removed,
        problems,
    } = thing::all(root, &lumap)?;
    if !problems.is_empty() {
        bail!("the Shelf cannot be made:\n{}", problems.join("\n"));
    }
    let ids = things.iter().map(|t| t.id.as_str());
    let ids = ids.chain(removed.iter().map(|r| r.id.as_str()));
    let mut out = BTreeMap::from([
        ("index.html".to_string(), page::page(&things).into_bytes()),
        ("index.json".to_string(), index(&things)?.into_bytes()),
        ("sitemap.xml".to_string(), sitemap(ids).into_bytes()),
    ]);
    for listed in &things {
        let page = thing_page::page(listed, &things);
        out.insert(format!("{}/index.html", listed.id), page.into_bytes());
    }
    for gone in &removed {
        let page = thing_page::removed(gone);
        out.insert(format!("{}/index.html", gone.id), page.into_bytes());
    }
    for listed in things {
        out.insert(format!("{}/{}", listed.id, thing::POSTER), listed.poster);
        if !listed.thing.still {
            out.insert(format!("{}/{}", listed.id, thing::CLIP), listed.clip);
        }
    }
    Ok(out)
}

/// Every file under `dir`, as paths from it. Refuses symbolic links without following them.
fn files(dir: &Path) -> anyhow::Result<Vec<String>> {
    if std::fs::symlink_metadata(dir).is_ok_and(|meta| meta.file_type().is_symlink()) {
        bail!(
            "{} is a symbolic link, which the Shelf refuses",
            dir.display()
        );
    }
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let mut stack = vec![String::new()];
    while let Some(at) = stack.pop() {
        let folder = dir.join(&at);
        for entry in
            std::fs::read_dir(&folder).with_context(|| format!("reading {}", folder.display()))?
        {
            let entry = entry?;
            let path = format!("{at}{}", entry.file_name().to_string_lossy());
            let entry_path = entry.path();
            let meta = std::fs::symlink_metadata(&entry_path)
                .with_context(|| format!("reading {}", entry_path.display()))?;
            if meta.file_type().is_symlink() {
                bail!("site/shelf/{path} is a symbolic link, which the Shelf refuses");
            }
            if meta.is_dir() {
                stack.push(path + "/");
            } else {
                out.push(path);
            }
        }
    }
    Ok(out)
}

/// Whether two Shelf output files match; text files treat `\r\n` and `\n` as equal.
fn same(path: &str, on_disk: &[u8], made: &[u8]) -> bool {
    if Path::new(path)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("mp4"))
    {
        return on_disk == made;
    }
    String::from_utf8_lossy(on_disk).replace("\r\n", "\n") == String::from_utf8_lossy(made)
}

/// `cargo xtask shelf` (`write`) and `cargo xtask check-shelf`.
///
/// # Errors
///
/// When a thing is not fit to be listed (nothing is written then), a file cannot be read or
/// written, or, when checking, `site/shelf/` is not what `shelf/` makes.
pub fn run(root: &Path, write: bool) -> anyhow::Result<()> {
    println!("==> the website's Shelf");
    let made = build(root)?;
    let site = root.join("site/shelf");
    let old: Vec<String> = files(&site)?
        .into_iter()
        .filter(|path| !made.contains_key(path))
        .collect();
    let stale: Vec<&String> = made
        .iter()
        .filter(|(path, bytes)| {
            !std::fs::read(site.join(path)).is_ok_and(|on_disk| same(path, &on_disk, bytes))
        })
        .map(|(path, _)| path)
        .collect();
    if write {
        for path in &stale {
            let to = site.join(path);
            if let Some(dir) = to.parent() {
                std::fs::create_dir_all(dir)
                    .with_context(|| format!("making {}", dir.display()))?;
            }
            std::fs::write(&to, &made[*path])
                .with_context(|| format!("writing {}", to.display()))?;
        }
        for path in &old {
            std::fs::remove_file(site.join(path)).with_context(|| format!("removing {path}"))?;
        }
        println!(
            "==> {} files, {} written, {} removed",
            made.len(),
            stale.len(),
            old.len()
        );
        return Ok(());
    }
    let wrong: Vec<&str> = stale.into_iter().chain(&old).map(String::as_str).collect();
    if !wrong.is_empty() {
        bail!(
            "site/shelf/ is not what shelf/ makes ({}); run `cargo xtask shelf` and commit what it writes",
            wrong.join(", ")
        );
    }
    println!("==> the Shelf is current ({} files)", made.len());
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;
