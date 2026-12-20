//! `lumap logs`: reading lumap's own logs from the command line.
//!
//! `lumap logs why` is the first thing to run when lumap failed: it reads the last run's JSON
//! log and says how the run ended, what was slow, how busy the machine was, and what the log
//! cannot tell. See `docs/developers/logs.md`.

#![allow(clippy::print_stdout)]

use crate::logging::{self, read, report};
use anyhow::{anyhow, Context};
use clap::Subcommand;
use std::path::PathBuf;
use std::process::ExitCode;

/// What to do with the logs.
#[derive(Debug, Subcommand)]
pub enum LogsCommand {
    /// Say how a run ended and why, as far as its log shows: clean, a crash, a hang, a kill;
    /// what was slow; how busy the machine was; the last minute; what the log cannot tell.
    Why {
        /// The run to read, by its id or the end of it (see `lumap logs list`).
        #[arg(long, conflicts_with = "last")]
        run: Option<String>,
        /// The last run of the app (the default).
        #[arg(long)]
        last: bool,
        /// Print the verdict as JSON.
        #[arg(long)]
        json: bool,
    },
    /// List the runs whose logs are kept, oldest first, with how each one ended.
    List,
    /// Save a report on a run to a folder: its two log files, the verdict and the settings,
    /// with paths, tokens and file names of songs and films taken out. Nothing is sent.
    Report {
        /// The run to report on (the last run of the app when left out).
        #[arg(long)]
        run: Option<String>,
        /// The folder the report's folder is made in (a `reports` folder beside the logs when
        /// left out).
        #[arg(long, short = 'o')]
        out: Option<PathBuf>,
    },
}

/// Runs `lumap logs ...`. The logs are read from `LUMAP_LOG_DIR` when it is set.
pub fn run(what: &LogsCommand) -> anyhow::Result<ExitCode> {
    let dir = logging::dir().context("lumap has no log folder on this system")?;
    match what {
        LogsCommand::Why { run, json, .. } => {
            let verdict = read::why_in(&dir, logging::current_run(), run.as_deref())
                .map_err(|e| anyhow!(e))?;
            if *json {
                println!("{}", serde_json::to_string_pretty(&verdict)?);
            } else {
                print!("{}", verdict.text());
            }
        }
        LogsCommand::List => {
            let lines = read::list_in(&dir);
            if lines.is_empty() {
                println!("no lumap logs in {}", dir.display());
            }
            for line in lines {
                println!("{line}");
            }
        }
        LogsCommand::Report { run, out } => {
            let out = out.clone().unwrap_or_else(|| report::default_folder(&dir));
            let settings = crate::settings::settings_path()
                .and_then(|path| std::fs::read_to_string(path).ok());
            let folder = report::save_from(
                &dir,
                &out,
                logging::current_run(),
                run.as_deref(),
                settings.as_deref(),
                &report::Who::here(),
            )
            .map_err(|e| anyhow!(e))?;
            println!("wrote {}", folder.display());
        }
    }
    Ok(ExitCode::SUCCESS)
}
