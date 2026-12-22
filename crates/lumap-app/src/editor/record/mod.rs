//! Recording app bindings and UI/frame ticker over [`lumap_session::record`].

mod app;
mod closing;
mod cut;
mod film;
mod show;

pub(crate) use cut::BeatCut;
pub(crate) use film::Film;
pub(crate) use show::Waits;

pub use lumap_session::record::*;
