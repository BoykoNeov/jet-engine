//! RUNG 117 — THE MIXED EXHAUST SLAMMED: rung 114's march with rung 116's pipe behind it.
//!
//! Spec `docs/rung117-spec.md`, anchor `docs/plans/rung117-anchor-mixed-slam.md`. There is no march here: rungs 40, 43 and 112's run as
//! they are. What a mixer adds to an instant is one search, on the static pressure `p6` the two streams meet at:
//!
//! ```text
//! core, fan     rung 114's closure, the fan blowing through A16 into p6      a duct cannot tell a room from a mixer
//! LP turbine    W45(x) = A6·ρV(pt5 → p6)                                     the core's gas leaves into the same room; M6 an OUTPUT
//! the pipe      rung 115's mixer at that M6                                  mass, momentum, energy
//! the nozzle    what A8 passes = what arrives                                closes p6
//! ```
//!
//! At a held `p6` nothing is circular: the engine ahead of the pipe is rung 114's with both its nozzles blowing into a room
//! ([`SteadyLp::Room`]). A higher `p6` holds the bypass air back, slows the core's gas and pushes harder on the throat, so "passes over
//! arrives" rises through one root ([`Exhaust::meet`]).
//!
//! With two nozzles the core holds no [`Exhaust`] and none of this is entered.

use std::cell::Cell;

use crate::afterburner::static_at_mach;
use crate::cooled_afterburner::way_out;
use crate::engine::FlightCondition;
use crate::fan_transient::FAN_CANNOT_BLOW;
use crate::flown_mixed::{fit_core, Arriving, FlownMixed, Pipe};
use crate::fuel_transient::FuelTransientCore;
use crate::gas::{powp, Abort, FlowState, Gas};
use crate::mixer::{try_mix, Mixer, MIXER_CHOKES, NO_MIXED_PRESSURE, PUSHED_BACK, TOO_FAST};
use crate::steady_unchoked::SteadyLp;
use crate::turbine_law::{illinois_from, tau_free};
use crate::two_spool::{IdleRule, TwoSpoolCore};
use crate::two_spool_transient::{Instant2, TwoSpoolTransientCore};
use crate::matcher::Branch;

/// How far "passes over arrives" may sit from one at an answer.
const CLOSED: f64 = 1e-9;
/// Where the search stops: below the inner loops' own scatter there is nothing to find.
const STILL: f64 = 1e-11;

/// The turbine's gas cannot get into the pipe: the pressure there is as high as its own.
pub(crate) const ROOM_FULL: &str = "rung-117: the core's gas cannot get into the mixer against the pressure there";
/// The core's gas would enter the pipe faster than sound.
const CORE_AT_SOUND: &str = "rung-117: the core's gas would enter the mixer faster than sound";

/// How a refusal of the pipe's starts, mid-run (a stop kind of its own on the page).
pub const STOPS: &str = "rung-117: the two streams can no longer meet: ";
pub const PUSHED_OUT: &str = "the pressure where they meet is more than the fan makes at this shaft speed, so the bypass air is driven back up its duct.";
pub const AIR_FAST: &str = "the bypass air arrives with so much more pressure than the core's gas that it would enter the mixer faster than sound.";
pub const PIPE_CHOKED: &str = "the pipe is too small for what arrives: the gas would reach the speed of sound inside it.";
pub const NO_PUSH: &str = "the mixed gas has no pressure left to leave the nozzle with.";

/// The fan is past the end of its chart: the only split left stands on the edge where its work ends, and does not fill its own duct.
pub const WINDMILLS: &str = "rung-117: at this shaft speed the fan is past the end of its chart: it makes no pressure, and the outside air \
                             blows through it.";

/// What the pipe was doing at one instant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PipeAt {
    /// The static pressure both streams meet at, Pa.
    pub p_meet: f64,
    /// `pt16/pt5`.
    pub pressure_ratio: f64,
    /// Mach numbers: the core's gas and the bypass air at the lip, the mixed gas behind.
    pub m6: f64,
    pub m16: f64,
    pub m6a: f64,
    pub s6a: FlowState,
    /// The one nozzle's exit Mach number.
    pub m9: f64,
    pub choked: bool,
    /// The one jet's net push per kilogram of CORE air, N·s/kg.
    pub push: f64,
}

/// The exhaust of a slammed core, and where its last instant met (a start, never an answer).
pub struct Exhaust { pub pipe: Pipe, near: Cell<(f64, f64)>, trials: Cell<u64> }

/// Holds a core's two openings on the pressure `p` for the length of one trial, panics included.
pub(crate) struct Against<'a>(&'a TwoSpoolCore);
impl<'a> Against<'a> {
    pub(crate) fn at(b: &'a TwoSpoolCore, p: f64) -> Self { b.steady_lp.set(SteadyLp::Room { p }); Against(b) }
}
impl Drop for Against<'_> { fn drop(&mut self) { self.0.steady_lp.set(SteadyLp::Pin) } }

/// The hot section's `(T, V, M)` expanded from `(tt, pt)` to static `p`: [`static_at_mach`] read the other way.
fn entry(gas: &Gas, far: f64, tt: f64, pt: f64, p: f64) -> Result<(f64, f64, f64), Abort> {
    let t = gas.try_t_from_pr_t(gas.pr_t(tt, far) * (p / pt), far)?;
    let v = powp(2.0 * (gas.h_t(tt, far) - gas.h_t(t, far)).max(0.0), 0.5);
    Ok((t, v, v / powp(gas.gamma_t_at(t, far) * gas.r_t_at(far) * t, 0.5)))
}

/// The core gas's flow per area into a pipe at static `p`, held at its sonic value below the sonic pressure (as
/// [`crate::mixer::bypass_flux`] on the other stream).
pub(crate) fn core_flux(gas: &Gas, far: f64, tt: f64, pt: f64, p: f64) -> Result<f64, Abort> {
    if !(pt > p) { return Ok(0.0) }
    // The sonic pressure is near 0.54 of the total on burnt gas: above 0.6 it need not be asked for.
    let p = if p > 0.6 * pt { p } else { p.max(static_at_mach(gas, far, tt, pt, 1.0).1) };
    let (t, v, _) = entry(gas, far, tt, pt, p)?;
    Ok(p / (gas.r_t_at(far) * t) * v)
}

/// The LP turbine whose gas leaves through the pipe's entry (`A8`'s place on this core) into static `p`: `(π_LPT, τ_LPT, Tt5)`.
pub(crate) fn try_lp_into_room(b: &TwoSpoolCore, gas: &Gas, tt45: f64, f45: f64, eta: f64, pt45: f64, p: f64)
    -> Result<(f64, f64, f64), Abort> {
    let (lo, hi) = (f64::max(0.02, p / pt45), 0.9995);
    if !(lo < hi) { return Err(Abort(ROOM_FULL.into())) }
    // Falls as the turbine expands less: its vane passes less, and more pressure is left to push the gas out.
    let resid = |x: f64| -> Result<f64, Abort> {
        let tt5 = tau_free(gas, tt45, f45, x, eta)?;
        Ok(b.w45(gas, x, tt45, f45, eta)? * pt45 / powp(tt45, 0.5) - b.a8 * core_flux(gas, f45, tt5, x * pt45, p)?)
    };
    let x = illinois_from(resid, b.lp_capacity.xd, 0.02, lo, hi, 0.0)
        .map_err(|e| if e.0.contains(crate::turbine_law::NO_BRACKET) { Abort(ROOM_FULL.into()) } else { e })?;
    let tt5 = tau_free(gas, tt45, f45, x, eta)?;
    Ok((x, tt5 / tt45, tt5))
}

/// Nothing gets into the pipe (the last: rung 112's cooled turbines, no work small enough).
fn too_high(m: &str) -> bool { [FAN_CANNOT_BLOW, ROOM_FULL, PUSHED_BACK].contains(&m) || m.starts_with(crate::flown_two_cooling::NO_WAY_OUT) }

/// Which side of the answer a refused trial lies on, as the sign of "passes less arrives" (it RISES with `p6`): nothing gets into the
/// pipe, `p6` too high; something is too fast, the fan is asked for more air than its chart reaches or no pressure is left, too low. `None`: a failure of the engine's own.
fn side(e: &Abort) -> Option<f64> {
    let m = e.0.as_str();
    if too_high(m) { return Some(1.0) }
    if [TOO_FAST, MIXER_CHOKES, CORE_AT_SOUND].contains(&m) || m.starts_with("nozzle back-pressure") || m == NO_MIXED_PRESSURE
        || m == WINDMILLS {
        return Some(-1.0);
    }
    None
}

/// The edge a search ended on, in words.
fn words(e: &Abort) -> Abort {
    let m = e.0.as_str();
    if m == WINDMILLS { return e.clone() }
    let why = if too_high(m) { PUSHED_OUT } else if m == TOO_FAST { AIR_FAST }
              else if m == MIXER_CHOKES || m == CORE_AT_SOUND { PIPE_CHOKED } else { NO_PUSH };
    Abort(format!("{STOPS}{why}"))
}

type Read<T> = (f64, Option<(T, PipeAt)>);

impl Exhaust {
    pub fn new(pipe: Pipe) -> Self { Exhaust { pipe, near: Cell::new((f64::NAN, f64::NAN)), trials: Cell::new(0) } }

    /// Forget where the last instant met: the next search starts cold.
    pub fn forget(&self) { self.near.set((f64::NAN, f64::NAN)) }
    /// Trials so far.
    pub fn trials(&self) -> u64 { self.trials.get() }

    /// The pipe and the nozzle at a trial `p6`: "passes over arrives, less one", and the reading.
    fn behind(&self, p: f64, a: &Arriving, p0: f64, v0: f64) -> Result<(f64, PipeAt), Abort> {
        let (s5, s13) = (&a.s5, &a.s13);
        if !(s13.mdot > 0.0) { return Err(Abort(FAN_CANNOT_BLOW.into())) }
        if !(s5.pt > p) { return Err(Abort(ROOM_FULL.into())) }
        let m6 = entry(&a.gas, s5.far, s5.tt, s5.pt, p)?.2;
        if !(m6 < 1.0) { return Err(Abort(CORE_AT_SOUND.into())) }
        let x = try_mix(&a.gas, &a.frozen_at, s5, s13, &Mixer { m_core: m6, ..self.pipe.mixer })?;
        assert!((x.detail.p_meet / p - 1.0).abs() <= 1e-9, "rung-117: the mixer meets at another pressure than the one held");
        let (d, s6a) = (&x.detail, x.detail.s6a);
        // The two streams must fill the two openings they are given (the perfect gas's rounded `cp` moves this by a few 1e-4). A stream
        // almost at rest shows the solver's rounding: its flow goes as the root of a pressure step, so the area's error grows as 1/M².
        let room = 1e-3 + 1e-9 / (d.m_bypass * d.m_bypass);
        if !((d.area_ratio * self.pipe.a6 / self.pipe.a16 - 1.0).abs() <= room) { return Err(Abort(WINDMILLS.into())) }
        let o = way_out(None, self.pipe.pi_n, self.pipe.a8, &x.gas, &x.frozen_at, &s6a, p0, false)?;
        let (e, far) = (o.exit, s6a.far);
        let per_air = (1.0 + far) * (e.v9 + x.gas.r_t_at(far) * e.t9 * (1.0 - p0 / e.p9) / e.v9) - v0;
        let alpha = s13.mdot / (s5.mdot / (1.0 + s5.far));
        Ok((o.passes / o.arrives - 1.0,
            PipeAt { p_meet: p, pressure_ratio: d.s16.pt / s5.pt, m6, m16: d.m_bypass, m6a: d.m_mixed, s6a, m9: e.m9, choked: e.p9 > p0 + 1e-6,
                     push: (1.0 + alpha) * per_air }))
    }

    /// The pressure at which the nozzle passes what the engine delivers. `trial` runs the engine ahead of the pipe against a held
    /// pressure ([`Against`]); `cold` is where to look with no last instant to start from.
    pub(crate) fn meet<T>(&self, p0: f64, v0: f64, cold: f64, mut trial: impl FnMut(f64) -> Result<(T, Arriving), Abort>)
        -> Result<(T, PipeAt), Abort> {
        let mut at = |p: f64| -> Result<(f64, (T, PipeAt)), Abort> {
            self.trials.set(self.trials.get() + 1);
            let (t, a) = trial(p)?;
            self.behind(p, &a, p0, v0).map(|(r, x)| (r, (t, x)))
        };
        // A SECANT from the last instant's answer and slope; whatever does not land in a few steps is searched for.
        let (near, slope) = self.near.get();
        if near.is_finite() {
            let (mut x, mut k) = (near, slope);
            let mut last: Option<(f64, f64, (T, PipeAt))> = None;
            for _ in 0..12 {
                let (r, c) = match at(x) { Ok(v) => v, Err(e) if side(&e).is_some() => break, Err(e) => return Err(e) };
                if let Some((x1, r1, c1)) = last.take() {
                    // At the inner loops' floor the readings stop falling: that is the root.
                    if r1.abs() <= 0.1 * CLOSED && r.abs() >= 0.5 * r1.abs() { self.near.set((x1, k)); return Ok(c1) }
                    let new = (r - r1) / (x / x1 - 1.0);
                    if new > 0.0 && new.is_finite() { k = new }
                }
                if r.abs() <= STILL { self.near.set((x, k)); return Ok(c) }
                let step = -r / k;
                if !(step.abs() < 0.2) { break }
                last = Some((x, r, c));
                x *= 1.0 + step;
            }
        }
        let mut met: Option<Abort> = None;
        let mut read = |p: f64| -> Result<Read<T>, Abort> {
            match at(p) {
                Ok((r, c)) => Ok((r, Some(c))),
                Err(e) => match side(&e) { Some(s) => { met = Some(e); Ok((s, None)) } None => Err(e) },
            }
        };
        // OUTWARD to a change of sign. A trial the engine cannot follow (not a side) is stepped towards more slowly.
        let mut a = if near.is_finite() { near } else { cold };
        let (mut ra, mut ca) = read(a)?;
        let up = ra < 0.0;
        let (mut step, mut short) = (if near.is_finite() { 0.01 } else { 0.05 }, 0);
        let (mut b, mut rb, mut cb) = loop {
            let to = if up { a * (1.0 + step) } else { a / (1.0 + step) };
            match read(to) {
                Ok((r, c)) if (r < 0.0) != up => break (to, r, c),
                Ok((r, c)) => {
                    if !(1e-3 * cold..1e3 * cold).contains(&to) { return Err(met.as_ref().map_or_else(|| Abort(format!("{STOPS}{NO_PUSH}")), words)) }
                    (a, ra, ca) = (to, r, c);
                    step = f64::min(2.0 * step, 0.5);
                }
                Err(e) => { short += 1; step *= 0.25; if short > 8 { return Err(e) } }
            }
        };
        // INWARD: false position (Illinois) between two trials that ran, a halving where one is only a side.
        let mut best: Option<(T, PipeAt)> = None;
        let mut best_r = f64::INFINITY;
        let mut k = f64::NAN;
        for _ in 0..200 {
            for (r, c) in [(ra, &mut ca), (rb, &mut cb)] {
                if c.is_some() && r.abs() < best_r { (best, best_r) = (c.take(), r.abs()) }
            }
            let numbers = ra.abs() != 1.0 && rb.abs() != 1.0;
            if numbers { k = (rb - ra) / (b / a - 1.0) }
            if best_r <= STILL || (b / a - 1.0).abs() <= 1e-15 { break }
            // Closing on the edge of a refusal, not on a root: near enough to name it.
            if (b / a - 1.0).abs() <= 1e-10 && best_r > 1e-4 { break }
            let c = if numbers { (a * rb - b * ra) / (rb - ra) } else { 0.5 * (a + b) };
            let c = if (c - a) * (c - b) < 0.0 { c } else { 0.5 * (a + b) };
            let (rc, cc) = read(c)?;
            let floor = best_r <= 0.1 * CLOSED && rc.abs() >= 0.5 * best_r;
            if (rc > 0.0) != (rb > 0.0) { (a, ra, ca) = (b, rb, cb.take()) } else if numbers { ra *= 0.5 }
            (b, rb, cb) = (c, rc, cc);
            if floor { break }
        }
        match best {
            Some(c) if best_r <= CLOSED => { if k > 0.0 { self.near.set((c.1.p_meet, k)) } Ok(c) }
            _ => Err(met.as_ref().map_or_else(|| Abort(format!("rung-117: the mixer's pressure did not settle ({best_r:.1e})")), words)),
        }
    }
}

/// An open instant's two streams, kg/s.
pub(crate) fn arriving(t: &TwoSpoolTransientCore, i: &Instant2) -> Arriving {
    let c = &i.close;
    let x = c.fan.as_ref().expect("a mixed exhaust has a fan");
    let s13 = x.s13();
    let s4 = FlowState { tt: i.tt4, pt: c.pt4, mdot: c.mdot4, far: c.f };
    Arriving {
        gas: c.gas(&t.inner).clone(), frozen_at: s4, s13: FlowState { mdot: x.alpha * c.mdot_air, ..s13 },
        s5: FlowState { tt: i.tt5, pt: i.pi_lpt * i.pi_hpt * c.pt4, mdot: c.mdot_air * (1.0 + c.f), far: c.f },
    }
}

/// An instant whose streams meet in the pipe. `open` is the engine ahead of it, both openings against the pressure held on its core;
/// `inst` reads the instant inside whatever `open` returns.
pub(crate) fn try_met<T>(t: &TwoSpoolTransientCore, fl: &FlightCondition, inst: impl Fn(&mut T) -> &mut Instant2,
                         open: impl Fn() -> Result<T, Abort>) -> Result<T, Abort> {
    let b = &t.inner.base;
    let ex = b.exhaust.as_ref().expect("a mixed exhaust");
    let (_, pt2, v0) = t.inlet(fl);
    let (mut out, at) = ex.meet(fl.p0, v0, ex.cold(b, pt2), |p| {
        let _held = Against::at(b, p);
        let mut x = open()?;
        let a = arriving(t, inst(&mut x));
        Ok((x, a))
    })?;
    let i = inst(&mut out);
    (i.sp_thrust, i.m9) = (at.push, at.m9);
    i.branch = if at.choked { Branch::Choked } else { Branch::Subsonic };
    i.close.fan.as_mut().expect("a fan").pipe = Some(at);
    Ok(out)
}

impl Exhaust {
    /// Where a first search looks: the design's meeting pressure, carried by the pressure at the fan's face.
    pub(crate) fn cold(&self, b: &TwoSpoolCore, pt2: f64) -> f64 { self.pipe.p_meet_d * pt2 / b.reference.station("2").pt }

    /// "Passes over arrives, less one" at a held `p6` (the root census): the number, or the side a refusal put it on.
    pub fn scan(t: &TwoSpoolTransientCore, fl: &FlightCondition, nu: (f64, f64), tt4: f64, p6: &[f64]) -> Vec<Result<f64, f64>> {
        let b = &t.inner.base;
        let ex = b.exhaust.as_ref().expect("a mixed exhaust");
        let v0 = t.inlet(fl).2;
        p6.iter().map(|&p| {
            let r = { let _held = Against::at(b, p); t.try_instant_open(fl, nu.0, nu.1, tt4) };
            r.and_then(|i| ex.behind(p, &arriving(t, &i), fl.p0, v0)).map(|x| x.0).map_err(|e| side(&e).unwrap_or(f64::NAN))
        }).collect()
    }
}

/// The switches every slammed engine's core carries, and the pipe's own openings.
pub(crate) fn fit_plant(p: &mut FuelTransientCore, pipe: &Pipe) {
    let b = &mut p.inner.inner.base;
    b.below_choke.set(true);
    b.standing.set(true);
    b.idle_rule.set(IdleRule::Refuse);
    fit_core(b, pipe);
    b.exhaust = Some(Exhaust::new(*pipe));
}

impl FlownMixed {
    /// The slam's plant: rungs 40 and 43 on this engine's own hardware, its shafts `rho` apart.
    pub fn plant(&self, rho: f64) -> FuelTransientCore {
        let (c, core) = (self.ft.components, self.ft.map_core().expect("two shafts"));
        let lip = self.pipe.p_meet_d;
        let engine = c.engine(&self.ft.gas, lip).with_lip(lip);
        let mut p = crate::fan_transient::plant(engine, self.ft.flight_design, self.ft.mdot_design, core.map_lp(), core.map_hp(), rho);
        fit_plant(&mut p, &self.pipe);
        p
    }
}
