//! The web sandbox's model side (`docs/plans/sandbox-plan.md`) — NOT a rung.
//!
//! The user changes the engine's design and watches it respond (the project's direction since
//! 2026-10-06). This module is the whole bridge between a page's knobs and the model, written as
//! ordinary Rust so the normal gate tests it: settings arrive as JSON text, the model runs, the
//! result leaves as JSON text. The browser build (`rust/sandbox-wasm/`) is only a thin export
//! shell around [`call`].
//!
//! Three rules shape it:
//! - **Full precision out.** No `r6`: the result is the model's own `f64`s, so a check that the
//!   browser's numbers match the native ones measures the model, not a rounding.
//! - **A design that does not run is a result.** The cheap, common failure (a turbine-inlet
//!   temperature not above the compressor exit) is caught BEFORE the solve and named in plain
//!   words. Anything else panics inside the model, as it always has — the conservation asserts are
//!   the contract — and the page shows [`explain`]'s plain words beside the model's own message.
//! - **It edits no model code.** It calls `build_turbojet(…).run(…)` exactly as the CLI does, so
//!   every golden and oracle is unchanged.

use crate::afterburner::{build_afterburning_turbojet, is_refusal, try_afterburn, try_score_total_or_static, AbDetail, AbMode,
                         AbResult, Afterburner, FlyAfterburner, FlyPoint, Throat};
use crate::atmosphere::{self, Ambient};
use crate::components::{choked_mfp, ram_recovery, Component, Nozzle};
use crate::engine::{build_turbojet, score_or_static, EngineResult, FlightCondition, Losses};
use crate::gas::{powp, Abort, FlowState, Gas};
use crate::charged_cooling::{Charge, STAGES_MAX};
use crate::flown_cooling::Shares;
use crate::hp_vane::HpVane;
use crate::jobj;
use crate::map::ComponentMap;
use crate::rotor_inertia::RotorKnobs;
use crate::matcher::{Branch, Rebuilt};
use crate::spool::SpoolTransient;
use crate::turbofan::{best_pi_f, build_turbofan, BestFan, CoreTo4, Fan, Turbofan, TurbofanResult};
use crate::sandbox_cooled_design::DesignCooled;
use crate::sandbox_mixed::MixedOutcome;
use crate::mixer::Mixer;
use crate::sandbox_cooled_fly::{self, FlyCooled};
use crate::panels::{flight, real_losses, PI_C, TT4};
use crate::visuals::Json;

/// The five gas models of rungs 1–6.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GasModel {
    /// Rungs 1–2: constant cp (the textbook cold-air standard).
    Perfect,
    /// Rung 3: cp(T) from the NASA tables.
    ThermallyPerfect,
    /// Rung 4: the products' composition follows the fuel-air ratio.
    Reacting,
    /// Rung 5: the heat release derived from formation enthalpies.
    ForkB,
    /// Rung 6: chemical equilibrium — the production cycle.
    Equilibrium,
}

impl GasModel {
    pub const ALL: [GasModel; 5] = [GasModel::Perfect, GasModel::ThermallyPerfect,
                                    GasModel::Reacting, GasModel::ForkB, GasModel::Equilibrium];

    pub fn key(self) -> &'static str {
        match self {
            GasModel::Perfect => "perfect",
            GasModel::ThermallyPerfect => "thermally_perfect",
            GasModel::Reacting => "reacting",
            GasModel::ForkB => "fork_b",
            GasModel::Equilibrium => "equilibrium",
        }
    }

    fn from_key(k: &str) -> Result<Self, String> {
        GasModel::ALL.into_iter().find(|g| g.key() == k)
            .ok_or_else(|| format!("unknown gas model {k:?}"))
    }

    pub fn gas(self) -> Gas {
        match self {
            GasModel::Perfect => Gas::default(),
            GasModel::ThermallyPerfect => Gas::thermally_perfect(),
            GasModel::Reacting => Gas::reacting(),
            GasModel::ForkB => Gas::reacting_forkb(),
            GasModel::Equilibrium => Gas::reacting_equilibrium(),
        }
    }
}

/// How the nozzle's exit pressure is decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NozzleMode {
    /// Exit pressure = ambient (an ideally-shaped nozzle).
    Expanded,
    /// Exit pressure set by the `p_exit` knob (under/over-expanded; thrust gains a pressure term).
    ExitPressure,
    /// Rung 30: a fixed convergent nozzle — the flow picks the exit pressure (sonic if choked).
    Convergent,
}

impl NozzleMode {
    pub const ALL: [NozzleMode; 3] = [NozzleMode::Expanded, NozzleMode::ExitPressure, NozzleMode::Convergent];

    pub fn key(self) -> &'static str {
        match self {
            NozzleMode::Expanded => "expanded",
            NozzleMode::ExitPressure => "exit_pressure",
            NozzleMode::Convergent => "convergent",
        }
    }

    fn from_key(k: &str) -> Result<Self, String> {
        NozzleMode::ALL.into_iter().find(|n| n.key() == k)
            .ok_or_else(|| format!("unknown nozzle mode {k:?}"))
    }
}

/// Every knob of the design-point sandbox (slice 1).
///
/// Both efficiency spellings are kept for each machine and a mode picks one (the model forbids
/// setting both — rung 2b), so toggling the mode does not lose the other value. Likewise
/// `p_exit` is kept while the nozzle is in another mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Ambient static temperature, K, and pressure, Pa — what the model runs on. The altitude
    /// knobs are a view of these ([`Ambient`]).
    pub t0: f64,
    pub p0: f64,
    pub m0: f64,
    pub pi_c: f64,
    pub tt4: f64,
    /// Air mass flow, kg/s — scales thrust and fuel flow, nothing per-kilogram.
    pub mdot: f64,
    /// The inlet's own recovery; the model is fed `pi_d_max · ram_recovery(M0)`, so the inlet
    /// keeps answering to flight speed above Mach 1 (the plan's "inlet trap").
    pub pi_d_max: f64,
    pub compressor_polytropic: bool,
    pub eta_c: f64,
    pub e_c: f64,
    pub turbine_polytropic: bool,
    pub eta_t: f64,
    pub e_t: f64,
    pub eta_b: f64,
    pub pi_b: f64,
    pub eta_m: f64,
    pub pi_n: f64,
    pub nozzle: NozzleMode,
    pub p_exit: f64,
    pub gas: GasModel,
    /// RUNG 102 — an afterburner behind the turbine, lit, and its four knobs (`afterburner::Afterburner`). Off by
    /// default; a reply carries these keys only when one is off its default, so every default reply keeps slice 1's
    /// shape.
    pub afterburner: bool,
    pub tt7: f64,
    pub eta_ab: f64,
    pub pi_fh: f64,
    pub m6: f64,
    /// RUNG 109 — a fan (`turbofan::Fan`): the bypass ratio (0, the default, is the turbojet), the fan's pressure ratio,
    /// its two efficiencies (the compressor's switch picks one) and the bypass duct's pressure ratio. `mdot` stays the
    /// CORE airflow. Written in a reply only off their defaults.
    pub alpha: f64,
    pub pi_f: f64,
    pub eta_f: f64,
    pub e_f: f64,
    pub pi_fn: f64,
    /// RUNG 115 — the bypass air mixed into the core's gas behind the turbine, one nozzle for both (`mixer::Mixer`; off: two
    /// nozzles; nothing with no bypass air): the core's Mach number where they meet, the bypass duct's pressure ratio and the
    /// mixer's own. `pi_fn` is then not read. Written in a reply only off their defaults.
    pub mixed: bool,
    pub mix_mach: f64,
    pub pi_bd: f64,
    pub pi_mf: f64,
    /// RUNG 112 — the engine charged for its turbine's cooling air (`sandbox_cooled_design`; off: slice 1's engine, untouched),
    /// and the turbine being cooled: its stages (D21), `Δh_stage/U²` (D23), the share of the blade air's spin-up a pre-swirl
    /// nozzle saves (D25). *Fly it* has its own switch ([`FlySettings::cooling`]) and reads these three. Written in a reply
    /// only off their defaults.
    pub cooling: bool,
    pub cool_stages: f64,
    pub cool_loading: f64,
    pub cool_pre_swirl: f64,
    /// RUNG 113 — what the rotors' weights are worked out from (`sandbox_seconds`; no cycle number reads them): the axial Mach
    /// number leaving each turbine rotor, the turbine's least hub-to-tip ratio, and the discs' safety factor.
    pub rotor_exit_mach: f64,
    pub rotor_hub_tip: f64,
    pub rotor_safety: f64,
}

impl Settings {
    /// What the page opens on: the CLI's design point and loss set (`panels`), on the
    /// production gas (user decision, plan § 9.2).
    pub fn defaults() -> Self {
        let f = flight();
        let l = real_losses();
        let ab = Afterburner::default();
        let ch = Charge::default();
        let rk = RotorKnobs::default();
        let mx = Mixer::default();
        Settings {
            t0: f.t0, p0: f.p0, m0: f.m0, pi_c: PI_C, tt4: TT4, mdot: 20.0,
            pi_d_max: l.pi_d, compressor_polytropic: false, eta_c: l.eta_c, e_c: 0.90,
            turbine_polytropic: false, eta_t: l.eta_t, e_t: 0.90,
            eta_b: l.eta_b, pi_b: l.pi_b, eta_m: l.eta_m, pi_n: l.pi_n,
            nozzle: NozzleMode::Expanded, p_exit: f.p0, gas: GasModel::Equilibrium,
            afterburner: false, tt7: ab.tt7, eta_ab: ab.eta_ab, pi_fh: ab.pi_fh, m6: ab.m6,
            alpha: 0.0, pi_f: Fan::default().pi_f, eta_f: Fan::default().eta_f, e_f: 0.90, pi_fn: Fan::default().pi_fn,
            mixed: false, mix_mach: mx.m_core, pi_bd: mx.pi_bd, pi_mf: mx.pi_mf,
            cooling: false, cool_stages: ch.stages as f64, cool_loading: ch.loading, cool_pre_swirl: ch.pre_swirl,
            rotor_exit_mach: rk.exit_mach, rotor_hub_tip: rk.hub_tip, rotor_safety: rk.safety,
        }
    }

    /// The fan the knobs describe (rung 109); its efficiency follows the compressor's switch.
    pub fn fan(&self) -> Fan {
        let (eta_f, e_f) = if self.compressor_polytropic { (1.0, Some(self.e_f)) } else { (self.eta_f, None) };
        Fan { alpha: self.alpha, pi_f: self.pi_f, eta_f, e_f, pi_fn: self.pi_fn }
    }

    /// The mixer behind the turbine (rung 115); `None` with two nozzles, or with no bypass air to mix.
    pub fn mixer(&self) -> Option<Mixer> {
        (self.mixed && self.alpha > 0.0).then_some(Mixer { m_core: self.mix_mach, pi_bd: self.pi_bd, pi_mf: self.pi_mf })
    }

    /// The turbine the cooling air is charged on (rung 112), or which knob is out of range.
    pub fn charge(&self) -> Result<Charge, DoesNotRun> {
        let no = |m: String| Err(DoesNotRun(m));
        if !(self.cool_stages.fract() == 0.0 && (1.0..=STAGES_MAX as f64).contains(&self.cool_stages)) {
            return no(format!("The turbine must have a whole number of stages, 1 to {STAGES_MAX}."));
        }
        if !(1.0..=4.0).contains(&self.cool_loading) {
            return no("The turbine's stage loading must be between 1 and 4: efficient stages run at about 1 to 2, and more \
                       work than that per stage turns the gas too sharply.".into());
        }
        if !(0.0..=1.0).contains(&self.cool_pre_swirl) {
            return no("The share of the blade air's spin-up saved must be between 0 and 1.".into());
        }
        Ok(Charge { stages: self.cool_stages as usize, loading: self.cool_loading, pre_swirl: self.cool_pre_swirl,
                    ..Charge::default() })
    }

    /// A bypass stream or a fan pressure ratio above 1 puts the engine on two shafts (*Fly it*, and rung 112's cooled design).
    pub fn two_shafts(&self) -> bool { self.alpha > 0.0 || self.pi_f > 1.0 }

    /// The afterburner the knobs describe.
    pub fn ab(&self) -> Afterburner { Afterburner { tt7: self.tt7, eta_ab: self.eta_ab, pi_fh: self.pi_fh, m6: self.m6 } }

    pub fn flight(&self) -> FlightCondition { FlightCondition::new(self.t0, self.p0, self.m0) }

    /// The inlet recovery the model actually runs with.
    pub fn pi_d(&self) -> f64 { self.pi_d_max * ram_recovery(self.m0) }

    pub fn losses(&self) -> Losses {
        let (eta_c, e_c) = if self.compressor_polytropic { (1.0, Some(self.e_c)) } else { (self.eta_c, None) };
        let (eta_t, e_t) = if self.turbine_polytropic { (1.0, Some(self.e_t)) } else { (self.eta_t, None) };
        Losses {
            pi_d: self.pi_d(), eta_c, e_c, eta_b: self.eta_b, pi_b: self.pi_b, eta_t, e_t,
            eta_m: self.eta_m, pi_n: self.pi_n,
            p_exit: if self.nozzle == NozzleMode::ExitPressure { Some(self.p_exit) } else { None },
            nozzle_convergent: self.nozzle == NozzleMode::Convergent,
        }
    }

    pub fn to_json(&self) -> Json {
        let mut j = jobj! {
            "T0" => self.t0, "p0" => self.p0, "M0" => self.m0, "pi_c" => self.pi_c,
            "Tt4" => self.tt4, "mdot" => self.mdot, "pi_d_max" => self.pi_d_max,
            "compressor_eff" => if self.compressor_polytropic { "polytropic" } else { "isentropic" },
            "eta_c" => self.eta_c, "e_c" => self.e_c,
            "turbine_eff" => if self.turbine_polytropic { "polytropic" } else { "isentropic" },
            "eta_t" => self.eta_t, "e_t" => self.e_t,
            "eta_b" => self.eta_b, "pi_b" => self.pi_b, "eta_m" => self.eta_m, "pi_n" => self.pi_n,
            "nozzle" => self.nozzle.key(), "p_exit" => self.p_exit, "gas" => self.gas.key(),
        };
        // Rung 102's five, only off their defaults (slice 1's replies keep their shape).
        let d = Afterburner::default();
        if let Json::Obj(kv) = &mut j {
            if self.afterburner { kv.push(("afterburner".into(), Json::Int(1))); }
            for (k, v, dv) in [("Tt7", self.tt7, d.tt7), ("eta_ab", self.eta_ab, d.eta_ab), ("pi_fh", self.pi_fh, d.pi_fh),
                               ("M6", self.m6, d.m6)] {
                if v != dv { kv.push((k.into(), Json::Float(v))); }
            }
            // Rung 109's five, likewise.
            let d = Settings::defaults();
            for (k, v, dv) in [("alpha", self.alpha, d.alpha), ("pi_f", self.pi_f, d.pi_f), ("eta_f", self.eta_f, d.eta_f),
                               ("e_f", self.e_f, d.e_f), ("pi_fn", self.pi_fn, d.pi_fn)] {
                if v != dv { kv.push((k.into(), Json::Float(v))); }
            }
            // Rung 115's four, likewise.
            if self.mixed { kv.push(("mixed".into(), Json::Int(1))); }
            for (k, v, dv) in [("mix_mach", self.mix_mach, d.mix_mach), ("pi_bd", self.pi_bd, d.pi_bd), ("pi_mf", self.pi_mf, d.pi_mf)] {
                if v != dv { kv.push((k.into(), Json::Float(v))); }
            }
            // Rung 112's four and rung 113's three, likewise.
            if self.cooling { kv.push(("cooling".into(), Json::Int(1))); }
            for (k, v, dv) in [("cool_stages", self.cool_stages, d.cool_stages), ("cool_loading", self.cool_loading, d.cool_loading),
                               ("cool_pre_swirl", self.cool_pre_swirl, d.cool_pre_swirl),
                               ("rotor_exit_mach", self.rotor_exit_mach, d.rotor_exit_mach),
                               ("rotor_hub_tip", self.rotor_hub_tip, d.rotor_hub_tip), ("rotor_safety", self.rotor_safety, d.rotor_safety)] {
                if v != dv { kv.push((k.into(), Json::Float(v))); }
            }
        }
        j
    }

    /// Read settings; a missing key keeps its default, so a page may send only what it changed.
    pub fn from_json(j: &Json) -> Result<Self, String> {
        let mut s = Settings::defaults();
        let num = |k: &str, into: &mut f64| -> Result<(), String> {
            match j.get(k) {
                None => Ok(()),
                Some(Json::Float(x)) => { *into = *x; Ok(()) }
                Some(Json::Int(n)) => { *into = *n as f64; Ok(()) }
                Some(other) => Err(format!("setting {k:?} must be a number, got {other:?}")),
            }
        };
        let text = |k: &str| -> Result<Option<String>, String> {
            match j.get(k) {
                None => Ok(None),
                Some(Json::Str(t)) => Ok(Some(t.clone())),
                Some(other) => Err(format!("setting {k:?} must be text, got {other:?}")),
            }
        };
        num("T0", &mut s.t0)?;
        num("p0", &mut s.p0)?;
        num("M0", &mut s.m0)?;
        num("pi_c", &mut s.pi_c)?;
        num("Tt4", &mut s.tt4)?;
        num("mdot", &mut s.mdot)?;
        num("pi_d_max", &mut s.pi_d_max)?;
        num("eta_c", &mut s.eta_c)?;
        num("e_c", &mut s.e_c)?;
        num("eta_t", &mut s.eta_t)?;
        num("e_t", &mut s.e_t)?;
        num("eta_b", &mut s.eta_b)?;
        num("pi_b", &mut s.pi_b)?;
        num("eta_m", &mut s.eta_m)?;
        num("pi_n", &mut s.pi_n)?;
        num("p_exit", &mut s.p_exit)?;
        num("Tt7", &mut s.tt7)?;
        num("eta_ab", &mut s.eta_ab)?;
        num("pi_fh", &mut s.pi_fh)?;
        num("M6", &mut s.m6)?;
        num("alpha", &mut s.alpha)?;
        num("pi_f", &mut s.pi_f)?;
        num("eta_f", &mut s.eta_f)?;
        num("e_f", &mut s.e_f)?;
        num("pi_fn", &mut s.pi_fn)?;
        num("mix_mach", &mut s.mix_mach)?;
        num("pi_bd", &mut s.pi_bd)?;
        num("pi_mf", &mut s.pi_mf)?;
        num("cool_stages", &mut s.cool_stages)?;
        num("cool_loading", &mut s.cool_loading)?;
        num("cool_pre_swirl", &mut s.cool_pre_swirl)?;
        num("rotor_exit_mach", &mut s.rotor_exit_mach)?;
        num("rotor_hub_tip", &mut s.rotor_hub_tip)?;
        num("rotor_safety", &mut s.rotor_safety)?;
        for (k, into) in [("afterburner", &mut s.afterburner), ("cooling", &mut s.cooling), ("mixed", &mut s.mixed)] {
            match j.get(k) {
                None => {}
                Some(Json::Int(n)) if *n == 0 || *n == 1 => *into = *n == 1,
                Some(o) => return Err(format!("switch {k:?} must be 0 or 1, got {o:?}")),
            }
        }
        let mode = |k: &str, cur: bool| -> Result<bool, String> {
            match text(k)?.as_deref() {
                None => Ok(cur),
                Some("isentropic") => Ok(false),
                Some("polytropic") => Ok(true),
                Some(o) => Err(format!("setting {k:?} must be \"isentropic\" or \"polytropic\", got {o:?}")),
            }
        };
        s.compressor_polytropic = mode("compressor_eff", s.compressor_polytropic)?;
        s.turbine_polytropic = mode("turbine_eff", s.turbine_polytropic)?;
        if let Some(n) = text("nozzle")? { s.nozzle = NozzleMode::from_key(&n)?; }
        if let Some(g) = text("gas")? { s.gas = GasModel::from_key(&g)?; }
        Ok(s)
    }
}

/// A design that does not run, in plain words — what the page shows instead of numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct DoesNotRun(pub String);

/// Rung 102's knob ranges, in words — the Design view's lit afterburner and the one fitted to the engine you fly.
pub fn ab_precheck(ab: &Afterburner) -> Result<(), DoesNotRun> {
    let no = |m: &str| Err(DoesNotRun(m.to_string()));
    let named = [("Tt7", ab.tt7), ("eta_ab", ab.eta_ab), ("pi_fh", ab.pi_fh), ("M6", ab.m6)];
    if let Some((k, _)) = named.iter().find(|(_, v)| !v.is_finite()) {
        return Err(DoesNotRun(format!("Setting {k} is not a number.")));
    }
    if !(0.5..=1.0).contains(&ab.eta_ab) {
        return no("The afterburner's combustion efficiency must be between 0.5 and 1 (100 %).");
    }
    if !(0.85..=1.0).contains(&ab.pi_fh) {
        return no("The flame holders' pressure ratio must be between 0.85 and 1 — they can only lose pressure, \
                   and real ones lose a few percent.");
    }
    if !(0.0..=0.35).contains(&ab.m6) {
        return no("The burning zone's entry speed must be between Mach 0 and 0.35: a faster zone blows the flame \
                   out, and heating fast gas chokes the duct.");
    }
    Ok(())
}

/// Rung 109's knob ranges, in words.
pub fn fan_precheck(s: &Settings) -> Result<(), DoesNotRun> {
    let no = |m: &str| Err(DoesNotRun(m.to_string()));
    let named = [("alpha", s.alpha), ("pi_f", s.pi_f), ("eta_f", s.eta_f), ("e_f", s.e_f), ("pi_fn", s.pi_fn)];
    if let Some((k, _)) = named.iter().find(|(_, v)| !v.is_finite()) {
        return Err(DoesNotRun(format!("Setting {k} is not a number.")));
    }
    if !(0.0..=15.0).contains(&s.alpha) {
        return no("The bypass ratio must be between 0 (a turbojet) and 15.");
    }
    if !(1.0..=4.0).contains(&s.pi_f) {
        return no("The fan pressure ratio must be between 1 and 4: a single fan stage gives about 1.5 to 1.8, a \
                   military multi-stage fan up to about 4.");
    }
    let eff = if s.compressor_polytropic { s.e_f } else { s.eta_f };
    if !(0.5..=1.0).contains(&eff) {
        return no("The fan efficiency must be between 0.5 and 1 (100 %).");
    }
    if !(0.85..=1.0).contains(&s.pi_fn) {
        return no("The bypass duct's pressure ratio must be between 0.85 and 1 — a duct can only lose pressure, and \
                   real ones lose a few percent.");
    }
    if s.alpha > 0.0 && s.afterburner && !s.mixed {
        return no("The afterburner is not modelled on a turbofan with two nozzles (it would need the two streams mixed first). \
                   Mix the exhaust, set the bypass ratio to 0, or switch the afterburner off.");
    }
    crate::sandbox_mixed::precheck(s)
}

/// The checks made BEFORE the solve. Each names the knob and the physical reason.
pub fn precheck(s: &Settings) -> Result<(), DoesNotRun> {
    let no = |m: String| Err(DoesNotRun(m));
    let named = [("T0", s.t0), ("p0", s.p0), ("M0", s.m0), ("pi_c", s.pi_c), ("Tt4", s.tt4),
                 ("mdot", s.mdot), ("pi_d_max", s.pi_d_max), ("eta_c", s.eta_c), ("e_c", s.e_c),
                 ("eta_t", s.eta_t), ("e_t", s.e_t), ("eta_b", s.eta_b), ("pi_b", s.pi_b),
                 ("eta_m", s.eta_m), ("pi_n", s.pi_n), ("p_exit", s.p_exit),
                 ("mix_mach", s.mix_mach), ("pi_bd", s.pi_bd), ("pi_mf", s.pi_mf)];
    if let Some((k, _)) = named.iter().find(|(_, v)| !v.is_finite()) {
        return no(format!("Setting {k} is not a number."));
    }
    if s.t0 <= 0.0 || s.p0 <= 0.0 {
        return no("Ambient temperature and pressure must be above zero.".into());
    }
    // Mach 0 is the STANDING engine (the static rating point): it runs, with no propulsive work to score
    // (`engine::score_or_static`; lit, `afterburner::try_score_total_or_static`).
    if s.m0 < 0.0 {
        return no("Flight Mach number cannot be below zero.".into());
    }
    if s.mdot <= 0.0 {
        return no("Air mass flow must be above zero.".into());
    }
    if s.pi_c <= 1.0 {
        return no("Compressor pressure ratio must be above 1. At 1 the compressor does no work, so \
                   the turbine has nothing to drive; below 1 it would be a turbine itself.".into());
    }
    let eff = [("compressor efficiency", if s.compressor_polytropic { s.e_c } else { s.eta_c }),
               ("turbine efficiency", if s.turbine_polytropic { s.e_t } else { s.eta_t }),
               ("combustion efficiency", s.eta_b), ("shaft mechanical efficiency", s.eta_m)];
    if let Some((k, _)) = eff.iter().find(|(_, v)| !(*v > 0.0 && *v <= 1.0)) {
        return no(format!("The {k} must be above 0 and at most 1 (100 %)."));
    }
    let rec = [("inlet pressure recovery", s.pi_d_max), ("burner pressure ratio", s.pi_b),
               ("nozzle pressure ratio", s.pi_n)];
    if let Some((k, _)) = rec.iter().find(|(_, v)| !(*v > 0.0 && *v <= 1.0)) {
        return no(format!("The {k} must be above 0 and at most 1 — a duct can only lose pressure."));
    }
    if s.nozzle == NozzleMode::ExitPressure && s.p_exit <= 0.0 {
        return no("The nozzle exit pressure must be above zero.".into());
    }
    fan_precheck(s)?;
    if s.cooling {
        s.charge()?;
    }
    if s.afterburner {
        ab_precheck(&s.ab())?;
    }
    // The one solve-dependent check: the burner can only ADD heat. Run the inlet and compressor
    // (cheap, and pure) to find the compressor-exit temperature.
    let engine = build_turbojet(s.gas.gas(), s.pi_c, s.tt4, s.p0, s.losses());
    let (mut st, _) = if s.m0 == 0.0 { engine.freestream_or_static(&s.flight(), s.mdot) } else {
        engine.try_freestream(&s.flight(), s.mdot)
            .map_err(|e| DoesNotRun(format!("The freestream could not be formed: {}", e.0)))?
    };
    for (label, c) in &engine.components {
        if *label == "4" { break; }
        if let Component::Inlet(_) | Component::Compressor(_) = c {
            st = c.apply(&st, &engine.gas);
        }
    }
    if s.tt4 <= st.tt {
        return no(format!(
            "The turbine-inlet temperature ({:.0} K) is not above the compressor-exit temperature \
             ({:.0} K), so the burner would have to cool the air. Raise Tt4 or lower the pressure ratio.",
            s.tt4, st.tt));
    }
    Ok(())
}

/// One sandbox run: the model's own result plus what the page needs beside it.
pub struct Outcome {
    pub settings: Settings,
    /// With the afterburner lit, the LIT engine (stations 0 2 3 4 5 7 9, performance on the total fuel).
    pub result: EngineResult,
    /// `(label, s, T)` for the T–s diagram — see [`ts_points`].
    pub ts: Vec<(&'static str, f64, f64)>,
    /// The burner and exhaust-cooling legs as `(s, T)` curves — see [`ts_curves`].
    pub curves: [Vec<(f64, f64)>; 2],
    /// Rung 102, with the afterburner lit: the same engine unlit, and what the afterburner did.
    pub ab: Option<AbOutcome>,
    /// Rung 109, with a fan: the bypass stream, the best fan pressure ratio and the fuel-versus-bypass chart.
    pub fan: Option<FanOutcome>,
    /// Rung 112, with the cooling air charged: what it took and what the same engine does without the charge.
    pub cooled: Option<DesignCooled>,
    /// Rung 115, with one exhaust: `result` is then per TOTAL air on one jet, and `fan` is `None`.
    pub mixed: Option<MixedOutcome>,
}

impl Outcome {
    /// The air `result` is per kilogram of, kg/s: the core's, or with one exhaust all of it.
    pub fn air(&self) -> f64 { self.settings.mdot * if self.settings.mixer().is_some() { 1.0 + self.settings.alpha } else { 1.0 } }
}

/// What the Design view shows beside a turbofan (rung 109).
pub struct FanOutcome {
    pub result: TurbofanResult,
    /// The fan pressure ratio with the lowest fuel per thrust at this bypass ratio (`None`: none runs).
    pub best: Option<BestFan>,
    /// Bypass ratios 0, 1, … [`FAN_CHART_MAX`] at the current settings — see [`fan_chart`].
    pub chart: Vec<FanChartPoint>,
    /// `(label, s, T)` for the bypass stream on the T–s diagram: 13 (fan exit, total) and 19 (the fan's jet, static),
    /// on the cold section from the run's ambient datum (station 2 is the core's).
    pub ts_fan: Vec<(&'static str, f64, f64)>,
}

/// One bypass ratio on the fuel-versus-bypass chart: at the current fan pressure ratio and at the best one —
/// `(TSFC kg/(N·s), thrust per kilogram of CORE air N·s/kg)`, `None` where that setting does not run.
pub struct FanChartPoint {
    pub alpha: f64,
    pub current: Option<(f64, f64)>,
    /// `(π_f, TSFC, thrust per core air, at the knob's top, against the turbine's wall)`.
    pub best: Option<(f64, f64, f64, bool, bool)>,
}

/// The chart's last bypass ratio.
pub const FAN_CHART_MAX: usize = 12;

/// The fuel-versus-bypass chart (rung 109, the user's choice): every bypass ratio 0 … [`FAN_CHART_MAX`] on the same
/// core, at the current fan pressure ratio and at each one's best. At α = 0 both are the turbojet. Thrust per core air
/// is `f/TSFC` (`TSFC = f/((1+α)·F/ṁ0)`), so the best's needs no second run.
pub fn fan_chart(tf: &Turbofan, core: &CoreTo4, s: &Settings) -> Vec<FanChartPoint> {
    let jet = tf.engine.run(&core.flight, s.mdot);
    let f = jet.station("4").far;
    let j = (jet.performance.tsfc, jet.performance.specific_thrust);
    let mut out = vec![FanChartPoint { alpha: 0.0, current: Some(j), best: Some((1.0, j.0, j.1, false, false)) }];
    for k in 1..=FAN_CHART_MAX {
        let fan = Fan { alpha: k as f64, ..s.fan() };
        let current = tf.try_finish(core, fan).ok().map(|r| (r.core.performance.tsfc, r.thrust_per_core()));
        let best = best_pi_f(tf, core, fan).map(|b| (b.pi_f, b.tsfc, f / b.tsfc, b.at_top, b.at_wall));
        out.push(FanChartPoint { alpha: k as f64, current, best });
    }
    out
}

/// The bypass stream's T–s points — slice 1's cold-section entropy ([`ts_points`]), the same expressions.
pub fn ts_fan_points(gas: &Gas, r: &TurbofanResult, fl: &FlightCondition) -> Vec<(&'static str, f64, f64)> {
    let s_cold = |t: f64, p: f64| cold_entropy(gas, fl, t, p);
    let fs = r.fan.as_ref().expect("a fan run");
    vec![("13", s_cold(fs.s13.tt, fs.s13.pt), fs.s13.tt), ("19", s_cold(fs.exit.t9, fs.exit.p9), fs.exit.t9)]
}

/// Roadmap A6's equivalent-jet split for TWO jets (rung 109): each jet's equivalent speed from its own thrust —
/// `V_eq9 = (F_core + V0)/(1+f)`, `V_eq19 = F_fan + V0` — then thermal = kinetic energy gained by both per fuel energy,
/// propulsive = thrust power over that gain, computed on its own. Returns the split (its `v_eq` the core's) and
/// `V_eq19`. Fully expanded, each equals its jet's speed, so this is the speed-only split.
pub fn equivalent_jets(core: f64, fan: f64, alpha: f64, v0: f64, f: f64, hpr: f64) -> (EquivalentJet, f64) {
    let v_eq9 = (core + v0) / (1.0 + f);
    let v_eq19 = fan + v0;
    let ke_gain = (1.0 + f) * (v_eq9 * v_eq9) + alpha * (v_eq19 * v_eq19) - (1.0 + alpha) * (v0 * v0);
    let eta_propulsive = 2.0 * (core + alpha * fan) * v0 / ke_gain;
    (EquivalentJet { v_eq: v_eq9, eta_thermal: ke_gain / (2.0 * f * hpr), eta_propulsive }, v_eq19)
}

/// What the Design view shows beside a lit afterburner.
pub struct AbOutcome {
    pub detail: AbDetail,
    /// The same engine with the afterburner fitted and unlit — the "dry" readout (`None` where it does not run).
    pub dry: Option<AbResult>,
    /// The engine with no afterburner at all (the core's own nozzle on station 5).
    pub none: EngineResult,
    /// The nozzle throat the lit engine needs, over the dry one's.
    pub a8_ratio: f64,
    /// The afterburner leg (5 → 7) as an `(s, T)` curve — see [`ts_afterburner_leg`].
    pub curve: Vec<(f64, f64)>,
}

/// Run one design. The solve itself is `build_turbojet(…).run(…)`, the CLI's own call; with the afterburner
/// lit, rung 102's builder continues that very run from station 5.
pub fn run(s: &Settings) -> Result<Outcome, DoesNotRun> {
    run_with_gas(s).map(|(o, _)| o)
}

/// [`run`], and the gas the run ended on: the equilibrium gas carries the mixtures its burners froze (with the
/// afterburner lit, both), so a later property call on the run's own stations needs THIS gas, not a fresh one —
/// the Engine view's nozzle throats (roadmap A11). MOVED out of the run, never cloned: a clone of the equilibrium
/// gas is a fresh one, with no mixture frozen (`gas::EquilibriumSection`'s `Clone`).
pub fn run_with_gas(s: &Settings) -> Result<(Outcome, Gas), DoesNotRun> {
    precheck(s)?;
    if s.cooling {
        return crate::sandbox_cooled_design::run_with_gas(s);
    }
    if let Some(mx) = s.mixer() {
        return crate::sandbox_mixed::run_with_gas(s, &mx);
    }
    if s.alpha > 0.0 {
        // Rung 109: the core to the burner exit once, then the fan's run, its best and its chart on that core.
        let tf = build_turbofan(s.gas.gas(), s.pi_c, s.tt4, s.p0, s.losses(), s.fan());
        let fl = s.flight();
        let core = tf.core_to_4(&fl, s.mdot);
        let r = tf.try_finish(&core, s.fan()).map_err(|e| {
            if crate::turbofan::is_refusal(&e) { DoesNotRun(e.0) } else { DoesNotRun(format!("{} Model message: {}", explain(&e.0), e.0)) }
        })?;
        let best = best_pi_f(&tf, &core, s.fan());
        let chart = fan_chart(&tf, &core, s);
        let result = r.core.clone();
        let ts = ts_points(&tf.engine.gas, &result, &fl);
        let curves = ts_curves(&tf.engine.gas, &result, &ts);
        let ts_fan = ts_fan_points(&tf.engine.gas, &r, &fl);
        return Ok((Outcome { settings: *s, result, ts, curves, ab: None,
                             fan: Some(FanOutcome { result: r, best, chart, ts_fan }), cooled: None, mixed: None }, tf.engine.gas));
    }
    if s.afterburner {
        let e = build_afterburning_turbojet(s.gas.gas(), s.pi_c, s.tt4, s.p0, s.losses(), s.ab());
        let none = e.run_core(&s.flight(), s.mdot);
        let lit = e.try_continue(&none, AbMode::Lit).map_err(|x| DoesNotRun(ab_words(x.0)))?;
        // The unlit readout can itself fail where the lit engine runs (an engine near zero dry thrust, whose
        // efficiency bookkeeping is 0/0): then it is left out, and the page says so.
        let dry = e.try_continue(&none, AbMode::Unlit).ok();
        let gas = &e.engine.gas;       // carries both frozen mixtures on the equilibrium gas
        let a8_ratio = lit_throat_ratio(gas, s, none.station("5"), lit.station("7"));
        let result = EngineResult { stations: lit.stations.clone(), performance: lit.performance, v0: lit.v0,
                                    v9: lit.v9, m9: lit.m9, t9: lit.t9, p9: lit.p9 };
        let ts = ts_points(gas, &result, &s.flight());
        let curves = ts_curves(gas, &result, &ts);
        let curve = ts_afterburner_leg(gas, &result, &ts);
        let ab = AbOutcome { detail: lit.detail, dry, none, a8_ratio, curve };
        return Ok((Outcome { settings: *s, result, ts, curves, ab: Some(ab), fan: None, cooled: None, mixed: None }, e.engine.gas));
    }
    let engine = build_turbojet(s.gas.gas(), s.pi_c, s.tt4, s.p0, s.losses());
    let result = engine.run(&s.flight(), s.mdot);
    let ts = ts_points(&engine.gas, &result, &s.flight());
    let curves = ts_curves(&engine.gas, &result, &ts);
    Ok((Outcome { settings: *s, result, ts, curves, ab: None, fan: None, cooled: None, mixed: None }, engine.gas))
}

/// The afterburner's own refusals are already plain words; anything else (the lit jet barely faster than the flight, the
/// efficiency bookkeeping) gets slice 1's words beside the model's message.
pub(crate) fn ab_words(m: String) -> String {
    if m.starts_with("The ") || m.starts_with("Heating ") { m } else { format!("{} Model message: {m}", explain(&m)) }
}

/// The nozzle throat the lit engine needs over the unlit one's, from the turbine's exit and the afterburner's.
pub(crate) fn lit_throat_ratio(gas: &Gas, s: &Settings, s5: &FlowState, s7: &FlowState) -> f64 {
    let area = |st: &FlowState| st.mdot * powp(st.tt, 0.5) / (st.pt * choked_mfp(gas, st.tt, st.far));
    let s7_unlit = FlowState { pt: s.pi_fh * s5.pt, ..*s5 };     // the unlit duct (`afterburner::try_afterburn`)
    area(s7) / area(&s7_unlit)
}

/// Entropy of air at `(t, p)` above the outside air's, J/(kg·K).
pub(crate) fn cold_entropy(gas: &Gas, fl: &FlightCondition, t: f64, p: f64) -> f64 {
    let (tref, pref) = (fl.t0, fl.p0);
    if gas.cold_is_cpg() {
        gas.spec.cp_c * (t / tref).ln() - gas.spec.r_c * (p / pref).ln()
    } else {
        gas.r_c() * (gas.pr_c(t).ln() - gas.pr_c(tref).ln()) - gas.r_c() * (p / pref).ln()
    }
}

/// Entropy of the burned mixture `far` at `(t, p)` above the same mixture at the outside air's state, J/(kg·K).
pub(crate) fn hot_entropy(gas: &Gas, fl: &FlightCondition, t: f64, p: f64, far: f64) -> f64 {
    let (tref, pref) = (fl.t0, fl.p0);
    if gas.hot_is_cpg() {
        gas.spec.cp_t * (t / tref).ln() - gas.spec.r_t * (p / pref).ln()
    } else {
        let rt = gas.r_t_at(far);
        rt * (gas.pr_t(t, far).ln() - gas.pr_t(tref, far).ln()) - rt * (p / pref).ln()
    }
}

/// Entropy at each station for the T–s diagram, ON THE RUN'S OWN GAS and from the run's OWN
/// ambient datum — `visuals::cycle_points` uses the perfect gas and the panels' flight whatever it
/// is handed, so it is right only there (and this reduces to it there, bit for bit:
/// `tests/sandbox.rs`).
///
/// Station 0 and 9 are STATIC states (the ambient air, the jet), 2–5 TOTAL ones — the existing
/// chart's convention. Stations 0–3 use the cold (air) section; 4–9 the hot section at the run's
/// fuel-air ratio, each referenced to ITS OWN mixture at the ambient datum — so the burner's jump
/// mixes heat addition with a change of reference mixture (the page says so).
pub fn ts_points(gas: &Gas, r: &EngineResult, fl: &FlightCondition) -> Vec<(&'static str, f64, f64)> { ts_points_on(gas, gas, r, fl) }

/// [`ts_points`] with the gas behind station 5 its own: rung 115's mixed stream (6A, 7 and 9).
pub(crate) fn ts_points_on(gas: &Gas, jet: &Gas, r: &EngineResult, fl: &FlightCondition) -> Vec<(&'static str, f64, f64)> {
    let far = r.station("4").far;
    let s_cold = |t: f64, p: f64| cold_entropy(gas, fl, t, p);
    // Rung 102: the hot stations each on their OWN mixture — station 7 and the jet carry the afterburner's. Without one,
    // station 9's fuel/air ratio IS station 4's, so this is the slice-1 arithmetic bit for bit. Rung 112: likewise station
    // 5, which carries the cooling air.
    let s_hot = |t: f64, p: f64, far: f64| hot_entropy(gas, fl, t, p, far);
    let st = |l: &str| -> FlowState { *r.station(l) };
    let mut pts = vec![
        ("0", s_cold(fl.t0, fl.p0), fl.t0),
        ("2", s_cold(st("2").tt, st("2").pt), st("2").tt),
        ("3", s_cold(st("3").tt, st("3").pt), st("3").tt),
        ("4", s_hot(st("4").tt, st("4").pt, far), st("4").tt),
        ("5", s_hot(st("5").tt, st("5").pt, st("5").far), st("5").tt),
    ];
    let s_jet = |t: f64, p: f64, far: f64| hot_entropy(jet, fl, t, p, far);
    for l in ["6A", "7"] {
        if r.stations.iter().any(|(n, _)| *n == l) {
            pts.push((l, s_jet(st(l).tt, st(l).pt, st(l).far), st(l).tt));
        }
    }
    pts.push(("9", s_jet(r.t9, r.p9, st("9").far), r.t9));
    pts
}

/// The two heat-exchange legs of the T–s diagram as CURVES, `TS_CURVE_POINTS` each: the burner
/// (3 → 4) and the exhaust cooling back to the outside air (9 → 0). The compression and expansion
/// legs are drawn straight between stations; these two are not, because heat added or removed at
/// near-constant pressure follows a curve, and a straight 3 → 4 line misdraws the cycle's biggest leg.
///
/// The SHAPE is the burned gas's own constant-pressure line on the run's gas (`cp ln T` on the
/// perfect gas, `R ln pr(T)` from the tables), from the leg's first station; whatever that misses
/// the second station by (the pressure loss, the change of mixture) is spread linearly in `T` —
/// the charts page's `ts_legs` method, there on the perfect gas only. Both ends land on the
/// stations, so the curve and the points agree (`tests/sandbox.rs`).
pub fn ts_curves(gas: &Gas, r: &EngineResult, pts: &[(&'static str, f64, f64)]) -> [Vec<(f64, f64)>; 2] { ts_curves_on(gas, gas, r, pts) }

/// [`ts_curves`], the jet cooling as its own gas (rung 115).
pub(crate) fn ts_curves_on(gas: &Gas, jet: &Gas, r: &EngineResult, pts: &[(&'static str, f64, f64)]) -> [Vec<(f64, f64)>; 2] {
    // The burner leg on the main burner's products; the cooling leg on the JET's (rung 102: the afterburner's, when
    // lit — and station 4's otherwise, the same value, so slice 1's curve bit for bit).
    [ts_leg(gas, pts, "3", "4", r.station("4").far), ts_leg(jet, pts, "9", "0", r.station("9").far)]
}

/// RUNG 102: the afterburner's heat addition (5 → 7) as a curve, on the afterburner's products, by [`ts_curves`]'s
/// method — the change of reference mixture spread with the pressure loss, as the main burner's leg does.
pub fn ts_afterburner_leg(gas: &Gas, r: &EngineResult, pts: &[(&'static str, f64, f64)]) -> Vec<(f64, f64)> {
    let from = if pts.iter().any(|p| p.0 == "6A") { "6A" } else { "5" };         // rung 115: behind the mixer
    ts_leg(gas, pts, from, "7", r.station("7").far)
}

fn ts_leg(gas: &Gas, pts: &[(&'static str, f64, f64)], a: &str, b: &str, far: f64) -> Vec<(f64, f64)> {
    let at = |l: &str| { let p = pts.iter().find(|p| p.0 == l).unwrap(); (p.1, p.2) };
    let shape = |t: f64, ta: f64| {
        if gas.hot_is_cpg() {
            gas.spec.cp_t * (t / ta).ln()
        } else {
            gas.r_t_at(far) * (gas.pr_t(t, far).ln() - gas.pr_t(ta, far).ln())
        }
    };
    let ((sa, ta), (sb, tb)) = (at(a), at(b));
    let residual = sb - (sa + shape(tb, ta));
    (0..TS_CURVE_POINTS)
        .map(|i| {
            let t = ta + (tb - ta) * i as f64 / (TS_CURVE_POINTS - 1) as f64;
            if ta == tb {
                return (sa + residual * i as f64 / (TS_CURVE_POINTS - 1) as f64, t);     // no heat added: a pressure loss alone
            }
            (sa + shape(t, ta) + residual * (t - ta) / (tb - ta), t)
        })
        .collect()
}

/// Points per curved T–s leg.
pub const TS_CURVE_POINTS: usize = 32;

/// Plain words for a message the MODEL panicked with — shown above the message itself, which the
/// page always prints verbatim. Unrecognised messages get a general line; a wrong guess here
/// would mislead, so each entry matches a message the model was MEASURED to raise, and
/// `tests/sandbox.rs` drives each one with a design that raises it.
pub fn explain(message: &str) -> String {
    // The seven messages a 13 000-design sweep over every gas model actually produced
    // (2026-10-06, pressure ratio 1.02–60, Tt4 600–2800 K, Mach 0.05–3.5, efficiencies 0.6–1).
    const TURBINE_STARVED: &str =
        "The turbine has to take out more work than the hot gas can give: its exit temperature falls \
         off the bottom of the gas tables. Raise Tt4, lower the pressure ratio, or improve the \
         compressor and turbine efficiencies.";
    const BURNER_OVERREACH: &str =
        "The burner's energy balance did not close. This shows up when the burner is asked for a very \
         large temperature rise — a mixture at or past the point where all the oxygen is used. Lower \
         Tt4, or raise the pressure ratio so the air arrives hotter.";
    const KNOWN: &[(&str, &str)] = &[
        ("rich mixture",
         "Reaching this turbine-inlet temperature needs more fuel than the air can burn (a rich \
          mixture), and this gas model handles only lean burning. Lower Tt4, or raise the pressure \
          ratio so the air arrives hotter."),
        ("Fork B absolute-enthalpy balance", BURNER_OVERREACH),
        ("equilibrium burner balance", BURNER_OVERREACH),
        ("nozzle back-pressure",
         "The gas reaching the nozzle has less pressure than the air it must push into, so the nozzle \
          cannot expel it. The turbine has used up too much of the pressure (poor efficiencies or a low \
          Tt4), or the nozzle exit pressure asked for is too high."),
        ("root not bracketed", TURBINE_STARVED),
        ("turbine substate not isentropic", TURBINE_STARVED),
        ("efficiency cascade",
         "The efficiency bookkeeping failed. This happens at very low thrust, where the jet is barely \
          faster than the flight speed."),
    ];
    KNOWN.iter().find(|(k, _)| message.contains(k)).map(|(_, v)| v.to_string()).unwrap_or_else(|| {
        "The model stopped on one of its internal checks for this design.".to_string()
    })
}

/// Plain words for a message the model panicked with WHILE FLYING (slice 3). The fly solve's own
/// failure is rung 34's "equilibrium does not bracket": no shaft speed balances turbine against
/// compressor. Its message carries the ends of the speed search — `Phi[Some(ν)]=Some(Φ)` or
/// `Phi[None]=None` — and the plain words read them, because the same message means opposite things:
/// a 27 610-point sweep (2026-10-07, plan § 10.4) found the shaft slowing at every workable speed
/// (below idle), speeding up all the way to the search's top (overspeed), and speeding up where only
/// the SLOWEST speeds were workable — fast flight, low throttle, the compressor heating the air past
/// the throttle setting above them. Each branch is driven by a test (`tests/sandbox_fly.rs`).
/// Anything else falls back to [`explain`].
pub fn explain_fly(message: &str) -> String {
    if !message.contains("equilibrium does not bracket") {
        return explain(message);
    }
    // Each end of the search: `None` (no workable speed found from that side) or `(ν, Φ)`.
    let ends: Vec<Option<(f64, f64)>> = message.split("Phi[").skip(1).map(|part| {
        let inner = |s: &str| s.strip_prefix("Some(").and_then(|r| r.split(')').next()).and_then(|v| v.parse::<f64>().ok());
        let nu = inner(part);
        let phi = part.split("]=").nth(1).and_then(inner);
        nu.zip(phi)
    }).collect();
    const SPOOL_DOWN: &str =
        "At this throttle and flight the turbine cannot keep the compressor turning at any shaft speed: the \
         engine would spool down. This is below idle. Raise the throttle (the turbine-inlet temperature).";
    const OVERSPEED: &str =
        "At this throttle the turbine gives more power than the compressor can absorb at every shaft speed up \
         to 160 % of design: the shaft would overspeed. Lower the throttle.";
    const HOT_AIR: &str =
        "Only the slowest shaft speeds can be worked out here, and at each the turbine still out-pulls the \
         compressor. At any higher speed the compressor heats the air past the turbine-inlet temperature you \
         set, so the burner would have to cool it. This happens at a low throttle in fast flight, where the \
         air arrives already hot. Raise the throttle.";
    const NO_SPEED: &str =
        "No shaft speed gives a workable operating point at this throttle and flight: at every speed the \
         model tries, the burner, the turbine or the nozzle leaves its range. Usually the throttle is too low \
         for the flight; try raising it.";
    match ends.as_slice() {
        [Some((_, a)), Some((_, b))] if *a < 0.0 && *b < 0.0 => SPOOL_DOWN,
        [Some((_, a)), Some((nu_hi, b))] if *a > 0.0 && *b > 0.0 && *nu_hi >= SPEED_LINE_MAX - 0.05 => OVERSPEED,
        [Some((_, a)), Some((_, b))] if *a > 0.0 && *b > 0.0 => HOT_AIR,
        _ => NO_SPEED,
    }.to_string()
}

pub(crate) fn finite(x: f64, what: &str) -> Result<f64, DoesNotRun> {
    if x.is_finite() { Ok(x) } else { Err(DoesNotRun(format!("The model gave a non-finite {what}."))) }
}

/// A value the page may show as "–": a non-finite one goes out as null instead of refusing the run.
pub(crate) fn or_null(x: f64) -> Json {
    if x.is_finite() { Json::Float(x) } else { Json::Null }
}

/// Roadmap A6 — the efficiency split counted on the EQUIVALENT jet speed, so it survives a jet that leaves the nozzle
/// off the outside pressure (derivation: `docs/sandbox/README.md`, slice 1, "An efficiency split that counts the
/// pressure push"). The page's addition only: the model's own split ([`crate::engine::Performance`]) stays as recorded.
#[derive(Clone, Copy, Debug)]
pub struct EquivalentJet {
    /// The speed a fully expanded jet of the same mass would need for the same thrust, m/s.
    pub v_eq: f64,
    /// The jet's kinetic-energy gain at `v_eq`, per unit of fuel energy.
    pub eta_thermal: f64,
    /// Thrust power per that energy gain — computed on its own, not as overall ÷ thermal.
    pub eta_propulsive: f64,
}

/// [`EquivalentJet`] from the specific thrust `fs` (N·s/kg of air), the flight speed `v0`, the jet's fuel-air ratio `f`
/// (all the fuel burnt) and the fuel's heating value `hpr` (J/kg).
pub fn equivalent_jet(fs: f64, v0: f64, f: f64, hpr: f64) -> EquivalentJet {
    let v_eq = (fs + v0) / (1.0 + f);
    let ke_gain = (1.0 + f) * (v_eq * v_eq) - v0 * v0;
    EquivalentJet { v_eq, eta_thermal: ke_gain / (2.0 * f * hpr), eta_propulsive: 2.0 * fs * v0 / ke_gain }
}

/// One bypass ratio of the fuel chart.
pub(crate) fn chart_point_json(c: &FanChartPoint) -> Result<Json, DoesNotRun> {
    let current = match c.current { None => Json::Null,
        Some((t, st)) => jobj! { "tsfc" => finite(t, "TSFC")?, "st_core" => finite(st, "specific thrust")? } };
    let best = match c.best { None => Json::Null,
        Some((pf, t, st, top, wall)) => jobj! { "pi_f" => pf, "tsfc" => finite(t, "TSFC")?,
            "st_core" => finite(st, "specific thrust")?, "at_top" => Json::Int(top as i64), "at_wall" => Json::Int(wall as i64) } };
    Ok(jobj! { "alpha" => c.alpha, "current" => current, "best" => best })
}

/// The page's view of a run, FULL precision.
pub fn outcome_json(o: &Outcome) -> Result<Json, DoesNotRun> {
    let r = &o.result;
    let p = &r.performance;
    let s = &o.settings;
    let mut stations = Vec::new();
    for (l, st) in &r.stations {
        stations.push(jobj! { "label" => *l, "Tt" => finite(st.tt, "temperature")?,
                              "pt" => finite(st.pt, "pressure")?, "far" => finite(st.far, "fuel-air ratio")? });
    }
    let mut ts = Vec::new();
    for &(l, sv, t) in &o.ts {
        ts.push(jobj! { "label" => l, "s" => finite(sv, "entropy")?, "T" => finite(t, "temperature")? });
    }
    let mut curves = Vec::new();
    for c in &o.curves {
        let mut line = Vec::new();
        for &(sv, t) in c {
            line.push(Json::List(vec![Json::Float(finite(sv, "entropy")?), Json::Float(finite(t, "temperature")?)]));
        }
        curves.push(Json::List(line));
    }
    // The TOTAL fuel: the jet's fuel/air ratio — station 4's without an afterburner (the same value), the main burner's
    // plus the afterburner's with one (rung 102).
    let f = r.station("9").far;
    // Rung 109: `specific_thrust` is per TOTAL air and `mdot` the CORE's, so a turbofan's thrust carries (1+α). Without a
    // fan this is the turbojet's line, untouched.
    let thrust = match &o.fan {
        None => finite(p.specific_thrust, "specific thrust")? * o.air(),
        Some(fo) => finite(fo.result.thrust_per_core(), "specific thrust")? * s.mdot,
    };
    // Roadmap A6: on the run's own gas model, so its own heating value (a derived one on the Fork B and equilibrium gases).
    // With a fan, the two-jet split (rung 109).
    let hpr = s.gas.gas().hpr();
    let (eq, v_eq19) = match &o.fan {
        None => (equivalent_jet(p.specific_thrust, r.v0, f, hpr), None),
        Some(fo) => {
            let (e, v) = equivalent_jets(fo.result.core_thrust, fo.result.fan_thrust, fo.result.alpha, r.v0, f, hpr);
            (e, Some(v))
        }
    };
    if let Some(fs) = o.fan.as_ref().and_then(|fo| fo.result.fan.as_ref()) {
        for (l, st) in [("13", &fs.s13), ("19", &fs.exit.state)] {
            stations.push(jobj! { "label" => l, "Tt" => finite(st.tt, "temperature")?,
                                  "pt" => finite(st.pt, "pressure")?, "far" => 0.0 });
        }
    }
    if let Some(m) = &o.mixed {
        for (l, st) in [("13", &m.run.s13), ("16", &m.run.detail.s16)] {
            stations.push(jobj! { "label" => l, "Tt" => finite(st.tt, "temperature")?,
                                  "pt" => finite(st.pt, "pressure")?, "far" => 0.0 });
        }
    }
    let mut j = jobj! {
        "ok" => Json::Int(1),
        "settings" => s.to_json(),
        "ambient" => ambient_json(s.t0, s.p0),
        "pi_d" => s.pi_d(),
        "stations" => Json::List(stations),
        "V0" => finite(r.v0, "flight speed")?, "V9" => finite(r.v9, "jet speed")?,
        "M9" => finite(r.m9, "jet Mach number")?, "T9" => finite(r.t9, "jet temperature")?,
        "p9" => finite(r.p9, "jet pressure")?,
        "specific_thrust" => p.specific_thrust, "thrust" => thrust,
        "fuel_flow" => f * o.air(),
        "tsfc" => finite(p.tsfc, "TSFC")?,
        "eta_brayton" => finite(p.eta_brayton, "efficiency")?,
        "eta_thermal" => finite(p.eta_thermal, "efficiency")?,
        "eta_propulsive" => finite(p.eta_propulsive, "efficiency")?,
        "eta_overall" => finite(p.eta_overall, "efficiency")?,
        "V_eq" => or_null(eq.v_eq), "eta_thermal_eq" => or_null(eq.eta_thermal),
        "eta_propulsive_eq" => or_null(eq.eta_propulsive),
        "ts" => Json::List(ts),
        "ts_burner" => curves[0].clone(),
        "ts_reject" => curves[1].clone(),
    };
    if let (Some(ab), Json::Obj(kv)) = (&o.ab, &mut j) {
        let mut leg = Vec::new();
        for &(sv, t) in &ab.curve {
            leg.push(Json::List(vec![Json::Float(finite(sv, "entropy")?), Json::Float(finite(t, "temperature")?)]));
        }
        kv.push(("ts_afterburner".into(), Json::List(leg)));
        let d = &ab.detail;
        let np = &ab.none.performance;
        let dry = match &ab.dry {
            None => Json::Null,
            Some(dr) => {
                let dp = &dr.performance;
                jobj! {
                    "thrust" => finite(dp.specific_thrust, "specific thrust")? * o.air(),
                    "specific_thrust" => dp.specific_thrust, "tsfc" => finite(dp.tsfc, "TSFC")?,
                    "fuel_flow" => d.f5 * o.air(), "V9" => finite(dr.v9, "jet speed")?,
                    "eta_overall" => finite(dp.eta_overall, "efficiency")?,
                }
            }
        };
        kv.push(("afterburner".into(), jobj! {
            "f_main" => d.f5, "f_ab" => d.f7 - d.f5, "pi_ab" => d.pi_ab, "pi_heat" => d.pi_r,
            "M6" => d.m6, "M7" => d.m7, "passes" => Json::Int(d.passes as i64),
            "a8_ratio" => finite(ab.a8_ratio, "nozzle area ratio")?,
            "dry" => dry,
            "none" => jobj! {
                "thrust" => finite(np.specific_thrust, "specific thrust")? * o.air(), "tsfc" => finite(np.tsfc, "TSFC")?,
            },
        }));
    }
    if let (Some(fo), Json::Obj(kv)) = (&o.fan, &mut j) {
        let tr = &fo.result;
        let fs = tr.fan.as_ref().expect("a fan run carries its bypass stream");
        let best = match &fo.best {
            None => Json::Null,
            Some(b) => jobj! { "pi_f" => b.pi_f, "tsfc" => b.tsfc,
                               "at_top" => Json::Int(b.at_top as i64), "at_wall" => Json::Int(b.at_wall as i64) },
        };
        let mut chart = Vec::new();
        for c in &fo.chart { chart.push(chart_point_json(c)?) }
        let mut ts_fan = Vec::new();
        for &(l, sv, t) in &fo.ts_fan {
            ts_fan.push(jobj! { "label" => l, "s" => finite(sv, "entropy")?, "T" => finite(t, "temperature")? });
        }
        kv.push(("fan".into(), jobj! {
            "alpha" => tr.alpha, "mdot_bypass" => tr.alpha * s.mdot,
            "Tt13" => finite(fs.s13.tt, "temperature")?, "pt13" => finite(fs.s13.pt, "pressure")?,
            "V19" => finite(fs.exit.v9, "fan jet speed")?, "M19" => finite(fs.exit.m9, "fan jet Mach number")?,
            "T19" => finite(fs.exit.t9, "fan jet temperature")?, "p19" => finite(fs.exit.p9, "fan jet pressure")?,
            "core_thrust" => finite(tr.core_thrust, "core thrust")?, "fan_thrust" => finite(tr.fan_thrust, "fan thrust")?,
            "thrust_per_core" => finite(tr.thrust_per_core(), "specific thrust")?,
            "V_eq19" => or_null(v_eq19.unwrap_or(f64::NAN)),
            "best" => best,
            "chart" => Json::List(chart),
        }));
        kv.push(("ts_fan".into(), Json::List(ts_fan)));
    }
    if let (Some(m), Json::Obj(kv)) = (&o.mixed, &mut j) {
        kv.push(("mixer".into(), crate::sandbox_mixed::json(o, m)?));
    }
    if let (Some(c), Json::Obj(kv)) = (&o.cooled, &mut j) {
        kv.push(("cooling".into(), crate::sandbox_cooled_design::json(o, c)?));
    }
    Ok(j)
}

/// The four connected flight knobs for raw `T0`/`p0` — `Null` when `p0` lies outside the
/// standard atmosphere used (the page then shows only the raw values).
pub fn ambient_json(t0: f64, p0: f64) -> Json {
    let (_, p_lo) = atmosphere::standard(atmosphere::Z_MAX);
    let (_, p_hi) = atmosphere::standard(atmosphere::Z_MIN);
    if !(p0 >= p_lo && p0 <= p_hi && t0.is_finite()) {
        return Json::Null;
    }
    let a = Ambient::from_ambient(t0, p0);
    jobj! { "altitude" => a.altitude, "delta_t" => a.delta_t, "T0" => a.t0, "p0" => a.p0 }
}

fn refusal(reason: &str) -> Json {
    jobj! { "ok" => Json::Int(0), "reason" => reason }
}

/// The ONE entry point the browser shell exports. `request` is a JSON object with an `"op"`:
///
/// - `{"op":"defaults"}` → the opening settings.
/// - `{"op":"run","settings":{…}}` → a run, or `{"ok":0,"reason":…}` for a design that does not
///   run by [`precheck`]. A design that fails INSIDE the model panics (the browser shell turns
///   that into a message; see `explain`).
/// - `{"op":"atmosphere","altitude":…,"delta_t":…}` → `T0`/`p0` for those knobs;
///   `{"op":"atmosphere","T0":…,"p0":…}` → the altitude and deviation they read as.
/// - `{"op":"explain","message":…}` → [`explain`]'s plain words; with `"view":"fly"`, [`explain_fly`]'s.
/// - `{"op":"range"}` → the atmosphere's altitude range, for the page's slider.
///
/// Slice 3, flying the design's frozen hardware (`fly` settings: [`FlySettings::from_json`]):
/// - `{"op":"fly_defaults"}` → the opening fly settings.
/// - `{"op":"fly","fly":{…}}` → one operating point ([`fly_json`]), or a plain-words refusal.
/// - `{"op":"running_point","fly":{…}}` → the spool equilibrium alone at the fly throttle (no
///   station table) — the page streams the running line point by point with it.
/// - `{"op":"running_grid","fly":{…}}` → the throttle grid of the running line.
/// - `{"op":"map_lines","fly":{…}}` → the compressor map's speed lines and stall line.
/// - `blade_defaults`, `blade_size`, `blade_grid`, `blade_lever` (each with `"blades":{…}`; the last
///   also `"Tt4"`) → slice 2's blade view, [`crate::sandbox_blades::call_op`]. `explain` with
///   `"view":"blades"` → [`crate::sandbox_blades::explain_blades`].
/// - `slam_defaults`, `slam` (with `"slam":{…}`) → slice 4's throttle slam,
///   [`crate::sandbox_transient::call_op`].
/// - `controls_defaults`, `controls` (with `"controls":{…}`) → slice 4 (B)'s two-shaft *Controls*
///   view, [`crate::sandbox_controls::call_op`]. `explain` with `"view":"controls"` →
///   [`crate::sandbox_controls::explain_controls`].
/// - `burner_defaults`, `burner_inlet`, `burner`, `burner_path`, `burner_nozzle`, `burner_air`, `burner_grid` (with
///   `"settings":{…}` — the design — and `"burner":{…}`) → slice 5's burner view,
///   [`crate::sandbox_burner::call_op`]. `explain` with `"view":"burner"` →
///   [`crate::sandbox_burner::explain_burner`].
/// - `cooling_defaults`, `cooling_point` (with `"cooling":{…}` and `"Tt4"`), `cooling_knob` → the *Cool the
///   turbine* view (rung 93), [`crate::sandbox_cooling::call_op`]. `explain` with `"view":"cooling"` →
///   [`crate::sandbox_cooling::explain_cooling`].
/// - `cutaway`, `cutaway_flame` (with `"settings":{…}` — the design — and optionally `"ideal":1`) → the *Engine*
///   view (roadmap A9), [`crate::sandbox_cutaway::call_op`].
/// - `cooled_fan_point` (with `"settings":{…}` and `"alpha"`) → one bypass ratio of the fan chart with the cooling air
///   charged (rung 112), [`crate::sandbox_cooled_design::call_op`].
/// - `mixer_fan` (with `"settings":{…}`) → the fan ratios at which a mixed exhaust runs (rung 115),
///   [`crate::sandbox_mixed::call_op`].
/// - `rotors` → the rotors' weights and the seconds in a `τ` (rung 113), [`crate::sandbox_seconds::call_op`].
pub fn call(request: &str) -> String {
    let req = Json::parse(request);
    let op = match req.get("op") { Some(Json::Str(s)) => s.as_str(), _ => "" };
    let num = |k: &str| match req.get(k) {
        Some(Json::Float(x)) => Some(*x),
        Some(Json::Int(n)) => Some(*n as f64),
        _ => None,
    };
    let out = match op {
        // The page reads every knob's opening value here, so rung 102's five and rung 109's five ride along even at
        // their defaults (a run's reply echoes them only off their defaults).
        "defaults" => {
            let (s, mut j) = (Settings::defaults(), Settings::defaults().to_json());
            if let Json::Obj(kv) = &mut j {
                kv.push(("afterburner".into(), Json::Int(0)));
                for (k, v) in [("Tt7", s.tt7), ("eta_ab", s.eta_ab), ("pi_fh", s.pi_fh), ("M6", s.m6),
                               ("alpha", s.alpha), ("pi_f", s.pi_f), ("eta_f", s.eta_f), ("e_f", s.e_f), ("pi_fn", s.pi_fn),
                               ("mix_mach", s.mix_mach), ("pi_bd", s.pi_bd), ("pi_mf", s.pi_mf),
                               ("cool_stages", s.cool_stages), ("cool_loading", s.cool_loading), ("cool_pre_swirl", s.cool_pre_swirl),
                               ("rotor_exit_mach", s.rotor_exit_mach), ("rotor_hub_tip", s.rotor_hub_tip), ("rotor_safety", s.rotor_safety)] {
                    kv.push((k.into(), Json::Float(v)));
                }
                kv.push(("cooling".into(), Json::Int(0)));
                kv.push(("mixed".into(), Json::Int(0)));
            }
            j
        }
        "run" => {
            let empty = Json::Obj(Vec::new());
            match Settings::from_json(req.get("settings").unwrap_or(&empty)) {
                Err(e) => refusal(&e),
                Ok(s) => match run(&s).and_then(|o| outcome_json(&o)) {
                    Ok(j) => j,
                    Err(DoesNotRun(m)) => refusal(&m),
                },
            }
        }
        "atmosphere" => match (num("altitude"), num("delta_t"), num("T0"), num("p0")) {
            (Some(z), Some(dt), _, _) => {
                if !(atmosphere::Z_MIN..=atmosphere::Z_MAX).contains(&z) || !dt.is_finite() {
                    refusal("altitude outside the standard atmosphere used")
                } else {
                    let a = Ambient::from_altitude(z, dt);
                    jobj! { "altitude" => a.altitude, "delta_t" => a.delta_t, "T0" => a.t0, "p0" => a.p0 }
                }
            }
            (_, _, Some(t0), Some(p0)) => match ambient_json(t0, p0) {
                Json::Null => refusal("pressure outside the standard atmosphere used"),
                j => j,
            },
            _ => refusal("atmosphere needs altitude + delta_t, or T0 + p0"),
        },
        "explain" => match req.get("message") {
            Some(Json::Str(m)) if matches!(req.get("view"), Some(Json::Str(v)) if v == "fly") => jobj! { "plain" => explain_fly(m) },
            Some(Json::Str(m)) if matches!(req.get("view"), Some(Json::Str(v)) if v == "blades") =>
                jobj! { "plain" => crate::sandbox_blades::explain_blades(m) },
            Some(Json::Str(m)) if matches!(req.get("view"), Some(Json::Str(v)) if v == "blades_lever") =>
                jobj! { "plain" => crate::sandbox_blades::lever_words(m) },
            Some(Json::Str(m)) if matches!(req.get("view"), Some(Json::Str(v)) if v == "controls") =>
                jobj! { "plain" => crate::sandbox_controls::explain_controls(m) },
            Some(Json::Str(m)) if matches!(req.get("view"), Some(Json::Str(v)) if v == "burner") =>
                jobj! { "plain" => crate::sandbox_burner::explain_burner(m) },
            Some(Json::Str(m)) if matches!(req.get("view"), Some(Json::Str(v)) if v == "cooling") =>
                jobj! { "plain" => crate::sandbox_cooling::explain_cooling(m) },
            Some(Json::Str(m)) => jobj! { "plain" => explain(m) },
            _ => refusal("explain needs a message"),
        },
        "range" => jobj! { "z_min" => atmosphere::Z_MIN, "z_max" => atmosphere::Z_MAX },
        // Rung 102's four keys ride along at their opening values (a fly reply echoes them only off their defaults).
        "fly_defaults" => {
            let (d, mut j) = (FlySettings::defaults(), FlySettings::defaults().to_json());
            if let Json::Obj(kv) = &mut j {
                kv.extend(d.ab_defaults_json());
                // Rung 111: the fan's chart and stall line, so the page has a value to show (the settings' own JSON
                // leaves a default out).
                kv.push(("fan_map".into(), Json::Str(d.fan_map.key().into())));
                kv.push(("phi_surge_fan".into(), Json::Float(d.phi_surge_fan)));
                // Rung 112.
                kv.push(("cooling".into(), Json::Str("off".into())));
                kv.push(("cool_line".into(), Json::Str("point".into())));
            }
            j
        }
        "fly" | "running_point" | "running_grid" | "map_lines" => {
            let empty = Json::Obj(Vec::new());
            match FlySettings::from_json(req.get("fly").unwrap_or(&empty)) {
                Err(e) => refusal(&e),
                Ok(s) => match fly_precheck(&s) {
                    Err(DoesNotRun(m)) => refusal(&m),
                    Ok(()) => match op {
                        // RUNG 116: a mixed exhaust.
                        "fly" if crate::sandbox_mixed_fly::mixed(&s) => crate::sandbox_mixed_fly::fly_json(&s).unwrap_or_else(|DoesNotRun(m)| refusal(&m)),
                        "running_point" if crate::sandbox_mixed_fly::mixed(&s) => crate::sandbox_mixed_fly::running_point_json(&s),
                        "map_lines" if crate::sandbox_mixed_fly::mixed(&s) => crate::sandbox_mixed_fly::engine(&s)
                            .map_or_else(|DoesNotRun(m)| refusal(&m), |e| crate::sandbox_two_shaft::map_lines_of(e.ft())),
                        // RUNG 111: a fan ratio above 1 or a bypass stream flies two shafts on two charts.
                        "fly" if crate::sandbox_two_shaft::two_shafts(&s) => match if s.cooling.is_some() {
                            sandbox_cooled_fly::fly_two_json(&s)
                        } else {
                            crate::sandbox_two_shaft::fly_json(&s)
                        } {
                            Ok(j) => j,
                            Err(DoesNotRun(m)) => refusal(&m),
                        },
                        "fly" => match fly(&s).and_then(|o| fly_json(&o)) {
                            Ok(j) => j,
                            Err(DoesNotRun(m)) => refusal(&m),
                        },
                        "running_point" if s.cooling.is_some() => sandbox_cooled_fly::running_point_json(&s),
                        "running_point" if crate::sandbox_two_shaft::two_shafts(&s) =>
                            crate::sandbox_two_shaft::running_point_json(&s),
                        "running_point" => running_point_json(&s),
                        // Rung 112 (D46): the cooled engine on the equilibrium gas draws its point only, unless asked.
                        "running_grid" if sandbox_cooled_fly::no_line(&s).is_some() =>
                            jobj! { "no_line" => sandbox_cooled_fly::no_line(&s).unwrap() },
                        "running_grid" => Json::List(running_line_grid(&s).into_iter().map(Json::Float).collect()),
                        _ if crate::sandbox_two_shaft::two_shafts(&s) => crate::sandbox_two_shaft::map_lines(&s),
                        _ => map_lines(&s),
                    },
                },
            }
        }
        other => crate::sandbox_blades::call_op(other, &req)
            .or_else(|| crate::sandbox_transient::call_op(other, &req))
            .or_else(|| crate::sandbox_controls::call_op(other, &req))
            .or_else(|| crate::sandbox_burner::call_op(other, &req))
            .or_else(|| crate::sandbox_cooling::call_op(other, &req))
            .or_else(|| crate::sandbox_cutaway::call_op(other, &req))
            .or_else(|| crate::sandbox_cooled_design::call_op(other, &req))
            .or_else(|| crate::sandbox_mixed::call_op(other, &req))
            .or_else(|| crate::sandbox_seconds::call_op(other, &req))
            .unwrap_or_else(|| refusal(&format!("unknown op {other:?}"))),
    };
    out.dump_compact()
}

// ---------------------------------------------------------------------------------------------
// Slice 3 — FLY THE ENGINE YOU DESIGNED (`docs/plans/sandbox-plan.md` § 10).
//
// The design's hardware is frozen — the turbine and nozzle throat areas, the design flow and speed
// references — and the throttle and the flight move. The engine finds its own operating point.
// ONE solver, chosen by measurement (§ 10.1): rung 34's spool equilibrium on a rung-32 map, with
// rung 36's stall margin read off the solved point. It handles both nozzle branches; rung 32's map
// matcher does not, and stays off the page.

/// The compressor maps the fly view offers: rung 34's three surge-realistic shapes, as equals. The
/// model has no measured map; each is a representative shape, disclosed as such on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapShape {
    /// Curvature concentrated in flow (`ComponentMap::surge_flow`).
    Flow,
    /// Curvature concentrated in pressure (`ComponentMap::surge_pressure`).
    Pressure,
    /// A tilted efficiency island (`ComponentMap::surge_tilted`).
    Tilted,
    /// RUNG 118: NASA's readings, its two-stage fan's on the fan's knob and its compressor 74A's on the HP compressor's. Two shafts,
    /// steady and slammed ([`FlySettings::charts`], [`measured_refusal`]). Not in [`ALL`](Self::ALL), the invented shapes.
    Nasa,
}

impl MapShape {
    pub const ALL: [MapShape; 3] = [MapShape::Flow, MapShape::Pressure, MapShape::Tilted];

    pub fn key(self) -> &'static str {
        match self { MapShape::Flow => "flow", MapShape::Pressure => "pressure", MapShape::Tilted => "tilted", MapShape::Nasa => "nasa" }
    }

    fn from_key(k: &str) -> Result<Self, String> {
        MapShape::ALL.into_iter().chain([MapShape::Nasa]).find(|m| m.key() == k).ok_or_else(|| format!("unknown map shape {k:?}"))
    }

    pub fn map(self) -> ComponentMap {
        match self {
            MapShape::Flow => ComponentMap::surge_flow(),
            MapShape::Pressure => ComponentMap::surge_pressure(),
            MapShape::Tilted => ComponentMap::surge_tilted(),
            MapShape::Nasa => panic!("rung-118: which machine was measured depends on the knob: FlySettings::charts"),
        }
    }
}

/// Every knob of the fly view: the design whose hardware is frozen, then what moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlySettings {
    /// The design (slice 1's knobs). Its nozzle and gas are overridden when the hardware is
    /// captured — see [`FlySettings::capture`].
    pub design: Settings,
    /// The gas the engine is flown on. Opens on the thermally-perfect gas (user decision,
    /// plan § 10.7: live at 10–45 ms a point, where equilibrium takes 0.5–2.5 s).
    pub gas: GasModel,
    /// The throttle: turbine-inlet temperature, K.
    pub tt4: f64,
    /// The flight: ambient static temperature (K), pressure (Pa), Mach number.
    pub t0: f64,
    pub p0: f64,
    pub m0: f64,
    pub map: MapShape,
    /// The stall line's flow coefficient — rung 36's ONE chosen constant, a knob here because the
    /// model has no data for it (user decision, plan § 10.7). Only the margin's TREND is load-bearing.
    pub phi_surge: f64,
    /// RUNG 102 — an afterburner on the engine you fly: `None` not fitted (the shipped plant, untouched), or fitted
    /// unlit or lit (`afterburner::FlyAfterburner`). Its hardware knobs (`η_AB`, `π_fh`, `M6`) are the design's; the
    /// temperature it burns to is FLOWN, like the throttle.
    pub ab: Option<AbMode>,
    pub tt7: f64,
    /// The nozzle throat over the dry throat (1 = held), unless `a8_match` opens it by the rule.
    pub a8_ratio: f64,
    pub a8_match: bool,
    /// RUNG 105: what sets the HP turbine vane's flow — the old choked vane (the default) or the reaction law. Written to
    /// a reply only off its default.
    pub hp_vane: HpVane,
    /// RUNG 111 — on TWO shafts (`sandbox_two_shaft::two_shafts`), the fan's chart shape and stall line; `map` and
    /// `phi_surge` are then the HP compressor's (on one shaft, the one compressor's, as before). Written to a reply only
    /// off their defaults (every earlier reply keeps its bytes).
    pub fan_map: MapShape,
    pub phi_surge_fan: f64,
    /// RUNG 112 — the turbine's cooling air charged (`sandbox_cooled_fly`, one shaft or two): `None` off (the shipped plant,
    /// untouched), or on, re-set at every point or fixed at the design. Written to a reply only off its default.
    pub cooling: Option<Shares>,
    /// With the cooling air on the EQUILIBRIUM gas, one shaft: draw the whole running line (17 points of seconds each) instead of
    /// the chosen point only (the default; the user's decision D46). Every other gas, and two shafts, always draw it.
    pub cool_line_full: bool,
}

/// Where the page's stall-line knob opens: rung 36's own panel value.
pub const PHI_SURGE_DEFAULT: f64 = 0.65;

impl FlySettings {
    /// Flying the opening design at its own design point.
    pub fn defaults() -> Self {
        Self::at_design(Settings::defaults())
    }

    /// RUNG 111: the opening design with the fan ratio at 1 — the ONE-shaft engine (`fly`, rung 34's spool on a rung-32
    /// map), the page's only engine before rung 111 and still its engine for such a design. The opening design itself
    /// (fan ratio 1.6) flies two shafts (`sandbox_two_shaft`).
    pub fn one_shaft() -> Self {
        Self::at_design(Settings { pi_f: 1.0, ..Settings::defaults() })
    }

    /// Flying `design` at its own design point (the reduce: shaft speed 1, `π_c` = design).
    ///
    /// RUNG 112: the design's own cooling switch is dropped here: *Fly it* charges by [`FlySettings::cooling`] alone.
    pub fn at_design(design: Settings) -> Self {
        let design = Settings { cooling: false, ..design };
        FlySettings { design, gas: GasModel::ThermallyPerfect, tt4: design.tt4, t0: design.t0,
                      p0: design.p0, m0: design.m0, map: MapShape::Flow, phi_surge: PHI_SURGE_DEFAULT,
                      ab: None, tt7: design.tt7, a8_ratio: 1.0, a8_match: false, hp_vane: HpVane::default(),
                      fan_map: MapShape::Flow, phi_surge_fan: PHI_SURGE_DEFAULT, cooling: None, cool_line_full: false }
    }

    /// The two compressors' charts on two shafts, the fan's first: each shape with its typed stall line, or NASA's readings with their
    /// own (rung 118).
    pub fn charts(&self) -> (ComponentMap, ComponentMap) {
        use crate::measured_chart::MeasuredChart;
        let one = |shape: MapShape, typed: f64, nasa: fn() -> &'static MeasuredChart| match shape {
            MapShape::Nasa => ComponentMap::measured(nasa()),
            formula => formula.map().with_phi_surge(typed),
        };
        (one(self.fan_map, self.phi_surge_fan, MeasuredChart::fan), one(self.map, self.phi_surge, MeasuredChart::core))
    }

    /// The afterburner flown: the design's hardware knobs, this flight's temperature.
    pub fn afterburner(&self) -> Afterburner { Afterburner { tt7: self.tt7, ..self.design.ab() } }

    /// The throat setting.
    pub fn throat(&self) -> Throat { if self.a8_match { Throat::Match } else { Throat::Held(self.a8_ratio) } }

    /// Rung 102's four keys at their opening values — the `fly_defaults` reply carries them even there (a fly reply's
    /// settings echo writes them only off their defaults, so every earlier reply keeps its bytes).
    pub fn ab_defaults_json(&self) -> Vec<(String, Json)> {
        vec![("ab".into(), Json::Str("none".into())), ("Tt7".into(), Json::Float(self.design.tt7)),
             ("a8_ratio".into(), Json::Float(1.0)), ("a8_match".into(), Json::Int(0))]
    }

    /// The design the hardware is captured from: the user's, on the fly gas, with a FIXED
    /// CONVERGENT nozzle — capturing hardware needs a throat area (rung 30/31), so the design
    /// numbers here can differ from slice 1's "fully expanded" default. The page shows both.
    pub fn capture(&self) -> Settings {
        Settings { gas: self.gas, nozzle: NozzleMode::Convergent, cooling: false, ..self.design }
    }

    pub fn flight(&self) -> FlightCondition { FlightCondition::new(self.t0, self.p0, self.m0) }

    pub fn to_json(&self) -> Json {
        let mut j = jobj! {
            "design" => self.design.to_json(), "gas" => self.gas.key(), "Tt4" => self.tt4,
            "T0" => self.t0, "p0" => self.p0, "M0" => self.m0, "map" => self.map.key(),
            "phi_surge" => self.phi_surge,
        };
        // Rung 102's four, only off their defaults (every earlier fly and slam reply keeps its bytes).
        if let Json::Obj(kv) = &mut j {
            if let Some(m) = self.ab {
                kv.push(("ab".into(), Json::Str(if m == AbMode::Lit { "lit" } else { "unlit" }.into())));
            }
            if self.tt7 != self.design.tt7 { kv.push(("Tt7".into(), Json::Float(self.tt7))); }
            if self.a8_ratio != 1.0 { kv.push(("a8_ratio".into(), Json::Float(self.a8_ratio))); }
            if self.a8_match { kv.push(("a8_match".into(), Json::Int(1))); }
        }
        // Rung 105's, likewise.
        self.hp_vane.push_json(&mut j);
        // Rung 111's two, likewise.
        if let Json::Obj(kv) = &mut j {
            if self.fan_map != MapShape::Flow { kv.push(("fan_map".into(), Json::Str(self.fan_map.key().into()))); }
            if self.phi_surge_fan != PHI_SURGE_DEFAULT { kv.push(("phi_surge_fan".into(), Json::Float(self.phi_surge_fan))); }
            // Rung 112's two, likewise.
            if self.cooling.is_some() { kv.push(("cooling".into(), Json::Str(sandbox_cooled_fly::key(self.cooling).into()))); }
            if self.cool_line_full { kv.push(("cool_line".into(), Json::Str("full".into()))); }
        }
        j
    }

    /// Read fly settings; a missing key keeps its default. A missing `design` is the opening
    /// design, and a missing flight/throttle is that design's own point.
    pub fn from_json(j: &Json) -> Result<Self, String> {
        let design = match j.get("design") { Some(d) => Settings::from_json(d)?, None => Settings::defaults() };
        let mut s = FlySettings::at_design(design);
        let num = |k: &str, into: &mut f64| -> Result<(), String> {
            match j.get(k) {
                None => Ok(()),
                Some(Json::Float(x)) => { *into = *x; Ok(()) }
                Some(Json::Int(n)) => { *into = *n as f64; Ok(()) }
                Some(other) => Err(format!("setting {k:?} must be a number, got {other:?}")),
            }
        };
        num("Tt4", &mut s.tt4)?;
        num("T0", &mut s.t0)?;
        num("p0", &mut s.p0)?;
        num("M0", &mut s.m0)?;
        num("phi_surge", &mut s.phi_surge)?;
        num("phi_surge_fan", &mut s.phi_surge_fan)?;
        num("Tt7", &mut s.tt7)?;
        num("a8_ratio", &mut s.a8_ratio)?;
        match j.get("ab") {
            None => {}
            Some(Json::Str(k)) if k == "none" => s.ab = None,
            Some(Json::Str(k)) if k == "unlit" => s.ab = Some(AbMode::Unlit),
            Some(Json::Str(k)) if k == "lit" => s.ab = Some(AbMode::Lit),
            Some(o) => return Err(format!("setting \"ab\" must be \"none\", \"unlit\" or \"lit\", got {o:?}")),
        }
        match j.get("a8_match") {
            None => {}
            Some(Json::Int(n)) if *n == 0 || *n == 1 => s.a8_match = *n == 1,
            Some(o) => return Err(format!("switch \"a8_match\" must be 0 or 1, got {o:?}")),
        }
        match j.get("gas") {
            None => {}
            Some(Json::Str(g)) => s.gas = GasModel::from_key(g)?,
            Some(o) => return Err(format!("setting \"gas\" must be text, got {o:?}")),
        }
        match j.get("map") {
            None => {}
            Some(Json::Str(m)) => s.map = MapShape::from_key(m)?,
            Some(o) => return Err(format!("setting \"map\" must be text, got {o:?}")),
        }
        match j.get("fan_map") {
            None => {}
            Some(Json::Str(m)) => s.fan_map = MapShape::from_key(m)?,
            Some(o) => return Err(format!("setting \"fan_map\" must be text, got {o:?}")),
        }
        match j.get("cooling") {
            None => {}
            Some(Json::Str(k)) => s.cooling = sandbox_cooled_fly::from_key(k)?,
            Some(o) => return Err(format!("setting \"cooling\" must be text, got {o:?}")),
        }
        match j.get("cool_line") {
            None => {}
            Some(Json::Str(k)) if k == "point" || k == "full" => s.cool_line_full = k == "full",
            Some(o) => return Err(format!("setting \"cool_line\" must be \"point\" or \"full\", got {o:?}")),
        }
        s.hp_vane = HpVane::from_json(j, s.hp_vane)?;
        Ok(s)
    }
}

/// The checks made before the fly solve. The design itself must run (slice 1's [`precheck`], on
/// the captured design), and the off-design solver's own limits are named in plain words.
pub fn fly_precheck(s: &FlySettings) -> Result<(), DoesNotRun> {
    let no = |m: &str| Err(DoesNotRun(m.to_string()));
    measured_refusal(s)?;
    // RUNG 111: a turbofan flies (two shafts, `sandbox_two_shaft`); that engine's own refusals are there.
    crate::sandbox_two_shaft::precheck(s)?;
    if s.design.compressor_polytropic || s.design.turbine_polytropic {
        return no("Flying the engine uses the isentropic efficiencies: the off-design solver reads the \
                   compressor and turbine through them. Switch both efficiency knobs to isentropic.");
    }
    precheck(&s.capture()).map_err(|DoesNotRun(m)| DoesNotRun(format!("The design does not run: {m}")))?;
    let named = [("Tt4", s.tt4), ("T0", s.t0), ("p0", s.p0), ("M0", s.m0), ("phi_surge", s.phi_surge),
                 ("phi_surge_fan", s.phi_surge_fan)];
    if let Some((k, _)) = named.iter().find(|(_, v)| !v.is_finite()) {
        return Err(DoesNotRun(format!("Setting {k} is not a number.")));
    }
    s.hp_vane.check().map_err(DoesNotRun)?;
    if s.ab.is_some() && s.hp_vane != HpVane::Pin {
        return no("The afterburner on Fly it runs with the HP turbine's vanes choked (the old model) only: under the \
                   reaction law the vanes' flow depends on how far the turbine expands, and that depends on the lit \
                   nozzle — a solve not built yet. Set the HP turbine vanes back to choked, or remove the afterburner.");
    }
    if s.t0 <= 0.0 || s.p0 <= 0.0 {
        return no("Ambient temperature and pressure must be above zero.");
    }
    // Mach 0 is the standing engine: the solver's switch (`OffDesignMatcher::standing`, set in `fly_solver`).
    if s.m0 < 0.0 {
        return no("Flight Mach number cannot be below zero.");
    }
    if s.tt4 <= 0.0 {
        return no("The throttle (turbine-inlet temperature) must be above zero.");
    }
    if !(s.phi_surge > 0.0 && s.phi_surge < 1.0) {
        return no("The stall line must sit between 0 and 1 in flow coefficient: below the design \
                   flow (1), above no flow (0).");
    }
    if crate::sandbox_two_shaft::two_shafts(s) && !(s.phi_surge_fan > 0.0 && s.phi_surge_fan < 1.0) {
        return no("The fan's stall line must sit between 0 and 1 in flow coefficient: below the design flow (1),                    above no flow (0).");
    }
    if s.ab.is_some() {
        ab_precheck(&s.afterburner())?;
        if !s.a8_match && !(1.0..=2.0).contains(&s.a8_ratio) {
            return no("The nozzle throat opens from its dry size (1) to twice it (2).");
        }
    }
    // The throttle must at least beat the air's own temperature at the compressor face: below it no
    // shaft speed can work, and the solver could only say "no workable speed" (measured, plan § 10.4).
    let d = s.capture();
    let fs = build_turbojet(d.gas.gas(), d.pi_c, d.tt4, d.p0, d.losses());
    let (st0, _) = if s.m0 == 0.0 { fs.freestream_or_static(&s.flight(), d.mdot) } else {
        fs.try_freestream(&s.flight(), d.mdot)
            .map_err(|e| DoesNotRun(format!("The freestream could not be formed: {}", e.0)))?
    };
    if s.tt4 <= st0.tt {
        return Err(DoesNotRun(format!(
            "The throttle ({:.0} K) is not above the temperature the air already has entering the compressor \
             ({:.0} K, heated by the flight speed), so the burner would have to cool it before it is even \
             compressed. Raise the throttle.", s.tt4, st0.tt)));
    }
    Ok(())
}

/// RUNG 118: where NASA's measured charts are not built in yet, in words.
fn measured_refusal(s: &FlySettings) -> Result<(), DoesNotRun> {
    let two = crate::sandbox_two_shaft::two_shafts(s);
    if s.map != MapShape::Nasa && (s.fan_map != MapShape::Nasa || !two) { return Ok(()); }
    let no = |m: &str| Err(DoesNotRun(m.to_string()));
    if !two {
        return no("NASA's measured charts are for the engine with two shafts: one was measured on a fan, the other on a core compressor. \
                   Pick one of the invented chart shapes, or set the fan pressure ratio above 1 on the Design view.");
    }
    if s.ab.is_some() && s.design.mixer().is_none() {
        return no("The afterburner of the two-shaft engine without a mixed exhaust is not built for NASA's measured charts yet. Pick one of \
                   the invented chart shapes, or remove the afterburner.");
    }
    Ok(())
}

/// The stall margin at a fly point — or why there is none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stall {
    /// Rung 36's two definitions: the pressure-ratio headroom at constant SPEED and at constant FLOW.
    /// The constant-flow one reads a DIFFERENT speed line, `n·φ_op/φ_surge` — with a low stall line,
    /// a compressor spun at several times design, whose exit the gas tables may refuse. Then it is
    /// `None`: a reading the model cannot make, not a crash.
    Margin { sm_n: f64, sm_flow: Option<f64> },
    /// The nozzle is unchoked: rung 36's surge margin is a choked-branch reading only.
    Unchoked,
    /// The stall line the user set is at or beyond this operating point's flow coefficient.
    PastStallLine,
    /// The stall line sits where the map's speed line does no work (rung 36's `tau_c <= 1` edge).
    OffMap,
}

/// One fly run.
pub struct FlyOutcome {
    pub settings: FlySettings,
    /// The captured design's own run (convergent nozzle, fly gas) — the "before" the page compares.
    pub design: EngineResult,
    /// The operating point, rebuilt forward through the real components.
    pub result: EngineResult,
    /// The spool equilibrium it was rebuilt from.
    pub point: SpoolPoint,
    pub stall: Stall,
    pub ts: Vec<(&'static str, f64, f64)>,
    pub curves: [Vec<(f64, f64)>; 2],
    /// Rung 102, with the afterburner fitted.
    pub ab: Option<FlyAb>,
    /// Rung 112, with the turbine's cooling air charged (`design` is then the COOLED design's run).
    pub cooled: Option<FlyCooled>,
}

/// The fields of rung 34's equilibrium the page reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpoolPoint {
    /// Shaft speed over design.
    pub nu: f64,
    /// Corrected speed and corrected-flow ratio (design = 1), and the flow coefficient `m/n`.
    pub n: f64,
    pub m: f64,
    pub phi: f64,
    pub pi_c: f64,
    pub eta_c: f64,
    pub eta_t: f64,
    pub mdot_air: f64,
    pub thrust: f64,
    pub choked: bool,
}

/// [`fly_solver`], a design with next to no thrust (whose efficiencies do not close) refused in words first.
pub(crate) fn try_fly_solver(s: &FlySettings) -> Result<SpoolTransient, DoesNotRun> {
    let d = s.capture();
    build_turbojet(d.gas.gas(), d.pi_c, d.tt4, d.p0, d.losses()).try_run(&d.flight(), d.mdot)
        .map_err(|e| DoesNotRun(format!("The design does not run: {}", explain(&e.0))))?;
    Ok(fly_solver(s))
}

/// Capture the hardware and build the solver for this flight. A FRESH solver every call: the
/// reacting/equilibrium gases memoise per fuel-air ratio and never forget, so a long-lived solver
/// carries a growing memo (plan § 10.5); a capture costs ~1.5 ms.
///
/// The nozzle pushes against THIS flight's ambient pressure — the matchers do that themselves since
/// 2026-10-16. Until then they kept the design run's ambient and this function overrode it; the
/// sandbox was the first caller to change altitude with the hardware frozen (plan §§ 10.8, 26).
pub fn fly_solver(s: &FlySettings) -> SpoolTransient {
    let d = s.capture();
    let engine = build_turbojet(d.gas.gas(), d.pi_c, d.tt4, d.p0, d.losses());
    let st = SpoolTransient::new(engine, d.flight(), d.mdot, s.map.map());
    // The standing engine (roadmap A3): this solver may be flown at Mach 0. It changes nothing at any other flight.
    st.inner.inner.standing.set(true);
    // RUNG 105: the HP vane's law, recaptured on this design (the default — the old pin — captures nothing new).
    if s.hp_vane != st.inner.inner.hp_vane() {
        st.inner.inner.set_hp_vane(s.hp_vane);
    }
    st
}

/// The top of rung 34's shaft-speed search (`SpoolTransient::find_equilibrium_nu` marches 0.30–1.60
/// of design) — where [`explain_fly`] tells overspeed from a search cut short.
pub const SPEED_LINE_MAX: f64 = 1.6;

/// `SpoolTransient::pi_c_map`, COPIED with the gas tables' fallible inverse: the original panics when
/// a far speed line's exit leaves the tables, and a panic in the browser kills the whole fly point
/// for one secondary reading. Same arithmetic, same order — `tests/sandbox_fly.rs` holds it equal to
/// the original bit for bit wherever the original answers.
pub fn try_pi_c_map(st: &SpoolTransient, cmap: &ComponentMap, n: f64, phi: f64, tt2: f64) -> Option<f64> {
    let mm = &st.inner.inner;
    let gas = mm.gas();
    let tau_c = 1.0 + (st.inner.tau_c_d - 1.0) * cmap.psi(phi) * n * n;
    if !(tau_c > 1.0) {
        return None;
    }
    let tt3 = tt2 * tau_c;
    let eta_c = cmap.eta_c_at(mm.eta_c, phi, n);
    let (h2, h3) = (gas.h_c(tt2), gas.h_c(tt3));
    let tt3s = gas.try_t_from_h_c(h2 + eta_c * (h3 - h2)).ok()?;
    Some(gas.pr_c(tt3s) / gas.pr_c(tt2))
}

/// Rung 36's margin read off an ALREADY-SOLVED equilibrium — `SpoolTransient::surge_margin`'s own
/// arithmetic without its second equilibrium solve (which doubled the cost), and with its two
/// asserts returned as readings. `tests/sandbox.rs` holds it equal to `surge_margin`.
pub fn stall_reading(st: &SpoolTransient, eq: &crate::spool::Instant, cmap: &ComponentMap) -> Stall {
    if eq.branch != Branch::Choked {
        return Stall::Unchoked;
    }
    let phi_s = cmap.phi_surge;
    if !(phi_s < eq.flowcoef) {
        return Stall::PastStallLine;
    }
    let n_s = eq.flowcoef * eq.n / phi_s;
    let Ok(pn) = st.pi_c_map(cmap, eq.n, phi_s, eq.tt2) else { return Stall::OffMap };
    let sm_flow = try_pi_c_map(st, cmap, n_s, phi_s, eq.tt2).map(|pf| pf / eq.pi_c - 1.0);
    Stall::Margin { sm_n: pn / eq.pi_c - 1.0, sm_flow }
}

/// Rung 102's part of a fly run: the point flown, the same engine dry (fitted, unlit, its throat at the dry size), and
/// the afterburner's leg for the T–s chart.
pub struct FlyAb {
    pub mode: AbMode,
    pub matched: bool,
    pub point: FlyPoint,
    pub dry: FlyPoint,
    pub dry_stall: Stall,
    pub curve: Vec<(f64, f64)>,
}

/// Fly it's below-idle refusal (plan § 42; the pages' rule, § 38): the shaft settles at a speed, but the point has no
/// positive thrust. The shared scoring is not built for that (its efficiency check cannot pass below zero thrust), so
/// such a point reached the page as "the efficiency bookkeeping failed"; rung 34's low-speed wall had hidden most of them.
pub(crate) fn fly_below_idle(thrust: f64) -> DoesNotRun {
    DoesNotRun(format!(
        "At this throttle and flight the shaft settles at a steady speed, but the engine makes more drag than thrust \
         (net {thrust:.0} N): the jet's push no longer pays for the drag of the air the engine takes in. This is below \
         idle. Raise the throttle (the turbine-inlet temperature)."))
}

/// An afterburner Fly-it failure, or a slam's steady end, in words: its own refusals are words already; the speed search's "does not bracket"
/// gets [`explain_fly`]'s, anything else [`explain`]'s beside the model's message.
pub(crate) fn fly_words(e: Abort) -> DoesNotRun {
    if is_refusal(&e) {
        return DoesNotRun(e.0);
    }
    DoesNotRun(format!("{} Model message: {}", explain_fly(&e.0), e.0))
}

/// Fly with the afterburner fitted (`afterburner::FlyAfterburner` on the captured hardware). The dry engine is solved
/// first (the readout beside the lit one, and *match*'s starting point); the station table is the shipped forward
/// rebuild at the point's core, continued through the afterburner and the convergent nozzle, and the throat's mass
/// balance is checked there (the shipped rebuild never reads the throat area).
fn fly_ab(s: &FlySettings, mode: AbMode, st: &SpoolTransient, fl: &FlightCondition, cmap: &ComponentMap)
    -> Result<(EngineResult, Rebuilt, FlyAb), DoesNotRun>
{
    let fa = FlyAfterburner::capture(st, s.afterburner());
    let dry = fa.try_point(fl, s.tt4, cmap, AbMode::Unlit, Throat::Held(1.0)).map_err(fly_words)?;
    let point = match (mode, s.throat()) {
        (AbMode::Unlit, Throat::Held(x)) if x == 1.0 => dry,
        (_, throat) => fa.try_point_after_dry(fl, s.tt4, cmap, mode, throat, &dry).map_err(fly_words)?,
    };
    if !(point.eq.thrust > 0.0) {
        return Err(fly_below_idle(point.eq.thrust));
    }
    let m = &st.inner.inner;
    let pi_d = m.pi_d_max * ram_recovery(fl.m0);
    let eq = &point.eq;
    let rb = m.rebuild(fl, pi_d, eq.pi_c, s.tt4, eq.mdot_air, eq.eta_c, eq.eta_t);
    let ab = Afterburner { m6: point.detail.m6, ..s.afterburner() };
    let (s7, _) = try_afterburn(&rb.gas, &rb.s4, &rb.s5, eq.mdot_air, &ab, mode).map_err(fly_words)?;
    let exit = Nozzle::convergent(fl.p0, m.pi_n).try_apply(&s7, &rb.gas).map_err(fly_words)?;
    // Conservation (contract #4, Part B's own): the throat passes the flow plus the afterburner's fuel.
    let flux = exit.p9 / (rb.gas.r_t_at(s7.far) * exit.t9) * exit.v9;
    let m7 = eq.mdot_air * (1.0 + s7.far);
    let gap = (m7 - point.a8 * flux).abs() / m7;
    if !(gap <= FLY_THROAT_TOL) {
        return Err(DoesNotRun(format!("rung-102 throat continuity: the throat passes {:.6} kg/s of {m7:.6} \
                                       (relative gap {gap:.2e})", point.a8 * flux)));
    }
    let stations = vec![("0", rb.state0), ("2", rb.s2), ("3", rb.s3), ("4", rb.s4), ("5", rb.s5), ("7", s7),
                        ("9", exit.state)];
    let performance =
        try_score_total_or_static(&rb.gas, &stations, s7.far, rb.v0, exit.t9, exit.v9, exit.p9, fl.p0, rb.gas.hpr())
        .map_err(fly_words)?;
    let result = EngineResult { stations, performance, v0: rb.v0, v9: exit.v9, m9: exit.m9, t9: exit.t9, p9: exit.p9 };
    let dry_stall = stall_reading(st, &dry.eq, cmap);
    let fab = FlyAb { mode, matched: s.a8_match, point, dry, dry_stall, curve: Vec::new() };
    Ok((result, rb, fab))
}

/// How closely the rebuilt station table's throat must pass its flow: the point's turbine is converged to 1e−11 in
/// `π_t` and the rebuild re-derives it from the shaft balance at `dν/ds` ≈ 1e−11, so a correct relation closes far
/// inside this; a wrong throat (or one read off the wrong station) misses by percent.
pub const FLY_THROAT_TOL: f64 = 1e-7;

/// Fly the design's hardware at `s`'s throttle and flight.
pub fn fly(s: &FlySettings) -> Result<FlyOutcome, DoesNotRun> {
    fly_precheck(s)?;
    if s.cooling.is_some() {
        return sandbox_cooled_fly::fly(s);
    }
    let st = try_fly_solver(s)?;
    let design = st.inner.inner.reference.clone();
    let fl = s.flight();
    let cmap = s.map.map().with_phi_surge(s.phi_surge);
    if let Some(mode) = s.ab {
        let (result, rb, fab) = fly_ab(s, mode, &st, &fl, &cmap)?;
        let eq = fab.point.eq;
        let stall = stall_reading(&st, &eq, &cmap);
        let ts = ts_points(&rb.gas, &result, &fl);
        let curves = ts_curves(&rb.gas, &result, &ts);
        let curve = if mode == AbMode::Lit { ts_afterburner_leg(&rb.gas, &result, &ts) } else { Vec::new() };
        let point = SpoolPoint {
            nu: eq.nu, n: eq.n, m: eq.m, phi: eq.flowcoef, pi_c: eq.pi_c, eta_c: eq.eta_c, eta_t: eq.eta_t,
            mdot_air: eq.mdot_air, thrust: eq.thrust, choked: eq.branch == Branch::Choked,
        };
        return Ok(FlyOutcome { settings: *s, design, result, point, stall, ts, curves, ab: Some(FlyAb { curve, ..fab }), cooled: None });
    }
    let eq = st.equilibrium(&fl, s.tt4, Some(&cmap));
    if !(eq.thrust > 0.0) {
        return Err(fly_below_idle(eq.thrust));
    }
    let stall = stall_reading(&st, &eq, &cmap);
    // The station table: the forward rebuild every matcher ends with, at the equilibrium's
    // (pi_c, mdot, eta_c, eta_t) — it fires every conservation assert on the operating point.
    let m = &st.inner.inner;
    let pi_d = m.pi_d_max * ram_recovery(fl.m0);
    let Rebuilt { state0, v0, s2, s3, s4, s5, exit, gas } =
        m.rebuild(&fl, pi_d, eq.pi_c, s.tt4, eq.mdot_air, eq.eta_c, eq.eta_t);
    let stations = vec![("0", state0), ("2", s2), ("3", s3), ("4", s4), ("5", s5), ("9", exit.state)];
    let performance = score_or_static(&gas, &stations, v0, exit.t9, exit.v9, exit.p9, fl.p0, gas.hpr());
    let result = EngineResult { stations, performance, v0, v9: exit.v9, m9: exit.m9, t9: exit.t9, p9: exit.p9 };
    let ts = ts_points(&gas, &result, &fl);
    let curves = ts_curves(&gas, &result, &ts);
    let point = SpoolPoint {
        nu: eq.nu, n: eq.n, m: eq.m, phi: eq.flowcoef, pi_c: eq.pi_c, eta_c: eq.eta_c, eta_t: eq.eta_t,
        mdot_air: eq.mdot_air, thrust: eq.thrust, choked: eq.branch == Branch::Choked,
    };
    Ok(FlyOutcome { settings: *s, design, result, point, stall, ts, curves, ab: None, cooled: None })
}

/// The page's view of a fly run, FULL precision. The operating point carries slice 1's keys (so
/// the page's station table, T–s diagram and pin & compare read it unchanged) plus the spool's.
pub fn fly_json(o: &FlyOutcome) -> Result<Json, DoesNotRun> {
    let s = &o.settings;
    let p = &o.point;
    // Reuse slice 1's view: an Outcome carrying the operating point, with the air mass flow the
    // ENGINE chose (an output here) in place of the design's.
    let op = Outcome {
        settings: Settings { t0: s.t0, p0: s.p0, m0: s.m0, tt4: s.tt4, pi_c: p.pi_c, mdot: p.mdot_air,
                             gas: s.gas, nozzle: NozzleMode::Convergent, afterburner: false, ..s.design },
        result: o.result.clone(), ts: o.ts.clone(), curves: o.curves.clone(), ab: None, fan: None, cooled: None, mixed: None,
    };
    let mut j = outcome_json(&op)?;
    let d = &o.design;
    let stall = match o.stall {
        Stall::Margin { sm_n, sm_flow } => jobj! { "kind" => "margin", "sm_n" => sm_n,
                                                    "sm_flow" => sm_flow.map(Json::Float).unwrap_or(Json::Null) },
        Stall::Unchoked => jobj! { "kind" => "unchoked" },
        Stall::PastStallLine => jobj! { "kind" => "past_stall_line" },
        Stall::OffMap => jobj! { "kind" => "off_map" },
    };
    let extra = jobj! {
        "fly" => s.to_json(),
        "nu" => finite(p.nu, "shaft speed")?, "n_corr" => p.n, "m_corr" => p.m, "phi" => p.phi,
        "phi_surge" => s.phi_surge, "eta_c_op" => p.eta_c, "eta_t_op" => p.eta_t,
        "mdot_air" => p.mdot_air, "mdot_ratio" => p.mdot_air / s.design.mdot,
        "spool_thrust" => p.thrust, "choked" => Json::Int(p.choked as i64),
        "stall" => stall,
        "design_point" => jobj! {
            "pi_c" => s.design.pi_c, "Tt4" => s.design.tt4, "mdot" => s.design.mdot,
            "thrust" => d.performance.specific_thrust * s.design.mdot,
            "tsfc" => d.performance.tsfc, "M9" => d.m9,
        },
    };
    if let (Json::Obj(a), Json::Obj(b)) = (&mut j, extra) { a.extend(b); }
    if let (Some(c), Json::Obj(kv)) = (&o.cooled, &mut j) {
        kv.push(("cooling".into(), sandbox_cooled_fly::json(s, c)?));
    }
    if let (Some(ab), Json::Obj(kv)) = (&o.ab, &mut j) {
        let mut leg = Vec::new();
        for &(sv, t) in &ab.curve {
            leg.push(Json::List(vec![Json::Float(finite(sv, "entropy")?), Json::Float(finite(t, "temperature")?)]));
        }
        kv.push(("ts_afterburner".into(), Json::List(leg)));
        let (d, dry) = (&ab.point.detail, &ab.dry.eq);
        let dry_sm = match ab.dry_stall { Stall::Margin { sm_n, .. } => Json::Float(sm_n), _ => Json::Null };
        kv.push(("afterburner".into(), jobj! {
            "mode" => if ab.mode == AbMode::Lit { "lit" } else { "unlit" }, "match" => Json::Int(ab.matched as i64),
            "f_main" => d.f5, "f_ab" => d.f7 - d.f5, "pi_ab" => d.pi_ab, "pi_heat" => d.pi_r,
            "M6" => d.m6, "M7" => d.m7, "passes" => Json::Int(d.passes as i64),
            "a8_ratio" => finite(ab.point.s, "nozzle area ratio")?,
            "dry" => jobj! {
                "thrust" => finite(dry.thrust, "thrust")?, "tsfc" => finite(dry.f / dry.sp_thrust, "TSFC")?,
                "fuel_flow" => dry.f * dry.mdot_air, "nu" => dry.nu, "pi_c" => dry.pi_c, "mdot" => dry.mdot_air,
                "sm_n" => dry_sm,
            },
        }));
    }
    Ok(j)
}

/// One running-line point: the spool equilibrium at the fly throttle, without the forward rebuild.
/// A throttle where the engine does not run panics, as `fly` does — the page reads that as "the
/// running line ends here", not as a broken page.
pub fn running_point_json(s: &FlySettings) -> Json {
    let st = fly_solver(s);
    let cmap = s.map.map().with_phi_surge(s.phi_surge);
    // Rung 102: with the afterburner fitted, its own nozzle relation (a refusal ends the line, as a panic does here).
    let eq = match s.ab {
        None => st.equilibrium(&s.flight(), s.tt4, Some(&cmap)),
        Some(mode) => {
            let fa = FlyAfterburner::capture(&st, s.afterburner());
            let fl = s.flight();
            fa.try_point(&fl, s.tt4, &cmap, mode, s.throat()).unwrap_or_else(|e| panic!("{}", e.0)).eq
        }
    };
    let sm = match stall_reading(&st, &eq, &cmap) { Stall::Margin { sm_n, .. } => Json::Float(sm_n), _ => Json::Null };
    jobj! {
        "ok" => Json::Int(1), "Tt4" => s.tt4, "m_corr" => eq.m, "pi_c" => eq.pi_c, "nu" => eq.nu,
        "phi" => eq.flowcoef, "thrust" => eq.thrust, "choked" => Json::Int((eq.branch == Branch::Choked) as i64),
        "sm_n" => sm,
    }
}

/// The throttle grid the running line is drawn on — from well below idle to well above design,
/// so the chart shows where the engine stops running at each flight.
pub fn running_line_grid(s: &FlySettings) -> Vec<f64> {
    let hi = s.design.tt4.max(1000.0) * 1.2;
    (0..=RUNNING_LINE_POINTS).map(|i| 600.0 + (hi - 600.0) * i as f64 / RUNNING_LINE_POINTS as f64).collect()
}

/// Intervals on the running-line grid (so `RUNNING_LINE_POINTS + 1` points).
pub const RUNNING_LINE_POINTS: usize = 16;

/// The compressor map for the chart: speed lines `(n, [(m, π_c)])` and the stall line `[(m, π_c)]`,
/// read through the SAME map arithmetic the operating point uses (`pi_c_map`), at the design inlet.
pub fn map_lines(s: &FlySettings) -> Json {
    let st = fly_solver(s);
    let cmap = s.map.map().with_phi_surge(s.phi_surge);
    let tt2 = st.inner.tt2_d;
    let mut speed = Vec::new();
    let mut stall = Vec::new();
    for k in 0..=7 {
        let n = 0.5 + 0.1 * k as f64;
        let mut line = Vec::new();
        for i in 0..=24 {
            let phi = 0.4 + 1.0 * i as f64 / 24.0;
            if let Some(pc) = try_pi_c_map(&st, &cmap, n, phi, tt2).filter(|pc| pc.is_finite()) {
                line.push(Json::List(vec![Json::Float(phi * n), Json::Float(pc)]));
            }
        }
        speed.push(jobj! { "n" => n, "points" => Json::List(line) });
        if let Some(pc) = try_pi_c_map(&st, &cmap, n, s.phi_surge, tt2).filter(|pc| pc.is_finite()) {
            stall.push(Json::List(vec![Json::Float(s.phi_surge * n), Json::Float(pc)]));
        }
    }
    jobj! { "speed_lines" => Json::List(speed), "stall_line" => Json::List(stall) }
}

// ---------------------------------------------------------------------------------------------
// The page: the browser build is spliced into `docs/sandbox/template.html` as base64, so the page
// is ONE self-contained file that runs from a double-click (`file://` refuses a fetch of a
// sibling `.wasm`) and stays fully offline, like the charts page.

/// Where the template takes the base64 of the browser build.
pub const WASM_PLACEHOLDER: &str = "/*__SANDBOX_WASM_B64__*/";

/// Standard base64 (RFC 4648, with padding) — the crate has no dependency to borrow one from.
pub fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            out.push(if i <= c.len() { A[(n >> shift & 63) as usize] as char } else { '=' });
        }
    }
    out
}

/// The inverse of [`base64`] — the page gate reads the shipped build back out of the page.
pub fn unbase64(text: &str) -> Vec<u8> {
    let val = |c: u8| -> u32 {
        match c {
            b'A'..=b'Z' => (c - b'A') as u32,
            b'a'..=b'z' => (c - b'a' + 26) as u32,
            b'0'..=b'9' => (c - b'0' + 52) as u32,
            b'+' => 62,
            b'/' => 63,
            _ => panic!("base64: bad byte {c:?}"),
        }
    };
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    for q in text.as_bytes().chunks(4) {
        let pad = q.iter().filter(|&&c| c == b'=').count();
        let n = q.iter().take(4 - pad).enumerate().fold(0u32, |n, (i, &c)| n | val(c) << (18 - 6 * i));
        out.extend_from_slice(&[(n >> 16) as u8, (n >> 8) as u8, n as u8][..3 - pad]);
    }
    out
}

/// The built page: the template with the browser build in place of [`WASM_PLACEHOLDER`].
pub fn splice_page(template: &str, wasm: &[u8]) -> String {
    assert_eq!(template.matches(WASM_PLACEHOLDER).count(), 1, "the template must hold the placeholder exactly once");
    template.replacen(WASM_PLACEHOLDER, &base64(wasm), 1)
}

/// The designs the browser check runs natively AND in the browser build, and compares. Every gas,
/// every nozzle, both efficiency spellings, subsonic and supersonic, a high and a low altitude.
pub fn check_grid() -> Vec<Settings> {
    let mut out = Vec::new();
    for g in GasModel::ALL {
        for n in NozzleMode::ALL {
            for &(pi_c, tt4, m0) in &[(10.0, 1500.0, 0.85), (25.0, 1700.0, 0.6), (4.0, 1200.0, 2.0)] {
                for &(t0, p0) in &[(250.0, 50_000.0), (216.65, 19_330.4)] {
                    out.push(Settings { gas: g, nozzle: n, pi_c, tt4, m0, t0, p0, p_exit: 0.9 * p0,
                                        compressor_polytropic: out.len() % 2 == 1,
                                        turbine_polytropic: out.len() % 3 == 1, ..Settings::defaults() });
                }
            }
        }
    }
    out
}

/// The fly points the browser check runs natively AND in the browser build: every gas, three flights
/// (the design's own, cruise at 11 km, supersonic at 11 km), the three map shapes in turn. Every one
/// runs (a native panic would stop the check's native side).
pub fn check_fly_grid() -> Vec<FlySettings> { check_fly_grid_on(FlySettings::defaults()) }

/// [`check_fly_grid`] on another base engine (rung 111: the one-shaft copies).
pub fn check_fly_grid_on(base: FlySettings) -> Vec<FlySettings> {
    let mut out = Vec::new();
    for g in GasModel::ALL {
        for (i, &(tt4, m0, t0, p0)) in [(1500.0, 0.85, 250.0, 50_000.0), (1200.0, 0.85, 216.65, 22_632.1),
                                        (1700.0, 1.6, 216.65, 22_632.1)].iter().enumerate() {
            out.push(FlySettings { gas: g, tt4, m0, t0, p0, map: MapShape::ALL[(out.len() + i) % 3], ..base });
        }
    }
    out
}

/// One request line per grid design, as the page sends it — led by the page's opening request
/// (empty settings = the defaults), which the browser test also reads back off the page — then the
/// fly grid, its map lines, and two running-line points.
pub fn check_requests() -> Vec<String> {
    let mut out = vec![r#"{"op":"run","settings":{}}"#.to_string()];
    out.extend(check_grid().iter().map(|s| jobj! { "op" => "run", "settings" => s.to_json() }.dump_compact()));
    out.push(r#"{"op":"fly","fly":{}}"#.to_string());       // the page's opening fly point
    let fly = check_fly_grid();
    out.extend(fly.iter().map(|s| jobj! { "op" => "fly", "fly" => s.to_json() }.dump_compact()));
    for m in MapShape::ALL {
        out.push(jobj! { "op" => "map_lines", "fly" => FlySettings { map: m, ..FlySettings::defaults() }.to_json() }.dump_compact());
    }
    for tt4 in [900.0, 1300.0] {
        out.push(jobj! { "op" => "running_point", "fly" => FlySettings { tt4, ..FlySettings::defaults() }.to_json() }.dump_compact());
    }
    out.extend(crate::sandbox_blades::check_requests());
    out.extend(crate::sandbox_transient::check_requests());
    out.extend(crate::sandbox_controls::check_requests());
    out.extend(crate::sandbox_burner::check_requests());
    out.extend(crate::sandbox_cooling::check_requests());
    out.extend(check_ab_requests());
    out.extend(check_ab_fly_requests());
    out.extend(crate::sandbox_controls::check_ab_requests());
    out.extend(check_fan_requests());
    out.extend(crate::sandbox_cutaway::check_requests());
    out.extend(check_one_shaft_requests());
    out.extend(check_one_shaft_copies());
    out.extend(check_two_slam_requests());
    out.extend(sandbox_cooled_fly::check_requests());
    out.extend(crate::sandbox_cooled_design::check_requests());
    out.extend(crate::sandbox_cutaway::cooled_check_requests());
    out.extend(crate::sandbox_cooled_slam::check_requests());
    out.extend(crate::sandbox_controls::check_cooled_requests());
    out.extend(crate::sandbox_blades::check_cooled_requests());
    out.extend(crate::sandbox_cooling::check_cooled_requests());
    out.extend(crate::sandbox_burner::check_cooled_requests());
    out.extend(crate::sandbox_seconds::check_requests());
    out.extend(crate::sandbox_seconds::check_controls_requests());
    out.extend(crate::sandbox_two_slam::check_fan_requests());
    out.extend(crate::sandbox_mixed::check_requests());
    out.extend(crate::sandbox_mixed_fly::check_requests());
    out.extend(crate::sandbox_mixed_fly::check_slam_requests());
    out
}

/// RUNG 111's one-shaft Fly it requests, appended LAST (every earlier request keeps its number). The opening design now
/// flies TWO shafts, so the requests above that start from `FlySettings::defaults()` check the two-shaft engine; these
/// keep the one-shaft engine (the fan pressure ratio at 1) checked: the opening point, the slam, the afterburner lit
/// with the nozzle held and opened by the rule. The browser check's one-shaft slam and afterburner read them.
pub fn check_one_shaft_requests() -> Vec<String> {
    let one = FlySettings::one_shaft();
    let fly = |s: FlySettings| jobj! { "op" => "fly", "fly" => s.to_json() }.dump_compact();
    let lit = FlySettings { ab: Some(AbMode::Lit), tt7: 1900.0, ..one };
    let slam = crate::sandbox_transient::SlamSettings { fly: one, from: one.design.tt4 - 400.0, to: one.design.tt4,
                                                        ..crate::sandbox_transient::SlamSettings::defaults() };
    vec![
        fly(one),
        jobj! { "op" => "slam", "slam" => slam.to_json() }.dump_compact(),
        fly(lit),
        fly(FlySettings { a8_match: true, ..lit }),
    ]
}

/// RUNG 111: one-shaft COPIES of every earlier group built on the default design (the fly grid, its map lines and
/// running-line points, the slams, the afterburner flown), appended last. Since the default design flies two shafts,
/// those groups check the two-shaft engine — or, where it refuses, compare two refusals; these keep the one-shaft engine
/// checked as widely as before rung 111.
pub fn check_one_shaft_copies() -> Vec<String> {
    let one = FlySettings::one_shaft();
    let mut out: Vec<String> =
        check_fly_grid_on(one).iter().map(|s| jobj! { "op" => "fly", "fly" => s.to_json() }.dump_compact()).collect();
    for m in MapShape::ALL {
        out.push(jobj! { "op" => "map_lines", "fly" => FlySettings { map: m, ..one }.to_json() }.dump_compact());
    }
    for tt4 in [900.0, 1300.0] {
        out.push(jobj! { "op" => "running_point", "fly" => FlySettings { tt4, ..one }.to_json() }.dump_compact());
    }
    out.extend(crate::sandbox_transient::check_requests_on(one));
    out.extend(check_ab_fly_requests_on(one));
    out
}

/// RUNG 111 step 4: the two-shaft slam's measured stops on the opening design (`tests/sandbox_two_slam.rs`'s census):
/// a fast fuel-metered cut stops lean, a fast fuel-metered slam from low stops rich.
pub fn check_two_slam_requests() -> Vec<String> {
    let d = crate::sandbox_transient::SlamSettings::defaults();
    let fly = FlySettings { gas: GasModel::Perfect, ..d.fly };
    [(1500.0, 640.0, 0.06), (800.0, 1500.0, 0.02)].iter()
        .map(|&(from, to, ramp)| {
            let s = crate::sandbox_transient::SlamSettings { fly, from, to, ramp, settle: 3.0,
                                                            mode: crate::sandbox_transient::ThrottleMode::Fuel, weights: false };
            jobj! { "op" => "slam", "slam" => s.to_json() }.dump_compact()
        })
        .collect()
}

/// RUNG 109's Design-view requests, appended LAST (every earlier request keeps its number): a turbofan on every gas at
/// the opening design; the fixed convergent and set-exit-pressure nozzles; the polytropic fan; standing still; a high
/// bypass ratio whose best fan sits against the turbine's limit; and the refusals in words — the turbine's limit, the
/// fan's floor standing still, the fan with the afterburner, a knob out of range, and flying a turbofan.
pub fn check_fan_requests() -> Vec<String> {
    let run = |s: Settings| jobj! { "op" => "run", "settings" => s.to_json() }.dump_compact();
    let d = Settings::defaults();
    let fan = Settings { alpha: 6.0, ..d };
    let mut out: Vec<String> = GasModel::ALL.iter().map(|&g| run(Settings { gas: g, ..fan })).collect();
    out.push(run(Settings { nozzle: NozzleMode::Convergent, ..fan }));
    out.push(run(Settings { nozzle: NozzleMode::ExitPressure, p_exit: 0.9 * d.p0, gas: GasModel::ThermallyPerfect, ..fan }));
    out.push(run(Settings { compressor_polytropic: true, e_f: 0.92, gas: GasModel::Perfect, ..fan }));
    out.push(run(Settings { m0: 0.0, pi_f: 1.4, ..fan }));
    out.push(run(Settings { alpha: 12.0, tt4: 1400.0, pi_c: 40.0, gas: GasModel::Perfect, ..d }));
    out.push(run(Settings { alpha: 10.0, pi_f: 3.0, ..d }));                                  // the turbine's limit
    out.push(run(Settings { m0: 0.0, pi_f: 1.02, ..fan }));                                   // the fan's floor
    out.push(run(Settings { afterburner: true, ..fan }));                                      // with the afterburner
    out.push(run(Settings { alpha: 20.0, ..d }));                                              // out of range
    out.push(jobj! { "op" => "fly", "fly" => FlySettings { design: fan, ..FlySettings::defaults() }.to_json() }.dump_compact());
    out
}

/// RUNG 102's Design-view requests, appended LAST so every earlier request keeps its number (the check's bars cite
/// them): a lit afterburner on every gas at the opening design; the fixed convergent and set-exit-pressure nozzles; no
/// heat-addition loss (Mattingly's fixed duct); a hot, fast Mach-1.6 design; and the three refusals in words — too hot,
/// a choking duct, a knob out of range.
pub fn check_ab_requests() -> Vec<String> {
    let lit = |s: Settings| jobj! { "op" => "run", "settings" => Settings { afterburner: true, ..s }.to_json() }.dump_compact();
    let d = Settings::defaults();
    let mut out: Vec<String> = GasModel::ALL.iter().map(|&g| lit(Settings { gas: g, ..d })).collect();
    out.push(lit(Settings { nozzle: NozzleMode::Convergent, ..d }));
    out.push(lit(Settings { nozzle: NozzleMode::ExitPressure, p_exit: 0.9 * d.p0, gas: GasModel::ThermallyPerfect, ..d }));
    out.push(lit(Settings { m6: 0.0, pi_fh: 0.94, gas: GasModel::Perfect, ..d }));
    out.push(lit(Settings { m0: 1.6, t0: 216.65, p0: 22_632.1, pi_c: 6.0, tt4: 1600.0, tt7: 2150.0, ..d }));
    out.push(lit(Settings { tt7: 2600.0, ..d }));                                          // too hot
    out.push(lit(Settings { tt4: 1100.0, tt7: 2100.0, m6: 0.35, gas: GasModel::Reacting, ..d })); // the duct chokes
    out.push(lit(Settings { m6: 0.5, ..d }));                                             // out of range
    out
}

/// RUNG 102's Fly-it requests, appended after Part A's (every earlier request keeps its number): lit with the nozzle
/// held, opened partway, and matched; fitted unlit with the nozzle opened; lit on every gas but equilibrium (one point
/// there, matched, the cheaper solve); off its design flight; a running-line point; and the refusals in words — too
/// hot, a throat out of range, the slam with the afterburner fitted.
pub fn check_ab_fly_requests() -> Vec<String> { check_ab_fly_requests_on(FlySettings::defaults()) }

/// [`check_ab_fly_requests`] on another base engine (rung 111: the one-shaft copies).
pub fn check_ab_fly_requests_on(d: FlySettings) -> Vec<String> {

    let fly = |s: FlySettings| jobj! { "op" => "fly", "fly" => s.to_json() }.dump_compact();
    let lit = FlySettings { ab: Some(AbMode::Lit), tt7: 1900.0, ..d };
    let mut out = vec![
        fly(lit),
        fly(FlySettings { a8_ratio: 1.15, ..lit }),
        fly(FlySettings { a8_match: true, ..lit }),
        fly(FlySettings { ab: Some(AbMode::Unlit), a8_ratio: 1.3, ..d }),
    ];
    for g in [GasModel::Perfect, GasModel::Reacting, GasModel::ForkB] {
        out.push(fly(FlySettings { gas: g, ..lit }));
    }
    out.push(fly(FlySettings { gas: GasModel::Equilibrium, a8_match: true, ..lit }));
    out.push(fly(FlySettings { m0: 1.4, t0: 216.65, p0: 22_632.1, tt4: 1300.0, map: MapShape::Pressure, ..lit }));
    out.push(jobj! { "op" => "running_point", "fly" => FlySettings { tt4: 1300.0, a8_match: true, ..lit }.to_json() }.dump_compact());
    out.push(fly(FlySettings { tt7: 2600.0, ..lit }));                                     // too hot
    out.push(fly(FlySettings { a8_ratio: 2.5, ..lit }));                                   // out of range
    let slam = crate::sandbox_transient::SlamSettings { fly: lit, ..crate::sandbox_transient::SlamSettings::defaults() };
    out.push(jobj! { "op" => "slam", "slam" => slam.to_json() }.dump_compact());          // refused: fitted
    out
}
