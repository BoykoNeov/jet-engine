//! Rung 111's panel — **born in Rust**, held to its own capture (`rust/oracle/rust_owned/print_fan_charts_table.txt`),
//! a CHANGE detector only; its numbers are checked by `tests/rung111.rs` (the same engine is design (6, 1.6) on the
//! equilibrium gas, the flow/flow chart pair, in § 3's grid). Rung 110's turbofan flown again, now on CHARTS: the fan's
//! read at its face for all the air, the HP compressor's as rung 39's, each with a stall line at flow coefficient 0.65.

use super::{real_losses, Design, PI_C, TT4};
use crate::engine::FlightCondition;
use crate::flown_turbofan::{split_rung109, FlownTurbofan};
use crate::gas::Gas;
use crate::map::ComponentMap;
use crate::pyfmt::Printer;
use crate::turbofan::{build_turbofan, Fan};

/// `print_fan_charts_table` — rung 111.
pub fn fan_charts_table(p: &mut Printer, _d: &Design) {
    p.print("\nTHE TURBOFAN ON CHARTS (rung 111): the same frozen turbofan, its fan and HP compressor now read off");
    p.print("performance charts (representative shapes), so efficiencies fall off design and each compressor has a");
    p.print("stall margin.");
    let design = FlightCondition::new(250.0, 50_000.0, 0.85);
    let mut l = real_losses();
    l.nozzle_convergent = true;
    let tf = build_turbofan(Gas::reacting_equilibrium(), PI_C, TT4, design.p0, l,
                            Fan { alpha: 6.0, ..Fan::default() });
    let c = split_rung109(&tf, &design, 20.0).expect("the panel's turbofan splits");
    let chart = ComponentMap::surge_flow().with_phi_surge(0.65);
    let ft = FlownTurbofan::with_charts(&tf.engine.gas, c, &design, 20.0, chart, chart);
    for (name, fl) in [("Mach 0.85, 250 K, 50 kPa (the design flight)", design),
                       ("standing, sea level", FlightCondition::new(288.15, 101_325.0, 0.0))] {
        p.print(format!("\n  {name}"));
        p.print(format!("  {:>6}{:>8}{:>7}{:>8}{:>7}{:>7}{:>8}{:>7}{:>7}{:>8}{:>13}", "Tt4 K", "bypass", "fan",
                        "HP comp", "n fan", "phi", "SM fan", "n HP", "phi", "SM HP", "TSFC g/kN.s"));
        for tt4 in [1500.0, 1400.0, 1300.0, 1200.0, 1100.0, 1000.0, 900.0] {
            match ft.try_stall(&fl, tt4) {
                Ok(s) => {
                    let r = &s.point;
                    let sm = |m: crate::flown_turbofan::StallMargin| match m {
                        crate::flown_turbofan::StallMargin::Margin(x) => format!("{x:>8.3}"),
                        crate::flown_turbofan::StallMargin::PastStallLine => format!("{:>8}", "past"),
                    };
                    p.print(format!("  {tt4:>6.0}{:>8.3}{:>7.3}{:>8.3}{:>7.3}{:>7.3}{}{:>7.3}{:>7.3}{}{:>13.3}",
                                    r.alpha, r.pi_f, r.pi_hpc, r.n_fan_corr, r.phi_fan, sm(s.fan), r.n_hp_corr,
                                    r.phi_hp, sm(s.hp), r.performance.tsfc * 1e6));
                }
                Err(e) => p.print(format!("  {tt4:>6.0}  no operating point: {}", e.0)),
            }
        }
    }
    p.print("\n  (fan, HP comp: pressure ratios. n: corrected speed / design; phi: flow coefficient / design, the stall");
    p.print("  line at 0.65. SM: stall margin, the pressure-ratio headroom to the stall line on the same speed line.)");
}
