use crate::*;
use sim::manifest::manifest;
use sim::plan::{Arg, Router, Step};
use sim::routes::routes;

fn kind_value(publisher: &str, kind: &str) -> u32 {
    routes().iter().find(|r| r.publisher == publisher && r.kind == kind).unwrap_or_else(|| panic!("{publisher} {kind}")).value
}

fn payload(publisher: &str, kind: &str, tag: u8) -> Vec<u8> {
    let mut p = kind_value(publisher, kind).to_le_bytes().to_vec();
    p.extend_from_slice(&[tag, 0, 0, 0]);
    p
}

fn subs(d: &[sim::plan::Delivery]) -> Vec<&str> {
    d.iter().map(|d| d.subscriber.as_str()).collect()
}

#[test]
fn every_call_is_an_export_with_the_right_arity() {
    let m = manifest();
    for (label, plan) in [("tick", tick_plan()), ("tick_program", tick_plan_program_order()), ("load", load_plan())] {
        for st in &plan {
            if let Step::Call { module, slot, args, .. } = st {
                let md = m.module(module).unwrap_or_else(|| panic!("{label}: no module {module}"));
                assert!(md.exports.iter().any(|e| e == slot), "{label}: {module}.{slot} is not an export");
                assert!(!md.is_engine_slot(slot), "{label}: {module}.{slot} is an engine slot");
                let sig = md
                    .slots
                    .get(*slot)
                    .or_else(|| m.signatures.get(&md.interface).and_then(|i| i.get(*slot)))
                    .unwrap_or_else(|| panic!("{label}: no signature for {module}.{slot}"));
                assert_eq!(args.len(), sig.0.len(), "{label}: {module}.{slot} argument count");
            }
        }
    }
}

#[test]
fn natives_are_engine_slots_or_engine_work() {
    let m = manifest();
    for st in load_plan() {
        if let Step::Native { name } = st {
            if let Some((module, slot)) = name.split_once('.') {
                if module != "engine" {
                    let md = m.module(module).unwrap();
                    assert!(md.is_engine_slot(slot), "{name} is not an engine slot");
                }
            }
        }
    }
}

#[test]
fn load_has_the_27_steps_in_order() {
    let names: Vec<String> = load_plan()
        .iter()
        .filter_map(|s| match s {
            Step::Call { module, slot, .. } => Some(format!("{module}.{slot}")),
            Step::Native { name } if !name.starts_with("engine.") => Some(name.to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(names.len(), 27);
    assert_eq!(names[0], "features.LoadFeatureFileList");
    assert_eq!(names[5], "los_radar.LoadTntMap");
    assert_eq!(names[13], "wind_meteors.UpdateWind");
    assert_eq!(names[24], "players.InitPlayers");
    assert_eq!(names[26], "weapons.InitExplosions");
}

#[test]
fn named_args_are_all_documented_and_used() {
    let mut used = std::collections::BTreeSet::new();
    for st in tick_plan().iter().chain(load_plan().iter()) {
        if let Step::Call { args, .. } = st {
            for a in args {
                if let Arg::Named(n) = a {
                    used.insert(*n);
                }
            }
        }
    }
    for n in &used {
        assert!(NAMED_ARGS.iter().any(|(k, _)| k == n), "undocumented named arg {n}");
    }
    for (k, _) in NAMED_ARGS {
        assert!(used.contains(k), "documented but unused {k}");
    }
}

#[test]
fn optional_flags_follow_the_module() {
    for st in tick_plan().iter().chain(load_plan().iter()) {
        if let Step::Call { module, optional, .. } = st {
            assert_eq!(*optional, matches!(*module, "ai" | "mission" | "wind_meteors"), "{module}");
        }
    }
}

#[test]
fn describe_has_a_line_per_step() {
    let p = tick_plan();
    assert_eq!(describe(&p).lines().count(), p.len());
}

#[test]
fn synchronous_route_delivers_in_row_order_including_duplicates() {
    let mut s = Scheduler::new();
    let d = s.on_emit("weapons", &payload("weapons", "WEAPONS_EFFECT_ATTACKED", 1), true);
    assert_eq!(subs(&d), ["units", "ai", "orders", "units"]);
    assert_eq!(s.pending("units"), 0);
}

#[test]
fn queued_route_goes_to_the_inbox_inside_the_tick_and_is_delivered_outside() {
    let mut s = Scheduler::new();
    let p = payload("units", "ECONOMY_REQUEST", 7);
    assert!(s.on_emit("units", &p, true).is_empty());
    assert_eq!(s.pending("economy"), 1);
    assert_eq!(s.drain("economy"), vec![p.clone()]);
    assert!(s.drain("economy").is_empty());
    let d = s.on_emit("units", &p, false);
    assert_eq!(subs(&d), ["economy"]);
    assert_eq!(s.pending("economy"), 0);
}

#[test]
fn publisher_matters_and_unrouted_goes_nowhere() {
    let mut s = Scheduler::new();
    // AI_SET_SQUAD: synchronous from units, queued from engine.
    let a = s.on_emit("units", &payload("units", "AI_SET_SQUAD", 1), true);
    assert_eq!(subs(&a), ["ai"]);
    assert!(s.on_emit("engine", &payload("engine", "AI_SET_SQUAD", 2), true).is_empty());
    assert_eq!(s.pending("ai"), 1);
    // no row for (movement, ECONOMY_REQUEST)
    assert!(s.on_emit("movement", &payload("units", "ECONOMY_REQUEST", 3), true).is_empty());
    assert_eq!(s.pending("economy"), 0);
    // too short
    assert!(s.on_emit("units", &[1, 2], true).is_empty());
    assert!(!s.warnings.is_empty());
}

#[test]
fn synchronous_delivery_flushes_the_inbox_first() {
    let mut s = Scheduler::new();
    let q = payload("economy", "ECONOMY_EFFECT_SHARE", 1); // queued to players
    assert!(s.on_emit("economy", &q, true).is_empty());
    let sync = payload("engine", "PLAYERS_SET_STORE", 2); // synchronous to players
    let d = s.on_emit("engine", &sync, true);
    assert_eq!(d.len(), 2);
    assert_eq!(d[0].payload, q);
    assert_eq!(d[1].payload, sync);
    assert_eq!(s.pending("players"), 0);
}

#[test]
fn inbox_keeps_order() {
    let mut s = Scheduler::new();
    for t in 0..5u8 {
        s.on_emit("units", &payload("units", "ECONOMY_REQUEST", t), true);
    }
    let got: Vec<u8> = s.drain("economy").iter().map(|p| p[4]).collect();
    assert_eq!(got, [0, 1, 2, 3, 4]);
}

#[test]
fn full_inbox_is_delivered_first_then_takes_the_new_effect() {
    let mut s = Scheduler::new();
    for i in 0..INBOX_CAPACITY {
        assert!(s.on_emit("units", &payload("units", "ECONOMY_REQUEST", (i % 200) as u8), true).is_empty());
    }
    assert_eq!(s.pending("economy"), INBOX_CAPACITY);
    let d = s.on_emit("units", &payload("units", "ECONOMY_REQUEST", 250), true);
    assert_eq!(d.len(), INBOX_CAPACITY);
    assert!(d.iter().all(|x| x.subscriber == "economy"));
    assert_eq!(d[0].payload[4], 0);
    assert_eq!(s.pending("economy"), 1);
    assert_eq!(s.drain("economy")[0][4], 250);
    assert!(!s.warnings.is_empty());
    s.reset();
    assert!(s.warnings.is_empty() && !s.any_pending());
}
