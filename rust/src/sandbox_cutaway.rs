//! The web sandbox — **THE ENGINE** (roadmap A9, `docs/plans/a9-cutaway-view-plan.md`). NOT a rung.
//!
//! The animated cutaway, as a view that draws the *Design* view's engine: every number it draws is read
//! from this module's reply, which reads each one off a model the project already has. Nothing here
//! moves a cycle number.
//!
//! * **The stations, the jet, the performance**: the Design view's own run ([`sandbox::run`]).
//! * **The front-zone flame**: the Burner view's design run and pre-check ([`sandbox_burner::design_run`],
//!   [`sandbox_burner::precheck`]) at ITS opening knobs — a stoichiometric front zone (rung 8's design
//!   case) — so on the equilibrium gas, whatever gas the design runs on (that view's rule), then the very
//!   flame solve `zoned_nox` runs, in its fallible spelling ([`nox::try_primary_aft`]; the burner's own
//!   number, `tests/sandbox_cutaway.rs`). Where there is no flame to draw — the whole burner is already
//!   at or past stoichiometric, or the flame is past the model's 3200 K search — the reply says why and
//!   the view draws no separate flame.
//! * **The compressor**: rung 85's sizing ([`blade_speed::size`]) of the ONE compressor, at rung 85's
//!   own default blade knobs, on the map slope of the Fly view's opening map: its integer stage count,
//!   blade speeds and the front row's axial speed.
//! * **The shaft speed**: NEW ARITHMETIC (rung 85 never names a radius). Continuity at the compressor
//!   face, `A = ṁ·√Tt2 / (pt2·MFP(M))` with `M` the front row's design (axial) Mach and the face's `γ, R`;
//!   the annulus `A = π·r_tip²·(1 − h²)`; `N = U_tip / r_tip`. Anchored to NASA Rotor 37
//!   (`tests/sandbox_cutaway.rs`): its published airflow, tip speed and hub-to-tip ratio through this
//!   formula bracket its published 17 188.7 rpm between its own tip and hub inlet Mach numbers.
//! * **The nozzle throat**: the model's sonic throat ([`components::try_sonic_throat`]) on the run's OWN
//!   station 9 and the run's own gas ([`sandbox::run_with_gas`] — with the afterburner lit, the lit gas)
//!   when the jet reaches Mach 1 inside the nozzle (`p* ≥ p9`); otherwise the throat is the exit and its
//!   temperature `T9`.
//! * **The fan** (roadmap A11, `docs/plans/a11-cutaway-fan-afterburner-plan.md`; rung 109's turbofan): rung
//!   85's sizing of the FAN on its own duty (face `Tt2`, work `h(Tt13) − h(Tt2)`), the same continuity for
//!   `(1+α)·ṁ` at its face, so its own tip radius and shaft speed — a second, slower shaft (the user's choice,
//!   2026-12-03; the model lumps one turbine, so the page draws which stage drives it). The fan nozzle's throat:
//!   the cold sonic throat ([`turbofan::try_cold_sonic_throat`]) on station 19, by the same `p* ≥ p19` rule.
//! * **The lit afterburner** (rung 102): its exit `Tt7` and the lit nozzle throat over the unlit one are the
//!   design run's own; this module adds the throat RADIUS scale `√(A8 lit / A8 unlit)`.
//!
//! * **The cooling air charged** (rung 112): the turbine then HAS stages (the knob's count: one shaft, or one high-pressure
//!   stage and the rest low-pressure), so they are drawn as counted, each row with the air it takes and each tapped vane fed
//!   from its compressor stage. On two shafts the compressor is drawn split, each part sized by rung 85 on its own duty and
//!   turning at its own speed. Every count is the run's own (`Outcome::cooled`), asserted against the sizing here.
//!
//! Uncooled, the turbine's stage count, and always all geometry and every colour between the computed points stay DRAWN;
//! the page lists them as such.

use crate::blade_speed::{face_props, size, BladeKnobs, Binding, Sizing, SpoolDuty};
use crate::components::try_sonic_throat;
use crate::gas::{f_stoich, hf_fuel_default, FlowState};
use crate::jobj;
use crate::nox::try_primary_aft;
use crate::gas::Gas;
use crate::sandbox::{self, outcome_json, DoesNotRun, MapShape, Outcome, Settings};
use crate::sandbox_burner::{self, BurnerSettings};
use crate::turbofan::try_cold_sonic_throat;
use crate::visuals::Json;

/// The turbine's stage count as DRAWN with the cooling air not charged: the uncooled turbine has no stages.
pub const TURBINE_STAGES_DRAWN: usize = 2;

/// A real fan's front-row hub-to-tip ratio (about 0.3–0.4): the fan is sized at the COMPRESSOR's (rung 85's default),
/// and the page says what this value would change, sized again the same way ([`FanDrawn::typical_hub`]).
pub const FAN_HUB_TYPICAL: f64 = 0.35;

/// The design with every efficiency and every pressure recovery at 1, on the same gas: the view's
/// "ideal" case. (Rung 1's ideal cycle is also a frozen perfect gas; this one keeps the design's gas,
/// and the inlet keeps its shock loss above Mach 1, which is no knob.) With a fan, its two efficiencies
/// and its duct too; lit, the afterburner's efficiency and its holders' loss — the heat-addition loss
/// stays, as physics, not a knob. The cooling air is not charged: it is a loss too. Only when that part is on, so a turbojet's ideal twin is unchanged.
pub fn ideal(s: &Settings) -> Settings {
    let mut i = Settings { pi_d_max: 1.0, eta_c: 1.0, e_c: 1.0, eta_t: 1.0, e_t: 1.0, eta_b: 1.0, pi_b: 1.0, eta_m: 1.0, pi_n: 1.0, cooling: false, ..*s };
    if s.alpha > 0.0 { i.eta_f = 1.0; i.e_f = 1.0; i.pi_fn = 1.0; }
    if s.mixer().is_some() { i.pi_bd = 1.0; i.pi_mf = 1.0; }
    if s.afterburner { i.eta_ab = 1.0; i.pi_fh = 1.0; }
    i
}

/// Mass-flow parameter `ṁ·√Tt/(A·pt) = M·√(γ/R)·(1 + (γ−1)/2·M²)^(−(γ+1)/(2(γ−1)))`, perfect gas at the face.
pub fn mfp(m: f64, gamma: f64, r: f64) -> f64 {
    m * (gamma / r).sqrt() * (1.0 + 0.5 * (gamma - 1.0) * m * m).powf(-(gamma + 1.0) / (2.0 * (gamma - 1.0)))
}

/// The compressor's tip radius (m) from continuity at its face: annulus `A = ṁ·√Tt/(pt·MFP(M))`,
/// `A = π·r_tip²·(1 − h²)`.
pub fn tip_radius(mdot: f64, tt: f64, pt: f64, m: f64, gamma: f64, r: f64, h: f64) -> f64 {
    let area = mdot * tt.sqrt() / (pt * mfp(m, gamma, r));
    (area / (std::f64::consts::PI * (1.0 - h * h))).sqrt()
}

/// Shaft speed, rpm, from a tip speed (m/s) and a tip radius (m).
pub fn rpm(u_tip: f64, r_tip: f64) -> f64 {
    u_tip / r_tip * 60.0 / (2.0 * std::f64::consts::PI)
}

/// The compressor as sized.
pub struct Compressor {
    pub sizing: Sizing,
    pub vx: f64,
    pub r_tip: f64,
    pub rpm: f64,
}

/// The nozzle throat.
pub struct Throat {
    /// The jet reaches Mach 1 inside the nozzle.
    pub choked: bool,
    pub t: f64,
}

/// The fan as sized (a turbofan only): rung 85 on its own duty, continuity for all the air at its face.
pub struct FanDrawn {
    pub sizing: Sizing,
    pub vx: f64,
    pub r_tip: f64,
    pub rpm: f64,
    /// The fan nozzle's throat (cold air). `None`: the bypass air is mixed into the core's (rung 115).
    pub throat: Option<Throat>,
    /// The same fan sized at [`FAN_HUB_TYPICAL`]: its tip radius and shaft speed (`None`: that sizing fails).
    pub typical_hub: Option<(f64, f64)>,
}

pub struct CutawayOutcome {
    pub run: Outcome,
    /// The one compressor; with the cooling air charged on two shafts, the high-pressure one.
    pub compressor: Compressor,
    /// The low-pressure compressor (`None`: the compressor is not split).
    pub lp: Option<Compressor>,
    pub throat: Throat,
    pub fan: Option<FanDrawn>,
}

/// The compressor's duty, read off the run: face `Tt2`, work `h(Tt3) − h(Tt2)` on the run's gas, `γ, cp` at the face,
/// the Fly view's opening map slope.
pub fn duty(s: &Settings, run: &Outcome) -> SpoolDuty {
    between(s, run.result.station("2").tt, run.result.station("3").tt)
}

fn between(s: &Settings, tt2: f64, tt3: f64) -> SpoolDuty {
    let gas = s.gas.gas();
    let (gamma, cp) = face_props(&gas, tt2);
    SpoolDuty { tt: tt2, dh: gas.h_c(tt3) - gas.h_c(tt2), l: MapShape::Flow.map().l, gamma, cp }
}

/// Size the compressor and its shaft. A sizing error is a refusal in words.
pub fn compressor(s: &Settings, run: &Outcome) -> Result<Compressor, DoesNotRun> {
    sized(s, duty(s, run), run.result.station("2"))
}

/// The two compressors of a cooled two-shaft design, low pressure then high (`None`: one compressor). The core's air
/// passes both whole: every tap is taken at or after a high-pressure stage's exit (D45).
pub fn split_compressor(s: &Settings, run: &Outcome) -> Result<Option<(Compressor, Compressor)>, DoesNotRun> {
    let Some((c, s25)) = run.cooled.as_ref().and_then(|c| c.s25.as_ref().map(|q| (c, q))) else { return Ok(None) };
    let (s2, s3) = (run.result.station("2"), run.result.station("3"));
    let (lp, hp) = (sized(s, between(s, s2.tt, s25.tt), s2)?, sized(s, between(s, s25.tt, s3.tt), s25)?);
    assert!(c.compressor.as_deref() == Some(&[lp.sizing.k, hp.sizing.k][..]),
            "the drawn compressors ({} + {} stages) are not the ones the cooling air is tapped from: {:?}",
            lp.sizing.k, hp.sizing.k, c.compressor);
    Ok(Some((lp, hp)))
}

/// One compressor of duty `d`, its face at the total state `st2`.
fn sized(s: &Settings, d: SpoolDuty, st2: &FlowState) -> Result<Compressor, DoesNotRun> {
    let kn = BladeKnobs::default();
    let sizing = size(d, kn).map_err(|e| DoesNotRun(format!(
        "The compressor cannot be sized at rung 85's blade settings: {e}. The cutaway cannot draw it.")))?;
    let rg = d.cp * (d.gamma - 1.0) / d.gamma;
    let r_tip = tip_radius(s.mdot, st2.tt, st2.pt, sizing.m_abs, d.gamma, rg, kn.h);
    Ok(Compressor { vx: kn.phi_d * sizing.u_m, r_tip, rpm: rpm(sizing.u_tip, r_tip), sizing })
}

/// The front zone's flame temperature at the Burner view's opening knobs, or why there is none.
pub fn flame(s: &Settings) -> Result<f64, String> {
    let (engine, _, inlet) = sandbox_burner::design_run(s).map_err(|e| e.0)?;
    let b = BurnerSettings::defaults();
    sandbox_burner::precheck(&b, &inlet).map_err(|e| e.0)?;
    let hf = engine.gas.spec.hf_fuel_molar.unwrap_or_else(hf_fuel_default);
    try_primary_aft(b.phi_p * f_stoich(), inlet.pt4, inlet.tt3, hf).ok_or_else(|| {
        "The front zone's flame would be past 3200 K, the top of the model's temperature search: the air leaves \
         the compressor too hot. The cutaway draws the burner without a separate flame.".to_string()
    })
}

/// The throat: sonic inside the nozzle when the sonic pressure is at or above the exit's. On the run's OWN station 9 and
/// the gas the run ended on (an equilibrium gas carries the mixtures its burners froze; a fresh one has none) — so lit,
/// the lit jet's throat, and with a fan, the fan core's.
pub fn throat(run: &Outcome, gas: &Gas) -> Result<Throat, DoesNotRun> {
    let st9 = run.result.station("9");
    let gas = run.mixed.as_ref().map_or(gas, |m| &m.run.gas);
    let (tstar, pstar, _) = try_sonic_throat(gas, st9.tt, st9.pt, st9.far)
        .map_err(|e| DoesNotRun(format!("The nozzle's sonic throat could not be found: {}", e.0)))?;
    Ok(if pstar >= run.result.p9 { Throat { choked: true, t: tstar } } else { Throat { choked: false, t: run.result.t9 } })
}

/// The fan's duty, read off the run: face `Tt2`, work `h(Tt13) − h(Tt2)` on the run's gas, `γ, cp` at the face, the same
/// map slope as the compressor's.
pub fn fan_duty(s: &Settings, run: &Outcome) -> Option<SpoolDuty> {
    let s13 = match &run.mixed { Some(m) => m.run.s13, None => run.fan.as_ref()?.result.fan.as_ref()?.s13 };
    let gas = s.gas.gas();
    let tt2 = run.result.station("2").tt;
    let (gamma, cp) = face_props(&gas, tt2);
    Some(SpoolDuty { tt: tt2, dh: gas.h_c(s13.tt) - gas.h_c(tt2), l: MapShape::Flow.map().l, gamma, cp })
}

/// Size the fan and its shaft, and find its nozzle's throat (`None`: no fan). A sizing error is a refusal in words.
pub fn fan(s: &Settings, run: &Outcome, gas: &Gas) -> Result<Option<FanDrawn>, DoesNotRun> {
    let Some(d) = fan_duty(s, run) else { return Ok(None) };
    let alpha = run.fan.as_ref().map_or(s.alpha, |f| f.result.alpha);
    let kn = BladeKnobs::default();
    let sizing = size(d, kn).map_err(|e| DoesNotRun(format!(
        "The fan cannot be sized at rung 85's blade settings: {e}. The cutaway cannot draw it.")))?;
    let st2 = run.result.station("2");
    let rg = d.cp * (d.gamma - 1.0) / d.gamma;
    let r_tip = tip_radius((1.0 + alpha) * s.mdot, st2.tt, st2.pt, sizing.m_abs, d.gamma, rg, kn.h);
    let throat = match run.fan.as_ref().and_then(|f| f.result.fan.as_ref()) {
        None => None,
        Some(fs) => {
            let st19 = fs.exit.state;
            let (tstar, pstar, _) = try_cold_sonic_throat(gas, st19.tt, st19.pt)
                .map_err(|e| DoesNotRun(format!("The fan nozzle's sonic throat could not be found: {}", e.0)))?;
            Some(if pstar >= fs.exit.p9 { Throat { choked: true, t: tstar } } else { Throat { choked: false, t: fs.exit.t9 } })
        }
    };
    let typical_hub = size(d, BladeKnobs { h: FAN_HUB_TYPICAL, ..kn }).ok().map(|z| {
        let r = tip_radius((1.0 + alpha) * s.mdot, st2.tt, st2.pt, z.m_abs, d.gamma, rg, FAN_HUB_TYPICAL);
        (r, rpm(z.u_tip, r))
    });
    Ok(Some(FanDrawn { vx: kn.phi_d * sizing.u_m, r_tip, rpm: rpm(sizing.u_tip, r_tip), sizing, throat, typical_hub }))
}

/// One cutaway: the design run, the compressor, the throat, and with a fan the fan. The flame is its OWN request
/// ([`flame`]): it re-runs the design on the equilibrium gas, which can fail inside the model where the design's own
/// gas runs (a hot `Tt4` on another gas) — the page then draws the engine without a flame and says why, instead of
/// drawing nothing. The flame is the turbojet core's: a fan joins at the turbine, so stations 0–4 are the turbojet's
/// (`tests/sandbox_cutaway.rs`); the afterburner is behind it.
pub fn cutaway(s: &Settings) -> Result<CutawayOutcome, DoesNotRun> {
    let (run, gas) = sandbox::run_with_gas(s)?;
    let (lp, compressor) = match split_compressor(s, &run)? {
        Some((l, h)) => (Some(l), h),
        None => (None, compressor(s, &run)?),
    };
    let throat = throat(&run, &gas)?;
    let fan = fan(s, &run, &gas)?;
    Ok(CutawayOutcome { run, compressor, lp, throat, fan })
}

fn fin(x: f64, what: &str) -> Result<Json, DoesNotRun> {
    if x.is_finite() { Ok(Json::Float(x)) } else { Err(DoesNotRun(format!("The model gave a non-finite {what}."))) }
}

pub fn cutaway_json(o: &CutawayOutcome) -> Result<Json, DoesNotRun> {
    let machine = |c: &Compressor| -> Result<Json, DoesNotRun> {
        let z = &c.sizing;
        Ok(jobj! {
            "stages" => Json::Int(z.k as i64), "k_star" => fin(z.k_star, "stage count")?,
            "u_m" => fin(z.u_m, "blade speed")?, "u_tip" => fin(z.u_tip, "tip speed")?,
            "vx" => fin(c.vx, "axial speed")?, "m_abs" => fin(z.m_abs, "face Mach")?,
            "h" => z.knobs.h, "r_tip" => fin(c.r_tip, "tip radius")?, "rpm" => fin(c.rpm, "shaft speed")?,
            "binding" => match z.binding { Binding::Airflow => "airflow", Binding::Strength => "strength" },
        })
    };
    // The compressor at the engine's face: the low-pressure one where it is split.
    let face = o.lp.as_ref().unwrap_or(&o.compressor);
    let turbine = o.run.cooled.as_ref().map_or(TURBINE_STAGES_DRAWN, |c| c.turbine.iter().sum());
    let mut j = jobj! {
        "ok" => Json::Int(1),
        "run" => outcome_json(&o.run)?,
        "compressor" => machine(&o.compressor)?,
        "turbine_stages" => Json::Int(turbine as i64),
        "throat" => jobj! { "choked" => Json::Int(o.throat.choked as i64), "t" => fin(o.throat.t, "throat temperature")? },
        "speeds" => jobj! { "v0" => fin(o.run.result.v0, "flight speed")?, "vx" => fin(face.vx, "axial speed")?,
                            "v9" => fin(o.run.result.v9, "jet speed")? },
    };
    let Json::Obj(kv) = &mut j else { unreachable!() };
    if let Some(l) = &o.lp { kv.push(("lp_compressor".into(), machine(l)?)) }
    if let Some(f) = &o.fan {
        let z = &f.sizing;
        kv.push(("fan".into(), jobj! {
            "stages" => Json::Int(z.k as i64), "k_star" => fin(z.k_star, "fan stage count")?,
            "u_m" => fin(z.u_m, "fan blade speed")?, "u_tip" => fin(z.u_tip, "fan tip speed")?,
            "vx" => fin(f.vx, "fan axial speed")?, "m_abs" => fin(z.m_abs, "fan face Mach")?,
            "h" => z.knobs.h, "r_tip" => fin(f.r_tip, "fan tip radius")?, "rpm" => fin(f.rpm, "fan shaft speed")?,
            "binding" => match z.binding { Binding::Airflow => "airflow", Binding::Strength => "strength" },
            "radius_ratio" => fin(f.r_tip / face.r_tip, "fan size")?,
            "bypass_share" => {
                let a = o.run.fan.as_ref().map_or(o.run.settings.alpha, |fo| fo.result.alpha);
                fin(a / (1.0 + a), "bypass share")?
            },
            "throat" => match &f.throat {
                None => Json::Null,
                Some(t) => jobj! { "choked" => Json::Int(t.choked as i64), "t" => fin(t.t, "fan throat temperature")? },
            },
            "typical_hub" => match f.typical_hub {
                None => Json::Null,
                Some((r, n)) => jobj! { "h" => FAN_HUB_TYPICAL, "r_tip" => fin(r, "fan tip radius")?, "rpm" => fin(n, "fan shaft speed")? },
            },
        }));
    }
    if let Some(ab) = &o.run.ab {
        kv.push(("ab_throat_scale".into(), fin(ab.a8_ratio.sqrt(), "nozzle throat scale")?));
    }
    Ok(j)
}

fn refusal(m: &str) -> Json { jobj! { "ok" => Json::Int(0), "reason" => m } }

/// The designs the gates draw: the opening design and two that move every computed number — the stage count, the
/// shaft speed, the flame, the three anchor speeds, the throat (measured: `tests/sandbox_cutaway.rs`).
pub fn check_designs() -> Vec<Settings> {
    let d = Settings::defaults();
    vec![d, Settings { pi_c: 25.0, mdot: 60.0, m0: 0.6, ..d }, Settings { pi_c: 4.0, mdot: 5.0, m0: 1.6, tt4: 1300.0, ..d }]
}

/// The turbofans the gates draw (roadmap A11): two that move every fan number — its stages, size, speed, the share of
/// air around the core, the bypass temperatures, its jet and its throat — the second also the crowded π_c 25 core.
pub fn fan_check_designs() -> Vec<Settings> {
    let d = Settings::defaults();
    vec![Settings { alpha: 1.0, ..d }, Settings { alpha: 6.0, pi_f: 2.2, pi_c: 25.0, mdot: 60.0, m0: 0.6, tt4: 1650.0, ..d }]
}

/// The lit afterburners the gates draw: two that move its exit temperature, the nozzle's size and the throat.
pub fn ab_check_designs() -> Vec<Settings> {
    let d = Settings::defaults();
    vec![Settings { afterburner: true, ..d },
         Settings { afterburner: true, tt7: 1800.0, nozzle: sandbox::NozzleMode::Convergent, m0: 1.6, ..d }]
}

/// The engines with the cooling air charged that the gates draw (rung 112): one shaft, the opening two, a turbofan with four
/// turbine stages, a lit afterburner on two shafts, one too cool to need any air, and one split at another place.
pub fn cooled_check_designs() -> Vec<Settings> {
    let d = Settings { cooling: true, ..Settings::defaults() };
    vec![Settings { pi_f: 1.0, ..d }, d, Settings { alpha: 6.0, tt4: 1650.0, cool_stages: 4.0, ..d },
         Settings { afterburner: true, tt4: 1400.0, ..d }, Settings { tt4: 950.0, ..d },
         Settings { pi_c: 25.0, pi_f: 3.0, ..d }]
}

/// Their requests, appended last in [`crate::sandbox::check_requests`]; the last draws the first one's ideal twin.
pub fn cooled_check_requests() -> Vec<String> {
    let req = |op: &str, s: &Settings| jobj! { "op" => op, "settings" => s.to_json() }.dump_compact();
    let mut out: Vec<String> = cooled_check_designs().iter()
        .flat_map(|s| [req("cutaway", s), req("cutaway_flame", s)]).collect();
    out.push(jobj! { "op" => "cutaway", "settings" => cooled_check_designs()[0].to_json(), "ideal" => Json::Int(1) }.dump_compact());
    out
}

/// The *Engine* view's requests for the browser check, appended LAST in [`crate::sandbox::check_requests`] (every
/// earlier request keeps its number): the page's opening pair, each check design real and ideal with its flame, every
/// gas and nozzle at the opening design, standing still, and the refusals — a fan WITH the afterburner (the Design run's
/// own words), a flame past the model's search; then (roadmap A11) each fan and afterburner check design, real and
/// ideal, with its flame.
pub fn check_requests() -> Vec<String> {
    let req = |op: &str, s: &Settings, ideal: bool| {
        let mut j = jobj! { "op" => op, "settings" => s.to_json() };
        if ideal { if let Json::Obj(kv) = &mut j { kv.push(("ideal".into(), Json::Int(1))); } }
        j.dump_compact()
    };
    let mut out = vec![r#"{"op":"cutaway","settings":{}}"#.to_string(), r#"{"op":"cutaway_flame","settings":{}}"#.to_string()];
    for s in check_designs() {
        for ideal in [false, true] {
            out.push(req("cutaway", &s, ideal));
            out.push(req("cutaway_flame", &s, ideal));
        }
    }
    let d = Settings::defaults();
    for g in sandbox::GasModel::ALL {
        for n in sandbox::NozzleMode::ALL {
            out.push(req("cutaway", &Settings { gas: g, nozzle: n, p_exit: 0.9 * d.p0, ..d }, false));
        }
    }
    out.push(req("cutaway", &Settings { m0: 0.0, ..d }, false));
    out.push(req("cutaway", &Settings { alpha: 1.0, afterburner: true, ..d }, false));
    out.push(req("cutaway_flame", &Settings { pi_c: 60.0, m0: 3.0, tt4: 2400.0, ..d }, false));
    for s in fan_check_designs().into_iter().chain(ab_check_designs()) {
        for ideal in [false, true] {
            out.push(req("cutaway", &s, ideal));
            out.push(req("cutaway_flame", &s, ideal));
        }
    }
    out
}

/// `cutaway` (`"settings"`: the design; `"ideal"`: 1 for every loss knob at 1) → one cutaway, or a refusal;
/// `cutaway_flame` (the same two keys) → `{"ok":1,"t":…}`, or a refusal naming why there is no flame to draw.
pub fn call_op(op: &str, req: &Json) -> Option<Json> {
    if op != "cutaway" && op != "cutaway_flame" {
        return None;
    }
    let empty = Json::Obj(Vec::new());
    let s = match Settings::from_json(req.get("settings").unwrap_or(&empty)) {
        Ok(s) => s,
        Err(e) => return Some(refusal(&e)),
    };
    let s = if matches!(req.get("ideal"), Some(Json::Int(1))) { ideal(&s) } else { s };
    Some(if op == "cutaway_flame" {
        match flame(&s) {
            Ok(t) if t.is_finite() => jobj! { "ok" => Json::Int(1), "t" => t },
            Ok(_) => refusal("The model gave a non-finite flame temperature."),
            Err(m) => refusal(&m),
        }
    } else {
        cutaway(&s).and_then(|o| cutaway_json(&o)).unwrap_or_else(|DoesNotRun(m)| refusal(&m))
    })
}
