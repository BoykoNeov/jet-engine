//! RUNG 114 — THE THROTTLE SLAM ON A TURBOFAN: rungs 40/43's two-shaft plant with a fan on its LP shaft.
//!
//! Spec `docs/rung114-spec.md`, anchor `docs/plans/rung114-anchor-turbofan-slam.md`. There is no march here: rung 40's
//! (temperature commanded) and rung 43's (fuel metered) run as they are. What a fan adds to an instant is
//!
//! * **a second flow unknown** — how the air splits. The shaft speed is a STATE, so the fan's chart runs FORWARD (rung 111
//!   ran it backward, from the LP turbine's work): at a trial core flow, the bypass ratio is the one at which the fan
//!   nozzle, a fixed hole, passes the bypass air the fan has just compressed ([`try_fan_face`]);
//! * **a second load on the LP shaft** — `α·(h13 − h2)` per kilogram of core air, in the shaft's design power too
//!   ([`FanClose::bypass_work`]);
//! * **a second jet** ([`FanClose::try_thrust`]).
//!
//! The outer unknown stays the CORE flow, because the burner, the HP vane's throat and rung 43's mixture walls all read core
//! air. With no fan none of this is entered.

use crate::components::NozzleExit;
use crate::engine::FlightCondition;
use crate::fuel_transient::FuelTransientCore;
use crate::gas::{powp, Abort, FlowState, Gas};
use crate::map::ComponentMap;
use crate::steady_unchoked::SteadyLp;
use crate::spool::{try_illinois, ILLINOIS_MAXIT};
use crate::two_spool::{FanHw, TwoSpoolEngine, TwoSpoolMapCore};
use crate::two_spool_transient::{CloseState, TwoSpoolTransientHooks, R40};

/// Rung 40's own three bodies, on an engine whose fan they carry. A table of its own so that the constructor can tell it
/// from every other rung's: those bodies would drop the bypass air without a word, and still refuse it.
pub static R114: TwoSpoolTransientHooks = R40;

/// Refused where the fan makes too little pressure at these speeds to blow any air out of its nozzle.
pub const FAN_CANNOT_BLOW: &str = "rung-114: the fan cannot push its air out here: at this shaft speed it does not raise the \
                                   pressure enough to beat the outside air.";

/// The two-shaft plant of an engine with a fan (or without: then it is rung 43's own).
pub fn plant(engine: TwoSpoolEngine, flight: FlightCondition, mdot: f64, fan: ComponentMap, hp: ComponentMap, rho: f64)
    -> FuelTransientCore {
    if engine.fan.is_none() {
        return FuelTransientCore::new(engine, flight, mdot, fan, hp, rho);
    }
    assert!(engine.afterburner.is_none(), "rung 114 slams the turbofan dry: no afterburner with a fan");
    FuelTransientCore::with_hooks(engine, flight, mdot, fan, hp, rho, &R114)
}

/// What the fan does at one instant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FanClose {
    /// Bypass air per kilogram of core air.
    pub alpha: f64,
    pub pi_f: f64,
    /// The fan face's corrected flow (ALL the air) over design, and its flow coefficient.
    pub m_fan: f64,
    pub phi: f64,
    /// Station 25 and station 13 total temperatures: one pressure ratio, two efficiencies.
    pub tt25: f64,
    pub tt13: f64,
    pub eta_root: f64,
    pub eta_tip: f64,
    /// Station 2's total state, which the bypass stream starts from.
    pub tt2: f64,
    pub pt2: f64,
    /// RUNG 117: what happened where the two streams met; `None` with two nozzles.
    pub pipe: Option<crate::mixed_slam::PipeAt>,
}

impl FanClose {
    pub fn s13(&self) -> FlowState { FlowState { tt: self.tt13, pt: self.pi_f * self.pt2, mdot: self.alpha, far: 0.0 } }

    /// The fan tip's work per kilogram of CORE air, J/kg.
    pub fn bypass_work(&self, gas: &Gas) -> f64 { self.alpha * (gas.h_c(self.tt13) - gas.h_c(self.tt2)) }

    pub fn try_exit(&self, fan: &FanHw, p0: f64, gas: &Gas) -> Result<NozzleExit, Abort> {
        fan.bypass.try_exit(&self.s13(), p0, gas)
    }

    /// The fan jet's net push per kilogram of CORE air, N·s/kg (rung 109's `α·F_fan`).
    pub fn try_thrust(&self, fan: &FanHw, p0: f64, v0: f64, gas: &Gas) -> Result<f64, Abort> {
        let e = self.try_exit(fan, p0, gas)?;
        Ok(self.alpha * (e.v9 - v0 + gas.r_c() * e.t9 * (1.0 - p0 / e.p9) / e.v9))
    }
}

/// The fan at corrected speed `n` with `alpha` kilograms around the core per kilogram of the core flow `m_core` (corrected,
/// over the design CORE flow) — its chart read forward. Fails where it does no work or leaves the gas tables.
pub fn try_fan_at(c: &TwoSpoolMapCore, gas: &Gas, fan: &FanHw, tt2: f64, pt2: f64, n: f64, m_core: f64, alpha: f64)
    -> Result<FanClose, Abort> {
    let map = c.map_lp();
    let m_fan = (1.0 + alpha) / (1.0 + fan.bypass.alpha) * m_core;
    let phi = m_fan / n;
    let dtau = (c.tau_fan_d - 1.0) * map.psi(phi) * n * n;
    fan_at_rise(c, gas, fan, (tt2, pt2), (m_fan, phi), dtau, || map.eta_c_at(0.0, phi, n), alpha)
}

/// RUNG 118: the same fan where the chart has been read already, `rise` its work and `deta` its efficiency, both against design.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fan_on(c: &TwoSpoolMapCore, gas: &Gas, fan: &FanHw, face: (f64, f64), flow: (f64, f64), rise: f64, deta: f64, alpha: f64)
    -> Result<FanClose, Abort> {
    fan_at_rise(c, gas, fan, face, flow, (c.tau_fan_d - 1.0) * rise, || deta, alpha)
}

/// The fan making the mean temperature rise `dtau·Tt2` at `(flow, φ)`, `alpha` of its air around the core.
#[allow(clippy::too_many_arguments)]
fn fan_at_rise(c: &TwoSpoolMapCore, gas: &Gas, fan: &FanHw, (tt2, pt2): (f64, f64), (m_fan, phi): (f64, f64), dtau: f64,
               island: impl Fn() -> f64, alpha: f64) -> Result<FanClose, Abort> {
    let h2 = gas.h_c(tt2);
    // The blade speed sets the MASS-AVERAGED rise (rung 111 D1).
    let dh = gas.h_c(tt2 * (1.0 + dtau)) - h2;
    if !(dh > 0.0) {
        return Err(Abort(format!("rung-114: the fan does no work at flow coefficient {phi:.3}.")));
    }
    // One island for both streams (D2).
    let drop = -island();
    let (eta_root, eta_tip) = (c.base.eta_lpc - drop, fan.bypass.eta_f - drop);
    if !(eta_root > 0.0 && eta_tip > 0.0) {
        return Err(Abort(format!("rung-114: the fan is off its chart at flow coefficient {phi:.3}: no efficiency is left.")));
    }
    let dhs = dh * (1.0 + alpha) / (1.0 / eta_root + alpha / eta_tip);
    let pi_f = gas.pr_c(gas.try_t_from_h_c(h2 + dhs)?) / gas.pr_c(tt2);
    let (tt25, tt13) = (gas.try_t_from_h_c(h2 + dhs / eta_root)?, gas.try_t_from_h_c(h2 + dhs / eta_tip)?);
    Ok(FanClose { alpha, pi_f, m_fan, phi, tt25, tt13, eta_root, eta_tip, tt2, pt2, pipe: None })
}

/// A closed instant whose fan blows nothing is refused in words: air drawn back in through the fan nozzle is not modelled.
pub fn blowing(c: CloseState) -> Result<CloseState, Abort> {
    if c.fan.is_some_and(|f| f.alpha == 0.0) { Err(Abort(FAN_CANNOT_BLOW.to_string())) } else { Ok(c) }
}

/// The fan nozzle's mass flux at station 13, kg/(s·m²): `Bypass::flux` with the sonic throat found by Newton instead of ~45
/// halvings. The flux is at its LARGEST there, so a throat temperature good to 1e-9 gives it to the last digit; the closed
/// instant's own jet is rung 109's nozzle, unchanged ([`FanClose::try_exit`]). Gate 6 holds the two together.
pub fn flux(fan: &FanHw, s13: &FlowState, p0: f64, gas: &Gas) -> f64 {
    let (tt, pt, r) = (s13.tt, fan.bypass.pi_fn * s13.pt, gas.r_c());
    if gas.cold_is_cpg() { return fan.bypass.flux(s13, p0, gas) }
    let (h, pr) = (gas.h_c(tt), gas.pr_c(tt));
    let mut t = tt / 1.2;
    for _ in 0..12 {
        let g = 0.5 * gas.gamma_c_at(t) * r;
        let step = (h - gas.h_c(t) - g * t) / (gas.cp_c_at(t) + g);
        t += step;
        if step.abs() <= 1e-10 * tt { break }
    }
    if !(pt * gas.pr_c(t) / pr > p0) { return fan.bypass.flux(s13, p0, gas) }
    pt * gas.pr_c(t) / pr / (r * t) * (2.0 * (h - gas.h_c(t))).sqrt()
}

/// What the fan nozzle passes of this fan's air, over the design core flow (both corrected).
pub(crate) fn nozzle_passes(c: &TwoSpoolMapCore, gas: &Gas, fan: &FanHw, f: &FanClose, p0: f64) -> f64 {
    let s13 = f.s13();
    let blow = match c.base.steady_lp.get() {
        // RUNG 117: into a mixer, the mixer's own law (rung 116's build record 4).
        SteadyLp::Room { .. } => crate::mixer::bypass_flux(gas, &FlowState { pt: fan.bypass.pi_fn * s13.pt, ..s13 }, p0),
        _ => flux(fan, &s13, p0, gas),
    };
    fan.a18 * blow * powp(f.tt2, 0.5) / f.pt2 / c.mcorr_lp_d
}

/// The bypass air asked for less what the fan nozzle passes, over the design core flow (both corrected).
pub fn split_residual(c: &TwoSpoolMapCore, gas: &Gas, fan: &FanHw, tt2: f64, pt2: f64, p0: f64, n: f64, m_core: f64, alpha: f64)
    -> Result<f64, Abort> {
    // Past the end of the speed line the fan makes no pressure, so its nozzle passes nothing.
    let passed = match try_fan_at(c, gas, fan, tt2, pt2, n, m_core, alpha) {
        Ok(f) => nozzle_passes(c, gas, fan, &f, p0),
        Err(_) => 0.0,
    };
    Ok(alpha * m_core - passed)
}

/// The fan at a trial CORE flow: the split at which its nozzle passes the bypass air. More bypass air loads the fan less, so
/// the nozzle passes less while more is asked of it: one root (censused, `tests/rung114.rs` gate 6).
pub fn try_fan_face(c: &TwoSpoolMapCore, gas: &Gas, fan: &FanHw, tt2: f64, pt2: f64, p0: f64, n: f64, m_core: f64)
    -> Result<FanClose, Abort> {
    let g = |a: f64| split_residual(c, gas, fan, tt2, pt2, p0, n, m_core, a);
    // RUNG 117: against a mixer's pressure a trial can ask for more air than the fan's chart reaches; the "root" is then the chart's end,
    // where its work stops and the residual jumps. The fan stands there, on the side it still works, and the mixer's search names it.
    let room = matches!(c.base.steady_lp.get(), SteadyLp::Room { .. });
    let close = |a: f64| -> Result<FanClose, Abort> {
        let r = try_fan_at(c, gas, fan, tt2, pt2, n, m_core, a);
        if !room || r.is_ok() { return r }
        (0..9).map(|k| a * (1.0 - 1e-14 * f64::powi(10.0, k))).find_map(|a| try_fan_at(c, gas, fan, tt2, pt2, n, m_core, a).ok()).map_or(r, Ok)
    };
    // The design's bypass flow at this speed.
    let guess = fan.bypass.alpha * n / m_core;
    // One root (below), so a secant from there that stops moving has found it; anything else is searched for.
    let quick = || -> Option<f64> {
        let (mut a, mut ga) = (guess, g(guess).ok()?);
        let mut b = a - ga / m_core;                        // the bypass flow the nozzle passed there
        for _ in 0..12 {
            if !(b > 0.0 && b < 4.0 * guess) { return None }
            let gb = g(b).ok()?;
            let step = gb * (b - a) / (gb - ga);
            if gb == 0.0 || step.abs() <= 1e-14 * b { return Some(b) }
            if !step.is_finite() { return None }
            (a, ga, b) = (b, gb, b - step);
        }
        None
    };
    if let Some(a) = quick() { return close(a) }
    let (mut lo, mut glo) = (0.0, g(0.0)?);
    // Out until asked > passed.
    let mut hi = guess * f64::max(1.0, 1.0 / n);
    let mut ghi = g(hi)?;
    for _ in 0..60 {
        if ghi > 0.0 { break }
        (lo, glo) = (hi, ghi);
        hi *= 1.5;
        ghi = g(hi)?;
    }
    if !(glo < 0.0) {
        // Deep on the stall side a chart's work can fall towards zero flow: look inside before refusing.
        const LOOK: usize = 40;
        match (1..LOOK).map(|k| hi * k as f64 / LOOK as f64).find_map(|a| g(a).ok().filter(|v| *v < 0.0).map(|v| (a, v))) {
            Some(p) => (lo, glo) = p,
            // Nothing leaves the nozzle: no bypass air IS the split. A trial flow may sit here; a closed instant may not
            // ([`blowing`]).
            None => return try_fan_at(c, gas, fan, tt2, pt2, n, m_core, 0.0),
        }
    }
    if !(ghi > 0.0) {
        return Err(Abort("rung-114: no split of the air fills the fan nozzle.".to_string()));
    }
    let a = try_illinois(g, lo, hi, glo, ghi, 1e-13 * f64::max(1.0, hi), ILLINOIS_MAXIT)?;
    close(a)
}
