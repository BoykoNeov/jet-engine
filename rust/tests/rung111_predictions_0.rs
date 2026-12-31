//! RUNG 111 — the anchor's predictions scored at bypass 0 (rung 110's two-shaft turbojet). The checks: `common/fan_predictions.rs`.

#[path = "common/fan_charts.rs"]
mod charts;
#[path = "common/fan_predictions.rs"]
mod predictions;

#[test] fn predictions_section_3_scored_0() { predictions::score(0) }
#[test] fn the_frozen_counts_add_up() { predictions::frozen_counts_add_up() }
