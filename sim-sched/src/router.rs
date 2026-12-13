use sim::plan::{Delivery, Router};
use sim::routes::routes;
use std::collections::HashMap;

/// Size of one subscriber's inbox, in effects (schedule.md, "Routes").
pub const INBOX_CAPACITY: usize = 1024;

const MAX_WARNINGS: usize = 100;

/// Routes emitted effects by the route table.
///
/// The `value` column of the table is the numeric value of the effect kind (the `kind` column is its name). An
/// effect's payload starts with its kind as a 32-bit little-endian integer, so a route matches when the row's
/// `publisher` is the emitter's outbox and the row's `value` equals that integer. Rows for one (publisher, value)
/// are applied in table order; a subscriber that appears in two rows receives the effect twice, as the table says.
pub struct Scheduler {
    /// (publisher, kind value) -> (subscriber, synchronous), in table order
    index: HashMap<(String, u32), Vec<(String, bool)>>,
    inboxes: HashMap<String, Vec<Vec<u8>>>,
    /// Log of dropped or refused effects (capped at 100 lines).
    pub warnings: Vec<String>,
}

impl Default for Scheduler {
    fn default() -> Self {
        Self::new()
    }
}

impl Scheduler {
    pub fn new() -> Self {
        let mut index: HashMap<(String, u32), Vec<(String, bool)>> = HashMap::new();
        for r in routes() {
            index.entry((r.publisher.clone(), r.value)).or_default().push((r.subscriber.clone(), r.is_synchronous()));
        }
        Scheduler { index, inboxes: HashMap::new(), warnings: Vec::new() }
    }

    /// How many effects the subscriber's inbox holds.
    pub fn pending(&self, subscriber: &str) -> usize {
        self.inboxes.get(subscriber).map_or(0, |v| v.len())
    }

    /// Whether any inbox holds an effect (the engine drains again while this is true).
    pub fn any_pending(&self) -> bool {
        self.inboxes.values().any(|v| !v.is_empty())
    }

    fn warn(&mut self, s: String) {
        eprintln!("sim-sched: {s}");
        if self.warnings.len() < MAX_WARNINGS {
            self.warnings.push(s);
        }
    }

    fn flush(&mut self, subscriber: &str, out: &mut Vec<Delivery>) {
        if let Some(q) = self.inboxes.get_mut(subscriber) {
            for payload in q.drain(..) {
                out.push(Delivery { subscriber: subscriber.to_string(), payload });
            }
        }
    }
}

impl Router for Scheduler {
    fn on_emit(&mut self, publisher: &str, payload: &[u8], in_tick: bool) -> Vec<Delivery> {
        let mut out = Vec::new();
        if payload.len() < 4 {
            self.warn(format!("{publisher}: effect of {} bytes has no kind; dropped", payload.len()));
            return out;
        }
        let kind = u32::from_le_bytes([payload[0], payload[1], payload[2], payload[3]]);
        let Some(rows) = self.index.get(&(publisher.to_string(), kind)).cloned() else {
            return out; // an outbox and kind with no row go to no subsystem
        };
        for (sub, sync) in rows {
            if sync || !in_tick {
                // first what the subscriber's inbox holds, then the effect
                self.flush(&sub, &mut out);
                out.push(Delivery { subscriber: sub, payload: payload.to_vec() });
            } else {
                if self.pending(&sub) >= INBOX_CAPACITY {
                    // schedule.md: a full inbox "is delivered first when a publish finds it full"
                    self.warn(format!("inbox of {sub} full ({INBOX_CAPACITY}); delivered early by {publisher} kind {kind}"));
                    self.flush(&sub, &mut out);
                }
                self.inboxes.entry(sub).or_default().push(payload.to_vec());
            }
        }
        out
    }

    fn drain(&mut self, subscriber: &str) -> Vec<Vec<u8>> {
        self.inboxes.get_mut(subscriber).map(std::mem::take).unwrap_or_default()
    }

    fn reset(&mut self) {
        self.inboxes.clear();
        self.warnings.clear();
    }
}
