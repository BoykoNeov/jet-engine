//! What rung 117's two test programs share: the frozen grid's engines and one march of it.
#![allow(dead_code)]

use turbojet::engine::{FlightCondition, Losses};
use turbojet::flown_mixed::FlownMixed;
use turbojet::fuel_transient::{FuelLimiters, FuelTransientCore};
use turbojet::gas::Gas;
use turbojet::map::ComponentMap;
use turbojet::mixer::{best_mixed, Mixer};
use turbojet::sandbox::{MapShape, Settings};
use turbojet::turbofan::{build_turbofan, Turbofan};
use turbojet::two_spool_transient::Instant2;

pub const MDOT: f64 = 20.0;
pub fn cruise() -> FlightCondition { FlightCondition::new(250.0, 50_000.0, 0.85) }
pub fn sls() -> FlightCondition { FlightCondition::new(288.15, 101_325.0, 0.0) }
pub fn shapes() -> [(&'static str, ComponentMap); 3] {
    [("flow", MapShape::Flow.map()), ("pressure", MapShape::Pressure.map()), ("tilted", MapShape::Tilted.map())]
}
pub fn rel(a: f64, b: f64) -> f64 { ((a - b) / b).abs() }

pub fn design(gas: &Gas, alpha: f64, pi_f: f64) -> Turbofan {
    let s = Settings { alpha, pi_f, ..Settings::defaults() };
    build_turbofan(gas.clone(), 10.0, 1500.0, cruise().p0, Losses { nozzle_convergent: true, ..s.losses() }, s.fan())
}
/// Rung 115's best fan at this bypass ratio, on the grid's own gas.
pub fn best_fan(alpha: f64) -> f64 {
    let tf = design(&Gas::thermally_perfect(), alpha, 2.0);
    best_mixed(&tf, &tf.core_to_4(&cruise(), MDOT), tf.fan, &Mixer::default()).1.expect("a fan that runs").pi_f
}
pub fn mixed(gas: &Gas, alpha: f64, pi_f: f64, m: ComponentMap) -> FlownMixed {
    let m = m.with_phi_surge(0.65);
    FlownMixed::try_new(&design(gas, alpha, pi_f), &Mixer::default(), &cruise(), MDOT, m, m).unwrap_or_else(|e| panic!("({alpha},{pi_f}): {}", e.0))
}

#[derive(Clone, Copy)]
pub struct At { pub s: f64, pub tt4: f64, pub phi: [f64; 2], pub alpha: f64, pub thrust: f64 }
pub const DS: f64 = 0.02;

/// One run of the grid, every recorded point re-read; or why it stopped short.
pub fn march(p: &FuelTransientCore, fl: &FlightCondition, (from, to): (f64, f64), fuel: bool, ds: f64) -> Result<Vec<At>, String> {
    let steady = |t: f64| p.inner.try_equilibrium(fl, t, None).map(|x| x.0).map_err(|e| format!("steady {t}: {}", e.0));
    let ends = [steady(from)?, steady(to)?];
    let f = |i: &Instant2| i.close.f * i.close.mdot_air;
    let (a, b) = if fuel { (f(&ends[0]), f(&ends[1])) } else { (from, to) };
    let at = |s: f64| a + (b - a) * f64::min(s / 0.5, 1.0);
    let nu = (ends[0].nu_lp, ends[0].nu_hp);
    let pts: Vec<(f64, f64, f64)> = if fuel {
        p.integrate_fuel(fl, at, nu, 6.0, ds, &FuelLimiters { below_ceiling: true, ..FuelLimiters::default() })
            .iter().map(|x| (x.s, x.nu_lp, x.nu_hp)).collect()
    } else {
        p.inner.integrate(fl, at, nu, 6.0, ds).iter().map(|x| (x.s, x.nu_lp, x.nu_hp)).collect()
    };
    let read = |(s, l, h): (f64, f64, f64)| if fuel { p.try_instant_fuel(fl, l, h, at(s)).map(|i| i.base) } else { p.inner.try_instant(fl, l, h, at(s)) };
    if pts.len() != (6.0 / ds).round() as usize + 1 {
        let (s, l, h) = *pts.last().unwrap();
        return Err(format!("stopped at {s:.2}: {}", read((s + ds, l, h)).err().map_or("(a stage)".into(), |e| e.0)));
    }
    Ok(pts.into_iter().map(|q| {
        let i = read(q).unwrap_or_else(|e| panic!("a recorded point re-reads: {}", e.0));
        At { s: q.0, tt4: i.tt4, phi: [i.close.phi_lp, i.close.phi_hp], alpha: i.close.fan.map_or(0.0, |f| f.alpha), thrust: i.sp_thrust * i.close.mdot_air }
    }).collect())
}
