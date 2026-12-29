//! `lumap pack`: bundle a show with its media into a portable folder or uncompressed ZIP file
//! with relative paths (`media/...`, `scans/...`).

#![allow(clippy::print_stdout)]

use lumap_session::pack::{pack_show, PackOptions};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Arguments for `lumap pack`.
#[derive(Debug, Clone, clap::Args)]
pub struct PackArgs {
    /// Show file (`.lumap.toml`).
    pub show: PathBuf,
    /// Write one `.zip` archive (STORE method) instead of a folder.
    #[arg(long)]
    pub zip: bool,
    /// Include room scan folders (off by default because scans can be large).
    #[arg(long)]
    pub with_scan: bool,
    /// Exit with code 0 even when referenced files are missing and left out.
    #[arg(long)]
    pub allow_missing: bool,
    /// Destination folder or `.zip` path (never overwritten; adds ` (2)` when taken).
    #[arg(long, short = 'o')]
    pub out: PathBuf,
}

/// Runs `lumap pack`, printing the pack summary and exiting 1 if files are missing unless
/// `--allow-missing` is given.
pub fn run(args: &PackArgs) -> anyhow::Result<ExitCode> {
    pack_to(
        &args.show,
        &args.out,
        args.zip,
        args.with_scan,
        args.allow_missing,
    )
}

fn pack_to(
    show: &Path,
    out: &Path,
    zip: bool,
    with_scan: bool,
    allow_missing: bool,
) -> anyhow::Result<ExitCode> {
    let summary = pack_show(
        show,
        out,
        PackOptions {
            zip,
            with_scan,
            cancel: None,
        },
    )
    .map_err(anyhow::Error::msg)?;
    println!("{}", summary.line());
    println!("Packed to {}.", summary.dest.display());
    if !summary.missing.is_empty() && !allow_missing {
        Ok(ExitCode::from(1))
    } else {
        Ok(ExitCode::SUCCESS)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::{Project, Source, SourceKind};

    #[test]
    fn cli_pack_exits_nonzero_on_missing_unless_allowed() {
        let dir = tempfile::tempdir().unwrap();
        let show = dir.path().join("demo.lumap.toml");
        let mut p = Project {
            name: "Demo".into(),
            ..Project::default()
        };
        p.sources.push(Source {
            id: "gone".into(),
            kind: SourceKind::Image {
                path: dir.path().join("absent.png").to_string_lossy().into(),
            },
        });
        p.save(&show).unwrap();

        let out_a = dir.path().join("out-a");
        let code = pack_to(&show, &out_a, false, false, false).unwrap();
        assert_eq!(code, ExitCode::from(1));
        assert!(out_a.join("demo.lumap.toml").exists());

        let out_b = dir.path().join("out-b");
        let code = pack_to(&show, &out_b, false, false, true).unwrap();
        assert_eq!(code, ExitCode::SUCCESS);
        assert!(out_b.join("demo.lumap.toml").exists());
    }
}
