//! RUNG 117 — the frozen predictions scored at bypass 8, and what explains them. The checks: `common/grid.rs`.

#[path = "common/mixed_slam.rs"]
mod common;
#[path = "common/grid.rs"]
mod grid;

use common::{cruise, sls};

// Hits and cells, in the order Q9, Q1 to Q5, Q6, Q6's second half, Q7, Q8, Q10.
#[test] fn grid_8_cruise() { grid::score(8.0, cruise(), [[3, 3], [0, 3], [0, 3], [3, 3], [6, 6], [3, 3], [6, 6], [6, 6], [0, 3], [3, 3], [9, 9]]) }
#[test] fn grid_8_standing() { grid::score(8.0, sls(), [[0, 0], [0, 0], [0, 0], [0, 0], [6, 6], [0, 0], [6, 6], [0, 0], [3, 3], [3, 3], [9, 9]]) }
#[test] fn the_bigger_move_explains_the_hotter_run_8() { grid::hotter(8.0) }
