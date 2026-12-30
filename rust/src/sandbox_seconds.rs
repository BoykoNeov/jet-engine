//! RUNG 113 on the page — REAL SECONDS: the rotors of the engine a view shows, weighed (`rotor_inertia`). Anchor:
//! `docs/plans/rung113-anchor-real-seconds.md` § 11.
//!
//! A request of its own (`rotors`), so no other reply gains a key and an engine that cannot be weighed still slams and is
//! still drawn:
//!
//! * with `"fly"` — the engine *Fly it* marches: the design on the flown gas behind its convergent nozzle; with the cooling
//!   air charged, that plant's own cooled design;
//! * with `"settings"` — the *Design* view's engine with its cooling air charged, which is what *Engine* draws stage by stage;
//! * with `"controls"` — the *Controls* view's engine (rung 85's rig), its turbine given the view's stage count (O28, anchor § 14).
//!
//! With the cooling air not charged the turbine is cooled FOR FREE (§ 8.3): the design runs with its metal limits out of
//! reach, then its blades are weighed at the page's limits, hollow where they would have needed air.
//!
//! # One clock
//!
//! The march counts time in units of the one shaft's `τ`, or of the HIGH-pressure shaft's on two: `seconds = tau · s` for
//! every column of a slam, both shafts' ([`Weighed::clock`]). `τ_L` enters only through `ρ = τ_L/τ_H`, and only with the
//! slam's switch on (`SlamSettings::weights`).

use crate::charged_cooling::{try_charged_design, Charge};
use crate::charged_two_shaft::{try_two_shaft_design, try_two_shaft_mixed};
use crate::flown_cooling::Shares;
use crate::gas::Abort;
use crate::jobj;
use crate::metal_temperature::MetalLimit;
use crate::rotor_inertia::{try_one_shaft, try_rig, try_two_shaft, Life, Rotor, RotorKnobs};
use crate::sandbox::{finite, fly_precheck, precheck, DoesNotRun, FlySettings, GasModel, Settings};
use crate::sandbox_controls::{ControlsSettings, LOADING_MAX, LOADING_MIN, RHO_MAX, RHO_MIN};
use crate::sandbox_cooling::{LIFE_MAX, LIFE_MIN, YEAR_MAX, YEAR_MIN};
use crate::visuals::Json;

/// The engine's rotors.
#[derive(Clone, Debug)]
pub enum Weighed { One(Rotor), Two { lp: Rotor, hp: Rotor } }

impl Weighed {
    /// Seconds in one unit of a slam's time.
    pub fn clock(&self) -> f64 { match self { Weighed::One(r) => r.tau(), Weighed::Two { hp, .. } => hp.tau() } }

    /// `ρ = τ_L/τ_H` (`None`: one shaft).
    pub fn rho(&self) -> Option<f64> { match self { Weighed::One(_) => None, Weighed::Two { lp, hp } => Some(lp.tau() / hp.tau()) } }
}

pub fn knobs(s: &Settings) -> RotorKnobs {
    RotorKnobs { exit_mach: s.rotor_exit_mach, hub_tip: s.rotor_hub_tip, safety: s.rotor_safety, ..RotorKnobs::default() }
}

fn words(e: Abort) -> DoesNotRun {
    let m = match e.0.strip_prefix("rung-113: ") {
        Some(m) => m.to_string(),
        None => crate::sandbox_cooled_fly::two_words(e).0,
    };
    let mut c = m.chars();
    DoesNotRun(format!("The rotors cannot be weighed. {}", c.next().map_or(String::new(), |a| a.to_uppercase().chain(c).collect())))
}

/// The design `s` run with the charge `ch`, weighed at the metal limits `limit`.
fn design(s: &Settings, ch: &Charge, limit: &MetalLimit) -> Result<Weighed, Abort> {
    let (gas, fl, kn) = (s.gas.gas(), s.flight(), knobs(s));
    if s.two_shafts() {
        let d = match &s.mixer() {
            None => try_two_shaft_design(&gas, s.pi_c, s.tt4, s.losses(), s.fan(), ch, &fl, s.mdot)?,
            Some(mx) => try_two_shaft_mixed(&gas, s.pi_c, s.tt4, s.losses(), s.fan(), ch, &fl, s.mdot, mx)?,
        };
        let (lp, hp) = try_two_shaft(&d, limit, &kn)?;
        Ok(Weighed::Two { lp, hp })
    } else {
        Ok(Weighed::One(try_one_shaft(&try_charged_design(&gas, s.pi_c, s.tt4, s.losses(), ch, &fl, s.mdot)?, limit, &kn)?))
    }
}

/// The *Design* view's engine, its cooling air charged (before any afterburner: the rotors are in front of it).
pub fn design_rotors(s: &Settings) -> Result<Weighed, DoesNotRun> {
    precheck(s)?;
    if !s.cooling {
        return Err(words(Abort("rung-113: with the turbine's cooling air not charged this design's turbine has no stages to weigh. \
                                Charge it, or see Fly it's slam, which weighs the engine it flies either way.".into())));
    }
    let ch = s.charge()?;
    design(s, &ch, &ch.limit).map_err(words)
}

/// The engine *Fly it* marches.
pub fn fly_rotors(s: &FlySettings) -> Result<Weighed, DoesNotRun> {
    fly_precheck(s)?;
    let kn = knobs(&s.design);
    if s.cooling.is_none() {
        let ch = s.design.charge()?;
        let free = Charge { limit: MetalLimit::new(1.0, 5000.0, 5000.0), ..ch };
        return design(&s.capture(), &free, &ch.limit).map_err(words);
    }
    // The plant's own cooled design: its gas, its taps, its shares.
    if s.design.two_shafts() {
        let e = if crate::sandbox_mixed_fly::mixed(s) { crate::sandbox_mixed_fly::cooled_engine(s)? }          // rung 117
                else { crate::sandbox_cooled_fly::two_solver(s)? };
        try_two_shaft(&e.design, &e.charge.limit, &kn).map(|(lp, hp)| Weighed::Two { lp, hp }).map_err(words)
    } else {
        let e = crate::sandbox_cooled_fly::solver(s)?;
        try_one_shaft(&e.design, &e.charge.limit, &kn).map(Weighed::One).map_err(words)
    }
}

/// The airflow the *Controls* engine is weighed at, kg/s at its design flight: the *Design* view's default (its march is per
/// 1 kg/s, and `τ` grows as the square root of the airflow; the ratio of the two shafts' does not move).
pub const CONTROLS_MDOT: f64 = 20.0;

/// The *Controls* view's engine at [`CONTROLS_MDOT`]. Its own two cooling shares do not size it, so they do not weigh in.
pub fn controls_rotors(s: &ControlsSettings) -> Result<Weighed, DoesNotRun> { controls_rotors_at(s, CONTROLS_MDOT) }

pub fn controls_rotors_at(s: &ControlsSettings, mdot: f64) -> Result<Weighed, DoesNotRun> {
    let most = crate::charged_cooling::STAGES_MAX;
    let refuse = |m: String| Err(words(Abort(format!("rung-113: {m}"))));
    if !(s.stages.fract() == 0.0 && (2.0..=most as f64).contains(&s.stages)) {
        return refuse(format!("the turbine must have a whole number of stages, 2 to {most}: one on the high-pressure shaft, the others \
                               on the low-pressure one."));
    }
    if !(LOADING_MIN..=LOADING_MAX).contains(&s.cool_loading) {
        return refuse(format!("the turbine's stage loading must be between {LOADING_MIN} and {LOADING_MAX}."));
    }
    if !((YEAR_MIN..=YEAR_MAX).contains(&s.metal_year) && (LIFE_MIN..=LIFE_MAX).contains(&s.metal_life)) {
        return refuse(format!("the metal's year must be {YEAR_MIN} to {YEAR_MAX} and its life {LIFE_MIN} to {LIFE_MAX} hours."));
    }
    let (fl, d) = (s.design_flight(), s.blades().design());
    let d = match s.charge() { Some(rule) => d.try_with_charged_cooling(rule, &fl, mdot).map_err(words)?, None => d };
    try_rig(&d, &fl, mdot, s.stages as usize, s.cool_loading, &s.limit(), &RotorKnobs::default())
        .map(|(lp, hp)| Weighed::Two { lp, hp }).map_err(words)
}

/// The *Controls* run's `ρ` from its rotors; refused, never replaced by the knob's.
pub fn controls_rho(s: &ControlsSettings) -> Result<f64, DoesNotRun> { in_range(&controls_rotors(s)?, RHO_MAX, "Set the ratio yourself.") }

/// The heaviest LP shaft *Fly it*'s slam runs with. RUNG 114: a fan's shaft answers 3 to 6 times as slowly as the HP one, past the
/// *Controls* knob's range; at this ratio half the time step moves no extreme (`tests/rung114.rs`).
pub const SLAM_RHO_MAX: f64 = 10.0;

/// The two-shaft slam's `ρ` from its own rotors (D3's switch on); refused, never replaced by 1.
pub fn derived_rho(s: &FlySettings) -> Result<f64, DoesNotRun> { in_range(&fly_rotors(s)?, SLAM_RHO_MAX, "Set the shaft weights back to equal.") }

fn in_range(w: &Weighed, max: f64, instead: &str) -> Result<f64, DoesNotRun> {
    let rho = w.rho().expect("two shafts");
    if !(RHO_MIN..=max).contains(&rho) {
        return Err(DoesNotRun(format!(
            "By their rotors' weights the low-pressure shaft answers {rho:.2} times as slowly as the high-pressure shaft: outside {RHO_MIN} to \
             {max}, where the run's fixed time step has been checked. {instead}")));
    }
    Ok(rho)
}

fn rotor_json(name: &str, r: &Rotor) -> Result<Json, DoesNotRun> {
    let mut rows = Vec::new();
    for q in &r.turbine {
        let t = q.turbine.expect("a turbine row");
        let (hours, beyond) = match t.life {
            Life::Hours(h) => (Json::Float(finite(h, "blade life")?), Json::Null),
            Life::LongerThanData => (Json::Null, "longer".into()),
            Life::ShorterThanData => (Json::Null, "shorter".into()),
        };
        rows.push(jobj! {
            "r_hub" => finite(q.r_hub, "hub radius")?, "r_tip" => finite(q.r_tip, "tip radius")?, "mass" => finite(q.mass(), "row mass")?,
            "stress" => finite(q.root_stress, "blade stress")?, "loading" => finite(t.loading, "stage loading")?, "metal" => finite(t.metal, "metal")?,
            "hollow" => Json::Int(t.hollow as i64), "hours" => hours, "beyond" => beyond,
        });
    }
    Ok(jobj! {
        "shaft" => name, "mass" => finite(r.mass(), "rotor mass")?, "inertia" => finite(r.inertia(), "inertia")?, "rpm" => finite(r.rpm(), "speed")?,
        "tau" => finite(r.tau(), "response time")?, "p_ref" => finite(r.p_ref, "power")?, "turbine_share" => finite(r.turbine_share(), "share")?,
        "turbine_speed" => finite(r.turbine_speed, "blade speed")?, "floor_binds" => Json::Int(r.floor_binds as i64),
        "compressor_rows" => Json::Int(r.compressor.len() as i64), "turbine" => Json::List(rows),
    })
}

pub fn json(w: &Weighed) -> Result<Json, DoesNotRun> {
    let shafts = match w {
        Weighed::One(r) => vec![rotor_json("one", r)?],
        Weighed::Two { lp, hp } => vec![rotor_json("lp", lp)?, rotor_json("hp", hp)?],
    };
    Ok(jobj! { "ok" => Json::Int(1), "clock" => finite(w.clock(), "response time")?,
               "rho" => w.rho().map_or(Json::Null, Json::Float), "shafts" => Json::List(shafts) })
}

/// `rotors` with `"fly"` (what a slam reads), `"controls"` (what that view's run reads) or `"settings"` (the design) → the rotors, or a refusal in words.
pub fn call_op(op: &str, req: &Json) -> Option<Json> {
    if op != "rotors" { return None }
    let refusal = |m: &str| jobj! { "ok" => Json::Int(0), "reason" => m };
    let empty = Json::Obj(Vec::new());
    let r = match (req.get("fly"), req.get("controls")) {
        (Some(f), _) => FlySettings::from_json(f).map(|s| fly_rotors(&s)),
        (_, Some(c)) => ControlsSettings::from_json(c).map(|s| controls_rotors(&s)),
        _ => Settings::from_json(req.get("settings").unwrap_or(&empty)).map(|s| design_rotors(&s)),
    };
    Some(match r {
        Err(e) => refusal(&e),
        Ok(w) => w.and_then(|w| json(&w)).unwrap_or_else(|DoesNotRun(m)| refusal(&m)),
    })
}

/// The browser check's requests, appended last in `sandbox::check_requests`: the engines *Fly it* marches on two shafts and
/// one, cooled and not, on every slam gas; the opening design on two shafts and one; the knobs off their defaults; the
/// switch on, both throttle modes, cooled and not; and refusals.
pub fn check_requests() -> Vec<String> {
    use crate::sandbox_transient::{SlamSettings, ThrottleMode};
    let fly = |s: FlySettings| jobj! { "op" => "rotors", "fly" => s.to_json() }.dump_compact();
    let des = |s: Settings| jobj! { "op" => "rotors", "settings" => s.to_json() }.dump_compact();
    let (two, one) = (FlySettings::defaults(), FlySettings::one_shaft());
    let mut out = Vec::new();
    for base in [two, one] {
        for gas in [GasModel::Perfect, GasModel::ThermallyPerfect, GasModel::Reacting, GasModel::ForkB] {
            for cooling in [None, Some(Shares::ReSet)] { out.push(fly(FlySettings { gas, cooling, ..base })) }
        }
    }
    let d = Settings { cooling: true, ..Settings::defaults() };
    out.extend([d, Settings { pi_f: 1.0, ..d }, Settings { rotor_exit_mach: 0.5, rotor_hub_tip: 0.8, rotor_safety: 1.5, ..d },
                Settings { alpha: 6.0, ..d }, Settings { cooling: false, ..d }, Settings { rotor_exit_mach: 2.0, ..d }].map(des));
    for cooling in [None, Some(Shares::ReSet)] {
        for mode in ThrottleMode::ALL {
            let s = SlamSettings { fly: FlySettings { cooling, ..two }, mode, weights: true, settle: 1.0, ..SlamSettings::defaults() };
            out.push(jobj! { "op" => "slam", "slam" => s.to_json() }.dump_compact());
        }
    }
    let heavy = FlySettings { design: Settings { rotor_hub_tip: 0.99, ..two.design }, ..two };
    out.push(jobj! { "op" => "slam", "slam" => SlamSettings { fly: heavy, weights: true, ..SlamSettings::defaults() }.to_json() }.dump_compact());
    out
}

/// O28's requests, appended after every other: the *Controls* engine weighed at each stage count, cooled and not; a run at its
/// rotors' own ratio; and a refusal of each.
pub fn check_controls_requests() -> Vec<String> {
    let d = ControlsSettings::defaults();
    let weigh = |s: ControlsSettings| jobj! { "op" => "rotors", "controls" => s.to_json() }.dump_compact();
    let run = |s: ControlsSettings| jobj! { "op" => "controls", "controls" => s.to_json() }.dump_compact();
    let mut out = Vec::new();
    for cooling in [None, Some(Shares::ReSet), Some(Shares::Fixed)] {
        for stages in [2.0, 3.0, 4.0, 5.0, 6.0] { out.push(weigh(ControlsSettings { cooling, stages, ..d })) }
        out.push(run(ControlsSettings { cooling, weights: true, ..d }));
    }
    out.push(run(ControlsSettings { cooling: Some(Shares::ReSet), stages: 5.0, weights: true, ..d }));
    out.push(weigh(ControlsSettings { stages: 1.0, ..d }));
    out.push(run(ControlsSettings { stages: 2.5, weights: true, ..d }));
    out
}
