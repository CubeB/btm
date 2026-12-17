//! The pieces of a frame the simulation side hands the presentation (presentation.h `PresentationFrameInput`), shared by `view.rs` (which
//! makes them) and `present.rs` (which lays them out for the module).

/// A `PresentationInputEvent`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FInput {
    pub kind: i32,
    pub a: i32,
    pub b: i32,
    /// The tick of the scenario line that made the event (0: the frame's own), which `ui.txt` stamps the input record with.
    pub tick: i32,
}

/// A `PresentationEvent`: the tick and the 28 bytes of the event as a `ViewMessage` (docs/view.md).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FEvent {
    pub tick: i32,
    pub msg: [u8; 28],
}

/// A `PresentationRadar`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FRadar {
    pub tick: i32,
    pub kind: i32,
    pub bytes: Vec<u8>,
}

/// A `PresentationPose`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FPose {
    pub tick: i32,
    pub unit: i32,
    pub bank: i16,
    pub heading: i16,
    pub pitch: i16,
    pub dropped: i16,
}

/// What the simulation side gives a frame besides the view (which is written in the view region before the call).
#[derive(Clone, Debug, Default)]
pub struct FrameParts {
    pub events: Vec<FEvent>,
    pub radar: Vec<FRadar>,
    pub poses: Vec<FPose>,
}
