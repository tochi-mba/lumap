//! Films the things of the Shelf, all on the same drawn practice room: a poster, a short
//! silent clip that loops, and a note of what was filmed, beside each thing's `thing.toml`.
//!
//! ```text
//! cargo xtask shelf-film paper-lanterns            (writes into shelf/paper-lanterns/)
//! cargo xtask shelf-film --all
//! cargo xtask shelf-film fireflies --out C:/some/folder      (one that lumap has built in)
//! ```
//!
//! No projector, camera or real room is used. [`film`] says what a `thing.toml` may ask for.

mod film;
mod flash;
mod wall;

#[allow(clippy::print_stdout)]
fn main() -> anyhow::Result<()> {
    film::run(std::env::args().skip(1), &mut |line| println!("{line}"))
}
