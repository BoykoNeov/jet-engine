//! RUNG 111 — the engines on charts that `rung111.rs` and the `rung111_predictions_*` programs share.
#![allow(dead_code)]

use std::panic::{catch_unwind, AssertUnwindSafe};

use turbojet::engine::{FlightCondition, Losses};
use turbojet::flown_turbofan::{split_rung109, FlownPoint, FlownTurbofan};
use turbojet::gas::Gas;
use turbojet::map::ComponentMap;
use turbojet::turbofan::{build_turbofan, Fan, Turbofan};
use turbojet::two_spool::FanFace;

// --- the grid ----------------------------------------------------------------------------------------------------

pub fn page_losses() -> Losses {
    Losses { pi_d: 0.97, eta_c: 0.88, eta_b: 0.99, pi_b: 0.96, eta_t: 0.90, eta_m: 0.99, pi_n: 0.98,
             nozzle_convergent: true, ..Losses::default() }
}
pub fn cruise() -> FlightCondition { FlightCondition::new(250.0, 50_000.0, 0.85) }
pub fn sls() -> FlightCondition { FlightCondition::new(288.15, 101_325.0, 0.0) }
pub fn climb() -> FlightCondition { FlightCondition::new(268.65, 70_108.0, 0.5) }
pub fn gases() -> [(&'static str, fn() -> Gas); 3] {
    [("perfect", Gas::default), ("thermally_perfect", Gas::thermally_perfect), ("equilibrium", Gas::reacting_equilibrium)]
}
pub const MDOT: f64 = 20.0;
pub const TT4_D: f64 = 1500.0;
/// Anchor § 3's designs: rung 110's two-shaft turbojet, rung 109's best fans for cruise, the knob's default.
pub const DESIGNS: [(f64, f64); 5] = [(0.0, 1.6), (2.0, 3.46), (6.0, 1.81), (10.0, 1.48), (6.0, 1.6)];
pub const PHI_STALL: f64 = 0.65;

pub fn shapes() -> [(&'static str, ComponentMap); 3] {
    [("flow", ComponentMap::surge_flow()), ("pressure", ComponentMap::surge_pressure()),
     ("tilted", ComponentMap::surge_tilted())]
}

pub fn turbofan(g: fn() -> Gas, alpha: f64, pi_f: f64) -> Turbofan {
    build_turbofan(g(), 10.0, TT4_D, cruise().p0, page_losses(), Fan { alpha, pi_f, ..Fan::default() })
}

/// The design flown on two charts, each with the stall line, built at cruise (anchor § 3).
pub fn fly(g: fn() -> Gas, alpha: f64, pi_f: f64, fan: ComponentMap, hp: ComponentMap) -> FlownTurbofan {
    let tf = turbofan(g, alpha, pi_f);
    let c = split_rung109(&tf, &cruise(), MDOT).expect("split");
    FlownTurbofan::with_charts(&tf.engine.gas, c, &cruise(), MDOT, fan.with_phi_surge(PHI_STALL),
                               hp.with_phi_surge(PHI_STALL))
}

/// P1's isolation at the converged point: the cascade alone, base and weakened fan, same inputs.
pub fn p1_isolation(base: &FlownTurbofan, weak: &FlownTurbofan, p: &FlownPoint, fl: &FlightCondition, tt4: f64)
    -> Option<f64>
{
    let (mb, mw) = (base.map_core()?, weak.map_core()?);
    let (s2, s4) = (p.station("2"), p.station("4"));
    let run = |m: &turbojet::two_spool::TwoSpoolMapCore| -> Option<f64> {
        let owned = m.base.try_working_gas(s4.far, tt4, s4.pt).ok()?;
        let wg = owned.as_ref().unwrap_or(m.base.gas());
        let face = m.base.fan.map(|_| FanFace { pt4: s4.pt, p0: fl.p0 });
        catch_unwind(AssertUnwindSafe(|| m.try_cascade_map_at(wg, s2.tt, s2.pt, tt4, s4.far, face).ok()))
            .ok().flatten().map(|(c, _)| c.c.pi_hpc)
    };
    Some(run(mw)? / run(mb)? - 1.0)
}
