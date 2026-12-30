//! RUNG 117 — near idle, bypass 8: Q11's second balance, and no hole in rung 116's steady search. The checks: `common/near_idle.rs`.

#[path = "common/mixed_slam.rs"]
mod common;
#[path = "common/near_idle.rs"]
mod near_idle;

#[test] fn second_8() { near_idle::second(8.0) }
#[test] fn no_hole_above_idle_8() { near_idle::no_hole(8.0) }
