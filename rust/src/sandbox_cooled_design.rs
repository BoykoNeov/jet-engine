//! RUNG 112 on the page — the *Design* view with the turbine's cooling air charged (anchor
//! `docs/plans/rung112-anchor-cooling-charged.md` § 14). The *Engine* view draws the same run (`sandbox_cutaway`).
//!
//! A switch on the design's settings (`Settings::cooling`): off is slice 1's engine, untouched. On, every row of the
//! turbine takes the air its metal needs and the engine pays for it. Which engine follows the design, by the rule *Fly
//! it* uses ([`Settings::two_shafts`]), so *Fly it* at the design point returns to what this view shows:
//!
//! * one shaft — [`crate::charged_cooling`];
//! * a bypass stream or a fan ratio above 1 — [`crate::charged_two_shaft`] (one HP turbine stage, the rest LP).
//!
//! A lit afterburner continues either from the turbine's exit; with a bypass stream it is refused, as uncooled.
//!
//! # Why the numbers are honest
//!
//! The reply's thrust and fuel are per kg of the air the COMPRESSOR takes in: every stream is back in the gas before the
//! nozzle, so station 9's fuel-air ratio is fuel over all that air (asserted against `TSFC·F` below). Station 4's is not:
//! the cooling air skipped the burner.
//!
//! # The fan chart
//!
//! Each of its points is a cooled design of its own and the best fan ratio a search over dozens, seconds in all on the
//! equilibrium gas. The reply leaves them out (`pending`) and the page asks for one bypass ratio at a time
//! (`cooled_fan_point`). Never the uncooled chart beside a cooled engine.

use crate::afterburner::{AbMode, AbResult};
use crate::charged_cooling::{try_charged_design, Charge, ChargedDesign, LitDesign, Path, RowReading};
use crate::charged_two_shaft::{try_two_shaft_design, try_two_shaft_mixed, TwoShaftDesign};
use crate::sandbox_mixed::{finish, MixedOutcome};
use crate::engine::EngineResult;
use crate::gas::{Abort, FlowState, Gas};
use crate::jobj;
use crate::sandbox::{self, ab_words, cold_entropy, explain, finite, hot_entropy, lit_throat_ratio, or_null, ts_afterburner_leg,
                     ts_curves, ts_fan_points, ts_points, AbOutcome, DoesNotRun, FanOutcome, GasModel, NozzleMode, Outcome,
                     Settings, FAN_CHART_MAX};
use crate::sandbox_cooled_fly::row_list;
use crate::turbofan::{search_best_pi_f, Fan};
use crate::visuals::Json;

/// What the charge did to a design.
pub struct DesignCooled {
    pub rows: Vec<RowReading>,
    pub total: f64,
    /// Stages on each turbine and each compressor, front to back in the gas's order: one entry on one shaft; HP then LP
    /// turbine and LP then HP compressor on two. `None`: rung 85 cannot size a compressor.
    pub turbine: Vec<usize>,
    pub compressor: Option<Vec<usize>>,
    /// Two shafts: the air between the two compressors (station 25; a design that needs no air reports no such station).
    pub s25: Option<FlowState>,
    /// Turbine blade speed on each shaft, m/s, in `turbine`'s order.
    pub blade_speed: Vec<f64>,
    /// The same design without the charge — `(thrust, N; TSFC)` — where it runs.
    pub uncooled: Option<(f64, f64)>,
}

enum Charged { One(Box<ChargedDesign>), Two(Box<TwoShaftDesign>) }

/// A refusal of the cooled design, in words: its own sentences, rung 109's, or slice 1's words beside the message.
fn words(e: Abort) -> DoesNotRun {
    if e.0.starts_with("rung-112: ") { return crate::sandbox_cooled_fly::words(e) }
    if e.0.starts_with("The ") || e.0.starts_with("A ") { return DoesNotRun(e.0) }
    DoesNotRun(format!("{} Model message: {}", explain(&e.0), e.0))
}

fn try_design(s: &Settings, fan: Fan, ch: &Charge) -> Result<Charged, Abort> {
    let (gas, fl) = (s.gas.gas(), s.flight());
    Ok(if fan.alpha > 0.0 || fan.pi_f > 1.0 {
        Charged::Two(Box::new(match (Settings { alpha: fan.alpha, ..*s }).mixer() {
            None => try_two_shaft_design(&gas, s.pi_c, s.tt4, s.losses(), fan, ch, &fl, s.mdot)?,
            Some(mx) => try_two_shaft_mixed(&gas, s.pi_c, s.tt4, s.losses(), fan, ch, &fl, s.mdot, &mx)?,
        }))
    } else {
        Charged::One(Box::new(try_charged_design(&gas, s.pi_c, s.tt4, s.losses(), ch, &fl, s.mdot)?))
    })
}

impl Charged {
    fn path(&self) -> Path { match self { Charged::One(d) => d.path, Charged::Two(d) => d.path } }

    fn result(&self) -> EngineResult {
        match self {
            Charged::One(d) => EngineResult { stations: d.stations.clone(), performance: d.performance, v0: d.v0, v9: d.v9,
                                              m9: d.m9, t9: d.t9, p9: d.p9 },
            Charged::Two(d) => d.result.core.clone(),
        }
    }

    fn try_afterburn(&self, s: &Settings, mode: AbMode) -> Result<LitDesign, Abort> {
        match self { Charged::One(d) => d.try_afterburn(&s.ab(), mode), Charged::Two(d) => d.try_afterburn(&s.ab(), mode) }
    }

    fn gas(&self) -> &Gas { match self { Charged::One(d) => &d.gas, Charged::Two(d) => &d.gas } }

    /// Moved, never cloned: a clone of the equilibrium gas has no mixture frozen.
    fn into_gas(self) -> Gas { match self { Charged::One(d) => d.gas, Charged::Two(d) => d.gas } }

    fn cooled(&self, stages: usize, uncooled: Option<&Outcome>) -> DesignCooled {
        let uncooled = uncooled.map(|o| (thrust(o), o.result.performance.tsfc));
        match self {
            Charged::One(d) => DesignCooled {
                rows: d.rows.clone(), total: d.total_share, turbine: vec![stages], blade_speed: vec![d.blade_speed],
                compressor: d.compressor.as_ref().map(|c| vec![c.len()]), s25: None, uncooled,
            },
            Charged::Two(d) => DesignCooled {
                rows: d.rows.clone(), total: d.total_share, turbine: vec![1, stages - 1],
                blade_speed: vec![d.hp.blade_speed, d.lp.blade_speed],
                compressor: d.compressor_stages().ok().map(|(l, h)| vec![l, h]), s25: Some(d.s25), uncooled,
            },
        }
    }
}

/// Thrust of a run, N (rung 109: per core air with a fan, as `sandbox::outcome_json` reads it).
fn thrust(o: &Outcome) -> f64 {
    match &o.fan {
        None => o.result.performance.specific_thrust * o.air(),
        Some(f) => f.result.thrust_per_core() * o.settings.mdot,
    }
}

/// [`ts_points`] with the stations the cooling makes visible — 25 between the compressors, 41 after the first vane's air,
/// 45 between the turbines — each on its OWN mixture, in the gas's order.
fn points(gas: &Gas, r: &EngineResult, s: &Settings) -> Vec<(&'static str, f64, f64)> {
    with_cooled_stations(gas, r, s, ts_points(gas, r, &s.flight()))
}

fn with_cooled_stations(gas: &Gas, r: &EngineResult, s: &Settings, mut pts: Vec<(&'static str, f64, f64)>) -> Vec<(&'static str, f64, f64)> {
    let fl = s.flight();
    for (label, before) in [("25", "3"), ("41", "5"), ("45", "5")] {
        let Some((l, q)) = r.stations.iter().find(|(l, _)| *l == label) else { continue };
        let e = if label == "25" { cold_entropy(gas, &fl, q.tt, q.pt) } else { hot_entropy(gas, &fl, q.tt, q.pt, q.far) };
        let at = pts.iter().position(|p| p.0 == before).expect("a run reaches its turbine");
        pts.insert(at, (l, e, q.tt));
    }
    pts
}

/// What the *Burner* view reads of the cooled engine (anchor § 20), all of it behind the burner.
pub struct Exhaust {
    /// The turbine's air over the compressor's.
    pub total: f64,
    pub path: Path,
    /// Station 5's mixture: the fuel over all the compressor's air, and the last mixer it was frozen in.
    pub mixed_at: FlowState,
    /// The core nozzle: its total state and the pressure in its exit plane.
    pub s9: FlowState,
    pub p9: f64,
}

/// `design`'s cooled engine on the equilibrium gas, before any afterburner. One design run: no free-cooled twin, no chart.
pub fn exhaust(design: &Settings) -> Result<Exhaust, DoesNotRun> {
    let s = Settings { gas: GasModel::Equilibrium, cooling: true, afterburner: false, mixed: false, ..*design };
    sandbox::precheck(&s)?;
    let d = try_design(&s, s.fan(), &s.charge()?).map_err(words)?;
    let (total, mixed_at) = match &d {
        Charged::One(d) => (d.total_share, *d.mixed_at()),
        Charged::Two(d) => (d.total_share, *d.mixed_at()),
    };
    let r = d.result();
    Ok(Exhaust { total, path: d.path(), mixed_at, s9: *r.station("9"), p9: r.p9 })
}

/// `s` with its cooling air charged ([`sandbox::run_with_gas`], after its checks), and the gas the run ended on.
pub fn run_with_gas(s: &Settings) -> Result<(Outcome, Gas), DoesNotRun> {
    let ch = s.charge()?;
    let d = try_design(s, s.fan(), &ch).map_err(|e| if crate::mixer::is_refusal(&e) && s.mixer().is_some() { crate::sandbox_mixed::words(s, e) } else { words(e) })?;
    let plain = sandbox::run_with_gas(&Settings { cooling: false, ..*s });
    // No row needs air: the engine IS the one without the charge.
    if d.path() == Path::Uncooled {
        let (mut o, gas) = plain?;
        o.settings = *s;
        o.cooled = Some(d.cooled(ch.stages, Some(&o)));
        return Ok((o, gas));
    }
    let cooled = d.cooled(ch.stages, plain.as_ref().ok().map(|p| &p.0));
    if s.mixer().is_some() {
        let Charged::Two(d) = d else { unreachable!("a bypass stream is on two shafts") };
        let run = d.mixed.expect("a mixed exhaust");
        let twin = try_design(&Settings { mixed: false, ..*s }, s.fan(), &ch).ok();
        let separate = twin.and_then(|t| match t {
            Charged::Two(t) => Some((t.result.thrust_per_core() * s.mdot, t.performance().tsfc)), Charged::One(_) => None });
        let m = MixedOutcome { run, matched: None, best: None, separate, separate_best: None, chart: vec![], ts_bypass: vec![] };
        let mut o = finish(s, &d.gas, m, Some(cooled))?;
        o.ts = with_cooled_stations(&d.gas, &o.result, s, o.ts);
        return Ok((o, d.gas));
    }
    let fl = s.flight();
    let (mut result, gas) = (d.result(), d.gas());
    let mut ab = None;
    if s.afterburner {
        let none = result;
        let (lit, dry) = (d.try_afterburn(s, AbMode::Lit).map_err(|e| DoesNotRun(ab_words(e.0)))?, d.try_afterburn(s, AbMode::Unlit).ok());
        let through = |l: &LitDesign| {
            let mut stations: Vec<_> = none.stations.iter().copied().filter(|(n, _)| *n != "9").collect();
            stations.extend([("7", l.s7), ("9", l.exit.state)]);
            AbResult { stations, performance: l.performance, v0: none.v0, v9: l.v9, m9: l.exit.m9, t9: l.exit.t9, p9: l.exit.p9,
                       detail: l.detail }
        };
        let (l, dry) = (through(&lit), dry.as_ref().map(through));
        let a8_ratio = lit_throat_ratio(gas, s, none.station("5"), &lit.s7);
        result = EngineResult { stations: l.stations, performance: l.performance, v0: l.v0, v9: l.v9, m9: l.m9, t9: l.t9, p9: l.p9 };
        ab = Some((lit.detail, dry, none, a8_ratio));
    }
    let ts = points(gas, &result, s);
    let curves = ts_curves(gas, &result, &ts);
    let ab = ab.map(|(detail, dry, none, a8_ratio)| AbOutcome {
        detail, dry, none, a8_ratio, curve: ts_afterburner_leg(gas, &result, &ts) });
    let fan = match &d {
        Charged::Two(t) if s.alpha > 0.0 => Some(FanOutcome {
            result: t.result.clone(), best: None, chart: Vec::new(), ts_fan: ts_fan_points(gas, &t.result, &fl) }),
        _ => None,
    };
    let o = Outcome { settings: *s, result, ts, curves, ab, fan, cooled: Some(cooled), mixed: None };
    // CONSERVATION: the fuel the score charged is the fuel the jet carries, over all the air the compressor took in.
    let (burnt, scored) = (o.result.station("9").far * s.mdot, thrust(&o) * o.result.performance.tsfc);
    assert!((burnt - scored).abs() <= 1e-9 * burnt, "rung-112: the jet carries {burnt} kg/s of fuel, the score charged {scored}");
    Ok((o, d.into_gas()))
}

/// The reply's `cooling` object on the Design and Engine views.
pub fn json(o: &Outcome, c: &DesignCooled) -> Result<Json, DoesNotRun> {
    let ints = |v: &[usize]| Json::List(v.iter().map(|&k| Json::Int(k as i64)).collect());
    let speeds = c.blade_speed.iter().map(|&u| finite(u, "blade speed").map(Json::Float)).collect::<Result<_, _>>()?;
    Ok(jobj! {
        "total" => finite(c.total, "air share")?, "stages" => Json::Int(c.turbine.iter().sum::<usize>() as i64),
        "turbine" => ints(&c.turbine), "compressor" => c.compressor.as_deref().map_or(Json::Null, ints),
        "blade_speed" => Json::List(speeds),
        "uncooled" => match c.uncooled { None => Json::Null, Some((f, t)) => jobj! { "thrust" => or_null(f), "tsfc" => or_null(t) } },
        // The fan's best ratio and its chart are still to be asked for, one bypass ratio at a time.
        "fan_pending" => Json::Int((o.fan.as_ref().is_some_and(|f| f.chart.is_empty()) || o.mixed.as_ref().is_some_and(|m| m.chart.is_empty())) as i64),
        "fan_max" => Json::Int(FAN_CHART_MAX as i64),
        "rows" => row_list(&c.rows, &vec![false; c.rows.len()])?,
    })
}

/// One bypass ratio of the fuel-versus-bypass chart, charged: at the design's fan ratio, and at the ratio that burns least.
/// At bypass 0 there is no fan jet to choose a ratio for: only the engine this view shows there.
pub fn fan_point(s: &Settings, alpha: f64) -> Result<Json, DoesNotRun> {
    sandbox::precheck(&Settings { alpha, ..*s })?;
    let ch = s.charge()?;
    // Rung 115: the two nozzles first, then the mixed exhaust's own best beside them.
    let (mixer, s) = (s.mixer().is_some(), &Settings { mixed: false, ..*s });
    let at = |pi_f: f64| -> Result<(f64, f64), Abort> {
        Ok(match try_design(s, Fan { alpha, pi_f, ..s.fan() }, &ch)? {
            Charged::One(d) => (d.performance.tsfc, d.performance.specific_thrust),
            Charged::Two(d) => (d.performance().tsfc, d.result.thrust_per_core()),
        })
    };
    let point = |(t, st): (f64, f64)| jobj! { "tsfc" => or_null(t), "st_core" => or_null(st) };
    let best = if alpha > 0.0 { search_best_pi_f(|pf| at(pf).map(|q| q.0)) } else { None };
    let best = match best.and_then(|b| at(b.pi_f).ok().map(|q| (b, q))) {
        None => Json::Null,
        Some((b, (t, st))) => jobj! { "pi_f" => b.pi_f, "tsfc" => or_null(t), "st_core" => or_null(st),
                                      "at_top" => Json::Int(b.at_top as i64), "at_wall" => Json::Int(b.at_wall as i64) },
    };
    let mut j = jobj! { "ok" => Json::Int(1), "alpha" => alpha, "current" => at(s.pi_f).map_or(Json::Null, point), "best" => best };
    if let (true, Json::Obj(kv)) = (mixer && alpha > 0.0, &mut j) {
        let m = Settings { mixed: true, alpha, ..*s };
        let (matched, best) = crate::sandbox_mixed::search(&m, alpha)?;
        // The fuel burnt, per kg of core air, does not hang on the exhaust: off either run.
        let fuel = best.and_then(|b| try_design(&m, Fan { alpha, pi_f: b.pi_f, ..s.fan() }, &ch).ok())
            .map_or(f64::NAN, |d| d.result().station("9").far * (1.0 + alpha));
        kv.push(("mixed".into(), crate::sandbox_mixed::best_json(&best, fuel)));
        kv.push(("matched".into(), matched.map_or(Json::Null, Json::Float)));
    }
    Ok(j)
}

/// `cooled_fan_point` (`"settings"`: the design; `"alpha"`: the bypass ratio) → [`fan_point`], or a refusal.
pub fn call_op(op: &str, req: &Json) -> Option<Json> {
    if op != "cooled_fan_point" {
        return None;
    }
    let refusal = |m: &str| jobj! { "ok" => Json::Int(0), "reason" => m };
    let empty = Json::Obj(Vec::new());
    let s = match Settings::from_json(req.get("settings").unwrap_or(&empty)) { Ok(s) => s, Err(e) => return Some(refusal(&e)) };
    let alpha = match req.get("alpha") { Some(Json::Float(x)) => *x, Some(Json::Int(n)) => *n as f64, _ => s.alpha };
    Some(fan_point(&s, alpha).unwrap_or_else(|DoesNotRun(m)| refusal(&m)))
}

/// The browser check's cooled Design requests, appended last in `sandbox::check_requests`: one shaft, the opening two and a
/// turbofan on every gas; the afterburner lit on one shaft and two; the knobs off their defaults; standing still; a
/// convergent nozzle; a design too cool to need air; two chart points; and each refusal in words.
pub fn check_requests() -> Vec<String> {
    let two = Settings { cooling: true, ..Settings::defaults() };
    let one = Settings { pi_f: 1.0, ..two };
    let fan = Settings { alpha: 6.0, ..two };
    let ask = |s: Settings| jobj! { "op" => "run", "settings" => s.to_json() }.dump_compact();
    let mut out = Vec::new();
    for gas in GasModel::ALL {
        out.extend([one, two, fan].map(|s| ask(Settings { gas, ..s })));
    }
    out.extend([
        Settings { afterburner: true, ..one }, Settings { afterburner: true, ..two },
        Settings { cool_stages: 4.0, cool_loading: 1.5, cool_pre_swirl: 1.0, ..one },
        Settings { cool_stages: 2.0, cool_pre_swirl: 0.0, gas: GasModel::Reacting, ..two },
        Settings { m0: 0.0, nozzle: NozzleMode::Convergent, ..two },
        Settings { tt4: 950.0, ..two }, Settings { tt4: 950.0, ..one },                                      // no row needs air
        Settings { afterburner: true, ..fan }, Settings { cool_stages: 1.0, ..two }, Settings { pi_f: 1.0, ..fan },  // refused
        Settings { cool_stages: 9.0, ..one }, Settings { tt4: 2600.0, m0: 2.0, gas: GasModel::Perfect, ..one },
    ].map(ask));
    for alpha in [0.0, 6.0] {
        out.push(jobj! { "op" => "cooled_fan_point", "settings" => Settings { gas: GasModel::Perfect, ..fan }.to_json(),
                         "alpha" => alpha }.dump_compact());
    }
    out
}
