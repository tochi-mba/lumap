//! Prints the scan bench's table (see `lumap_vision::scan_bench`): `cargo xtask scan-bench`.
#![allow(clippy::print_stdout, clippy::print_stderr)]

use lumap_vision::scan_bench::{self, Sizes, Table};

const USAGE: &str = "\
Scans random drawn rooms whose sides are known, and prints how close the scan came.
The same numbers draw the same rooms, so run it before and after a change and compare.

cargo xtask scan-bench [ROOMS] [--first N] [--clean] [--full] [--each]

- ROOMS: how many rooms to scan (40)
- --first N: the number of the first room (1)
- --clean: use a camera with no blur or noise, to see what the camera's faults cost
- --full: draw full-size pictures, a phone's 1280x720 and a 1920x1080 projector (slow)
- --each: print a table for every room as well";

fn main() -> std::process::ExitCode {
    let (mut rooms, mut first, mut sizes) = (40u64, 1u64, Sizes::SMALL);
    let (mut each, mut clean) = (false, false);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let understood = match arg.as_str() {
            "--help" | "-h" => {
                println!("{USAGE}");
                return std::process::ExitCode::SUCCESS;
            }
            "--full" => {
                sizes = Sizes::FULL;
                true
            }
            "--each" => {
                each = true;
                true
            }
            "--clean" => {
                clean = true;
                true
            }
            "--first" => args
                .next()
                .and_then(|n| n.parse().ok())
                .map(|n| first = n)
                .is_some(),
            count => count
                .parse()
                .ok()
                .filter(|n| *n > 0)
                .map(|n| rooms = n)
                .is_some(),
        };
        if !understood {
            eprintln!("The scan bench does not understand \"{arg}\".\n\n{USAGE}");
            return std::process::ExitCode::FAILURE;
        }
    }
    let mut table = Table::default();
    for i in 0..rooms {
        let seed = first.saturating_add(i);
        eprintln!("room {seed} ({} of {rooms})", i + 1);
        let one = scan_bench::run([seed], sizes, clean);
        if each {
            println!("room {seed}: {one}\n");
        }
        table.join(one);
    }
    println!("{table}");
    std::process::ExitCode::SUCCESS
}
