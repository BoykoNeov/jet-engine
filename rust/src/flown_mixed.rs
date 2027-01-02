//! RUNG 116 — THE MIXED ENGINE FLOWN: rung 115's engine off its design point.
//!
//! Anchor: `docs/plans/rung116-anchor-mixed-flown.md`. Spec: `docs/rung116-spec.md`.
//!
//! # The equations
//!
//! The pipe the two streams meet in has a fixed share for each, `A6` and `A16`, and the one nozzle behind it a fixed throat `A8`:
//!
//! ```text
//! LP turbine    ṁ5 = A45's law (rung 104) = A6·(ρV)(M6; Tt5, pt5)     the pipe's entry is the turbine's exit throat
//! one pressure  p6 = pt5·(p/pt)(M6)                                   parallel streams push on each other until level
//! bypass air    α·ṁ = A16·(ρV)(p6; Tt13, π_bd·pt13)                   it takes the speed that pressure gives it
//! LP shaft      W_LPT = Δh_s(π_f)·(1/η_root + α/η_f)                  rung 110's: one shaft, two streams
//! the pipe      rung 115's mixer                                      mass, momentum, energy
//! the nozzle    ṁ6A = A8·(ρV)_9(π_n·pt6A, Tt6A; p0)                   one throat passes everything, choked or not
//! ```
//!
//! # The solve
//!
//! At a held `M6` the first four lines are rung 110's engine as it stands: a turbine with a throat behind it, a fan blowing
//! through a convergent opening against a known pressure. So that solver is used, charts and all, with two of its numbers
//! read differently ([`SteadyLp::Lip`]), and `M6` is one search outside it, closed by the nozzle ([`close`]). A faster entry
//! takes more work from the turbine, drives a stronger fan, brings more air and loses more pressure, so "what the nozzle
//! passes over what arrives" falls as `M6` rises, and crosses zero once. Near idle it also has a top at a slow entry ([`Pipe::top`]), so there is a second,
//! choked-down balance below the running one; where the two meet the engine stops running.
//!
//! # Reduce
//!
//! At its design the flown engine is rung 115's run. With two nozzles this module is never entered.

use crate::afterburner::{try_score_total_or_static, AbMode, Afterburner, Throat};
use crate::cooled_afterburner::{too_small, way_out, Behind, Burnt, Fitted, Out};
use crate::components::Component;
use crate::engine::FlightCondition;
use crate::flown_turbofan::{split_stations, FlownPoint, FlownStall, FlownTurbofan, EDGE_STEPS, EDGE_TAG};
use crate::gas::{powp, Abort, FlowState, Gas};
use crate::map::ComponentMap;
use crate::mixer::{try_mix, try_mixed, MixDetail, Mixed, MixedRun, Mixer, MIXER_CHOKES, NO_MIXED_PRESSURE, TOO_FAST};
use crate::steady_unchoked::{below_idle, SteadyLp};
use crate::turbine_law::{illinois_from, tau_free};
use crate::turbofan::Turbofan;
use std::rc::Rc;
use crate::two_spool::{try_joint, TwoSpoolCore, TwoSpoolMapCore, FAN_NOZZLE_DRY};

/// The core's Mach numbers the search looks between.
pub const M6_RANGE: (f64, f64) = (0.005, 0.98);
/// How far "passes less arrives" may sit from zero at an answer, of what arrives.
const CLOSED: f64 = 1e-8;
/// Where the search stops: below the inner loops' own scatter there is nothing to find.
const STILL: f64 = 1e-11;

/// The outer search's own failure: never a statement about the engine.
pub const UNSETTLED: &str = "did not settle";

/// A trial's core cannot run because the pipe's entry is too slow, or too fast ([`side`] reads them).
pub(crate) const TOO_LITTLE_LEFT: &str = "rung-116: the turbine has no expansion that lets its gas into the mixer this slowly";
const TOO_MUCH_ASKED: &str = "rung-116: the turbine has no expansion that lets its gas into the mixer this fast";

/// The refusals of the flown engine, in words about the throttle and the flight.
pub const AIR_AT_SOUND: &str = "The bypass air would enter the mixer faster than sound: here it arrives with so much more pressure than the \
    core's gas that the two cannot meet at one pressure. Try another throttle, or give the fan a lower pressure ratio.";
pub const NO_WAY_OUT: &str = "The engine has no running point here: at no speed of the core's gas into the mixer does the nozzle pass what \
    arrives. This is below idle; raise the throttle.";
pub const NOTHING_LEFT: &str = "The turbine cannot drive its fan here: what the core has left is used up before any bypass air reaches the \
    mixer. This is below idle; raise the throttle.";

/// The static pressure of the core's gas entering at Mach `m6`: the one both streams meet at.
pub(crate) fn p_meet(gas: &Gas, f: f64, tt5: f64, pt5: f64, m6: f64) -> f64 {
    crate::afterburner::static_at_mach(gas, f, tt5, pt5, m6).1
}

/// `ṁ√Tt/(pt·A)` of the hot section's gas at Mach `m`.
pub(crate) fn flow_at(gas: &Gas, f: f64, tt: f64, m: f64) -> f64 {
    let (t, p, v) = crate::afterburner::static_at_mach(gas, f, tt, 1.0, m);
    p / (gas.r_t_at(f) * t) * v * powp(tt, 0.5)
}

/// The LP turbine whose gas enters the pipe at Mach `m6` through `A8`'s place on this core (`A6`): `(π_LPT, τ_LPT, Tt5)`.
/// Rung 104's flow law against that opening, as `TwoSpoolCore::try_lp_choked` against a sonic throat.
pub(crate) fn try_lp_into_pipe(b: &TwoSpoolCore, gas: &Gas, tt45: f64, f45: f64, eta: f64, m6: f64) -> Result<(f64, f64, f64), Abort> {
    let resid = |x: f64| -> Result<f64, Abort> {
        let tt5 = tau_free(gas, tt45, f45, x, eta)?;
        Ok(b.w45(gas, x, tt45, f45, eta)? - b.a8 * flow_at(gas, f45, tt5, m6) * x / powp(tt5 / tt45, 0.5))
    };
    let (lo, hi) = (0.02, 0.9995);
    let x = illinois_from(resid, b.lp_capacity.xd, 0.02, lo, hi, 0.0)
        .map_err(|e| if !e.0.contains(crate::turbine_law::NO_BRACKET) { e } else {
            Abort((if resid(hi).is_ok_and(|r| r > 0.0) { TOO_LITTLE_LEFT } else { TOO_MUCH_ASKED }).into())
        })?;
    let tt5 = tau_free(gas, tt45, f45, x, eta)?;
    Ok((x, tt5 / tt45, tt5))
}

/// How an inner loop comes down from a core pressure the fan cannot push its air out against. The pressure where the streams meet rides
/// the core's, and the loop starts from the design's, often far above where it settles: a refusal there says nothing about the answer.
/// So the loop backs off below it, and the refusal stands only when the pressures that do run all lead back up to it.
#[derive(Default)]
pub(crate) struct Backing { lowest_dry: Option<f64>, ran: f64 }

impl Backing {
    /// Refused at `at`: where to look next, or the refusal itself.
    pub(crate) fn off(&mut self, at: f64, e: Abort) -> Result<f64, Abort> {
        if e.0 != FAN_NOZZLE_DRY { return Err(e) }
        self.lowest_dry = Some(at);
        if self.ran > 0.0 && self.ran < at { self.between() } else { Ok(0.9 * at) }
    }
    /// A pass that ran at `at` and leads to `to`: where to look instead, if that is a pressure already refused.
    pub(crate) fn short(&mut self, at: f64, to: f64) -> Result<Option<f64>, Abort> {
        self.ran = at;
        match self.lowest_dry { Some(d) if to >= d && at < d => self.between().map(Some), _ => Ok(None) }
    }
    fn between(&self) -> Result<f64, Abort> {
        let d = self.lowest_dry.expect("refused somewhere");
        if d - self.ran <= 1e-6 * d { return Err(Abort(FAN_NOZZLE_DRY.into())) }
        Ok(0.5 * (d + self.ran))
    }
}

/// Holds a core's LP turbine on the pipe's entry for the length of one inner solve, panics included.
pub(crate) struct Entering<'a>(&'a TwoSpoolCore);
impl<'a> Entering<'a> {
    pub(crate) fn at(b: &'a TwoSpoolCore, m6: f64) -> Self { b.steady_lp.set(SteadyLp::Lip { m6 }); Entering(b) }
}
impl Drop for Entering<'_> { fn drop(&mut self) { self.0.steady_lp.set(SteadyLp::Pin) } }

/// The two streams where they meet, kg/s, and the gas carrying station 5's mixture.
pub(crate) struct Arriving { pub gas: Gas, pub frozen_at: FlowState, pub s5: FlowState, pub s13: FlowState }

/// The exhaust's fixed hardware.
#[derive(Clone, Copy, Debug)]
pub struct Pipe {
    /// The design's knobs: `m_core` is where the search starts, `pi_bd` and `pi_mf` hold off design.
    pub mixer: Mixer,
    pub a6: f64,
    pub a16: f64,
    /// The one nozzle: its loss and its throat, m².
    pub pi_n: f64,
    pub a8: f64,
    /// The static pressure the streams meet at on the design, Pa.
    pub p_meet_d: f64,
}

/// What the search closed on: the mixed gas, and the way out (through the afterburner, where one is fitted).
pub(crate) struct Closed<T> { pub m6: f64, pub core: T, pub mixed: Mixed, pub out: Out }

impl Pipe {
    /// Off rung 115's own design run; `gas` carries its station 5's mixture.
    pub(crate) fn capture(gas: &Gas, d: &MixedRun, mx: &Mixer) -> Pipe {
        let (s5, x, e) = (d.result.core.station("5"), &d.detail, &d.result.core);
        let a6 = s5.mdot * powp(s5.tt, 0.5) / (s5.pt * flow_at(gas, s5.far, s5.tt, mx.m_core));
        let a8 = x.s6a.mdot / (e.p9 / (d.gas.r_t_at(x.s6a.far) * e.t9) * e.v9);
        Pipe { mixer: *mx, a6, a16: x.area_ratio * a6, pi_n: d.nozzle.pi_n, a8, p_meet_d: x.p_meet }
    }

    /// The afterburner on the design's mixed gas (rung 102's rules): its dry throat opened by the flame holders' loss, and gas already
    /// hotter than `Tt7` let by unheated, as on every two-shaft engine.
    pub(crate) fn fit(&self, d: &MixedRun, ab: Afterburner) -> Fitted {
        let f = Fitted::capture(&d.gas, &d.detail.s6a, self.a8, ab);
        Fitted { a8_dry: f.a8_dry, cold_passes: true, ..f }
    }

    /// The Mach number at which the nozzle passes what the pipe delivers. `core` runs the engine ahead of the pipe at a held
    /// `M6`; `from` is where to start looking and how far to step.
    pub(crate) fn close<T>(
        &self, behind: Option<&Behind>, p0: f64, from: (f64, f64), mut core: impl FnMut(f64) -> Result<(T, Arriving), Abort>,
    ) -> Result<Closed<T>, Abort> {
        let mut trial = |m6: f64| -> Result<(f64, Closed<T>), Abort> {
            let (core, a) = core(m6)?;
            let mixed = try_mix(&a.gas, &a.frozen_at, &a.s5, &a.s13, &Mixer { m_core: m6, ..self.mixer })?;
            let out = way_out(behind, self.pi_n, self.a8, &mixed.gas, &mixed.frozen_at, &mixed.detail.s6a, p0, false)?;
            Ok((out.passes / out.arrives - 1.0, Closed { m6, core, mixed, out }))
        };
        // A side is a number of size 1: the search only needs its sign.
        let mut met: Option<Abort> = None;
        let mut read = |m6: f64| -> Result<(f64, Option<Closed<T>>), Abort> {
            match trial(m6) {
                Ok((r, c)) => Ok((r, Some(c))),
                Err(e) => match side(&e) { Some(s) => { met = Some(e); Ok((s, None)) } None => Err(e) },
            }
        };
        let (lo, hi) = M6_RANGE;
        let (mut a, mut step) = (from.0.clamp(lo, hi), from.1);
        let (mut ra, mut ca) = read(a)?;
        let up = ra > 0.0;
        let (mut b, mut rb, mut cb);
        let mut short = 0;
        // OUTWARD to a change of sign; `above` is the trial before `a` on the way down. A trial the solver cannot follow (not a side) is
        // stepped towards more slowly.
        let mut above: Option<(f64, f64)> = None;
        loop {
            if ra.abs() <= STILL && ca.is_some() { return finish(ra, ca.expect("a trial that ran")) }
            let to = if up { (a + step).min(hi) } else { (a - step).max(lo) };
            match read(to) {
                Ok((r, c)) => {
                    if (r > 0.0) != up || r == 0.0 { (b, rb, cb) = (to, r, c); break }
                    // Going down the residual must climb. Where it falls again with no root passed, its top is between.
                    if !up && r < ra {
                        match self.top(&mut read, to, above.map_or((a + 2.0 * step).min(hi), |x| x.0))? {
                            Some((x, rx, cx, over)) => {
                                (b, rb, cb) = (x, rx, cx);
                                a = over;
                                (ra, ca) = read(a)?;
                                break;
                            }
                            None => return Err(Abort(NO_WAY_OUT.into())),
                        }
                    }
                    // Climbing still, but at under half its slope: the step may have passed over the top, and the running point with it
                    // (rung 117: met within 4 K of idle, where the stretch above zero is narrower than a step). Not there: go on down.
                    if let (false, Some((x, rx)), true, true) = (up, above, ca.is_some(), c.is_some()) {
                        if (r - ra) / (a - to) < 0.5 * (ra - rx) / (x - a) {
                            if let Ok(Some((x, rx, cx, over))) = self.top(&mut read, to, x) {
                                (b, rb, cb) = (x, rx, cx);
                                a = over;
                                (ra, ca) = read(a)?;
                                break;
                            }
                        }
                    }
                    if to == lo || to == hi { return Err(met.map_or_else(|| Abort(NO_WAY_OUT.into()), words)) }
                    // Down towards a top that may stand only just above zero: by the line through the last two, a little past its root.
                    step = if up { 2.0 * step } else if ca.is_some() && c.is_some() {
                        (1.3 * r / (ra - r) * (to - a)).abs().clamp(0.004, 0.05)
                    } else { (2.0 * step).min(0.05) };
                    above = Some((a, ra));
                    (a, ra, ca) = (to, r, c);
                }
                Err(e) => { short += 1; step *= 0.25; if short > 8 { return Err(e) } }
            }
        }
        // INWARD: false position (Illinois) between two trials that ran, a halving where one is only a side.
        let (mut best, mut best_r) = (None, f64::INFINITY);
        for _ in 0..100 {
            for (r, c) in [(ra, &mut ca), (rb, &mut cb)] {
                if c.is_some() && r.abs() < best_r { (best, best_r) = (c.take(), r.abs()) }
            }
            // Closing on the edge of a refusal, not on a root: near enough to name it.
            let edge = (b - a).abs() <= 1e-9 && best_r > 1e-3;
            if best_r <= STILL || edge || (b - a).abs() <= 1e-14 { break }
            let numbers = ra.abs() != 1.0 && rb.abs() != 1.0;
            let c = if numbers { (a * rb - b * ra) / (rb - ra) } else { 0.5 * (a + b) };
            let c = if (c - a) * (c - b) < 0.0 { c } else { 0.5 * (a + b) };
            let (rc, cc) = read(c)?;
            // At the inner loops' floor the readings stop falling: that is the root.
            let floor = best_r <= CLOSED && rc.abs() >= 0.5 * best_r;
            if (rc > 0.0) != (rb > 0.0) { (a, ra, ca) = (b, rb, cb.take()) } else if numbers { ra *= 0.5 }
            (b, rb, cb) = (c, rc, cc);
            if floor { break }
        }
        match best {
            Some(c) if best_r <= CLOSED => finish(best_r, c),
            // Between two trials that ran there is a root: the engine ahead of the pipe was not solved closely enough to show it.
            _ if ra.abs() != 1.0 && rb.abs() != 1.0 => Err(Abort(format!("rung-116: the mixer's entry {UNSETTLED} ({best_r:.1e})"))),
            // The sign changed across a refusal, not through zero: that edge is the reason.
            _ => Err(met.map_or_else(|| Abort(NO_WAY_OUT.into()), words)),
        }
    }
}

/// A trial that ran, or `None` for one a refusal only put on a side.
type Read<T> = (f64, Option<Closed<T>>);

impl Pipe {
    /// Near idle "passes less arrives" has a top: an engine at a slower entry than it holds chokes itself down, and there the nozzle passes
    /// less again. The running point is on the top's faster side; as the throttle falls the top sinks, and below zero there is none. A trial
    /// above zero on `[l, h]`, with one below zero at a faster entry; `None` where the top itself is below.
    #[allow(clippy::type_complexity)]
    fn top<T>(&self, read: &mut impl FnMut(f64) -> Result<Read<T>, Abort>, mut l: f64, mut h: f64)
        -> Result<Option<(f64, f64, Option<Closed<T>>, f64)>, Abort> {
        const G: f64 = 0.618_033_988_749_895;
        let mut failed = None;
        let mut at = |x: f64| read(x).unwrap_or_else(|e| { failed = Some(e); (-1.0, None) });
        let (mut x, mut y) = (h - G * (h - l), l + G * (h - l));
        let (mut rx, mut ry) = (at(x), at(y));
        while h - l > 1e-5 {
            // The faster one first: its neighbour above is the bracket's other end.
            if ry.0 > 0.0 { return Ok(Some((y, ry.0, ry.1, h))) }
            if rx.0 > 0.0 { return Ok(Some((x, rx.0, rx.1, y))) }
            if rx.0 > ry.0 {
                h = y;
                (y, ry) = (x, rx);
                x = h - G * (h - l);
                rx = at(x);
            } else {
                l = x;
                (x, rx) = (y, ry);
                y = l + G * (h - l);
                ry = at(y);
            }
        }
        // A top among trials that ran is a top, whatever the solver could not follow further down.
        if rx.1.is_some() || ry.1.is_some() { return Ok(None) }
        match failed { Some(e) => Err(e), None => Ok(None) }
    }
}

fn finish<T>(r: f64, c: Closed<T>) -> Result<Closed<T>, Abort> {
    assert!(r.abs() <= CLOSED, "rung-116: the nozzle does not pass what the pipe delivers ({r:.1e})");
    Ok(c)
}

/// `gas` holding the mixture frozen at `at` (only the equilibrium gas has one to hold).
pub(crate) fn carrying(gas: &Gas, at: &FlowState) -> Result<Gas, Abort> {
    let g = gas.clone();
    if g.is_equilibrium() { g.try_freeze_equilibrium(at.far, at.tt, at.pt)?; }
    Ok(g)
}

/// Which side of the answer a refused trial lies on, as the sign of "passes less arrives". `None`: a failure, not a refusal.
fn side(e: &Abort) -> Option<f64> {
    let m = &e.0;
    if m == TOO_LITTLE_LEFT || m == FAN_NOZZLE_DRY { return Some(1.0) }
    if [TOO_FAST, MIXER_CHOKES, TOO_MUCH_ASKED].contains(&m.as_str()) { return Some(-1.0) }
    crate::cooled_afterburner::side(e)
}

/// The edge a search ended on, about the throttle and the flight.
fn words(e: Abort) -> Abort {
    let m = e.0.as_str();
    if m == TOO_FAST { return Abort(AIR_AT_SOUND.into()) }
    if m == FAN_NOZZLE_DRY || m == TOO_LITTLE_LEFT { return Abort(NOTHING_LEFT.into()) }
    if m == MIXER_CHOKES || m == TOO_MUCH_ASKED || m.starts_with("nozzle back-pressure") || m == NO_MIXED_PRESSURE { return Abort(NO_WAY_OUT.into()) }
    e
}

/// Rung 111's edge rule (its anchor § 1 D7): where a solve stops settling, the throttle is stepped down, and the first refusal that names
/// a physical reason is the reason. A step that runs ends the search: the solver's own words stand.
pub(crate) fn name_the_edge(tt4: f64, e: Abort, mut try_at: impl FnMut(f64) -> Result<(), Abort>) -> Abort {
    let unsettled = |e: &Abort| ["did not settle", "did not converge"].iter().any(|w| e.0.contains(w));
    if !unsettled(&e) { return e }
    for k in [1.0, 3.0, 8.0, 20.0, EDGE_STEPS as f64] {
        match try_at(tt4 - k) {
            Ok(()) => return e,
            Err(x) if unsettled(&x) => continue,
            Err(x) => return Abort(format!("{} [{EDGE_TAG} the engine stops for this reason {k} K below this throttle; at {tt4:.0} K itself \
                                            the solve stopped settling, at the edge of running]", x.0)),
        }
    }
    e
}

/// Is this one of the rung's own refusals?
pub fn is_refusal(e: &Abort) -> bool { [AIR_AT_SOUND, NO_WAY_OUT, NOTHING_LEFT].iter().any(|w| e.0.starts_with(w)) }

/// A flown point: rung 111's, with one jet, and what happened in the pipe.
#[derive(Clone, Debug)]
pub struct MixedPoint {
    /// Stations 0 2 25 3 4 45 5 6A (7) 9; no fan jet; `performance` per TOTAL air.
    pub point: FlownPoint,
    pub s13: FlowState,
    pub detail: MixDetail,
    /// The jet's gas (its own mixture frozen on the equilibrium gas, which a clone would lose: shared).
    pub gas: Rc<Gas>,
    /// The afterburner's two stations, where one is fitted; the throat over its dry size.
    pub burnt: Option<Burnt>,
    pub throat: f64,
}

impl MixedPoint {
    /// `pt16/pt5`.
    pub fn pressure_ratio(&self) -> f64 { self.detail.s16.pt / self.point.station("5").pt }

    /// This dry point with its afterburner lit, through the throat that lets the hot gas out with nothing ahead of it moved.
    fn relit(&self, pipe: &Pipe, fit: &Fitted, fl: &FlightCondition) -> Result<MixedPoint, Abort> {
        let (b, o) = fit.matched(pipe.pi_n, &self.gas, self.burnt.as_ref().expect("fitted"), fl.p0)?;
        let (e, d) = (o.exit, &self.point);
        let mut stations: Vec<_> = d.stations.iter().filter(|(l, _)| *l != "9").copied().collect();
        stations.push(("7", o.burnt.expect("lit").s7));
        stations.push(("9", e.state));
        let performance = try_score_total_or_static(&self.gas, &stations, e.state.far, d.v0, e.t9, e.v9, e.p9, fl.p0, self.gas.hpr())?;
        let thrust = d.mdot_total() * performance.specific_thrust;
        let point = FlownPoint { stations, performance, thrust, core_thrust: thrust / d.mdot_core, core_exit: e, ..d.clone() };
        Ok(MixedPoint { point, burnt: o.burnt, throat: b.a8 / fit.a8_dry, ..self.clone() })
    }
}

/// The two openings a mixed engine's core captured from its own run must be the pipe's; then it takes the pipe's own two, and no
/// shortcut that reads a sonic throat. (The perfect gas's published constants are rounded, `cp ≠ γR/(γ−1)`, so there a nozzle's velocity
/// and a mixer's differ by one fixed factor.)
pub(crate) fn fit_core(b: &mut TwoSpoolCore, pipe: &Pipe) {
    let tol = if b.gas().cold_is_cpg() { 1e-3 } else { 1e-7 };
    let (x, y) = (b.a8 / pipe.a6 - 1.0, b.fan.expect("a fan").a18 / pipe.a16 - 1.0);
    assert!(x.abs() < tol && y.abs() < tol, "rung-116: the split engine's openings are not the mixer's ({x:.1e}, {y:.1e})");
    b.a8 = pipe.a6;
    b.fan.as_mut().expect("a fan").a18 = pipe.a16;
    b.law_shortcut.set(false);
    b.fast_joint.set(true);
}

/// The fixed mixed engine, uncooled.
pub struct FlownMixed {
    pub ft: FlownTurbofan,
    pub pipe: Pipe,
    pub design: MixedRun,
    pub fit: Option<Fitted>,
}

impl FlownMixed {
    /// Rung 115's design at `fl`, `mdot` kg/s of core air, its hardware frozen and put on two charts.
    pub fn try_new(tf: &Turbofan, mx: &Mixer, fl: &FlightCondition, mdot: f64, fan: ComponentMap, hp: ComponentMap) -> Result<Self, Abort> {
        assert!(matches!(tf.engine.components.last(), Some((_, Component::Nozzle(n))) if n.convergent),
                "rung-116: a fixed engine is flown on its convergent nozzle");
        let core = tf.core_to_4(fl, mdot);
        let design = try_mixed(tf, &core, tf.fan, mx)?;
        let at = |l: &str| *design.result.core.station(l);
        let c = split_stations(tf, [at("2"), at("3"), at("4"), at("5")], Some(design.s13));
        let pipe = Pipe::capture(&carrying(&tf.engine.gas, &at("4"))?, &design, mx);
        let mut ft = FlownTurbofan::with_lip(&tf.engine.gas, c, fl, mdot, fan, hp, design.detail.p_meet, mx.pi_bd);
        fit_core(&mut ft.map_core_mut().expect("two shafts").base, &pipe);
        Ok(FlownMixed { ft, pipe, design, fit: None })
    }

    /// The same engine with an afterburner behind the mixer.
    pub fn with_afterburner(mut self, ab: Afterburner) -> Self {
        self.fit = Some(self.pipe.fit(&self.design, ab));
        self
    }

    fn core(&self) -> &TwoSpoolMapCore { self.ft.map_core().expect("two shafts") }

    /// The engine ahead of the pipe at a held `M6`: rung 111's joint loop, then its stations.
    fn ahead(&self, fl: &FlightCondition, tt4: f64, m6: f64, from: &mut Option<(f64, f64)>) -> Result<(Ahead, Arriving), Abort> {
        let (core, b) = (self.core(), &self.core().base);
        let _held = Entering::at(b, m6);
        let j = try_joint(core, fl, tt4, *from)?;
        let (c, sp) = (j.c, j.split.expect("a fan"));
        if !(c.c.pi_lpc > 1.0 && c.c.pi_hpc > 1.0) {
            return Err(Abort(format!("rung-116: the mixed engine's compressors have no work at Tt4={tt4:.0}")));
        }
        *from = Some((j.f, j.pt4));
        let owned = b.try_working_gas(j.f, tt4, j.pt4)?;
        let gas = owned.as_ref().unwrap_or(b.gas());
        let mdot = c.c.a4 * j.pt4 * crate::components::try_choked_mfp(gas, tt4, j.f)? / powp(tt4, 0.5) / (1.0 + j.f);
        let (r, _) = b.try_rebuild_core(fl, j.pi_d, c.c.pi_lpc, c.c.pi_hpc, tt4, mdot, c.eta_lpc, c.eta_hpc, c.eta_hpt, c.eta_lpt,
                                        sp.alpha, Some(sp.eta_f))?;
        let s13 = r.s13.expect("a fan");
        let arriving = Arriving { gas: r.gas, frozen_at: r.s4, s5: r.s5, s13 };
        let stations = vec![("0", r.state0), ("2", r.s2), ("25", r.s25), ("3", r.s3), ("4", r.s4), ("45", r.s45), ("5", r.s5)];
        Ok((Ahead { stations, v0: r.v0, mdot, alpha: sp.alpha, s13, pi: [c.c.pi_hpc, c.c.pi_lpc], nu: [c.nh, c.nl], n: [c.n_h, c.n_l],
                    phi: [c.phi_h, c.phi_l] }, arriving))
    }

    fn solve(&self, fl: &FlightCondition, tt4: f64, behind: Option<&Behind>, from: (f64, f64)) -> Result<MixedPoint, Abort> {
        let mut near = None;
        let x = self.pipe.close(behind, fl.p0, from, |m6| self.ahead(fl, tt4, m6, &mut near))?;
        try_point(&self.ft, &self.pipe, x, fl, tt4, behind)
    }

    /// The steady point. With an afterburner fitted: unlit, its dry throat.
    pub fn try_point(&self, fl: &FlightCondition, tt4: f64) -> Result<MixedPoint, Abort> {
        let dry = self.fit.map(|f| f.dry());
        let at = |t: f64| self.solve(fl, t, dry.as_ref(), (self.pipe.mixer.m_core, 0.02));
        at(tt4).map_err(|e| name_the_edge(tt4, e, |t| at(t).map(|_| ())))
    }

    /// The point with the afterburner lit, its throat as `throat` says, and the DRY engine beside it.
    pub fn try_lit(&self, fl: &FlightCondition, tt4: f64, throat: Throat) -> Result<(MixedPoint, MixedPoint), Abort> {
        let fit = self.fit.as_ref().expect("an afterburner is fitted");
        let dry = self.try_point(fl, tt4)?;
        let lit = light(&self.pipe, fit, &dry, fl, throat, |b, from| self.solve(fl, tt4, Some(b), from))?;
        Ok((lit, dry))
    }

    /// Both stall margins at a point (rung 111's reading, on the same charts).
    pub fn stall(&self, p: &MixedPoint) -> FlownStall { self.ft.stall_of(p.point.clone()) }

    /// "What the nozzle passes over what arrives, less one" at a held `M6`.
    pub fn trial(&self, fl: &FlightCondition, tt4: f64, m6: f64) -> Result<f64, Abort> {
        let dry = self.fit.map(|f| f.dry());
        let (_, a) = self.ahead(fl, tt4, m6, &mut None)?;
        let x = try_mix(&a.gas, &a.frozen_at, &a.s5, &a.s13, &Mixer { m_core: m6, ..self.pipe.mixer })?;
        let o = way_out(dry.as_ref(), self.pipe.pi_n, self.pipe.a8, &x.gas, &x.frozen_at, &x.detail.s6a, fl.p0, false)?;
        Ok(o.passes / o.arrives - 1.0)
    }

    /// The residual at each `M6` (gate 5's scan): the number, or which side a refusal put it on.
    pub fn scan(&self, fl: &FlightCondition, tt4: f64, m6: &[f64]) -> Vec<Result<f64, f64>> {
        m6.iter().map(|&m| self.trial(fl, tt4, m).map_err(|e| side(&e).unwrap_or(f64::NAN))).collect()
    }
}

/// The lit engine from its dry point (D6). *Match*: the dry pipe's own gas, lit, through the throat that needs: nothing ahead of the
/// duct can move. *Held*: `solve` with the throat at `s`; where that is too far to find in one go, the throat walks there from the
/// matched one, each point starting the next.
pub(crate) fn light(
    pipe: &Pipe, fit: &Fitted, dry: &MixedPoint, fl: &FlightCondition, throat: Throat,
    mut solve: impl FnMut(&Behind, (f64, f64)) -> Result<MixedPoint, Abort>,
) -> Result<MixedPoint, Abort> {
    let at_dry = dry.burnt.as_ref().expect("fitted");
    let named = |e: Abort| fit.name(e, &dry.gas, at_dry);
    let s = match throat {
        Throat::Match => return dry.relit(pipe, fit, fl).map_err(named),
        Throat::Held(s) => s,
    };
    let mut why = match solve(&fit.at(AbMode::Lit, s), (dry.detail.m_core, 0.02)) { Ok(p) => return Ok(p), Err(e) => e };
    let Ok(lit) = dry.relit(pipe, fit, fl) else { return Err(named(why)) };
    let (mut at, mut m6) = (lit.throat, lit.detail.m_core);
    let mut step = 0.5 * (s - at);
    let least = step.abs() / 32.0;
    while step.abs() >= least && least > 0.0 {
        let to = if (s - at).abs() <= step.abs() { s } else { at + step };
        match solve(&fit.at(AbMode::Lit, to), (m6, 0.005)) {
            Ok(p) if to == s => return Ok(p),
            Ok(p) => (at, m6) = (to, p.detail.m_core),
            Err(e) => (why, step) = (e, 0.5 * step),
        }
    }
    Err(if s < lit.throat && is_refusal(&why) { too_small(&fit.at(AbMode::Lit, s)) } else { named(why) })
}

/// What the engine ahead of the pipe was doing. Pairs are `[HP, LP]`.
pub(crate) struct Ahead {
    pub stations: Vec<(&'static str, FlowState)>,
    pub v0: f64,
    pub mdot: f64,
    pub alpha: f64,
    pub s13: FlowState,
    pub pi: [f64; 2],
    pub nu: [f64; 2],
    pub n: [f64; 2],
    pub phi: [f64; 2],
}

/// The closed search as a flown point: the pipe's own areas checked, idle judged on the one jet, the score.
pub(crate) fn try_point(ft: &FlownTurbofan, pipe: &Pipe, x: Closed<Ahead>, fl: &FlightCondition, tt4: f64, behind: Option<&Behind>)
    -> Result<MixedPoint, Abort> {
    let Closed { m6, core: a, mixed, out: Out { exit, burnt, .. } } = x;
    let (d, gas) = (mixed.detail, mixed.gas);
    // The mixer was asked only for its laws: the areas its streams needed must be the engine's own.
    let area = |s: &FlowState, t: f64, p: f64, v: f64, r: f64| s.mdot * r * t / (p * v);
    let t16 = gas.t_from_pr_c(gas.pr_c(d.s16.tt) * (d.p_meet / d.s16.pt));
    let v16 = powp(2.0 * (gas.h_c(d.s16.tt) - gas.h_c(t16)), 0.5);
    let a16 = area(&d.s16, t16, d.p_meet, v16, gas.r_c());
    assert!((a16 / pipe.a16 - 1.0).abs() <= 1e-6 && (d.area_ratio * pipe.a6 / pipe.a16 - 1.0).abs() <= 1e-6,
            "rung-116: the streams do not fit the pipe at M6 {m6:.4} ({:.1e}, {:.1e})", a16 / pipe.a16 - 1.0,
            d.area_ratio * pipe.a6 / pipe.a16 - 1.0);

    let far = exit.state.far;
    let air = a.mdot * (1.0 + a.alpha);
    let push = (1.0 + far) * (exit.v9 + gas.r_t_at(far) * exit.t9 * (1.0 - fl.p0 / exit.p9) / exit.v9) - a.v0;
    if !(push > 0.0) { return Err(below_idle(tt4, push)) }
    let mut stations = a.stations;
    stations.push(("6A", d.s6a));
    if let (Some(b), Some(Behind { mode: AbMode::Lit, .. })) = (&burnt, behind) { stations.push(("7", b.s7)) }
    stations.push(("9", exit.state));
    let performance = try_score_total_or_static(&gas, &stations, far, a.v0, exit.t9, exit.v9, exit.p9, fl.p0, gas.hpr())?;
    let tt_at = |l: &str| stations.iter().find(|(n, _)| *n == l).map(|(_, s)| s.tt).expect("station");
    let (n_fan, n_hp) = ft.d8_speeds(tt_at("2"), tt_at("25"), a.pi[1], a.pi[0]);
    let thrust = air * performance.specific_thrust;
    let point = FlownPoint {
        tt4, m0: fl.m0, alpha: a.alpha, pi_f: a.pi[1], pi_hpc: a.pi[0], stations, fan: None, performance, thrust,
        mdot_core: a.mdot, v0: a.v0, core_thrust: thrust / a.mdot, core_exit: exit, n_fan, n_hp,
        n_fan_map: a.nu[1], n_hp_map: a.nu[0], n_fan_corr: a.n[1], phi_fan: a.phi[1], n_hp_corr: a.n[0], phi_hp: a.phi[0],
    };
    let point = ft.on_charts(point)?;
    Ok(MixedPoint { point, s13: a.s13, detail: d, gas: Rc::new(gas), burnt, throat: behind.map_or(1.0, |b| b.a8 / b.fit.a8_dry) })
}
