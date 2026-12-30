//! RUNG 117 — the frozen predictions scored at bypass 4, and what explains them. The checks: `common/grid.rs`.

#[path = "common/mixed_slam.rs"]
mod common;
#[path = "common/grid.rs"]
mod grid;

use common::{cruise, sls};

// Hits and cells, in the order Q9, Q1 to Q5, Q6, Q6's second half, Q7, Q8, Q10.
#[test] fn grid_4_cruise() { grid::score(4.0, cruise(), [[3, 3], [0, 3], [0, 3], [0, 0], [6, 6], [3, 3], [6, 6], [6, 6], [0, 3], [3, 3], [9, 9]]) }
#[test] fn grid_4_standing() { grid::score(4.0, sls(), [[0, 0], [0, 0], [0, 0], [0, 0], [6, 6], [0, 0], [6, 6], [0, 0], [0, 3], [3, 3], [9, 9]]) }
