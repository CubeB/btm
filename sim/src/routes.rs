//! `data/routes.csv` (docs/schedule.md, "Routes"). One row per (publisher outbox, kind, subscriber), in order.
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    /// the outbox the effect is published to: a subsystem name, or `engine`
    pub publisher: String,
    /// the effect kind name, e.g. ECONOMY_REQUEST
    pub kind: String,
    /// the effect kind's numeric value
    pub value: u32,
    /// the subsystem whose inbox receives it
    pub subscriber: String,
    /// `synchronous` (delivered before the publish returns, after flushing the subscriber's inbox)
    /// or `queued` (copied to the subscriber's 1024-entry inbox; delivered at once outside the tick)
    pub delivery: String,
}

impl Route {
    pub fn is_synchronous(&self) -> bool {
        self.delivery == "synchronous"
    }
}

pub fn routes() -> &'static [Route] {
    static R: OnceLock<Vec<Route>> = OnceLock::new();
    R.get_or_init(|| {
        include_str!("../data/routes.csv")
            .lines()
            .skip(1)
            .filter(|l| !l.trim().is_empty())
            .map(|l| {
                let f: Vec<&str> = l.trim_end_matches('\r').split(',').collect();
                assert_eq!(f.len(), 5, "bad routes.csv row: {l}");
                Route {
                    publisher: f[0].into(),
                    kind: f[1].into(),
                    value: f[2].parse().unwrap_or_else(|_| panic!("bad value in routes.csv row: {l}")),
                    subscriber: f[3].into(),
                    delivery: f[4].into(),
                }
            })
            .collect()
    })
}
