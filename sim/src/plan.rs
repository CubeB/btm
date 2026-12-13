//! The types the scheduler crate (`sim-sched`) and the engine crate (`sim-engine`) share, so that neither depends
//! on the other: the scheduler is pure data and routing, the engine executes it against the wasm instances.

/// An argument of a slot call in a plan.
#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    /// A literal value.
    Const(i32),
    /// A value the engine knows by name when it runs the step. The scheduler documents every name it uses in
    /// `sim-sched`'s `NAMED_ARGS`; the engine must resolve each (for example `"game"`, the address of the Game
    /// record, or `"tick"`).
    Named(&'static str),
}

/// One step of a plan (a tick, or the load).
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Call an exported slot of a module. `optional` steps are skipped when the module lacks the export or the
    /// engine was told to leave that module out (ai, mission...).
    Call { module: &'static str, slot: &'static str, args: Vec<Arg>, optional: bool },
    /// Deliver every queued effect to these subscribers, in this order, by calling each one's `Apply`.
    Drain { subscribers: Vec<&'static str> },
    /// Something only the engine can do natively (an `engine` slot of the manifest, or host work); the engine looks
    /// the name up in its table of native steps and ignores names it does not know after logging them once.
    Native { name: &'static str },
    /// A marker for logs and debugging: the start of a phase.
    Phase { name: &'static str },
}

/// Where one emitted effect goes.
#[derive(Clone, Debug, PartialEq)]
pub struct Delivery {
    pub subscriber: String,
    pub payload: Vec<u8>,
}

/// Effect routing, implemented by `sim-sched` and driven by the engine's `Emit` service.
pub trait Router {
    /// A module (or `"engine"`) emitted an effect: `payload` starts with the 32-bit kind. Returns the deliveries the
    /// engine must make at once (synchronous routes: call the subscriber's `Apply` now, in the order returned);
    /// queued routes are kept inside the router until `drain`. `in_tick` is false outside a tick (load, commands
    /// between ticks), where everything is delivered at once.
    fn on_emit(&mut self, publisher: &str, payload: &[u8], in_tick: bool) -> Vec<Delivery>;
    /// Take the queued effects of one subscriber, in delivery order.
    fn drain(&mut self, subscriber: &str) -> Vec<Vec<u8>>;
    /// Forget everything queued (a new match).
    fn reset(&mut self);
}
