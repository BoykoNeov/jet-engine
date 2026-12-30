//! RUNG 117 — near idle, bypass 2: Q11's second balance, and no hole in rung 116's steady search. The checks: `common/near_idle.rs`.

#[path = "common/mixed_slam.rs"]
mod common;
#[path = "common/near_idle.rs"]
mod near_idle;

#[test] fn second_2() { near_idle::second(2.0) }
#[test] fn no_hole_above_idle_2() { near_idle::no_hole(2.0) }
