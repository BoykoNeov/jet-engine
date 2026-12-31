//! RUNG 111 — the anchor's predictions scored at bypass 6, fan ratio 1.81. The checks: `common/fan_predictions.rs`.

#[path = "common/fan_charts.rs"]
mod charts;
#[path = "common/fan_predictions.rs"]
mod predictions;

#[test] fn predictions_section_3_scored_6() { predictions::score(2) }
