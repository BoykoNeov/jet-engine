//! RUNG 118, the slam — A COMPRESSOR CHART READ FORWARD: the shaft speeds are known, the flow and the pressure are not.
//!
//! Anchor `docs/plans/rung118-anchor-measured-charts.md` § 5.3. There is no march here: rungs 40, 43, 112 and 117's run as they are, and
//! only the search inside one instant is another where a chart is measured.
//!
//! # Why the flow cannot be the unknown
//!
//! Rung 40 closes an instant by trying core flows. On a measured line the last readings stand almost one above the other (the blades
//! choke): one flow, many pressures. So the unknown is where on the line each compressor stands, `β` ([`crate::measured_chart`]):
//!
//! ```text
//! HP      try a β_H                                     the outer search, on rung 40's own balance: the vane passes the air that came in
//! LP      the β_L whose delivery the HP face takes in   φ_H(β_L) = φ(β_H, n_H), no burner in it
//! fan     at its β_L: all the air T = (1+α_d)·φ·n; its nozzle passes X against the pressure the fan makes; the core gets T − X
//! ```
//!
//! *Why each has one root.* Further along a line a compressor takes in more air and makes less pressure. So the HP face is offered more
//! corrected flow as `β_L` grows, and the vane passes less of what comes in as `β_H` grows.
//!
//! # Outside the tests
//!
//! Trials leave the chart, so each line carries on past its ends without a step: left of stall the flow falls at the stall end's own rise;
//! past the last reading the rise falls at that flow; beyond the speeds tested the end line keeps its shape. No answer may stand there:
//! [`off_chart`] names the edge a closed instant is beyond, and a slam ends at it.
//!
//! An invented chart beside a measured one is read in the same coordinate, `β` from −1 at no flow to 2 at its own wall.

use crate::fan_transient::{fan_on, nozzle_passes, FanClose};
use crate::flown_turbofan::OFF_CHART;
use crate::gas::{is_rich, powp, Abort, Gas};
use crate::map::ComponentMap;
use crate::two_spool::TwoSpoolMapCore;
use crate::two_spool_transient::CloseState;

/// Where on its chart one compressor stands: `φ`, `(τ−1)/(τ−1)_d`, and its efficiency less its design's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand { pub phi: f64, pub rise: f64, pub deta: f64 }

/// Both compressors at one trial, and the fan's split where there is one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stands { pub lp: Stand, pub hp: Stand, pub fan: Option<FanClose> }

/// A trial that gave no number: which side of the answer it is on (`-1` too little flow, `+1` too much, `0` not known), and why.
pub(crate) type Aside = (f64, Abort);

/// The ends of the searches in `β`.
const LEAST: f64 = -1.0 + 1e-9;
const MOST: f64 = 2.0;
/// The largest core share a fan can lose: its bypass duct may not swallow the last of the air in a trial.
const ALL: f64 = 1.0 - 1e-9;

/// Is either compressor's chart measured?
pub fn measured(c: &TwoSpoolMapCore) -> bool { c.map_lp().measured.is_some() || c.map_hp().measured.is_some() }

/// One chart at `(β, n)`.
pub fn stand(map: &ComponentMap, beta: f64, n: f64) -> Stand {
    match map.measured {
        Some(c) => { let p = c.forward(beta, n); Stand { phi: p.phi, rise: p.rise(), deta: p.deta } }
        None => {
            let phi = map.phi_max(0.1) * (beta + 1.0) / (MOST + 1.0);
            Stand { phi, rise: map.psi(phi) * n * n, deta: map.eta_c_at(0.0, phi, n) }
        }
    }
}

/// The root of a function that rises from `LEAST` to `MOST`: outward from `from` to a change of sign, then false position (Illinois), a
/// halving where an end is only a side. `Ok((β, true))` a root; `Ok((end, false))` no change of sign, and the end it ran to.
fn climb(mut g: impl FnMut(f64) -> Result<f64, Aside>, from: f64, mut step: f64, tol: f64)
    -> Result<(f64, bool), Abort> {
    // A value, whether it is one, and why not.
    let mut read = |x: f64| -> Result<(f64, Option<Abort>), Abort> {
        match g(x) { Ok(v) => Ok((v, None)), Err((s, e)) if s != 0.0 => Ok((s, Some(e))), Err((_, e)) => Err(e) }
    };
    let (mut a, (mut ga, mut wa)) = (from, read(from)?);
    if ga == 0.0 { return Ok((a, true)) }
    let up = ga < 0.0;
    let (mut b, (mut gb, mut wb)) = loop {
        let to = if up { f64::min(a + step, MOST) } else { f64::max(a - step, LEAST) };
        let r = read(to)?;
        if (r.0 < 0.0) != up { break (to, r) }
        if to == MOST || to == LEAST { return match r.1 { Some(e) => Err(e), None => Ok((to, false)) } }
        (a, (ga, wa)) = (to, r);
        step *= 2.0;
    };
    for _ in 0..200 {
        if (b - a).abs() <= tol { break }
        let numbers = wa.is_none() && wb.is_none();
        let c = if numbers { (a * gb - b * ga) / (gb - ga) } else { 0.5 * (a + b) };
        let c = if (c - a) * (c - b) < 0.0 { c } else { 0.5 * (a + b) };
        if c == a || c == b { break }
        let moved = (c - b).abs();
        let (gc, wc) = read(c)?;
        if gc == 0.0 { return Ok((c, true)) }
        if (gc > 0.0) != (gb > 0.0) { (a, ga, wa) = (b, gb, wb) } else if numbers { ga *= 0.5 }
        (b, gb, wb) = (c, gc, wc);
        if numbers && wb.is_none() && moved <= tol { break }
    }
    match wb.or(if ga.abs() < gb.abs() { wa } else { None }) { Some(e) => Err(e), None => Ok((b, true)) }
}

/// The one root of a rising function by secant from `(x, slope)`, or `None` where it does not land in a few steps (then [`climb`]).
fn quick(mut g: impl FnMut(f64) -> Option<f64>, (x, slope): (f64, f64)) -> Option<(f64, f64)> {
    let (mut a, mut ga, mut k) = (x, g(x)?, slope);
    for _ in 0..12 {
        let step = -ga / k;
        if !(step.abs() < 0.3) { return None }
        let b = a + step;
        if !(LEAST..=MOST).contains(&b) { return None }
        if step.abs() <= 1e-14 { return Some((b, k)) }
        let gb = g(b)?;
        let new = (gb - ga) / step;
        if !(new > 0.0) { return None }
        (a, ga, k) = (b, gb, new);
    }
    None
}

/// The air the LP shaft's compressor sends on at a trial `β`.
struct Sent {
    lp: Stand,
    fan: Option<FanClose>,
    /// The core's corrected flow at the front face, over design.
    m: f64,
    tt25: f64,
    pi: f64,
}

/// The LP shaft's compressor at `(β, n)`.
fn sent(c: &TwoSpoolMapCore, gas: &Gas, tt2: f64, pt2: f64, p0: f64, n: f64, beta: f64) -> Result<Sent, Abort> {
    let lp = stand(&c.map_lp(), beta, n);
    let flow = lp.phi * n;
    let Some(hw) = &c.base.fan else {
        let tt25 = tt2 * (1.0 + (c.tau_lpc_d - 1.0) * lp.rise);
        let h2 = gas.h_c(tt2);
        let pi = gas.pr_c(gas.try_t_from_h_c(h2 + (c.base.eta_lpc + lp.deta) * (gas.h_c(tt25) - h2))?) / gas.pr_c(tt2);
        return Ok(Sent { lp, fan: None, m: flow, tt25, pi });
    };
    // The bypass share hangs on the fan's pressure, and that (weakly) on the share: two efficiencies, one pressure.
    let all = (1.0 + hw.bypass.alpha) * flow;
    let mut share = hw.bypass.alpha / (1.0 + hw.bypass.alpha);
    let mut last: Option<(f64, f64)> = None;
    for _ in 0..60 {
        let x = fan_on(c, gas, hw, (tt2, pt2), (flow, lp.phi), lp.rise, lp.deta, share / (1.0 - share))?;
        let new = (nozzle_passes(c, gas, hw, &x, p0) / all).clamp(0.0, ALL);
        if (new - share).abs() <= 1e-14 {
            return Ok(Sent { lp, fan: Some(x), m: all * (1.0 - share), tt25: x.tt25, pi: x.pi_f });
        }
        // Near enough a straight law in the share: the secant's next one.
        let off = new - share;
        let to = match last { Some((s, o)) if o != off => share - off * (share - s) / (off - o), _ => new };
        last = Some((share, off));
        share = to.clamp(0.0, ALL);
    }
    let x = fan_on(c, gas, hw, (tt2, pt2), (flow, lp.phi), lp.rise, lp.deta, share / (1.0 - share))?;
    Ok(Sent { lp, fan: Some(x), m: all * (1.0 - share), tt25: x.tt25, pi: x.pi_f })
}

/// Close an instant at two shaft speeds: `balance(m, stands)` is rung 40's, the air that comes in less what the vane passes, over the design
/// core flow. Returns the core flow and both stands at its root. `no_root` is what to say where there is none.
#[allow(clippy::too_many_arguments)]
pub(crate) fn close(c: &TwoSpoolMapCore, gas: &Gas, (tt2, pt2): (f64, f64), p0: f64, n_lp: f64, nu_hp: f64,
                    mut balance: impl FnMut(f64, &Stands) -> Result<f64, Aside>, no_root: impl Fn() -> Abort)
    -> Result<(f64, Stands), Abort> {
    let mut near: Option<(f64, f64)> = None;
    let mut at = |beta_h: f64| -> Result<(f64, Stands), Aside> {
        let hp_at = |s: &Sent| {
            let n = nu_hp * powp(c.tt25_d / s.tt25, 0.5);
            let m = s.m * c.mcorr_lp_d * powp(s.tt25 / tt2, 0.5) / s.pi / c.mcorr_hp_d;
            (m / n, stand(&c.map_hp(), beta_h, n))
        };
        let gap = |b: f64| -> Result<f64, Aside> {
            let s = sent(c, gas, tt2, pt2, p0, n_lp, b).map_err(|e| (0.0, e))?;
            let (phi, hp) = hp_at(&s);
            Ok(phi - hp.phi)
        };
        let (b, root) = match near.and_then(|at| quick(|b| gap(b).ok(), at)) {
            Some(found) => { near = Some(found); (found.0, true) }
            None => {
                let (b, root) = climb(gap, near.map_or(0.5, |x| x.0), if near.is_some() { 0.01 } else { 0.1 }, 1e-15).map_err(|e| (0.0, e))?;
                // A slope to start the next one from.
                let (lo, hi) = (f64::max(b - 1e-4, LEAST), f64::min(b + 1e-4, MOST));
                if let (true, Ok(u), Ok(v)) = (root, gap(lo), gap(hi)) { near = (v > u).then(|| (b, (v - u) / (hi - lo))) }
                (b, root)
            }
        };
        // The LP compressor cannot send the HP face that much (or that little) air.
        if !root { return Err((if b == MOST { 1.0 } else { -1.0 }, no_root())) }
        let s = sent(c, gas, tt2, pt2, p0, n_lp, b).map_err(|e| (0.0, e))?;
        Ok((s.m, Stands { lp: s.lp, hp: hp_at(&s).1, fan: s.fan }))
    };
    let (b, root) = climb(|b| { let (m, x) = at(b)?; balance(m, &x) }, 0.5, 0.1, 1e-14)?;
    if !root { return Err(no_root()) }
    at(b).map_err(|e| e.1)
}

/// A temperature-commanded trial that failed: too rich is too much air for so hot a burner.
pub(crate) fn rich_side(e: Abort) -> Aside { (if is_rich(&e) { 1.0 } else { 0.0 }, e) }

/// The edge of its test a closed instant's compressor is beyond, or `None`.
pub fn off_chart(c: &TwoSpoolMapCore, gas: &Gas, x: &CloseState) -> Option<Abort> {
    let named = |who: &str, e: Abort| Abort(format!("{OFF_CHART} the {who} is {}", e.0));
    if let Some(chart) = c.map_lp().measured {
        let (rise, who) = match &x.fan {
            None => ((x.tt25 / x.tt2 - 1.0) / (c.tau_lpc_d - 1.0), "low-pressure compressor"),
            Some(f) => {
                // All the air's mean rise (rung 111 D1).
                let h2 = gas.h_c(x.tt2);
                let dh = ((gas.h_c(f.tt25) - h2) + f.alpha * (gas.h_c(f.tt13) - h2)) / (1.0 + f.alpha);
                ((gas.t_from_h_c(h2 + dh) / x.tt2 - 1.0) / (c.tau_fan_d - 1.0), "fan")
            }
        };
        if let Err(e) = chart.within(x.n_lp, x.phi_lp, rise) { return Some(named(who, e)) }
    }
    let chart = c.map_hp().measured?;
    chart.within(x.n_hp, x.phi_hp, (x.tau_hpc - 1.0) / (c.tau_hpc_d - 1.0)).err().map(|e| named("high-pressure compressor", e))
}
