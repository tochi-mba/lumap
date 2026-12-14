//! Next-generation room effects, each drawn from a scan's [`crate::room_fields::RoomFields`]
//! and what is happening in the room, each in its own file.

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
