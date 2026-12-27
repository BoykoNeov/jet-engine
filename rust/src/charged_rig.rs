//! RUNG 112, part 7 — THE COOLING AIR CHARGED ON THE *CONTROLS* RIG: rung 85's two-shaft engine, perfect gas, with every
//! fuel limiter, airflow lever and aircraft load the *Controls* view has.
//!
//! Anchor: `docs/plans/rung112-anchor-cooling-charged.md` decisions D10, D15, D16, D20, D22–D26, D38, D39, D41, D43, § 3.6;
//! what was built and measured, § 16.
//!
//! # What is cooled
//!
//! Rung 93's two rows — the first vane and the HP rotor blade, both on compressor-exit air; the LP turbine is uncooled, as
//! the rig always had it. The air joins through rung 91's two mixers. What this adds to rung 91:
//!
//! ```text
//! design   η_m·Δh·[(G+ε₁) − (1−k)·ε₂/ψ] = h3 − h25,   U_d² = Δh/ψ     the rotor also spins up its own blade air
//! ν ≠ 1    q = (1−k)·U_d²·ν_H²                                         the blade is hardware: its speed is the shaft's
//! shaft    η_m·[(G+ε₁)(h41 − h44) − ε₂·q] = h3 − h25
//! mixer 2  (G+ε₁)·h44 + ε₂·(h_c(Tt3) + q) = (G+ε)·h45                  that power is in the blade air when it joins
//! metal    ε₁ = w_v·G,  ε₂ = w_b·(G+ε₁),  G = (1−c)(1+f)/(1 + (1+f)(w_v + w_b(1+w_v)))
//! ```
//!
//! *Why they hold.* `w` is what Gauntner's rule says a row needs over the gas entering it, so the shares are the two row
//! balances solved with the burner's: `G = (1−c−ε₁−ε₂)(1+f)`. The metal is held on `Tt3`, the air that enters the blade.
//! On a held burner temperature `f` is known and the shares are explicit; on metered fuel they thin the burner's air, which
//! heats the gas, which asks for more air: [`Trial::on_fuel`] climbs that loop from no cooling at all, so where two
//! answers exist it takes the one joined to the cold engine.
//!
//! # Where it lives
//!
//! On the DESIGN ENGINE ([`TwoSpoolEngine::charged`]), like every aircraft load: whatever rebuilds a plant from it — the
//! airflow levers' siblings, the tables, the governor — keeps the cooling, its throats and its blades.
//!
//! # Reduce — by dispatch
//!
//! No charge ⇒ nothing here runs. No share at a point ⇒ the uncooled bodies solve that point, on these throats. A frozen
//! design that needs no air ⇒ no charge at all. `k = 1`, throats sized uncooled, shares given ⇒ rung 91 bit for bit.

use std::cell::Cell;

use crate::components::{Component, Turbine};
use crate::engine::{EngineResult, FlightCondition};
use crate::flown_cooling::Shares;
use crate::gas::{Abort, FlowState, Gas};
use crate::metal_temperature::{try_need, MetalLimit, Row, MAX_PASSES};
use crate::turbine_cooling::{is_perfect_gas, mix, mixed_tt, TurbineCooling};
use crate::two_spool::TwoSpoolEngine;

/// The metered-fuel loop's stop on the burner's share, relative. It sits inside a root-finder, so its error is that
/// root-finder's noise: far below the closure's own tolerance.
const LOOP_TOL: f64 = 1e-14;

/// The rule, before the engine is sized on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RigCharge {
    pub limit: MetalLimit,
    /// `ψ = Δh/U²` at design, and `k`, the share of the spin-up a pre-swirl nozzle saves (D23, D25).
    pub loading: f64,
    pub pre_swirl: f64,
    pub shares: Shares,
}

/// The rule off design: a design's blade speed, and its shares held or re-set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RigCooling {
    pub rule: RigCharge,
    /// The HP blade's speed at design, squared, (m/s)².
    pub u2_d: f64,
    /// The shares at the design point.
    pub design: TurbineCooling,
}

impl RigCooling {
    pub fn re_set(&self) -> bool { self.rule.shares == Shares::ReSet }
    /// What one kilogram of blade air takes from the HP shaft and carries into the gas, J/kg, at `ν_H`.
    pub fn spin_up(&self, nu_hp: f64) -> f64 { (1.0 - self.rule.pre_swirl) * self.u2_d * nu_hp * nu_hp }
}

/// An engine charged for its cooling: the rule and the design run its throats are cut to.
#[derive(Clone, Debug)]
pub struct ChargedRig {
    pub cooling: RigCooling,
    /// The cooled design: stations 0, 2, 25, 3, 4, 41, 44, 45, 5, 9, each with the gas that reaches it.
    pub run: EngineResult,
    pub flight: FlightCondition,
    pub mdot: f64,
}

/// The coolant arriving at mixer 2: compressor air plus the spin-up's `q`. No `q`: that air itself, untouched.
pub fn blade_air(gas: &Gas, tt3: f64, q: f64) -> f64 {
    if q == 0.0 { tt3 } else { gas.t_from_h_c(gas.h_c(tt3) + q) }
}

/// The bound at a converged point, in words.
fn check(cool: TurbineCooling, tt4: f64) -> Result<TurbineCooling, Abort> {
    let max = TurbineCooling::SHARE_MAX;
    if cool.vane < max && cool.blade < max && cool.total() < TurbineCooling::TOTAL_MAX {
        return Ok(cool);
    }
    Err(Abort(format!(
        "rung-112: at {tt4:.0} K holding the metal at its limit takes {:.1} % of the compressor's air for the vanes and {:.1} % \
         for the blades, past the {:.0} % one row may take.", 100.0 * cool.vane, 100.0 * cool.blade, 100.0 * max)))
}

/// One trial point's needs: the coolant's temperature and the customer's share are known, the burner's gas is not yet.
pub struct Trial<'a> { pub gas: &'a Gas, pub limit: MetalLimit, pub tt3: f64, pub customer: f64 }

impl Trial<'_> {
    /// The shares at a burner temperature and mixture. NOT bounded: a search's trial may ask for any.
    pub fn at(&self, tt4: f64, f: f64) -> Result<TurbineCooling, Abort> {
        let (gas, tt3, lim) = (self.gas, self.tt3, &self.limit);
        let w_v = try_need(Row::Vane, tt4, tt3, lim.vane, lim.factor)?;
        // Mixer 1 on the vane's own ratio: `w_v` of air per kg of burner gas.
        let f41 = (f / (1.0 + f)) / (1.0 / (1.0 + f) + w_v);
        let tt41 = mixed_tt(gas, 1.0, tt4, f, w_v, tt3, f41);
        let w_b = try_need(Row::Blade, tt41, tt3, lim.blade, lim.factor)?;
        let a = 1.0 + f;
        let g = (1.0 - self.customer) * a / (1.0 + a * (w_v + w_b * (1.0 + w_v)));
        Ok(TurbineCooling { vane: w_v * g, blade: w_b * g * (1.0 + w_v) })
    }

    /// On metered fuel: `fuel` per kg of HP-compressor air, `tt4_of(f)` the burner run forward. Climbs from no cooling;
    /// each pass can only ask for more, so it stops at the first answer or runs out of burner air.
    pub fn on_fuel(&self, fuel: f64, tt4_of: impl Fn(f64) -> Result<f64, Abort>) -> Result<TurbineCooling, Abort> {
        let mut burner = 1.0 - self.customer;
        for _ in 0..MAX_PASSES {
            if !(burner > 0.0) { break }
            let f = fuel / burner;
            let cool = self.at(tt4_of(f)?, f)?;
            let next = 1.0 - self.customer - cool.total();
            if (next - burner).abs() <= LOOP_TOL { return Ok(cool) }
            burner = next;
        }
        Err(Abort("rung-112: a trial on metered fuel where the cooling air and the hotter gas chase each other up.".into()))
    }
}

/// The cooled run at given shares: [`TwoSpoolEngine::run`] with the two mixers and the spin-up. Returns it with `U_d²`.
fn try_run(
    e: &TwoSpoolEngine, bare: &EngineResult, rule: &RigCharge, cool: TurbineCooling, p0: f64, mdot: f64,
) -> Result<(EngineResult, f64), Abort> {
    let gas = &e.gas;
    let by = |label: &str| e.components.iter().find(|(l, _)| *l == label).expect("a two-shaft engine's component").1;
    let turbine = |label: &str| -> Turbine {
        match by(label) { Component::Turbine(t) => t, _ => panic!("station {label} must be a Turbine") }
    };
    // Nothing ahead of the burner knows about the cooling; the mixture is set by temperatures alone.
    let (s2, s25, s3) = (*bare.station("2"), *bare.station("25"), *bare.station("3"));
    let far = bare.station("4").far;
    let (vane, blade) = (cool.vane * mdot, cool.blade * mdot);
    let s4 = FlowState { mdot: (mdot - vane - blade) * (1.0 + far), ..*bare.station("4") };
    let s41 = mix(&s4, vane, s3.tt, s3.pt, gas);
    let p_hp = mdot * (gas.h_c(s3.tt) - gas.h_c(s25.tt));
    let lost = 1.0 - rule.pre_swirl;
    let bracket = s41.mdot - lost * blade / rule.loading;
    if !(bracket > 0.0) {
        return Err(Abort("rung-112: spinning up the blade air would take more than the turbine makes.".into()));
    }
    let dh = p_hp / (e.eta_m * bracket);
    let u2 = dh / rule.loading;
    let s44 = turbine("45").apply(&s41, gas, dh);
    let q = lost * u2;
    let made = e.eta_m * (s41.mdot * (gas.h_t(s41.tt, s41.far) - gas.h_t(s44.tt, s44.far)) - blade * q);
    assert!((made - p_hp).abs() < 1e-6 * p_hp, "rung-112 rig design: HP shaft does not close");
    let s45 = mix(&s44, blade, blade_air(gas, s3.tt, q), s3.pt, gas);
    let p_lp = mdot * (gas.h_c(s25.tt) - gas.h_c(s2.tt));
    let s5 = turbine("5").apply(&s45, gas, p_lp / (e.eta_m * s45.mdot));
    let exit = match by("9") { Component::Nozzle(n) => n.try_apply(&s5, gas)?, _ => panic!("station 9 must be a Nozzle") };
    let s0 = *bare.station("0");
    let stations = vec![("0", s0), ("2", s2), ("25", s25), ("3", s3), ("4", s4), ("41", s41), ("44", s44), ("45", s45),
                        ("5", s5), ("9", exit.state)];
    let performance = crate::turbine_cooling::try_score_nozzle(&stations, s45.far, gas, bare.v0, exit.t9, exit.v9, exit.p9, p0,
                                                      gas.hpr())?;
    Ok((EngineResult { stations, performance, v0: bare.v0, v9: exit.v9, m9: exit.m9, t9: exit.t9, p9: exit.p9 }, u2))
}

/// Rung 3's gas: one fixed hot mixture on the air's own enthalpy zero, so mixing air in conserves enthalpy and re-reacts
/// nothing (anchor § 17.1). *Size the blades* offers it.
pub fn is_table_gas(gas: &Gas) -> bool {
    let s = &gas.spec;
    s.cp_c_coeffs.is_some() && s.cp_t_coeffs.is_some() && !s.reacting_hot && !s.fork_b && !s.equilibrium
}

impl TwoSpoolEngine {
    /// RUNG 112: the engine charged for its cooling air, sized at `flight` with `mdot` kg/s — `None` inside where a frozen
    /// design needs no air. Refused in words where no air holds the metal. The perfect gas or the thermally perfect one.
    pub fn try_with_charged_cooling(mut self, rule: RigCharge, flight: &FlightCondition, mdot: f64) -> Result<Self, Abort> {
        assert!(is_perfect_gas(&self.gas) || is_table_gas(&self.gas),
                "rung-112's rig: the perfect gas or the thermally perfect one; a reacting mixture would re-react at a mixer");
        assert!(self.cooling.is_none(), "rung-112: the metal sets the shares, so none may be given (D41)");
        let bare = self.run(flight, mdot);
        let (s3, s4) = (bare.station("3"), bare.station("4"));
        // The design's shares are explicit: neither the burner's mixture nor the coolant moves with them.
        let trial = Trial { gas: &self.gas, limit: rule.limit, tt3: s3.tt, customer: 0.0 };
        let design = check(trial.at(s4.tt, s4.far)?, s4.tt)?;
        if rule.shares == Shares::Fixed && !design.is_active() {
            return Ok(self);
        }
        let (run, u2_d) = try_run(&self, &bare, &rule, design, flight.p0, mdot)?;
        if rule.shares == Shares::Fixed { self.cooling = Some(design) }
        self.charged = Some(ChargedRig { cooling: RigCooling { rule, u2_d, design }, run, flight: *flight, mdot });
        Ok(self)
    }
}

/// The converged point's shares, bounded in words with the customer's.
pub fn check_root(cool: TurbineCooling, tt4: f64) -> Result<(), Abort> { check(cool, tt4).map(|_| ()) }

thread_local! {
    static UNCOOLED: Cell<u64> = const { Cell::new(0) };
    static RE_SET: Cell<u64> = const { Cell::new(0) };
}

/// Re-set closures that took air, and those handed to the uncooled bodies, on this thread.
pub fn counts() -> [u64; 2] { [RE_SET.with(Cell::get), UNCOOLED.with(Cell::get)] }
pub fn reset_counts() { RE_SET.with(|c| c.set(0)); UNCOOLED.with(|c| c.set(0)) }
pub(crate) fn count(took_air: bool) { (if took_air { &RE_SET } else { &UNCOOLED }).with(|c| c.set(c.get() + 1)) }
