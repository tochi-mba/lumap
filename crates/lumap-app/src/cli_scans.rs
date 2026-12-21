//! `lumap scans --clean <show>`: the scan folders in a show's scan folder that nothing names
//! (see `lumap_session::scan::unused`), listed with their sizes. Only `--yes` moves them, into
//! `<show>.scan/deleted`, where they are kept 30 days; never while a lumap window is open, whose
//! Undo and Redo this command cannot see.

#![allow(clippy::print_stdout)]

use anyhow::bail;
use lumap_session::scan::unused::{self, Open, DELETED, KEPT_DAYS};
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
    let open = Open::default();
    let survey = unused::survey_show(show, &open).map_err(anyhow::Error::msg)?;
    if survey.unused.is_empty() {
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
    let count = lumap_core::words::count(survey.unused.len(), "unused scan");
    let size = unused::size_words(survey.bytes());
    if !yes {
        println!(
            "{count}, {size}. Nothing was moved: run this again with --yes to move them to {} \
             for {KEPT_DAYS} days.",
            survey.root.join(DELETED).display()
        );
        return Ok(ExitCode::SUCCESS);
    }
    let chosen: Vec<_> = survey.unused.iter().map(|u| u.folder.clone()).collect();
    let moved = unused::remove_from_show(show, &open, &chosen, lumap_session::mappings::now_unix())
        .map_err(anyhow::Error::msg)?;
    println!("{}", moved.said());
    Ok(if moved.stayed.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}
