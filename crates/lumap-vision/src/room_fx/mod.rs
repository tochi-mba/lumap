//! Next-generation room effects, each drawn from a scan's [`crate::room_fields::RoomFields`]
//! and what is happening in the room, each in its own file.

pub mod fx_kit;
mod lamps;
pub(crate) mod play_kit;
pub use lamps::{Lamp, Lamps, MAX_LAMPS};

// At play
mod bounce;
mod marbles;

pub use bounce::Bounce;
pub use marbles::MarbleRun;

// Light and relief
mod arcs;
mod kintsugi;
mod light_kit;
mod portals;
mod topography;

pub use arcs::RoomArcs;
pub use kintsugi::Kintsugi;
pub use light_kit::Drive as LightDrive;
pub use portals::{Rims, ShadowPortals};
pub use topography::{Ground, Topography};

// Physics and nature
pub mod fireflies;
pub mod nature;
pub mod ripples;
pub mod vines;
pub mod waterfall;

pub use fireflies::Fireflies;
pub use nature::{apply_clutter_mask, Drive};
pub use ripples::AcousticRipples;
pub use vines::ShadowVines;
pub use waterfall::Waterfall;
