//! Writes pictures of *Sing to the door* into the folder given: three shapes with six notes
//! each, the way from one note to the next, and prints what a frame costs.
#![allow(clippy::print_stdout, clippy::expect_used, clippy::unwrap_used)]

use lumap_sources::generator::sing_sheet;
use std::path::PathBuf;

fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).expect("a folder to write into"));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, w, h, rgba) in sing_sheet::sheets() {
        let file = dir.join(format!("{name}.png"));
        image::save_buffer(&file, &rgba, w, h, image::ColorType::Rgba8).unwrap();
        println!("{}", file.display());
    }
    for line in sing_sheet::costs() {
        println!("{line}");
    }
}
