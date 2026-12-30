//! RUNG 112 on the page — *Fly it* with the turbine's cooling air charged: one shaft (`flown_cooling`; anchor
//! `docs/plans/rung112-anchor-cooling-charged.md` § 10), two shafts and the turbofan (`flown_two_cooling`; § 13).
//!
//! A switch on the *Fly it* settings (`FlySettings::cooling`): off (today's page, bit for bit), re-set at every point
//! (D15), or fixed at the design (D20). The engine flown is then the COOLED design, its throats sized on it (D38). With an
//! afterburner fitted, unlit or lit, that engine carries it too, one shaft and two (`cooled_afterburner`; § 19).
//!
//! # The running line on the equilibrium gas (D46, the user's)
//!
//! One cooled point there takes seconds, and the line is 17 of them. By default the page works out the chosen point only
//! and says why there is no line; `FlySettings::cool_line_full` asks for the whole line. Every other gas always gets it.

use crate::afterburner::{is_refusal, AbMode, FlyPoint};
use crate::charged_cooling::RowReading;
use crate::engine::EngineResult;
use crate::flown_cooling::{CooledInstant, FlownCooling, Hardware, Shares};
use crate::flown_turbofan::FlownStall;
use crate::flown_two_cooling::{FlownTwoCooling, TwoCooledPoint};
use crate::gas::Abort;
use crate::jobj;
use crate::map::ComponentMap;
use crate::matcher::Branch;
use crate::metal_temperature::Row;
use crate::sandbox::{explain_fly, finite, fly_below_idle, stall_reading, ts_afterburner_leg, ts_curves, ts_points, DoesNotRun, FlyAb, FlyOutcome,
                     FlySettings, GasModel, Settings, SpoolPoint, Stall};
use crate::sandbox_two_slam::{fit_of, push_ab, AbReply};
use crate::spool::Instant;
use crate::visuals::Json;

/// The `cooling` setting's words.
pub fn key(c: Option<Shares>) -> &'static str {
    match c { None => "off", Some(Shares::ReSet) => "reset", Some(Shares::Fixed) => "fixed" }
}

pub fn from_key(k: &str) -> Result<Option<Shares>, String> {
    [None, Some(Shares::ReSet), Some(Shares::Fixed)].into_iter().find(|c| key(*c) == k)
        .ok_or_else(|| format!("unknown cooling-air setting {k:?}"))
}

/// Why this engine gets no running line — `None`: it gets one. Two shafts always do: a point there takes
/// about 0.1 s here and half a second in a browser (anchor § 13), so D46's reason does not hold.
pub fn no_line(s: &FlySettings) -> Option<&'static str> {
    (s.cooling.is_some() && !crate::sandbox_two_shaft::two_shafts(s) && s.gas == GasModel::Equilibrium && !s.cool_line_full).then_some(
        "no running line: with cooling air on the equilibrium gas each point takes seconds, so only your point is worked \
         out (choose \"the whole line\" to draw it)")
}

/// A refusal of the cooled engine: its own are sentences behind a tag, anything else gets the fly words.
pub(crate) fn words(e: Abort) -> DoesNotRun {
    match e.0.strip_prefix("rung-112: ") {
        Some(m) => {
            let mut c = m.chars();
            DoesNotRun(c.next().map_or(String::new(), |a| a.to_uppercase().chain(c).collect()))
        }
        None if is_refusal(&e) => DoesNotRun(e.0),            // the afterburner's own: sentences already
        None => DoesNotRun(format!("{} Model message: {}", explain_fly(&e.0), e.0)),
    }
}

/// Two shafts: the same, and rung 111's words for that engine's own refusals.
pub(crate) fn two_words(e: Abort) -> DoesNotRun {
    if e.0.starts_with("rung-112: ") { words(e) } else { crate::sandbox_two_shaft::words(e, "") }
}

pub(crate) fn no_design(DoesNotRun(m): DoesNotRun) -> DoesNotRun { DoesNotRun(format!("The cooled design does not run: {m}")) }

pub(crate) fn hardware(s: &FlySettings) -> (Settings, Hardware, Shares) {
    let d = s.capture();
    let hw = Hardware { pi_c: d.pi_c, tt4: d.tt4, losses: d.losses(), flight: d.flight(), mdot: d.mdot };
    (d, hw, s.cooling.expect("the cooled engine is asked for with the cooling air on"))
}

/// The turbine being cooled: the design's knobs.
pub(crate) fn charge(s: &FlySettings) -> Result<crate::charged_cooling::Charge, DoesNotRun> { s.design.charge().map_err(no_design) }

/// The cooled design as hardware: the fly gas, the taps placed by the design's own gas (D36).
pub fn solver(s: &FlySettings) -> Result<FlownCooling, DoesNotRun> {
    let (d, hw, shares) = hardware(s);
    FlownCooling::try_new(&s.design.gas.gas(), &d.gas.gas(), hw, s.map.map(), s.hp_vane, charge(s)?, shares)
        .map_err(|e| no_design(words(e)))
}

/// The same on two shafts, each compressor on its chart with its stall line (as `sandbox_two_shaft::build`).
pub fn two_solver(s: &FlySettings) -> Result<FlownTwoCooling, DoesNotRun> {
    assert!(s.design.mixer().is_none(), "rung-116: a mixed exhaust is flown by sandbox_mixed_fly");
    let (d, hw, shares) = hardware(s);
    FlownTwoCooling::try_new(&s.design.gas.gas(), &d.gas.gas(), hw, d.fan(), s.fan_map.map().with_phi_surge(s.phi_surge_fan),
                             s.map.map().with_phi_surge(s.phi_surge), s.hp_vane, charge(s)?, shares)
        .map_err(|e| no_design(two_words(e)))
}

/// The two-shaft point at `s`'s throttle and flight, with both stall margins.
pub fn fly_two(s: &FlySettings) -> Result<(FlownTwoCooling, TwoCooledPoint, FlownStall), DoesNotRun> {
    fly_two_beside(s).map(|(e, p, st, _)| (e, p, st))
}

/// [`fly_two`] and, with an afterburner fitted, the same engine dry (unlit, its throat at the dry size).
fn fly_two_beside(s: &FlySettings) -> Result<(FlownTwoCooling, TwoCooledPoint, FlownStall, Option<TwoCooledPoint>), DoesNotRun> {
    let (mut e, fl) = (two_solver(s)?, s.flight());
    let (p, dry) = match s.ab {
        None => (e.try_point(&fl, s.tt4).map_err(two_words)?, None),
        Some(mode) => {
            e = e.with_afterburner(&s.capture().flight(), fit_of(s));
            let (p, dry) = e.try_fitted(&fl, s.tt4, mode).map_err(two_words)?;
            (p, Some(dry))
        }
    };
    if !(p.point.thrust > 0.0) {
        return Err(fly_below_idle(p.point.thrust));
    }
    let st = e.ft.stall_of(p.point.clone());
    Ok((e, p, st, dry))
}

/// The two-shaft reply: rung 111's, plus the `cooling` object.
pub fn fly_two_json(s: &FlySettings) -> Result<Json, DoesNotRun> {
    let (e, p, st, dry) = fly_two_beside(s)?;
    let own;
    let gas = match &p.gas {
        Some(g) => g.as_ref(),
        None => { own = crate::sandbox_two_slam::ts_gas(s, &p.point)?; &own }
    };
    let mut j = crate::sandbox_two_shaft::point_json_on(s, &e.ft, &e.design.result, &st, gas, gas)?;
    if let Some(d) = &dry {
        let far = |p: &TwoCooledPoint| p.point.station("5").far;
        push_ab(s, &mut j, gas, gas, &AbReply {
            st: &st, dry: &e.ft.stall_of(d.point.clone()), f_main: far(&p), detail: p.burnt.filter(|_| s.ab == Some(AbMode::Lit)).map(|b| b.detail),
            a8_ratio: p.throat, dry_tsfc: far(d) / d.point.performance.specific_thrust, dry_fuel: far(d) * d.point.mdot_core,
        })?;
    }
    if let Json::Obj(kv) = &mut j {
        kv.push(("cooling".into(), rows_json(s, &p.rows, &p.open, e.design.total_share, e.charge.stages)?));
    }
    Ok(j)
}

/// The cooled part of a fly run.
pub struct FlyCooled {
    pub at: CooledInstant,
    pub design_share: f64,
    pub stages: usize,
}

/// The one-shaft engine at `s`, and with an afterburner fitted the same engine dry.
fn at_point(s: &FlySettings, e: &FlownCooling, cmap: &ComponentMap) -> Result<(CooledInstant, Option<CooledInstant>), DoesNotRun> {
    let fl = s.flight();
    match s.ab {
        None => e.try_equilibrium(&fl, s.tt4, Some(cmap)).map(|p| (p, None)),
        Some(mode) => e.try_fitted(&fl, s.tt4, Some(cmap), mode, s.throat()).map(|(p, d)| (p, Some(d))),
    }.map_err(words)
}

fn fitted(s: &FlySettings) -> Result<FlownCooling, DoesNotRun> {
    let e = solver(s)?;
    Ok(if s.ab.is_some() { e.with_afterburner(s.afterburner()) } else { e })
}

/// A cooled point as the page's afterburner block reads one: its fuel over all the face air.
fn ab_point(c: &CooledInstant, dry: f64) -> FlyPoint {
    let b = c.burnt.expect("an afterburner is fitted");
    FlyPoint { eq: Instant { f: b.s5.far, ..c.inst }, detail: b.detail, s5: b.s5, s7: b.s7, a8: c.throat * dry, s: c.throat }
}

/// Fly the cooled engine at `s`'s throttle and flight (after `sandbox::fly_precheck`).
pub fn fly(s: &FlySettings) -> Result<FlyOutcome, DoesNotRun> {
    let e = fitted(s)?;
    let fl = s.flight();
    let cmap = s.map.map().with_phi_surge(s.phi_surge);
    let (at, dry) = at_point(s, &e, &cmap)?;
    if !(at.inst.thrust > 0.0) {
        return Err(fly_below_idle(at.inst.thrust));
    }
    let stall = stall_reading(&e.st, &at.inst, &cmap);
    let p = e.try_table(&fl, at).map_err(words)?;
    let result = p.result();
    let ts = ts_points(p.at.gas(), &result, &fl);
    let curves = ts_curves(p.at.gas(), &result, &ts);
    let ab = dry.map(|d| {
        let (mode, a8) = (s.ab.expect("fitted"), e.fit.expect("fitted").a8_dry);
        let curve = if mode == AbMode::Lit { ts_afterburner_leg(p.at.gas(), &result, &ts) } else { Vec::new() };
        FlyAb { mode, matched: s.a8_match, point: ab_point(&p.at, a8), dry_stall: stall_reading(&e.st, &d.inst, &cmap), dry: ab_point(&d, a8), curve }
    });
    let eq = &p.at.inst;
    let point = SpoolPoint {
        nu: eq.nu, n: eq.n, m: eq.m, phi: eq.flowcoef, pi_c: eq.pi_c, eta_c: eq.eta_c, eta_t: eq.eta_t,
        mdot_air: eq.mdot_air, thrust: eq.thrust, choked: eq.branch == Branch::Choked,
    };
    let d = &e.design;
    let design = EngineResult { stations: d.stations.clone(), performance: d.performance, v0: d.v0, v9: d.v9, m9: d.m9,
                                t9: d.t9, p9: d.p9 };
    let cooled = FlyCooled { design_share: d.total_share, stages: e.charge.stages, at: p.at };
    Ok(FlyOutcome { settings: *s, design, result, point, stall, ts, curves, ab, cooled: Some(cooled) })
}

/// The reply's `cooling` object: every row's air, where it comes from, its metal and its limit.
pub fn json(s: &FlySettings, c: &FlyCooled) -> Result<Json, DoesNotRun> {
    rows_json(s, &c.at.rows, &c.at.open, c.design_share, c.stages)
}

pub(crate) fn rows_json(s: &FlySettings, read: &[RowReading], open: &[bool], design_share: f64, stages: usize) -> Result<Json, DoesNotRun> {
    Ok(jobj! {
        "mode" => key(s.cooling), "total" => read.iter().map(|r| r.share).sum::<f64>(), "design_total" => design_share,
        "stages" => Json::Int(stages as i64), "rows" => row_list(read, open)?,
    })
}

/// Every row, as the page's tables read it. `open[k]`: its tap is short of pressure, so it is on compressor-exit air (D35).
pub(crate) fn row_list(read: &[RowReading], open: &[bool]) -> Result<Json, DoesNotRun> {
    let mut rows = Vec::new();
    for (k, r) in read.iter().enumerate() {
        rows.push(jobj! {
            "stage" => Json::Int(r.stage as i64), "row" => if r.row == Row::Vane { "vane" } else { "blade" },
            "gas_Tt" => finite(r.gas_tt, "gas temperature")?, "air_Tt" => finite(r.coolant_tt, "cooling-air temperature")?,
            "share" => finite(r.share, "air share")?, "metal" => finite(r.metal, "metal temperature")?, "limit" => r.limit,
            // The compressor stage a later vane is tapped from; null: compressor-exit air (always, or switched to: D35).
            "tap" => match r.tap { Some(t) if !open[k] => Json::Int(t as i64), _ => Json::Null },
            "switched" => Json::Int(open[k] as i64),
        });
    }
    Ok(Json::List(rows))
}

/// One running-line point. Like the uncooled one's, a throttle that does not run ends the line there.
pub fn running_point_json(s: &FlySettings) -> Json {
    if crate::sandbox_two_shaft::two_shafts(s) {
        return match fly_two(s) {
            Ok((_, p, st)) => {
                let mut j = crate::sandbox_two_shaft::running_json(s, &st);
                if let Json::Obj(kv) = &mut j { kv.push(("air".into(), Json::Float(p.total_share()))) }
                j
            }
            Err(DoesNotRun(m)) => jobj! { "ok" => Json::Int(0), "reason" => m },
        };
    }
    let cmap = s.map.map().with_phi_surge(s.phi_surge);
    let run = || -> Result<Json, DoesNotRun> {
        let e = fitted(s)?;
        let (c, _) = at_point(s, &e, &cmap)?;
        let eq = &c.inst;
        let sm = match stall_reading(&e.st, eq, &cmap) { Stall::Margin { sm_n, .. } => Json::Float(sm_n), _ => Json::Null };
        Ok(jobj! {
            "ok" => Json::Int(1), "Tt4" => s.tt4, "m_corr" => eq.m, "pi_c" => eq.pi_c, "nu" => eq.nu,
            "phi" => eq.flowcoef, "thrust" => eq.thrust, "choked" => Json::Int((eq.branch == Branch::Choked) as i64),
            "sm_n" => sm, "air" => c.total_share(),
        })
    };
    run().unwrap_or_else(|DoesNotRun(m)| jobj! { "ok" => Json::Int(0), "reason" => m })
}

/// The browser check's cooled requests (appended last in `sandbox::check_requests`): both share settings on the gases that
/// are quick, a hot and a cold point, a running-line point, both answers of the line's choice, and the refusals in words.
pub fn check_requests() -> Vec<String> {
    let on = FlySettings { cooling: Some(Shares::ReSet), ..FlySettings::one_shaft() };
    let ask = |op: &str, s: FlySettings| jobj! { "op" => op, "fly" => s.to_json() }.dump_compact();
    let mut out = Vec::new();
    for gas in [GasModel::Perfect, GasModel::ThermallyPerfect, GasModel::Reacting] {
        for (shares, tt4) in [(Shares::ReSet, 1300.0), (Shares::Fixed, 1650.0)] {
            out.push(ask("fly", FlySettings { gas, tt4, cooling: Some(shares), ..on }));
        }
    }
    out.push(ask("fly", FlySettings { gas: GasModel::Equilibrium, ..on }));
    out.push(ask("fly", FlySettings { tt4: 900.0, ..on }));                                   // no row needs air
    out.push(ask("running_point", FlySettings { tt4: 1300.0, ..on }));
    out.push(ask("running_grid", FlySettings { gas: GasModel::Equilibrium, ..on }));          // the point only
    out.push(ask("running_grid", FlySettings { gas: GasModel::Equilibrium, cool_line_full: true, ..on }));
    // Two shafts: the opening design and a turbofan, both share settings, hot, cold and past the running line's end.
    let two = |alpha: f64, gas: GasModel, tt4: f64, shares: Shares| {
        let d = FlySettings::defaults();
        FlySettings { gas, tt4, cooling: Some(shares), design: Settings { alpha, ..d.design }, ..d }
    };
    out.push(ask("fly", two(0.0, GasModel::ThermallyPerfect, 1500.0, Shares::ReSet)));
    for gas in [GasModel::Perfect, GasModel::Reacting] {
        out.push(ask("fly", two(0.0, gas, 1300.0, Shares::ReSet)));
        out.push(ask("fly", two(6.0, gas, 1650.0, Shares::Fixed)));
    }
    out.push(ask("fly", two(0.0, GasModel::Equilibrium, 1500.0, Shares::ReSet)));
    out.push(ask("fly", two(6.0, GasModel::Perfect, 850.0, Shares::ReSet)));                   // no row needs air
    out.push(ask("fly", FlySettings { t0: 288.15, p0: 101_325.0, m0: 0.0,
                                         ..two(6.0, GasModel::ThermallyPerfect, 750.0, Shares::Fixed) }));                 // below idle
    out.push(ask("running_point", two(6.0, GasModel::Perfect, 1300.0, Shares::ReSet)));
    // An afterburner behind it (§ 19): held at the dry size, opened by the rule, unlit, a refusal in words, and a running point.
    let lit = |s: FlySettings, a8_match: bool| FlySettings { ab: Some(AbMode::Lit), a8_match, ..s };
    for (gas, shares) in [(GasModel::Perfect, Shares::ReSet), (GasModel::Reacting, Shares::Fixed)] {
        for s in [FlySettings { gas, cooling: Some(shares), ..on }, two(0.0, gas, 1500.0, shares)] {
            out.push(ask("fly", lit(s, false)));
            out.push(ask("fly", lit(s, true)));
        }
    }
    out.push(ask("fly", lit(FlySettings { gas: GasModel::Equilibrium, ..on }, true)));
    out.push(ask("fly", FlySettings { ab: Some(AbMode::Unlit), tt4: 1650.0, ..on }));
    out.push(ask("fly", lit(FlySettings { tt4: 900.0, ..two(0.0, GasModel::Perfect, 900.0, Shares::ReSet) }, false)));        // the gas cannot get out
    out.push(ask("running_point", lit(FlySettings { tt4: 1300.0, ..on }, true)));
    out
}
