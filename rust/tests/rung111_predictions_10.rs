//! RUNG 111 — the anchor's predictions scored at bypass 10, fan ratio 1.48. The checks: `common/fan_predictions.rs`.

#[path = "common/fan_charts.rs"]
mod charts;
#[path = "common/fan_predictions.rs"]
mod predictions;

#[test] fn predictions_section_3_scored_10() { predictions::score(3) }
