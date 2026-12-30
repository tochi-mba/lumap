//! Source transport, generator kinds, and built-in test patterns.

use serde::{Deserialize, Serialize};

/// Transport state of a playable source. Every field is optional in a project file.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Playback {
    /// Start again at the end.
    pub looping: bool,
    /// Rate multiplier, `1` is normal speed.
    pub speed: f64,
    /// Frozen on the current frame.
    pub paused: bool,
    /// Bumped by a restart request; never saved.
    #[serde(skip)]
    pub restart_token: u32,
}

impl Default for Playback {
    fn default() -> Self {
        Self {
            looping: true,
            speed: 1.0,
            paused: false,
            restart_token: 0,
        }
    }
}

/// Procedural patterns, curated architectural scenes, and optical illusions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeneratorKind {
    /// Classic sine plasma.
    Plasma,
    /// Smooth value noise.
    Noise,
    /// Hue sweep across the frame.
    ColorCycle,
    /// Full-frame flashes.
    Strobe,
    /// Rotating radar sweep.
    Radar,
    /// Grid whose lines pulse.
    GridPulse,
    /// A bright segment running around the frame's border.
    EdgeChase,
    /// The border pulsing in and out.
    Outline,
    /// A light bar sweeping across, then down.
    Scan,
    /// A brick wall whose bricks breathe in waves.
    Bricks,
    /// A grid of windows lighting up and going dark.
    Windows,
    /// Blocks falling and stacking.
    Blocks,
    /// A rotating wireframe cube.
    Wireframe,
    /// Ripples spreading from drifting drops.
    Water,
    /// Flames rising.
    Fire,
    /// Slow curtains of light.
    Aurora,
    /// Twinkling stars drifting.
    Stars,
    /// Tiles flashing on the beat.
    Disco,
    /// Plasma folded into six mirrored wedges.
    Kaleidoscope,
    /// Soft glowing hearts drifting upwards, with a gentle heartbeat.
    Hearts,
    /// One tapered candle flame with a soft warm halo, flickering gently.
    Candle,
    /// Contour lines of a slowly drifting relief map, a bright line every fourth.
    TopoContour,
    /// A Bauhaus grid of primary-coloured circles, quarter discs, half discs and frames that
    /// turn and breathe in their cells.
    BauhausGrid,
    /// Warm shafts of light fanning down from a sun above the picture, dust drifting in them.
    SunShafts,
    /// An old cathode-ray screen: a glowing trace on a rounded screen with scanlines, phosphor
    /// stripes and a slowly rolling band.
    CrtPhosphor,
    /// Two sets of fine rings drifting past each other in a moire, every line changing under
    /// two times a second.
    KineticMoire,
    /// A low bed of smouldering coals with sparks curling up from it.
    HearthEmbers,
    /// A swirling magenta-and-gold gas cloud round a bright star.
    SolarNebula,
    /// Luminous tendrils of ink unfurling and sinking slowly.
    InkFlow,
    /// Laser ribbons tracing turning three-dimensional Lissajous figures over a fan of rays.
    LissajousLaser,
    /// Sing to the door: grains of light gathering into the pattern of the note that is sung in
    /// the room (Chladni's figures), and bursting into the next one.
    SingToTheDoor,
    /// Cherry blossom petals tumbling across the picture.
    CherryDrift,
    /// Sky lanterns rising at three depths, their flames flickering.
    AutumnLanterns,
    /// A six-fold frost crystal growing its branches and melting back.
    FrostCrystal,
    /// A window onto a snowy night: frost on its panes, snow on its sill, a candle inside, and
    /// now and then a sleigh across the moon.
    WinterWindow,
    /// Dressed firs whose lights light their needles and chase each other, with the music too.
    ChristmasTree,
    /// A fire of logs in a stone hearth under a dressed mantel, its light moving on the stones.
    ChristmasFireside,
    /// Light from a window that is not there: a soft slanted patch of four panes with leaf
    /// shadows stirring in it, laid as the sun would cast it at the hour of the show, and faint
    /// street light with a passing car after dark.
    WindowLight,
    /// Somebody's in there: light leaking out all round a closed door, strongest at the gap
    /// along the floor, and the shadows of feet going past under it. With music, a party.
    SomebodysInThere,
    /// Two small birds on a sagging wire, far apart at first, shuffling together over the
    /// evening until one falls asleep on the other.
    TwoBirds,
    /// Deep obsidian-and-gold recessed coffered gallery vault with floating kinetic astrolabe.
    AstrolabeVault,
    /// Midnight rain-drenched Kyoto garden window with lanterns and falling raindrops.
    KyotoWindow,
    /// Towering Art-Deco cathedral gallery corridor with receding golden and sapphire arches.
    CathedralCorridor,
    /// Rotating 3D obsidian volcanic moon fractured with molten champagne-gold kintsugi veins.
    KintsugiMoon,
    /// Dual opposing golden and cyan light filaments tracing a recessed architectural molding.
    MoldingGlow,
    /// Shimmering underwater light caustics fading smoothly into darkness.
    Caustics,
    /// Gilded cartographer compass rose with orbiting star points.
    CompassRose,
    /// Cafe wall illusion: sliding offset tiles whose straight grey mortar lines appear to tilt.
    CafeWall,
    /// Barber pole illusion: drifting diagonal stripes that appear to climb continuously.
    BarberPole,
    /// Striped sage-and-cream wallpaper with a shaded lump running beneath it, bending the stripes.
    UnderTheWallpaper,
    /// Infinite shaft: log-depth stepped portal frames receding into the wall.
    InfiniteTunnel,
    /// Kinetic depth cylinder: rotating dot field perceived as a solid 3D spinning column.
    KineticColumn,
    /// Stepping feet illusion: blocks gliding over stripes at steady speed that seem to step in turns.
    SteppingFeet,
    /// Lilac chaser illusion: missing-dot orbital ring producing a vivid green afterimage.
    LilacChaser,
    /// Waterfall motion aftereffect: steady flowing bands pausing around a fixation point.
    Waterfall,
    /// Afterimage: a picture in opposite colours to stare at, then the same picture in greys.
    ColoursYouMadeUp,
    /// Submerged titanium-and-glass underwater corridor with turquoise god-rays.
    AbyssalHallway,
    /// Octagonal spacecraft observation airlock overlooking Earth's blue atmospheric limb.
    OrbitalAirlock,
    /// Impossible multi-axis basalt and brushed-brass Escher stairwell.
    EscherStairwell,
    /// Bioluminescent deep-sea jellyfish centered on pitch black.
    BiolumJellyfish,
    /// Fractured obsidian wall splitting open into a molten gold and sapphire rift.
    MonolithRift,
    /// Side-lit Saturn ringed gas giant centered on pure space black.
    FloatingSaturn,
    /// Rain-slicked misty nocturnal stone alleyway receding into distant headlights.
    NocturnalAlley,
    /// Suspended 4D brushed-brass and crystal optical tesseract refracting caustics.
    TesseractPrism,
    /// Studio Ghibli inspired arched wooden clockmaker workshop window with glowing astrolabe.
    GhibliWorkshop,
    /// Spider-Verse inspired electric-cyan and magenta midnight subway portal arch.
    NeonSubway,
    /// Backlit French cut-paper shadow theater forest archway with golden cranes.
    PaperForest,
    /// Japanese Ukiyo-e Prussian-blue storm waves cresting beneath a vermilion torii gate.
    UkiyoeStorm,
    /// Illuminated Gothic stained-glass cathedral rose and lancet celestial waltz.
    StainedGlassWaltz,
    /// Handcrafted nocturnal stop-motion lantern attic and cobblestone hillside village.
    StopmotionVillage,
    /// Rotating snakes illusion: still wheels of four grey steps that seem to turn at the edge of
    /// sight.
    WheelsThatTurn,
    /// What a turning mirror ball throws: soft spots of light sweeping across the wall, racing
    /// and stretching towards its ends and dimming as they do.
    MirrorBallSpots,
    /// A lift: two metal halves that part on somewhere else every time, a needle swinging over
    /// a half-moon of lamps above them. On a wide surface, a goods lift.
    TheLift,
    /// Warm wood door with two closed eyes that breathes slowly and wakes up to music.
    TheSleepingDoor,
    /// A stack of loudspeakers whose cones push in and out with the bass, by their shading alone.
    LoudspeakerDoor,
    /// Fogged glass a finger nobody has draws on, drops running down from its lines, until the
    /// mist creeps back.
    WrittenInTheSteam,
    /// A zip runs down the middle of cloth (sideways on a wide shape), peels back with a rolled
    /// edge, and opens onto flat sky, gold or clear underneath.
    Unzipped,
    /// A row of flames along the bottom edge that plays the music, low notes on the left and
    /// high notes on the right, sinking to blue pilot lights in silence.
    FlameOrgan,
    /// Deep red velvet curtain in vertical folds with gold fringe that parts cleanly on whatever
    /// is beneath it (`alpha == 0` in the opened middle).
    TheatreCurtain,
    /// A tree that runs through a whole year in a minute and stops at today.
    TreeThatKnowsTheDate,
    /// Soft cloth-like door where a hand, two hands or cat's paws press gently out from behind
    /// (fingertips first, then the palm) before drawing back to flat.
    HandInTheDoor,
}

/// Built-in test patterns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TestPattern {
    /// Alignment grid with a centre crosshair.
    Grid,
    /// SMPTE-style colour bars.
    Bars,
    /// Checkerboard.
    Checker,
    /// Linear grey ramp, left to right.
    Ramp,
}
