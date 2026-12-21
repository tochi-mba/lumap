//! Recording app bindings and UI/frame ticker over [`lumap_session::record`].

mod app;
mod cut;

pub(crate) use cut::BeatCut;

pub use lumap_session::record::*;
