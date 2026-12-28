//! RUNG 112, part 10 — WHAT STANDS BEHIND A COOLED TURBINE: the nozzle alone, or rung 102's afterburner and then the nozzle.
//!
//! Anchor: `docs/plans/rung112-anchor-cooling-charged.md` § 19.1. The cooled flown engines ([`crate::flown_cooling`], one
//! shaft; [`crate::flown_two_cooling`], two) solve their turbines against one number: what the throat passes, less what
//! arrives. This module answers it. The duct, the burner and their refusals are [`crate::afterburner`]'s own.
//!
//! ```text
//! duct      Mach 6 from ṁ(1+f5)√Tt5/(A6·pt5)      every cooling stream has joined: the duct passes the whole gas
//! nozzle    ṁ(1+f7) = A8·ρ9·V9 behind pt7          one relation, choked or not
//! ```
//!
//! The gas arriving carries the LAST MIXER's mixture, not the burner's: it is `frozen_at`, never station 4.

use std::cell::RefCell;

use crate::afterburner::{afterburn, area_at_mach, is_refusal, m6_in_duct, AbDetail, AbMode, Afterburner, FlyAfterburner, REFUSED};
use crate::components::{Nozzle, NozzleExit};
use crate::gas::{Abort, FlowState, Gas};
use crate::spool::SpoolTransient;

/// The afterburner's hardware on a cooled design (D38): sized on the gas that design's turbine sends it.
#[derive(Clone, Copy, Debug)]
pub struct Fitted {
    pub ab: Afterburner,
    /// The burning zone's area, m², from the design's station 5 at the `M6` knob (∞ at 0).
    pub a6: f64,
    /// The dry throat, m²: the design's own over `π_fh`.
    pub a8_dry: f64,
    /// Gas arriving hotter than `Tt7`: rung 102's two-shaft engine lets it by unheated, its one-shaft engine refuses.
    pub(crate) cold_passes: bool,
}

/// The afterburner as it is set at one solve: burning or not, and the throat, m².
#[derive(Clone, Copy, Debug)]
pub struct Behind { pub fit: Fitted, pub mode: AbMode, pub a8: f64 }

/// What it did there: its own two stations, kg/s, and the condition station 5's mixture was frozen at.
#[derive(Clone, Copy, Debug)]
pub struct Burnt { pub s5: FlowState, pub s7: FlowState, pub detail: AbDetail, pub frozen_at: FlowState }

/// The way out of the engine at one turbine exit.
pub(crate) struct Out { pub exit: NozzleExit, pub burnt: Option<Burnt>, pub passes: f64, pub arrives: f64 }

impl Fitted {
    /// On the design's station 5 and its core throat `a8`.
    pub fn capture(gas: &Gas, s5: &FlowState, a8: f64, ab: Afterburner) -> Fitted {
        let a6 = if ab.m6 == 0.0 { f64::INFINITY } else { area_at_mach(gas, s5.far, s5.tt, s5.pt, s5.mdot, ab.m6) };
        Fitted { ab, a6, a8_dry: a8 / ab.pi_fh, cold_passes: false }
    }

    pub fn dry(&self) -> Behind { Behind { fit: *self, mode: AbMode::Unlit, a8: self.a8_dry } }

    pub fn at(&self, mode: AbMode, s: f64) -> Behind { Behind { fit: *self, mode, a8: s * self.a8_dry } }

    /// Rung 102's flown engine on the same hardware: what a state that takes no cooling air is.
    pub(crate) fn uncooled<'a>(&self, st: &'a SpoolTransient) -> FlyAfterburner<'a> {
        FlyAfterburner { st, ab: self.ab, a6: self.a6, a8_dry: self.a8_dry }
    }

    /// Station 5 → 7. `s5` in real kg/s, on the gas that carries its mixture.
    fn burn(&self, gas: &Gas, frozen_at: &FlowState, s5: &FlowState, mode: AbMode, name: bool)
        -> Result<(FlowState, AbDetail), Abort> {
        let mode = if self.cold_passes && s5.tt >= self.ab.tt7 { AbMode::Unlit } else { mode };
        let m6 = match mode {
            AbMode::Lit => m6_in_duct(gas, s5.far, s5.tt, s5.pt, s5.mdot, self.a6, self.ab.m6, name)?,
            AbMode::Unlit => self.ab.m6,
        };
        afterburn(gas, frozen_at, s5, s5.mdot / (1.0 + s5.far), &Afterburner { m6, ..self.ab }, mode, name)
    }

    /// The unlit duct's Mach number (no pressure hangs on it: read once, at the point).
    pub(crate) fn unlit_mach(&self, gas: &Gas, s5: &FlowState) -> Result<f64, Abort> {
        m6_in_duct(gas, s5.far, s5.tt, s5.pt, s5.mdot, self.a6, self.ab.m6, true)
    }

    /// The throat that lets the lit engine out with its turbine exit where the dry engine has it (*match*).
    pub(crate) fn matched(&self, pi_n: f64, gas: &Gas, dry: &Burnt, p0: f64) -> Result<(Behind, Out), Abort> {
        let o = way_out(Some(&self.at(AbMode::Lit, 1.0)), pi_n, f64::NAN, gas, &dry.frozen_at, &dry.s5, p0, true)?;
        let a8 = self.a8_dry * o.arrives / o.passes;
        Ok((Behind { fit: *self, mode: AbMode::Lit, a8 }, Out { passes: o.arrives, ..o }))
    }

    /// A bare refusal in words, at the turbine exit of this throttle's DRY engine, as rung 102 names its own.
    pub(crate) fn name(&self, e: Abort, gas: &Gas, dry: &Burnt) -> Abort {
        if !e.0.starts_with(REFUSED) { return e }
        let own = gas.clone();
        let named = (|| {
            let at = &dry.frozen_at;
            if own.is_equilibrium() { own.try_freeze_equilibrium(at.far, at.tt, at.pt)?; }
            self.burn(&own, at, &dry.s5, AbMode::Lit, true)
        })();
        match named { Err(w) if is_refusal(&w) => w, _ => crate::afterburner::refusal_words(&e, self.ab.tt7) }
    }
}

/// The gas `s5` (real kg/s) through what stands behind the turbine: [`Behind`], or the core's own nozzle on throat `a8`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn way_out(behind: Option<&Behind>, pi_n: f64, a8: f64, gas: &Gas, frozen_at: &FlowState, s5: &FlowState, p0: f64, name: bool)
    -> Result<Out, Abort> {
    let (s, a8, burnt) = match behind {
        None => (*s5, a8, None),
        Some(b) => {
            let (s7, detail) = b.fit.burn(gas, frozen_at, s5, b.mode, name)?;
            (s7, b.a8, Some(Burnt { s5: *s5, s7, detail, frozen_at: *frozen_at }))
        }
    };
    let exit = Nozzle::convergent(p0, pi_n).try_apply(&s, gas)?;
    let passes = a8 * exit.p9 / (gas.r_t_at(s.far) * exit.t9) * exit.v9;
    Ok(Out { exit, burnt, passes, arrives: s.mdot })
}

/// Which side of the root a refused trial lies on, as the sign of "passes less arrives" (it falls as the turbine works
/// harder): a gas that cannot get out, cannot get through the duct or has no oxygen left to reach `Tt7` has been worked too
/// hard; one hotter than `Tt7` not hard enough. `None`: not a refusal but a failure.
pub(crate) fn side(e: &Abort) -> Option<f64> {
    if e.0.starts_with("nozzle back-pressure") { return Some(-1.0) }
    if !is_refusal(e) { return None }
    Some(if e.0.contains("too cold") || e.0.contains("cannot cool") { 1.0 } else { -1.0 })
}

/// The last refusal a search met: what it says when it ends on the edge of one instead of a root.
#[derive(Default)]
pub(crate) struct Edge(RefCell<Option<Abort>>);

impl Edge {
    pub fn side(&self, e: Abort) -> Result<f64, Abort> {
        let Some(s) = side(&e) else { return Err(e) };
        if is_refusal(&e) { *self.0.borrow_mut() = Some(e) }
        Ok(s)
    }
    /// The refusal, or that the throat is too small.
    pub fn why(&self, b: &Behind) -> Abort { self.0.take().unwrap_or_else(|| too_small(b)) }
}

pub(crate) const NO_GETTING_OUT: &str = "the hot gas cannot get out";

/// A lit engine behind a throat that cannot pass its gas.
pub(crate) fn too_small(b: &Behind) -> Abort {
    let s = b.a8 / b.fit.a8_dry;
    Abort(match b.mode {
        AbMode::Lit => format!("rung-112: with the nozzle at {s:.2} times its dry size and the afterburner lit, {NO_GETTING_OUT} at this \
                                engine pressure: there is no running point here. Open the nozzle further, or raise the throttle."),
        AbMode::Unlit => "rung-112: no turbine expansion lets the nozzle pass the engine's gas here.".to_string(),
    })
}

/// How far "passes less arrives" may sit from zero at an answer, of what arrives.
pub(crate) const CLOSED: f64 = 1e-8;
