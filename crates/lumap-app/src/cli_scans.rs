//! `lumap scans --clean <show>`: the scan folders in a show's scan folder that nothing names
//! (see `lumap_session::scan::unused`), listed with their sizes, and the scans removed more
//! than 30 days ago. Only `--yes` moves the first into `<show>.scan/.lumap-removed`, and only
//! `--delete-old` deletes the second for good; neither while a lumap window is open, whose
//! Undo and Redo this command cannot see.

#![allow(clippy::print_stdout)]

use anyhow::bail;
use lumap_session::scan::unused::{self, Open, KEPT_DAYS, REMOVED, UNSEEN};
use std::path::Path;
use std::process::ExitCode;
use std::time::SystemTime;

/// Said when `--yes` or `--delete-old` is given while a lumap window is open.
pub const WINDOW_OPEN: &str = "lumap is open on this computer, and this command cannot see what \
     its Undo and Redo bring back. Close lumap first, or use Remove unused scans in the Tools menu of its Map.";

/// Said under the old removed scans when `--delete-old` was not given.
pub const HOW_TO_DELETE: &str = "They stay until you run this again with --delete-old, which \
     deletes them for good. That cannot be undone.";

/// What `lumap scans` was asked to do beyond listing.
#[derive(Debug, Clone, Copy, Default, clap::Args)]
pub struct Asked {
    /// Look for scans nothing names (what this command does; the flag says so in scripts).
    #[arg(long)]
    pub clean: bool,
    /// Move the listed unused scans away, where they can be moved back. Refused while lumap
    /// is open.
    #[arg(long)]
    pub yes: bool,
    /// Delete for good the scans moved away more than 30 days ago. This cannot be undone.
    /// Refused while lumap is open.
    #[arg(long)]
    pub delete_old: bool,
}

/// Runs `lumap scans`: lists the unused scans of `show`, moves them away with `--yes`, and
/// deletes the old removed ones for good with `--delete-old`.
pub fn run(show: &Path, asked: Asked) -> anyhow::Result<ExitCode> {
    log::debug!(
        "lumap scans, --clean {}, --yes {}, --delete-old {}",
        asked.clean,
        asked.yes,
        asked.delete_old
    );
    // While changing anything, hold the lock an open editor holds, so none opens part-way.
    let _lock = if asked.yes || asked.delete_old {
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
    let (settings, said) = lumap_session::settings::Settings::load_saying();
    if let Some(line) = model_move_notice(said.as_deref()) {
        println!("{line}");
    }
    let (others, note) = unused::known_shows(&settings, &[]).map_err(anyhow::Error::msg)?;
    if let Some(note) = note {
        println!("{note}");
    }
    let open = Open {
        others,
        ..Open::default()
    };
    let secs = lumap_session::mappings::now_unix();
    let survey = unused::survey_show(show, &open, secs).map_err(anyhow::Error::msg)?;
    println!("{UNSEEN}");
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
        println!("Removed more than {KEPT_DAYS} days ago:");
        for old in &survey.expired {
            println!("{}", old.line(secs));
        }
        if !asked.delete_old {
            println!("{HOW_TO_DELETE}");
        }
    }
    let mut chosen = Vec::new();
    if asked.yes {
        chosen.extend(survey.to_move());
    } else if !survey.unused.is_empty() {
        let count = lumap_core::words::count(survey.unused.len(), "unused scan");
        println!(
            "{count}, {}. Nothing was moved: run this again with --yes to move them to {} for {KEPT_DAYS} days.",
            unused::size_words(survey.bytes()),
            survey.root.join(REMOVED).display()
        );
    }
    if asked.delete_old {
        chosen.extend(survey.to_delete());
    }
    if chosen.is_empty() {
        return Ok(ExitCode::SUCCESS);
    }
    let moved = unused::remove_from_show(show, &open, &chosen, secs).map_err(anyhow::Error::msg)?;
    println!("{}", moved.said());
    Ok(if moved.stayed.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

/// Returns the startup settings notice printed by `lumap scans`, when one is waiting.
fn model_move_notice(said: Option<&str>) -> Option<&str> {
    said.filter(|s| !s.trim().is_empty())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::model_move_notice;
    use lumap_session::assistant_anthropic::{DEFAULT_MODEL, OLD_DEFAULT_MODEL};
    use lumap_session::settings::Settings;

    #[test]
    fn scans_prints_old_default_model_move_notice_once_and_stays_quiet_next_time() {
        let mut settings = Settings::default();
        settings.assistant.model = OLD_DEFAULT_MODEL.into();
        settings.assistant.model_default_moved = false;

        let first = settings.assistant.move_old_default_model();
        let line = model_move_notice(first.as_deref()).unwrap();
        assert!(line.contains(DEFAULT_MODEL), "{line}");
        assert!(line.contains(OLD_DEFAULT_MODEL), "{line}");
        assert_eq!(settings.assistant.model, DEFAULT_MODEL);

        let second = settings.assistant.move_old_default_model();
        assert!(model_move_notice(second.as_deref()).is_none());
        assert!(model_move_notice(Some("   ")).is_none());
    }
}
