//! What the unsynced scripts ask of the host's effects pass in a frame (`specs/client-lua.md`, section 4.15). It is display only: nothing
//! here is read by the match, hashed or recorded. A frame with no `Fx` is shown exactly as one without mods.
//!
//! Positions are in frame pixels, as the items of the frame are. Colours are parts of 1.0 of light, and may be above it.
use std::ops::Range;
use std::sync::Arc;

/// The most of each kind one frame may hold. What the scripts ask for past it is left out.
pub const MAX_LIGHTS: usize = 1024;
pub const MAX_RINGS: usize = 64;
pub const MAX_WAKES: usize = 4096;
pub const MAX_PUFFS: usize = 2048;
pub const MAX_MARKS: usize = 8192;
pub const MAX_FLARES: usize = 64;
pub const MAX_SHARDS: usize = 4096;
pub const MAX_CASES: usize = 1024;
pub const MAX_LIFTS: usize = 32;
pub const MAX_TOPPLED: usize = 1024;
pub const MAX_HAZES: usize = 256;
pub const MAX_TRAILS: usize = 2048;
pub const MAX_GUSTS: usize = 64;
pub const MAX_BUILDS: usize = 128;

/// A soft round light, added to the picture: full at its middle and nothing at `radius`. `h` is its height on the map's scale, as
/// a unit's `y` is, so that it lights the sides of models and the slopes of the ground that face it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub x: f32,
    pub y: f32,
    pub h: f32,
    pub radius: f32,
    pub rgb: [f32; 3],
}

/// A soft puff of smoke, laid over the world and under the fog of war, the later over the earlier. It is lit by the lights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Puff {
    pub x: f32,
    pub y: f32,
    pub h: f32,
    pub radius: f32,
    /// How much it hides at its middle, 0 to 1.
    pub alpha: f32,
    pub rgb: [f32; 3],
    /// Picks its shape and turn, so that puffs differ and one keeps its look from frame to frame.
    pub seed: f32,
}

/// What a unit leaves on the ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind {
    /// A run of tank tread from `a` to `b`: cross bars, at places fixed by `phase`.
    Tread,
    /// A run of a wheel's track.
    Wheel,
    /// One print of a foot, heel at `a` and toe at `b`.
    Foot,
    /// A blast crater: its middle at `a`, `half` its radius; `b` is `a`. A dark bowl with a raised rim, scorched around.
    Crater,
    /// A burn on the ground, as `Crater` is given: a ragged black middle with rays, no relief.
    Scorch,
    /// An oil stain, as `Crater` is given: dark and smooth with an uneven edge, and a faint sheen.
    Oil,
}

/// A mark pressed into the ground, darker with a lit rim: under everything that stands on the ground, and never on water.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub kind: MarkKind,
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub half: f32,
    /// The length of the track before `a`, in pixels, so that the bars of the runs of one track meet.
    pub phase: f32,
    pub alpha: f32,
}

/// A camera's lens flare on something bright: a star and a long streak at the place, and ghosts on the line through the view's middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flare {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub strength: f32,
    pub rgb: [f32; 3],
}

/// A flying piece of wreckage: a small solid plate, `size` long, turned by the angles (radians, about the map's x, y and z axes), lit
/// and shadowed as the models are. `heat` from 0 to 1 makes it glow. The game's explosions hide it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shard {
    pub x: f32,
    pub y: f32,
    pub h: f32,
    pub size: f32,
    pub turn: [f32; 3],
    pub rgb: [f32; 3],
    pub heat: f32,
}

/// A cartridge case in the air or on the ground: a flat picture of one from its side, its base at one end of its `length` and its open
/// mouth at the other. `angle` is where the mouth points on the screen, clockwise from the right; `thick` a part of the length.
/// Models that are higher and the game's explosions hide it. `alpha` from 0 to 1 is how much it hides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Case {
    pub x: f32,
    pub y: f32,
    pub h: f32,
    pub length: f32,
    pub angle: f32,
    pub rgb: [f32; 3],
    pub thick: f32,
    pub alpha: f32,
}

/// Draws a unit `up` pixels of height above where it is. Only its picture moves: the unit in the match stays where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lift {
    pub unit: i32,
    pub up: f32,
}

/// Draws the feature whose north-west cell is (`cx`, `cz`) falling over about its foot: `angle` radians from upright, towards `heading`
/// on the screen (0 to the right, clockwise), and `burnt` 0 to 1 darker. Only its picture changes: the feature stays in the match.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Topple {
    pub cx: i32,
    pub cz: i32,
    pub angle: f32,
    pub heading: f32,
    pub burnt: f32,
}

/// The samples of a sound that a script plays, interleaved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pcm {
    pub rate: u32,
    pub channels: usize,
    pub data: Vec<i16>,
}

/// A sound that a script starts in the frame (`Client.sound`), in `Packet::client_sounds`. `volume` is an amplitude from 0 to 1, under the
/// player's volume of the effects; `place` is from the view's middle, as the x and z of a `play` line of the sound log.
#[derive(Clone, Debug, PartialEq)]
pub struct ClientSound {
    pub sound: Arc<Pcm>,
    pub volume: f32,
    pub place: Option<(i32, i32)>,
}

/// Shadows cast from the shapes of the models and the ground, in place of the game's flat ones. `strength` is 0 to 1; `lights`
/// makes the strongest lights cast them too.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadows {
    pub strength: f32,
    pub softness: f32,
    pub lights: bool,
}

/// A shockwave: the picture is bent outwards by up to `strength` pixels in a ring `width` wide at `radius`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub width: f32,
    pub strength: f32,
}

/// One piece of a boat's wake: a quad between two cross-sections, each a middle, a half width and a height (0 to 1) of the
/// water there. The pass raises the water's surface over them, lights its slopes and lays foam on it; only on water.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wake {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub half: [f32; 2],
    pub height: [f32; 2],
    pub foam: [f32; 2],
}

/// How bright pixels spread: those of the items in `Fx::emissive`, by `strength`, over about `radius` pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glow {
    pub strength: f32,
    pub radius: f32,
}

/// The water: strengths are 0 for none and 1 for full; `caustics` may go to 3. `time` is in seconds and stands still while the game is paused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Water {
    pub time: f32,
    pub caustics: f32,
    /// The size in pixels of a caustic cell.
    pub scale: f32,
    /// Waves that roll in to the coasts and break: how strong, and how far out in pixels they start.
    pub surf: f32,
    pub surf_reach: f32,
    /// How much of a coast is drawn as clear shallows, from wet ground to deep water: 0 to 1.
    pub shallows: f32,
}

/// How the battle view is moved as a whole, its overlays too, and never the panels: turned by `angle` radians (clockwise on the
/// screen) about its middle, then moved by (`x`, `y`) pixels, and enlarged by just enough to leave no bare corner or edge. All 0 is
/// the picture as it is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shake {
    pub x: f32,
    pub y: f32,
    pub angle: f32,
}

/// The most a view may be moved, in pixels, and turned, in radians: a script's values are held to these.
pub const MAX_SHAKE: f32 = 96.0;
pub const MAX_TILT: f32 = 0.2;

/// The map's ground, for telling water from land: one height per cell of 16 by 16, and the sea level. A cell is under water
/// when its height is below `sea`. The point (x, z) at height h is drawn at row z - h / 2.
#[derive(Debug, Default)]
pub struct FxGround {
    pub width: u32,
    pub depth: u32,
    pub sea: u8,
    pub heights: Vec<u8>,
}

/// Hot air: the picture behind it shimmers by up to `strength` pixels, rising from (`x`, `y`) at height `h`, full in the middle and
/// nothing at `radius`. It bends the world only, never the interface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Haze {
    pub x: f32,
    pub y: f32,
    pub h: f32,
    pub radius: f32,
    pub strength: f32,
}

/// A piece of a ribbon of vapour in the air, from `a` to `b`, with half its width, its height and its alpha at each end. Pieces that
/// share an end join without a seam.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trail {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub half: [f32; 2],
    pub height: [f32; 2],
    pub alpha: [f32; 2],
    pub rgb: [f32; 3],
}

/// The wind: trees sway and waves of light run over the green ground. `strength` 0 to 1 and more, `heading` on the screen in radians
/// (0 to the right, clockwise). `time` as in `Water`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wind {
    pub time: f32,
    pub strength: f32,
    pub heading: f32,
}

/// A blast's push: trees and grass bend away from (`x`, `y`), most at `radius` and in a band of `width` about it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gust {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub width: f32,
    pub strength: f32,
}

/// A unit being built, shown as a hologram: glowing edges, scan lines and see-through above `progress` (0 to 1, from its foot up), its
/// own look below, with a bright line between.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Build {
    pub unit: i32,
    pub progress: f32,
    pub strength: f32,
    pub rgb: [f32; 3],
}

/// The colours of the whole battle view, after everything else in it: the hue turned by `hue` radians, `saturation` and `contrast` (1 for
/// none), then `flash` laid over by its fourth number. Never the interface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grade {
    pub hue: f32,
    pub saturation: f32,
    pub contrast: f32,
    pub flash: [f32; 4],
}

#[derive(Clone, Debug, Default)]
pub struct Fx {
    /// The battle view in the frame: x0, y0, x1, y1, the last two exclusive. The pass changes no pixel outside it.
    pub view: [i32; 4],
    /// The map position, in pixels, drawn at the view's top left corner.
    pub camera: (i32, i32),
    /// The same `Arc` for the whole match.
    pub ground: Arc<FxGround>,
    /// Places in `Packet::ops`: `ops[..terrain_end]` ends with the terrain; `ops[..world_end]` with the world, before the fog of
    /// war and the interface, which the pass must leave readable.
    pub terrain_end: usize,
    pub world_end: usize,
    /// `ops[world_end..fog_start]` is what the scripts draw on the world layer: over the world and its effects, and under the fog of war.
    pub fog_start: usize,
    /// `ops[screen_start..]` is what the scripts draw on the screen layer, over everything else (their panels): `shake` doesn't move it.
    pub screen_start: usize,
    /// Ranges of `Packet::ops` that draw things that give light (shots, beams, explosions, nano particles, flames), in order.
    pub emissive: Vec<Range<usize>>,
    /// The places in `Packet::ops` of the pictures of features that blow up and of the light of explosions (`@ExplosionFrame`), in
    /// order, for a frame with shards or cases: they hide those, and are no light.
    pub bursts: Vec<usize>,
    pub lights: Vec<Light>,
    pub rings: Vec<Ring>,
    pub wakes: Vec<Wake>,
    pub glow: Option<Glow>,
    pub water: Option<Water>,
    pub shake: Shake,
    pub puffs: Vec<Puff>,
    pub marks: Vec<Mark>,
    pub shadows: Option<Shadows>,
    pub flares: Vec<Flare>,
    pub shards: Vec<Shard>,
    pub cases: Vec<Case>,
    /// Only those with an operation in the frame, each unit and each feature once.
    pub lifts: Vec<Lift>,
    pub toppled: Vec<Topple>,
    /// The operations that draw them, in order: the place in `Packet::ops`, and the one in `lifts` or `toppled`. A unit's are its `model`
    /// and the `cargo` items it carries; a feature's its `model`, or its shadow and its picture.
    pub lift_ops: Vec<(usize, usize)>,
    pub topple_ops: Vec<(usize, usize)>,
    /// No smoothing anywhere in the picture: structures are drawn at their own size (as with the anti-alias option off), and the
    /// view moved by the shake and the frame scaled to the window take the nearest pixel, with no blending.
    pub crisp: bool,
    pub hazes: Vec<Haze>,
    pub trails: Vec<Trail>,
    pub wind: Option<Wind>,
    pub gusts: Vec<Gust>,
    /// The operations that draw trees and other plants, with how far the top is moved sideways, in frame pixels, by wind and gusts.
    pub sway_ops: Vec<(usize, f32)>,
    pub builds: Vec<Build>,
    /// The operations that draw them, in order: the place in `Packet::ops`, and the one in `builds`. A carried unit's is its `cargo` item,
    /// which is drawn with the `model` item before it.
    pub build_ops: Vec<(usize, usize)>,
    pub grade: Option<Grade>,
    /// The match's tick over 30, in seconds, as `Water.time`; always set.
    pub time: f32,
}
