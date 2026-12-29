//! RUNG 115 on the page — the *Design* view with one exhaust (`crate::mixer`). The *Engine* view draws the same run.
//!
//! A switch on the design's settings (`Settings::mixed`), read only with a bypass stream: off is rung 109's two nozzles,
//! untouched. The engine may be charged for its cooling air (rung 112) and may light an afterburner behind the mixer
//! (rung 102), which with two nozzles it cannot.
//!
//! The fan ratios at which two streams can meet are a narrow window, so a design outside it is refused WITH the window in
//! the words, and `mixer_fan` answers it as numbers for the page's button.
//!
//! The reply keeps slice 1's keys (one jet: thrust and fuel over ALL the air) and adds `mixer`: the meeting, the matched and
//! the best fan, the same engine with two nozzles, and the fuel-versus-bypass chart. On a cooled engine the last three are a
//! search over whole engines each, so they are left `pending` and asked for one bypass ratio at a time (`cooled_fan_point`).

use crate::afterburner::{AbMode, AbResult};
use crate::charged_two_shaft::try_two_shaft_mixed;
use crate::engine::EngineResult;
use crate::gas::{Abort, Gas};
use crate::jobj;
use crate::mixer::{best_mixed, best_mixed_pi_f, matched_pi_f, try_mixed, BestMixed, MixedRun, Mixer, PUSHED_BACK};
use crate::sandbox::{self, ab_words, cold_entropy, explain, fan_chart, finite, lit_throat_ratio, or_null, ts_afterburner_leg,
                     ts_curves_on, ts_points_on, AbOutcome, DoesNotRun, FanChartPoint, GasModel, NozzleMode, Outcome, Settings};
use crate::sandbox_cooled_design::DesignCooled;
use crate::turbofan::{best_pi_f, build_turbofan, BestFan, Fan};
use crate::visuals::Json;

/// What the Design view shows beside a mixed exhaust.
pub struct MixedOutcome {
    pub run: MixedRun,
    pub matched: Option<f64>,
    pub best: Option<BestMixed>,
    /// The same engine and fan with two nozzles, `(thrust, N; TSFC)`, where it runs; and the best fan for two nozzles.
    pub separate: Option<(f64, f64)>,
    pub separate_best: Option<BestFan>,
    /// Rung 109's chart, and at each bypass ratio the mixed exhaust's best. Empty: still to be asked for (cooled).
    pub chart: Vec<(FanChartPoint, Option<BestMixed>)>,
    pub ts_bypass: Vec<(&'static str, f64, f64)>,
}

/// The knobs' ranges, in words.
pub fn precheck(s: &Settings) -> Result<(), DoesNotRun> {
    if s.mixer().is_none() { return Ok(()) }
    let no = |m: &str| Err(DoesNotRun(m.to_string()));
    if !(0.1..=0.8).contains(&s.mix_mach) {
        return no("The core's Mach number at the mixer must be between 0.1 and 0.8: slower needs a huge pipe, and faster \
                   leaves the mixed gas no room below the speed of sound.");
    }
    if ![s.pi_bd, s.pi_mf].iter().all(|v| (0.85..=1.0).contains(v)) {
        return no("The bypass duct's and the mixer's pressure ratios must be between 0.85 and 1: they can only lose pressure, \
                   and real ones lose about a percent each.");
    }
    if s.pi_f <= 1.0 {
        return no("A bypass stream needs a fan pressure rise: with a fan pressure ratio of 1 nothing drives air around the \
                   core. Set the fan pressure ratio above 1, or the bypass ratio to 0.");
    }
    Ok(())
}

/// What the off-design views say to a mixed exhaust.
pub const DESIGN_ONLY: &str = "A mixed exhaust is built for the design point only: off design the two streams must still meet at \
    one pressure, which ties the fan to the turbine in a way the flying engine does not solve yet. Set the exhaust back to two \
    nozzles on the Design view to fly it.";

/// The matched fan and the best one, on the engine `s` describes (cooled or not) at bypass ratio `alpha`.
pub fn search(s: &Settings, alpha: f64) -> Result<(Option<f64>, Option<BestMixed>), DoesNotRun> {
    let mx = s.mixer().expect("a mixed exhaust");
    let fan = |pi_f: f64| Fan { alpha, pi_f, ..s.fan() };
    if !s.cooling {
        let tf = build_turbofan(s.gas.gas(), s.pi_c, s.tt4, s.p0, s.losses(), s.fan());
        return Ok(best_mixed(&tf, &tf.core_to_4(&s.flight(), s.mdot), fan(s.pi_f), &mx));
    }
    let (ch, gas, fl) = (s.charge()?, s.gas.gas(), s.flight());
    let at = |pi_f: f64| try_two_shaft_mixed(&gas, s.pi_c, s.tt4, s.losses(), fan(pi_f), &ch, &fl, s.mdot, &mx);
    let matched = matched_pi_f(|x| match at(x) {
        Ok(d) => d.mixed.map(|m| m.pressure_ratio()),
        Err(e) => (e.0 == PUSHED_BACK).then_some(0.5),     // too weak a fan: the match lies above
    });
    Ok((matched, best_mixed_pi_f(|x| at(x).map(|d| d.performance().tsfc), matched)))
}

/// A refusal of the mixer in words, with the fan ratios that would run.
pub fn words(s: &Settings, e: Abort) -> DoesNotRun {
    if !crate::mixer::is_refusal(&e) {
        return DoesNotRun(if e.0.starts_with("The ") || e.0.starts_with("A ") { e.0 }
                          else { format!("{} Model message: {}", explain(&e.0), e.0) });
    }
    let hint = match search(s, s.alpha) {
        Ok((m, Some(b))) => format!(" At this bypass ratio it runs with a fan pressure ratio from {:.2} to {:.2}{}.", b.window.0, b.window.1,
                                    m.map_or(String::new(), |m| format!("; the two streams match at {m:.3}"))),
        _ => " At this bypass ratio no fan pressure ratio up to 4 brings the two streams together: raise the bypass ratio.".into(),
    };
    DoesNotRun(e.0 + &hint)
}

/// The uncooled engine, and the core's gas.
pub fn run_with_gas(s: &Settings, mx: &Mixer) -> Result<(Outcome, Gas), DoesNotRun> {
    let tf = build_turbofan(s.gas.gas(), s.pi_c, s.tt4, s.p0, s.losses(), s.fan());
    let core = tf.core_to_4(&s.flight(), s.mdot);
    let run = try_mixed(&tf, &core, s.fan(), mx).map_err(|e| words(s, e))?;
    let (matched, best) = best_mixed(&tf, &core, s.fan(), mx);
    let chart = fan_chart(&tf, &core, s).into_iter().map(|p| {
        let b = if p.alpha > 0.0 { best_mixed(&tf, &core, Fan { alpha: p.alpha, ..s.fan() }, mx).1 } else { None };
        (p, b)
    }).collect();
    let separate = tf.try_finish(&core, s.fan()).ok().map(|r| (r.thrust_per_core() * s.mdot, r.core.performance.tsfc));
    let m = MixedOutcome { run, matched, best, separate, separate_best: best_pi_f(&tf, &core, s.fan()), chart, ts_bypass: vec![] };
    Ok((finish(s, &tf.engine.gas, m, None)?, tf.engine.gas))
}

/// The page's outcome of a mixed run: the afterburner if lit, and the T–s diagram, whose last stations run on the MIXED gas.
pub fn finish(s: &Settings, gas: &Gas, mut m: MixedOutcome, cooled: Option<DesignCooled>) -> Result<Outcome, DoesNotRun> {
    let fl = s.flight();
    let mut result = m.run.result.core.clone();
    let mut ab = None;
    if s.afterburner {
        let none = result.clone();
        let lit = m.run.try_afterburn(&s.ab(), AbMode::Lit).map_err(|e| DoesNotRun(ab_words(e.0)))?;
        let dry = m.run.try_afterburn(&s.ab(), AbMode::Unlit).ok();
        let through = |l: &crate::mixer::LitMixed| {
            let mut stations: Vec<_> = none.stations.iter().copied().filter(|(n, _)| *n != "9").collect();
            stations.extend([("7", l.s7), ("9", l.exit.state)]);
            AbResult { stations, performance: l.performance, v0: none.v0, v9: l.exit.v9, m9: l.exit.m9, t9: l.exit.t9, p9: l.exit.p9,
                       detail: l.detail }
        };
        let (l, dry) = (through(&lit), dry.as_ref().map(through));
        let a8_ratio = lit_throat_ratio(&m.run.gas, s, none.station("6A"), &lit.s7);
        result = EngineResult { stations: l.stations, performance: l.performance, v0: l.v0, v9: l.v9, m9: l.m9, t9: l.t9, p9: l.p9 };
        ab = Some((lit.detail, dry, none, a8_ratio));
    }
    let jet = &m.run.gas;
    let ts = ts_points_on(gas, jet, &result, &fl);
    let curves = ts_curves_on(gas, jet, &result, &ts);
    let ab = ab.map(|(detail, dry, none, a8_ratio)| AbOutcome { detail, dry, none, a8_ratio, curve: ts_afterburner_leg(jet, &result, &ts) });
    let s16 = m.run.detail.s16;
    m.ts_bypass = [("13", m.run.s13), ("16", s16)].map(|(l, q)| (l, cold_entropy(gas, &fl, q.tt, q.pt), q.tt)).to_vec();
    let o = Outcome { settings: *s, result, ts, curves, ab, fan: None, cooled, mixed: Some(m) };
    // CONSERVATION: the fuel the score charged is the fuel the one jet carries.
    let (burnt, p) = (o.result.station("9").far, &o.result.performance);
    assert!((burnt - p.specific_thrust * p.tsfc).abs() <= 1e-9 * burnt, "rung-115: the jet's fuel is not the fuel scored");
    Ok(o)
}

pub fn best_json(b: &Option<BestMixed>, fuel: f64) -> Json {
    match b {
        None => Json::Null,
        // Thrust per kg of CORE air is the core's fuel over the fuel per thrust.
        Some(b) => jobj! { "pi_f" => b.pi_f, "tsfc" => or_null(b.tsfc), "st_core" => or_null(fuel / b.tsfc), "lo" => b.window.0,
                           "hi" => b.window.1, "at_top" => Json::Int(b.at_top as i64) },
    }
}

/// The reply's `mixer` object.
pub fn json(o: &Outcome, m: &MixedOutcome) -> Result<Json, DoesNotRun> {
    let (d, s) = (&m.run.detail, &o.settings);
    let mut chart = Vec::new();
    // The main burner's fuel, per kg of core air.
    let fuel = d.s6a.far * (1.0 + s.alpha);
    for (c, b) in &m.chart {
        let Json::Obj(mut kv) = sandbox::chart_point_json(c)? else { unreachable!() };
        kv.push(("mixed".into(), best_json(b, fuel)));
        chart.push(Json::Obj(kv));
    }
    let ts = m.ts_bypass.iter().map(|&(l, e, t)| Ok(jobj! { "label" => l, "s" => finite(e, "entropy")?, "T" => finite(t, "temperature")? }))
        .collect::<Result<Vec<_>, DoesNotRun>>()?;
    let n = |x: f64, what: &str| finite(x, what);
    Ok(jobj! {
        "alpha" => s.alpha, "mdot_bypass" => s.alpha * s.mdot, "mdot_total" => o.air(),
        "Tt13" => n(m.run.s13.tt, "temperature")?, "pt13" => n(m.run.s13.pt, "pressure")?, "pt16" => n(d.s16.pt, "pressure")?,
        "pressure_ratio" => n(m.run.pressure_ratio(), "pressure ratio")?, "p_meet" => n(d.p_meet, "pressure")?,
        "M6" => d.m_core, "M16" => n(d.m_bypass, "Mach number")?, "M6A" => n(d.m_mixed, "Mach number")?,
        "area_ratio" => n(d.area_ratio, "area ratio")?, "pi_mix" => n(d.pi_mix, "pressure ratio")?,
        "thrust_per_core" => o.result.performance.specific_thrust * (1.0 + s.alpha),
        "matched" => m.matched.map_or(Json::Null, Json::Float), "best" => best_json(&m.best, fuel),
        "separate" => m.separate.map_or(Json::Null, |(f, t)| jobj! { "thrust" => or_null(f), "tsfc" => or_null(t) }),
        "separate_best" => m.separate_best.as_ref().map_or(Json::Null, |b| jobj! { "pi_f" => b.pi_f, "tsfc" => b.tsfc,
            "at_top" => Json::Int(b.at_top as i64), "at_wall" => Json::Int(b.at_wall as i64) }),
        "chart" => Json::List(chart), "ts" => Json::List(ts),
    })
}

/// `mixer_fan` (`"settings"`: the design): the matched fan, the best one and the window that runs — whether or not the
/// design's own fan ratio does.
pub fn call_op(op: &str, req: &Json) -> Option<Json> {
    if op != "mixer_fan" { return None }
    let refusal = |m: &str| jobj! { "ok" => Json::Int(0), "reason" => m };
    let empty = Json::Obj(Vec::new());
    let s = match Settings::from_json(req.get("settings").unwrap_or(&empty)) { Ok(s) => s, Err(e) => return Some(refusal(&e)) };
    if s.mixer().is_none() { return Some(refusal("There is no mixer: the exhaust is not mixed, or no air goes around the core.")) }
    Some(match sandbox::precheck(&s).and_then(|_| search(&s, s.alpha)) {
        Err(DoesNotRun(m)) => refusal(&m),
        Ok((_, None)) => refusal("At this bypass ratio no fan pressure ratio up to 4 brings the two streams together. Raise the bypass ratio."),
        Ok((matched, Some(b))) => jobj! { "ok" => Json::Int(1), "matched" => matched.map_or(Json::Null, Json::Float), "best" => b.pi_f,
                                          "lo" => b.window.0, "hi" => b.window.1 },
    })
}

/// The browser check's requests, appended LAST: a mixed exhaust on every gas, cooled and not; each nozzle; lit; standing; a
/// chart point; the fan's button; the drawing; each refusal in words, and *Fly it*'s.
pub fn check_requests() -> Vec<String> {
    let d = Settings { alpha: 2.0, pi_f: 2.25, mixed: true, ..Settings::defaults() };
    let ask = |op: &str, s: Settings| jobj! { "op" => op, "settings" => s.to_json() }.dump_compact();
    let tp = Settings { gas: GasModel::ThermallyPerfect, ..d };
    let mut out: Vec<String> = GasModel::ALL.iter()
        .flat_map(|&gas| [ask("run", Settings { gas, ..d }), ask("run", Settings { gas, cooling: true, ..d })]).collect();
    out.extend([
        Settings { nozzle: NozzleMode::Convergent, ..tp }, Settings { nozzle: NozzleMode::ExitPressure, p_exit: 0.9 * d.p0, ..tp },
        Settings { m0: 0.0, pi_f: 2.65, ..tp }, Settings { mix_mach: 0.6, pi_bd: 0.97, pi_mf: 0.98, ..tp },
        Settings { afterburner: true, ..d }, Settings { afterburner: true, ..tp }, Settings { afterburner: true, cooling: true, ..d },
        Settings { alpha: 0.0, ..tp },                                                                           // nothing to mix
        Settings { pi_f: 1.6, ..tp }, Settings { pi_f: 3.6, ..tp }, Settings { mix_mach: 0.9, ..tp }, Settings { pi_bd: 0.5, ..tp },
        Settings { alpha: 0.1, tt4: 1800.0, ..tp },                                                              // no fan can
    ].map(|s| ask("run", s)));
    out.extend([ask("mixer_fan", Settings { pi_f: 1.6, ..d }), ask("mixer_fan", Settings { pi_f: 1.6, cooling: true, ..tp }),
                ask("cutaway", d), ask("cutaway", Settings { cooling: true, afterburner: true, ..tp })]);
    out.push(jobj! { "op" => "cooled_fan_point", "settings" => Settings { cooling: true, ..tp }.to_json(), "alpha" => 4.0 }.dump_compact());
    out.push(jobj! { "op" => "cutaway", "settings" => d.to_json(), "ideal" => Json::Int(1) }.dump_compact());
    out.push(jobj! { "op" => "fly", "fly" => sandbox::FlySettings { design: d, ..sandbox::FlySettings::defaults() }.to_json() }.dump_compact());
    out
}
