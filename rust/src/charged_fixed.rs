//! RUNG 112, part 9 — THE CHARGED ENGINE RUN HOTTER: what *Cool the turbine* flies.
//!
//! Anchor: `docs/plans/rung112-anchor-cooling-charged.md` § 18; decisions D28 (this view pays for spinning up the blades' air)
//! and D40 (which design its throats are cut to).
//!
//! Rung 93's fixed engine on [`crate::charged_steady`]'s solve. It adds no balance, only the engine's hardware and who sets
//! the air:
//!
//! ```text
//! limited(Tt4)   the air that holds both metals at their limits        re-set at each burner temperature
//! held(ε, Tt4)   your air, on the same throats and blades              ε = 0 is the bare engine
//! U_d² = Δh_HP/ψ of the design the throats were cut to                 the blades are the same hardware as the vanes
//! ```
//!
//! # Reduce
//!
//! `k = 1` on throats cut for the uncooled engine is rung 93's [`FixedEngine`](crate::metal_temperature::FixedEngine); the
//! page calls that code there, and `tests/rung112_fixed_rig.rs` holds this one to it.

use crate::charged_rig::{RigCharge, RigCooling};
use crate::charged_steady::shares_of;
use crate::engine::{EngineResult, FlightCondition};
use crate::flown_cooling::Shares;
use crate::gas::Abort;
use crate::map::ComponentMap;
use crate::metal_temperature::{read, try_hottest, MetalInputs, MetalLimit, MetalReading};
use crate::turbine_cooling::TurbineCooling;
use crate::two_spool::{IdleRule, TwoSpoolEngine, TwoSpoolMapCore, TwoSpoolMapResult};

const NO_AIR: TurbineCooling = TurbineCooling { vane: 0.0, blade: 0.0 };

/// The design the throats and the blades are cut to (D40).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sizing {
    /// The cooled design, its metal at its limit: the *Controls* engine.
    Cooled,
    /// The design with no cooling air: rung 93's.
    Uncooled,
}

/// A two-shaft perfect-gas engine with its hardware fixed.
pub struct HotterEngine {
    /// Charged when sized cooled, bare otherwise.
    engine: TwoSpoolEngine,
    /// The rule off design, re-set; [`Self::core`] holds given shares instead.
    cooling: RigCooling,
    flight: FlightCondition,
    mdot: f64,
    maps: (ComponentMap, ComponentMap),
}

/// A steady point: the engine, the air its rows took, and their metal.
#[derive(Clone, Debug)]
pub struct HotterPoint {
    pub run: TwoSpoolMapResult,
    pub cool: TurbineCooling,
    pub inputs: MetalInputs,
    pub reading: MetalReading,
}

impl HotterEngine {
    /// `design` carries no cooling; `limit` sizes the design's air (sized cooled) and re-sets it off design.
    pub fn try_new(
        design: TwoSpoolEngine, sizing: Sizing, limit: MetalLimit, loading: f64, pre_swirl: f64, flight: FlightCondition,
        mdot: f64, maps: (ComponentMap, ComponentMap),
    ) -> Result<Self, Abort> {
        let rule = RigCharge { limit, loading, pre_swirl, shares: Shares::ReSet };
        let (engine, cooling) = match sizing {
            Sizing::Cooled => {
                let e = design.try_with_charged_cooling(rule, &flight, mdot)?;
                let c = e.charged.as_ref().expect("a re-set charge is always carried").cooling;
                (e, c)
            }
            Sizing::Uncooled => {
                let r = design.run(&flight, mdot);
                let (s25, s3, s4) = (r.station("25"), r.station("3"), r.station("4"));
                let dh = (design.gas.h_c(s3.tt) - design.gas.h_c(s25.tt)) / (design.eta_m * (1.0 + s4.far));
                (design, RigCooling { rule, u2_d: dh / loading, design: NO_AIR })
            }
        };
        Ok(HotterEngine { engine, cooling, flight, mdot, maps })
    }

    pub fn cooling(&self) -> &RigCooling { &self.cooling }

    /// The matcher with the air re-set (`None`) or held; unchoked throttles solved and below idle refused, as the pages have it.
    fn core(&self, held: Option<TurbineCooling>) -> TwoSpoolMapCore {
        let mut core = TwoSpoolMapCore::new(self.engine.clone(), self.flight, self.mdot, self.maps.0, self.maps.1);
        let mut cooling = self.cooling;
        if held.is_some() { cooling.rule.shares = Shares::Fixed }
        core.base.cooling = held;
        core.base.charged = Some(cooling);
        core.base.below_choke.set(true);
        core.base.idle_rule.set(IdleRule::Refuse);
        core
    }

    fn point(&self, core: &TwoSpoolMapCore, flight: &FlightCondition, tt4: f64) -> Result<HotterPoint, Abort> {
        let run = core.try_match_point(flight, tt4)?;
        let inputs = MetalInputs::of_stations(&run.base.stations);
        Ok(HotterPoint { cool: shares_of(&run), reading: read(&inputs, &self.cooling.rule.limit), inputs, run })
    }

    /// The air that holds both metals at their limits.
    pub fn try_limited(&self, flight: &FlightCondition, tt4: f64) -> Result<HotterPoint, Abort> {
        self.point(&self.core(None), flight, tt4)
    }

    /// Your air.
    pub fn try_held(&self, cool: TurbineCooling, flight: &FlightCondition, tt4: f64) -> Result<HotterPoint, Abort> {
        self.point(&self.core(Some(cool)), flight, tt4)
    }

    /// The hottest `Tt4` in `[lo, hi]` your air allows, and the point there.
    pub fn try_hottest(&self, cool: TurbineCooling, flight: &FlightCondition, lo: f64, hi: f64) -> Result<(f64, HotterPoint), Abort> {
        let core = self.core(Some(cool));
        let (tt4, p, _) = try_hottest(lo, hi, |t| self.point(&core, flight, t).map(|p| { let r = p.reading; (p, r) }))?;
        Ok((tt4, p))
    }
}

/// A design cut to itself at its own `Tt4`, its metal at its limit: the redesigned engine. Its run, and its air.
pub fn try_fresh(design: TwoSpoolEngine, rule: RigCharge, flight: &FlightCondition, mdot: f64)
                 -> Result<(EngineResult, TurbineCooling), Abort> {
    let rig = design.try_with_charged_cooling(RigCharge { shares: Shares::ReSet, ..rule }, flight, mdot)?
        .charged.expect("a re-set charge is always carried");
    Ok((rig.run, rig.cooling.design))
}
