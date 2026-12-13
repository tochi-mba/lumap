//! Types, sound events, and internal entities for Room Breaker.

/// Semantic arcade sound events emitted by [`super::RoomBreaker::step`] and drained via
/// [`super::RoomBreaker::take_sfx`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArcadeSfx {
    /// Ball bounced cleanly off the paddle (or cracked a multi-hit brick).
    PaddleBounce,
    /// Brick shattered.
    BrickBreak,
    /// Ball warped through a linked room portal.
    PortalWarp,
    /// Final brick cleared while a Boss Vault Door is present.
    DoorUnlock,
    /// Ball entered an unlocked Boss Vault Door.
    DoorBreach,
    /// Wave cleared.
    WaveClear,
    /// Ball fell below the bottom edge.
    LifeLost,
    /// Player caught a falling power capsule.
    PowerUp,
}

impl ArcadeSfx {
    /// All sound effect variants in stable order.
    pub const ALL: [Self; 8] = [
        Self::PaddleBounce,
        Self::BrickBreak,
        Self::PortalWarp,
        Self::DoorUnlock,
        Self::DoorBreach,
        Self::WaveClear,
        Self::LifeLost,
        Self::PowerUp,
    ];
}

/// Per-frame player controls passed to [`super::RoomBreaker::step`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct ArcadeInput {
    /// Move paddle left (`A`, `ArrowLeft`, or D-pad Left).
    pub left: bool,
    /// Move paddle right (`D`, `ArrowRight`, or D-pad Right).
    pub right: bool,
    /// Analog left-stick steering in `-1.0..=1.0` (`DS4Windows` / `XInput`).
    pub axis_x: f32,
    /// Launch ball from paddle (`Space` or Cross / A).
    pub launch: bool,
    /// Restart after game over (`R` or Options / Start).
    pub restart: bool,
    /// Optional normalised pointer X (`0..=1`) from DS4 touchpad or camera tracking.
    pub pointer_x: Option<f32>,
}

/// Read-only HUD snapshot for the editor UI card and tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArcadeHud {
    /// Current score.
    pub score: u32,
    /// Best score seen in this session.
    pub high_score: u32,
    /// Current wave (1-based).
    pub wave: u32,
    /// Remaining lives.
    pub lives: u32,
    /// Current hit streak multiplier.
    pub combo: u32,
    /// Alive bricks remaining in this wave.
    pub bricks_left: usize,
    /// True once all bricks are cleared and a Boss Door is ready to breach.
    pub door_unlocked: bool,
    /// True when all lives are lost.
    pub game_over: bool,
    /// True while a ball sits on the paddle waiting for Launch.
    pub waiting_launch: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct SurfaceZone {
    pub bounds: [f32; 4],
    pub corners: [[f32; 2]; 4],
    pub flash: f32,
}

#[derive(Debug, Clone)]
pub(crate) struct Brick {
    pub rect: [f32; 4],
    pub color: [u8; 3],
    pub hp: u8,
    pub alive: bool,
    pub bank_index: usize,
}

#[derive(Debug, Clone)]
pub(crate) struct Ball {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub stuck: bool,
    pub warp_cooldown: f32,
    pub trail: [(f32, f32); 6],
    pub trail_len: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PowerKind {
    Wide,
    Multi,
    Slow,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct PowerCapsule {
    pub x: f32,
    pub y: f32,
    pub vy: f32,
    pub kind: PowerKind,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub max_life: f32,
    pub color: [u8; 3],
}
