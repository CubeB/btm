//! The scheduler: effect routing (`Scheduler`), the tick as data (`tick_plan`) and the load as data (`load_plan`).
//! Source of truth: btm-kit docs/schedule.md ("The tick", "Routes", "The load").
mod plan_data;
mod router;

pub use plan_data::{describe, load_plan, tick_plan, tick_plan_program_order, DRAIN_ORDER, DRAIN_ORDER_PROGRAM, NAMED_ARGS};
pub use router::{Scheduler, INBOX_CAPACITY};

#[cfg(test)]
mod tests;
