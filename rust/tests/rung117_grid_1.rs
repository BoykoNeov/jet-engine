//! RUNG 117 — the frozen predictions scored at bypass 1, and what explains them. The checks: `common/grid.rs`.

#[path = "common/mixed_slam.rs"]
mod common;
#[path = "common/grid.rs"]
mod grid;

use common::{cruise, sls};

// Hits and cells, in the order Q9, Q1 to Q5, Q6, Q6's second half, Q7, Q8, Q10.
#[test] fn grid_1_cruise() { grid::score(1.0, cruise(), [[0, 3], [1, 3], [0, 3], [3, 3], [6, 6], [3, 3], [6, 6], [6, 6], [0, 3], [3, 3], [9, 9]]) }
#[test] fn grid_1_standing() { grid::score(1.0, sls(), [[0, 0], [0, 0], [0, 0], [0, 0], [6, 6], [0, 0], [6, 6], [0, 0], [0, 3], [3, 3], [9, 9]]) }
#[test] fn the_bigger_move_explains_the_hotter_run_1() { grid::hotter(1.0) }
#[test] fn the_flow_law_charges_the_hp_compressor_1() { grid::flow_law(1.0) }
