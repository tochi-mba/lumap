//! Next-generation room effects, each drawn from a scan's [`crate::room_fields::RoomFields`]
//! and what is happening in the room, each in its own file.

pub mod behind_switch;
pub(crate) mod block_limiter;
pub mod copycat;
pub mod eyes_in_gaps;
pub mod fx_kit;
mod lamps;
pub(crate) mod play_kit;
mod steady_mask;
pub use lamps::{Lamp, Lamps, MAX_LAMPS};

// At play
mod bounce;
mod marbles;

pub use bounce::Bounce;
pub use marbles::MarbleRun;

// Light and relief
pub mod apart;
mod arcs;
mod christmas;
mod kintsugi;
pub(crate) mod light_kit;
pub(crate) mod lines;
mod portals;
mod topography;

pub use apart::{ApartLook, RoomApart};
pub use arcs::RoomArcs;
pub use christmas::{ChristmasRoom, Clock as ChristmasClock, Evening};
pub use kintsugi::Kintsugi;
pub use light_kit::Drive as LightDrive;
pub use portals::{Rims, ShadowPortals};
pub use topography::{Ground, Topography};

// Physics and nature
pub mod fireflies;
pub mod generative_five;
pub mod kit_audit;
pub mod nature;
mod nature_kit;
pub mod ripples;
pub mod river;
pub mod room_ears;
pub mod shove_up;
pub mod snow;
pub mod stillness;
pub mod unseen_moth;
pub mod vines;
pub mod waterfall;

// Time
mod second_ago;

pub use fireflies::Fireflies;
pub use nature::{apply_clutter_mask, Drive};
pub use ripples::AcousticRipples;
pub use river::River;
pub use second_ago::SecondAgo;
pub use snow::Snowfall;
pub use stillness::Stillness;
pub use vines::ShadowVines;
pub use waterfall::Waterfall;

// The room wonders
mod wonder_kit;
pub use wonder_kit::Wonder;
pub mod tide;
pub use tide::Tide;
pub mod blueprint;
pub use blueprint::Blueprint;
pub mod laser_sweep;
pub use laser_sweep::LaserSweep;
pub mod frost;
pub use frost::Frost;
pub mod window_light;
pub use window_light::WindowLight;
pub mod lanterns;
pub use lanterns::Lanterns;
pub mod peekaboo;
pub use peekaboo::Peekaboo;
pub mod cobwebs;
pub use cobwebs::Cobwebs;
pub mod black_hole;
pub use black_hole::BlackHole;
pub mod thunderstorm;
pub use thunderstorm::Thunderstorm;
pub mod glass_lagoon;
pub use glass_lagoon::GlassLagoon;
pub mod adaptive_story;
pub mod bring_to_life;
pub mod comes_apart;
pub mod coral_edge;
pub mod creature_cover;
pub mod dome_guard;
pub mod long_one;
pub mod room_bends;
pub mod slime_roads;
pub mod things_walk;
pub mod turing_skin;
pub mod wind_tunnel;

// Shadows that stay
mod keep_shadow;

pub use keep_shadow::{KeepShadow, Watch as ShadowWatch, APART_LEAST};
