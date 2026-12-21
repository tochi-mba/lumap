//! `lumap scans --clean <show>`: the scan folders in a show's scan folder that nothing names
//! (see `lumap_session::scan::unused`), listed with their sizes, and the scans removed more
//! than 30 days ago. Only `--yes` moves the first into `<show>.scan/.lumap-removed` and deletes
//! the second for good; never while a lumap window is open, whose
//! Undo and Redo this command cannot see.

#![allow(clippy::print_stdout)]

use anyhow::bail;
use lumap_session::scan::unused::{self, Open, KEPT_DAYS, REMOVED};
use std::path::Path;
use std::process::ExitCode;
use std::time::SystemTime;

/// Said when `--yes` is given while a lumap window is open.
pub const WINDOW_OPEN: &str = "lumap is open on this computer, and this command cannot see what \
     its Undo and Redo bring back. Close lumap first, or use Remove unused scans in the Tools menu of its Map.";

/// Runs `lumap scans`: lists the unused scans of `show`, and moves them away with `yes`.
/// `clean` (`--clean`) only says so in a script: listing is what the command does.
pub fn run(show: &Path, clean: bool, yes: bool) -> anyhow::Result<ExitCode> {
    log::debug!("lumap scans, --clean {clean}, --yes {yes}");
    // While moving, hold the lock an open editor holds, so none opens part-way through.
    let _lock = if yes {
        let Some(marker) = crate::one_lumap::marker() else {
            bail!("lumap has no settings folder here, so it cannot tell whether it is open");
        };
        match lumap_session::folders::hold_lock(&marker) {
            Ok(file) => Some(file),
            Err(std::fs::TryLockError::WouldBlock) => bail!(WINDOW_OPEN),
            Err(std::fs::TryLockError::Error(e)) => {
                bail!("lumap could not tell whether it is open: {e}")
            }
        }
    } else {
        None
    };
    if show.is_dir() {
        bail!(
            "{} is a folder. Give the show's file, such as gala.lumap.toml.",
            show.display()
        );
    }
    // The shows lumap knows of elsewhere: one may name a scan here by its full name.
    let open = Open {
        others: lumap_session::settings::Settings::load().recent,
        ..Open::default()
    };
    let secs = lumap_session::mappings::now_unix();
    let survey = unused::survey_show(show, &open, secs).map_err(anyhow::Error::msg)?;
    if survey.is_empty() {
        println!(
            "Every scan in {} is used. There is nothing to remove.",
            survey.root.display()
        );
        return Ok(ExitCode::SUCCESS);
    }
    let now = SystemTime::now();
    for folder in &survey.unused {
        println!("{}", folder.line(now));
    }
    if !survey.expired.is_empty() {
        println!("Removed more than {KEPT_DAYS} days ago, deleted for good with --yes:");
        for old in &survey.expired {
            println!("{}", old.line(secs));
        }
    }
    let count = lumap_core::words::count(survey.unused.len(), "unused scan");
    let size = unused::size_words(survey.bytes());
    if !yes {
        println!(
            "{count}, {size}. Nothing was moved or deleted: run this again with --yes to move them to {} for {KEPT_DAYS} days.",
            survey.root.join(REMOVED).display()
        );
        return Ok(ExitCode::SUCCESS);
    }
    let moved = unused::remove_from_show(show, &open, &survey.chosen(), secs)
        .map_err(anyhow::Error::msg)?;
    println!("{}", moved.said());
    Ok(if moved.stayed.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}
