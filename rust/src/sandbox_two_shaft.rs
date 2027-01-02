//! RUNG 111 — *Fly it* on TWO SHAFTS (`docs/plans/rung111-anchor-fan-charts.md` § 1 D6). A design with a fan pressure
//! ratio above 1, or a bypass stream, flies rung 110's split engine (`flown_turbofan::split_rung109`) on rung 111's two
//! charts (`FlownTurbofan::with_charts`): the fan (with no bypass stream, the LP compressor) on its own chart shape and
//! stall line, the HP compressor on `FlySettings::map` / `phi_surge`. A design with bypass 0 and fan ratio 1 keeps the
//! one-shaft path in `sandbox.rs`, untouched (gate 3). One engine for every design: the user's decision
//! (memory `rung111-decisions`).
//!
//! The reply carries slice 1's keys (the station table, T–s chart and pin & compare read it unchanged; with a bypass
//! stream, rung 109's `fan` object and `ts_fan`), plus `two` — where each compressor sits on its chart, both shaft speeds,
//! both stall margins. A margin past its stall line is the word `past_stall_line`, never a number.

use crate::engine::EngineResult;
use crate::flown_turbofan::{split_rung109, FlownStall, FlownTurbofan, StallMargin, EDGE_TAG, NOT_SETTLED, OFF_CHART};
use crate::gas::{Abort, Gas};
use crate::hp_vane::HpVane;
use crate::jobj;
use crate::map::ComponentMap;
use crate::measured_chart::MeasuredChart;
use crate::sandbox::{finite, or_null, outcome_json, ts_curves_on, ts_fan_points, ts_points_on, DoesNotRun, FanOutcome,
                     FlySettings, NozzleMode, Outcome, Settings};
use crate::turbofan::{build_turbofan, FanStream, Turbofan, TurbofanResult};
use crate::two_spool::TwoSpoolMapCore;
use crate::visuals::Json;

/// Which engine *Fly it* flies (anchor D6): two shafts when the design has a bypass stream or a fan pressure ratio above
/// 1 (rung 110's rule); otherwise the one-shaft path.
pub fn two_shafts(s: &FlySettings) -> bool { s.design.two_shafts() }

/// The two-shaft engine's own refusals, in words (anchor D9). Called first by `sandbox::fly_precheck`; nothing here on
/// one shaft.
pub fn precheck(s: &FlySettings) -> Result<(), DoesNotRun> {
    if !two_shafts(s) {
        return Ok(());
    }
    let no = |m: &str| Err(DoesNotRun(m.to_string()));
    if s.design.alpha > 0.0 && s.design.pi_f <= 1.0 {
        return no("A bypass stream needs a fan pressure rise: with a fan pressure ratio of 1 nothing drives air around \
                   the core. Set the fan pressure ratio above 1, or the bypass ratio to 0.");
    }
    if s.design.pi_f >= s.design.pi_c {
        return Err(DoesNotRun(format!(
            "On two shafts the fan's pressure ratio ({:.2}) must be below the whole compressor's ({:.2}): the \
             high-pressure compressor behind it does the rest, and here nothing is left for it. Lower the fan pressure \
             ratio or raise the compressor's on the Design view.", s.design.pi_f, s.design.pi_c)));
    }
    if s.ab.is_some() && s.design.alpha > 0.0 && s.design.mixer().is_none() {
        return no("The afterburner is not modelled on a turbofan with two nozzles (it would need the two streams mixed first). \
                   Mix the exhaust on the Design view, set the bypass ratio to 0, or remove the afterburner.");
    }
    // Rung 111 step 4 (anchor D8): the afterburner on two shafts is rung 102 Part C's, whose nozzle throat opens WITH
    // the light-off; fitted and unlit it keeps its dry size.
    // The two-shaft afterburner (built for the Controls view, which has no gas knob) burns on the gas the core's burner
    // froze; the equilibrium gas holds one burn condition per gas, so its second burn is refused rather than reached.
    // (Rung 116's mixed engine burns on the mixed gas, a gas of its own, and flies on every model.)
    if s.ab.is_some() && s.gas == crate::sandbox::GasModel::Equilibrium && s.design.mixer().is_none() {
        return no("The afterburner on two shafts is not modelled on the equilibrium gas (its second burn needs a gas the \
                   model builds only for the one-shaft engine). Pick another gas (the reacting gas is the closest), or \
                   set the fan pressure ratio to 1 on the Design view to fly the one-shaft engine with it.");
    }
    if s.ab == Some(crate::afterburner::AbMode::Unlit) && (s.a8_match || s.a8_ratio != 1.0) {
        return no("On two shafts the model opens the nozzle throat together with the afterburner's light-off, so with \
                   the afterburner fitted but not lit the throat stays at its dry size. Set the throat back to 1 (not \
                   opened by the rule), or light the afterburner.");
    }
    if s.hp_vane != HpVane::default() && s.design.alpha > 0.0 {
        return no("The HP turbine vanes' reaction law is not built with a fan yet. Set the HP turbine vanes back to \
                   choked, or the bypass ratio to 0.");
    }
    Ok(())
}

/// The frozen two-shaft engine and the design it was captured from.
pub struct TwoShaftFly {
    pub tf: Turbofan,
    pub ft: FlownTurbofan,
    /// The captured design's own run (convergent nozzle, the fly gas) — the "before" the page compares.
    pub design: TurbofanResult,
}

/// Capture the design's hardware on two shafts and freeze it on the two charts (each with its stall line).
pub fn build(s: &FlySettings) -> Result<TwoShaftFly, DoesNotRun> {
    assert!(s.design.mixer().is_none(), "rung-116: a mixed exhaust is flown by sandbox_mixed_fly");
    let d = s.capture();
    let tf = build_turbofan(d.gas.gas(), d.pi_c, d.tt4, d.p0, d.losses(), d.fan());
    let fl_d = d.flight();
    let design = tf.try_run(&fl_d, d.mdot).map_err(|e| words(e, "The design does not run: "))?;
    let c = split_rung109(&tf, &fl_d, d.mdot).map_err(|e| words(e, "The design does not split onto two shafts: "))?;
    let (fan, hp) = s.charts();
    let ft = FlownTurbofan::with_charts(&tf.engine.gas, c, &fl_d, d.mdot, fan, hp);
    if s.hp_vane != HpVane::default() {
        ft.core().expect("two shafts").set_hp_vane(s.hp_vane);
    }
    // The page's speed: the joint loop jumps along its own shrink and stops at the fan's bar (`TwoSpoolCore::fast_joint`).
    // Measured (2026-12-03, the 2 400-request census on and off): no reply changes class; thrust moves ≤ 9e-8 relative
    // (micronewtons, just above idle), ≤ 1e-9 at 1 853 of 1 872 points; the census's compute 779 s → 309 s.
    ft.core().expect("two shafts").fast_joint.set(true);
    Ok(TwoShaftFly { tf, ft, design })
}

/// Plain words for a two-shaft refusal, the model's own message kept after them. The edge of running (D7) leads with
/// the physical refusal it found a little lower; its location is said in words too.
pub fn words(e: Abort, lead: &str) -> DoesNotRun {
    let m = &e.0;
    let plain = if m.starts_with(OFF_CHART) {
        return DoesNotRun(format!("{lead}{} Model message: {m}", off_chart_words(m)));
    } else if m.starts_with("rung-97:") || m.starts_with("rung-104:") {
        "The exhaust nozzle cannot pass the low-pressure turbine's flow against the outside air's pressure, however \
         little the turbine expands: the engine has no running point here. This is below idle; raise the throttle."
    } else if m.starts_with("rung-103:") {
        "At this throttle and flight the engine makes more drag than thrust: the jets' push no longer pays for the drag \
         of the air the engine takes in. This is below idle; raise the throttle."
    } else if crate::flown_two_cooling::too_fast(m) {
        "One of the compressors would have to turn faster than twice its design speed, the highest speed its chart covers: \
         the engine has no running point here. Lower the throttle, or open the nozzle less."
    } else if m.starts_with("speed-line bracket fails") {
        "The high-pressure compressor would have to turn slower than a tenth of its design speed, below the lowest speed \
         its chart covers: the engine has no running point here. Raise the throttle."
    } else if m.contains(NOT_SETTLED) {
        "The engine's joint solve stopped settling here, at the edge of running. Raise the throttle a little."
    } else if m.starts_with("The ") || m.starts_with("A ") || crate::afterburner::is_lit_failure(&e) {
        return DoesNotRun(format!("{lead}{m}")); // already words (rung 109's refusals)
    } else {
        return DoesNotRun(format!("{lead}{} Model message: {m}", crate::sandbox::explain(m)));
    };
    let edge = if m.contains(EDGE_TAG) {
        let k = m.split("for this reason ").nth(1).and_then(|r| r.split(" K below").next()).unwrap_or("?");
        format!(" (Found {k} K below this throttle: at this throttle itself the solve stopped settling, at the very \
                 edge of running.)")
    } else {
        String::new()
    };
    DoesNotRun(format!("{lead}{plain}{edge} Model message: {m}"))
}

/// RUNG 118: off a measured chart, in words: which compressor, beyond which edge of the test, and what would bring it back.
fn off_chart_words(m: &str) -> String {
    let who = ["fan", "low-pressure compressor", "high-pressure compressor"].into_iter().find(|w| m.contains(&format!("the {w} is"))).unwrap_or("compressor");
    let why = if m.contains("past the stall line") {
        "it would have to work past its stall line, where the air breaks away from the blades. Its chart has no point there: move the throttle, \
         or change the fan or the bypass ratio on the Design view."
    } else if m.contains("past the last reading") {
        "it would have to pass more air than its blades let through at that speed. Raise the throttle, or fly slower."
    } else if m.contains("faster than") {
        "it would have to turn faster than the fastest speed tested. Lower the throttle."
    } else if m.contains("slower than") {
        "it would have to turn slower than the slowest speed tested, half the design speed. Raise the throttle."
    } else {
        "the readings give two different speeds for this flow and pressure and do not say which. Move the throttle a little."
    };
    format!("Outside NASA's test of the {who}: {why}")
}

/// One two-shaft fly run: the frozen engine and its point with both stall margins.
pub fn fly(s: &FlySettings) -> Result<(TwoShaftFly, FlownStall), DoesNotRun> {
    crate::sandbox::fly_precheck(s)?;
    let t = build(s)?;
    let st = t.ft.try_stall(&s.flight(), s.tt4).map_err(|e| words(e, ""))?;
    if !(st.point.thrust > 0.0) {
        return Err(DoesNotRun(format!(
            "At this throttle and flight the engine makes more drag than thrust (net {:.0} N): this is below idle. \
             Raise the throttle.", st.point.thrust)));
    }
    Ok((t, st))
}

fn margin_json(m: StallMargin) -> Json {
    match m {
        StallMargin::Margin(x) => jobj! { "kind" => "margin", "sm_n" => x },
        StallMargin::PastStallLine => jobj! { "kind" => "past_stall_line" },
    }
}

/// The flown point as rung 109's design-run shape (core result + bypass stream), so slice 1's and rung 109's reply
/// writers read it unchanged.
fn as_turbofan(p: &crate::flown_turbofan::FlownPoint) -> TurbofanResult {
    let core = EngineResult { stations: p.stations.clone(), performance: p.performance, v0: p.v0,
                              v9: p.core_exit.v9, m9: p.core_exit.m9, t9: p.core_exit.t9, p9: p.core_exit.p9 };
    let (fan, fan_thrust) = match &p.fan {
        Some(f) => (Some(FanStream { s13: f.s13, exit: f.exit }), f.fan_thrust),
        None => (None, 0.0),
    };
    TurbofanResult { alpha: p.alpha, core, fan, core_thrust: p.core_thrust, fan_thrust }
}

/// The page's view of a two-shaft fly run, FULL precision.
pub fn fly_json(s: &FlySettings) -> Result<Json, DoesNotRun> {
    if s.ab.is_some() {
        return crate::sandbox_two_slam::fly_ab_json(s);
    }
    let (t, st) = fly(s)?;
    point_json(s, &t, &st)
}

/// The reply for one solved two-shaft point (the dry engine's, or the afterburner's — `sandbox_two_slam`), FULL precision.
pub fn point_json(s: &FlySettings, t: &TwoShaftFly, st: &FlownStall) -> Result<Json, DoesNotRun> {
    // A fresh gas with THIS point's station-4 mixture frozen, as the burner froze it (the afterburner's scratch-gas
    // route): a clone of the equilibrium gas is a fresh one with no mixture frozen (roadmap A11's lesson), and the solve's
    // own gas is not reachable from here.
    let gas = crate::sandbox_two_slam::ts_gas(s, &st.point)?;
    point_json_on(s, &t.ft, &t.design, st, &gas, &gas)
}

/// [`point_json`] on any engine frozen as rung 111's, its point's gas already known (rung 112's cooled one), and the gas behind its
/// turbine (`jet`: rung 116's mixed stream, else `gas`).
pub(crate) fn point_json_on(s: &FlySettings, ft: &FlownTurbofan, d: &TurbofanResult, st: &FlownStall, gas: &Gas, jet: &Gas)
    -> Result<Json, DoesNotRun> {
    let p = &st.point;
    let fl = s.flight();
    let tr = as_turbofan(p);
    let ts = ts_points_on(gas, jet, &tr.core, &fl);
    let curves = ts_curves_on(gas, jet, &tr.core, &ts);
    let fan = if tr.fan.is_some() {
        let ts_fan = ts_fan_points(gas, &tr, &fl);
        Some(FanOutcome { result: tr.clone(), best: None, chart: Vec::new(), ts_fan })
    } else {
        None
    };
    // Slice 1's view: the operating point, with the CORE air the engine chose (an output) and the pressure ratio overall.
    let settings = Settings { t0: s.t0, p0: s.p0, m0: s.m0, tt4: s.tt4, pi_c: p.pi_f * p.pi_hpc, mdot: p.mdot_core,
                              gas: s.gas, nozzle: NozzleMode::Convergent, afterburner: false, alpha: p.alpha,
                              pi_f: p.pi_f, ..s.design };
    let op = Outcome { settings, result: tr.core.clone(), ts, curves, ab: None, fan, cooled: None, mixed: None };
    let mut j = outcome_json(&op)?;
    let m = ft.map_core().expect("two shafts");
    let d_thrust = d.thrust_per_core() * s.design.mdot;
    let fan_choked = p.fan_choked(s.p0).map(|c| Json::Int(c as i64)).unwrap_or(Json::Null);
    let extra = jobj! {
        "fly" => s.to_json(),
        "two" => jobj! {
            "alpha" => p.alpha, "pi_f" => p.pi_f, "pi_hpc" => p.pi_hpc,
            "nu_fan" => finite(p.n_fan_map, "fan speed")?, "nu_hp" => finite(p.n_hp_map, "HP shaft speed")?,
            "n_fan" => p.n_fan_corr, "phi_fan" => p.phi_fan, "m_fan" => p.n_fan_corr * p.phi_fan,
            "n_hp" => p.n_hp_corr, "phi_hp" => p.phi_hp, "m_hp" => p.n_hp_corr * p.phi_hp,
            "stall_fan" => margin_json(st.fan), "stall_hp" => margin_json(st.hp),
            "phi_surge_fan" => phi_stall(m.map_lp(), p.n_fan_corr), "phi_surge_hp" => phi_stall(m.map_hp(), p.n_hp_corr),
            "fan_map" => s.fan_map.key(), "hp_map" => s.map.key(),
            "core_choked" => Json::Int(p.core_choked(s.p0) as i64), "fan_choked" => fan_choked,
            "mdot_core" => p.mdot_core, "mdot_total" => p.mdot_core * (1.0 + p.alpha),
            "mdot_ratio" => p.mdot_core / s.design.mdot,
        },
        "design_point" => jobj! {
            "pi_c" => s.design.pi_c, "Tt4" => s.design.tt4, "mdot" => s.design.mdot,
            "alpha" => s.design.alpha, "pi_f" => s.design.pi_f,
            "thrust" => finite(d_thrust, "design thrust")?, "tsfc" => finite(d.core.performance.tsfc, "design TSFC")?,
            "M9" => d.core.m9,
        },
    };
    if let (Json::Obj(a), Json::Obj(b)) = (&mut j, extra) { a.extend(b); }
    Ok(j)
}

/// One running-line point on both charts, without the reply's full rebuild. A throttle where the engine does not run
/// panics, as the one-shaft `running_point_json` does — the page reads that as "the running line ends here".
pub fn running_point_json(s: &FlySettings) -> Json {
    let t = build(s).unwrap_or_else(|DoesNotRun(m)| panic!("{m}"));
    // Rung 111 step 4: with the afterburner fitted, its own nozzle relation (lit, the LP shaft moves) — the dot and the
    // line read the same engine.
    let st = match s.ab {
        None => t.ft.try_stall(&s.flight(), s.tt4).unwrap_or_else(|e| panic!("{}", e.0)),
        Some(_) => {
            let core = crate::sandbox_two_slam::plant_with(s, Some(crate::sandbox_two_slam::fit_of(s)))
                .unwrap_or_else(|DoesNotRun(m)| panic!("{m}"));
            let w = if s.ab == Some(crate::afterburner::AbMode::Lit) { 1.0 } else { 0.0 };
            let p = crate::sandbox_two_slam::ab_point(&core, &t.ft, &s.flight(), s.tt4, w).unwrap_or_else(|e| panic!("{}", e.0));
            t.ft.stall_of(p.point)
        }
    };
    running_json(s, &st)
}

/// A running-line point's reply.
pub(crate) fn running_json(s: &FlySettings, st: &FlownStall) -> Json {
    let p = &st.point;
    let sm = |m: StallMargin| match m { StallMargin::Margin(x) => Json::Float(x), _ => Json::Null };
    jobj! {
        "ok" => Json::Int(1), "Tt4" => s.tt4, "thrust" => p.thrust, "alpha" => p.alpha,
        "two" => jobj! {
            "m_fan" => p.n_fan_corr * p.phi_fan, "pi_f" => p.pi_f, "phi_fan" => p.phi_fan, "sm_fan" => sm(st.fan),
            "m_hp" => p.n_hp_corr * p.phi_hp, "pi_hpc" => p.pi_hpc, "phi_hp" => p.phi_hp, "sm_hp" => sm(st.hp),
            "nu_fan" => or_null(p.n_fan_map), "nu_hp" => or_null(p.n_hp_map),
        },
    }
}

/// The flow coefficient at stall: the typed one, or on a measured chart the reading at the point's own speed (rung 118).
fn phi_stall(map: ComponentMap, n: f64) -> f64 {
    map.measured.map_or(map.phi_surge, |c| c.stall(n).expect("a flown point's speed was tested").phi)
}

/// RUNG 118: a measured chart for drawing, at the speeds [`map_lines`] draws and no faster than tested: each line from its stall end to
/// its last reading, and the stall ends joined.
fn measured_lines(m: &TwoSpoolMapCore, c: &MeasuredChart, fan: bool, alpha: f64) -> Json {
    let at = |beta: f64, n: f64| {
        let p = c.at(beta, n).expect("a speed tested");
        let pi = if !fan {
            m.pi_c_of(1.0 + (m.tau_hpc_d - 1.0) * p.rise(), m.base.eta_hpc + p.deta, m.tt25_d)
        } else if m.base.fan.is_some() {
            m.pi_fan_of(1.0 + (m.tau_fan_d - 1.0) * p.rise(), -p.deta, alpha, m.tt2_d)
        } else {
            m.pi_c_of(1.0 + (m.tau_lpc_d - 1.0) * p.rise(), m.base.eta_lpc + p.deta, m.tt2_d)
        };
        Json::List(vec![Json::Float(p.m()), Json::Float(pi)])
    };
    let speeds = [0.5, 0.6, 0.7, 0.8, 0.9, 1.0];
    let lines = speeds.iter().map(|&n| jobj! { "n" => n, "points" => Json::List((0..=24).map(|i| at(i as f64 / 24.0, n)).collect()) }).collect();
    jobj! { "speed_lines" => Json::List(lines), "stall_line" => Json::List((0..=20).map(|i| at(0.0, 0.5 + 0.025 * i as f64)).collect()) }
}

/// A chart's pressure ratio at `(n, φ)` for drawing, `None` where its speed line does no work (`ψ(φ) ≤ 0`).
fn chart_pi(m: &TwoSpoolMapCore, fan: bool, n: f64, phi: f64, alpha: f64) -> Option<f64> {
    let cmap = if fan { m.map_lp() } else { m.map_hp() };
    if !(cmap.psi(phi) > 0.0) {
        return None;
    }
    let pi = if !fan {
        m.pi_c_spool(&cmap, m.tau_hpc_d, m.base.eta_hpc, n, phi, m.tt25_d)
    } else if m.base.fan.is_some() {
        m.pi_fan_at(n, phi, alpha, m.tt2_d)
    } else {
        m.pi_c_spool(&cmap, m.tau_lpc_d, m.base.eta_lpc, n, phi, m.tt2_d)
    };
    Some(pi).filter(|x| x.is_finite())
}

/// Both charts for drawing: speed lines `(n, [(m, π)])` and the stall line `[(m, π)]` of each, read through the same
/// chart arithmetic the operating point and its margins use, at the design inlet of each compressor (the fan's at the
/// design bypass ratio).
pub fn map_lines(s: &FlySettings) -> Json {
    map_lines_of(&build(s).unwrap_or_else(|DoesNotRun(m)| panic!("{m}")).ft)
}

/// [`map_lines`] of an engine already frozen.
pub(crate) fn map_lines_of(ft: &FlownTurbofan) -> Json {
    let m = ft.map_core().expect("two shafts");
    let alpha_d = ft.components.alpha;
    let chart = |fan: bool| {
        let map = if fan { m.map_lp() } else { m.map_hp() };
        if let Some(c) = map.measured { return measured_lines(m, c, fan, alpha_d); }
        let phi_s = map.phi_surge;
        let (mut speed, mut stall) = (Vec::new(), Vec::new());
        for k in 0..=7 {
            let n = 0.5 + 0.1 * k as f64;
            let mut line = Vec::new();
            for i in 0..=24 {
                let phi = 0.4 + 1.0 * i as f64 / 24.0;
                if let Some(pc) = chart_pi(m, fan, n, phi, alpha_d) {
                    line.push(Json::List(vec![Json::Float(phi * n), Json::Float(pc)]));
                }
            }
            speed.push(jobj! { "n" => n, "points" => Json::List(line) });
            if let Some(pc) = chart_pi(m, fan, n, phi_s, alpha_d) {
                stall.push(Json::List(vec![Json::Float(phi_s * n), Json::Float(pc)]));
            }
        }
        jobj! { "speed_lines" => Json::List(speed), "stall_line" => Json::List(stall) }
    };
    jobj! { "fan" => chart(true), "hp" => chart(false) }
}
