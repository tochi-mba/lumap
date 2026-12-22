//! `lumap pack <show> --out <folder>`: a show and all it plays in one new folder, to send (see
//! `lumap_session::pack`).

#![allow(clippy::print_stdout)]

use anyhow::Context;
use lumap_core::project::Project;
use lumap_session::pack::{self, Plan, Progress, Show};
use lumap_session::scan::unused::size_words;
use std::path::PathBuf;
use std::process::ExitCode;

/// Arguments for `lumap pack`.
#[derive(Debug, clap::Args)]
pub struct PackArgs {
    /// The show file.
    pub project: PathBuf,
    /// The folder to make. It must not be there yet.
    #[arg(long, short = 'o')]
    pub out: PathBuf,
    /// Pack the room scans too. They are large and hold pictures of your room.
    #[arg(long)]
    pub with_scan: bool,
    /// Pack what there is, though something the show plays cannot go.
    #[arg(long)]
    pub allow_missing: bool,
}

/// Runs `lumap pack`: says what goes and what does not, then makes the folder.
pub fn run(args: &PackArgs) -> anyhow::Result<ExitCode> {
    let (project, repaired) = Project::load_repaired(&args.project)
        .with_context(|| format!("loading {}", args.project.display()))?;
    for sentence in repaired {
        println!("{sentence}");
    }
    let show = Show {
        project,
        file: Some(args.project.clone()),
        newer: lumap_session::state::newer_file::lost_by_saving_over(&args.project),
    };
    let plan = Plan::of(&show, args.with_scan);
    println!("{}", plan.summary());
    if let Some(bytes) = plan.scan_bytes.filter(|_| !args.with_scan) {
        println!(
            "The room scan ({}) is left out. Give --with-scan to pack it too.",
            size_words(bytes)
        );
    }
    for sentence in &plan.left_out {
        println!("{sentence}");
    }
    if let Some(missing) = plan.missing_words() {
        println!("{missing}");
        if !args.allow_missing {
            println!("Nothing was packed. Give --allow-missing to pack the show without them.");
            return Ok(ExitCode::from(1));
        }
    }
    pack::write(&plan, &args.out, &Progress::default()).map_err(anyhow::Error::msg)?;
    println!("Packed to {}.", args.out.display());
    Ok(ExitCode::SUCCESS)
}
