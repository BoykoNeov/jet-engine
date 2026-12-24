//! RUNG 112 on the page — *Fly it* with the turbine's cooling air charged, ONE shaft (`flown_cooling`; anchor
//! `docs/plans/rung112-anchor-cooling-charged.md` § 10).
//!
//! A switch on the *Fly it* settings (`FlySettings::cooling`): off (today's page, bit for bit), re-set at every point
//! (D15), or fixed at the design (D20). The engine flown is then the COOLED design, its throats sized on it (D38).
//!
//! # The running line on the equilibrium gas (D46, the user's)
//!
//! One cooled point there takes seconds, and the line is 17 of them. By default the page works out the chosen point only
//! and says why there is no line; `FlySettings::cool_line_full` asks for the whole line. Every other gas always gets it.

use crate::charged_cooling::Charge;
use crate::engine::EngineResult;
use crate::flown_cooling::{CooledInstant, FlownCooling, Hardware, Shares};
use crate::gas::Abort;
use crate::jobj;
use crate::matcher::Branch;
use crate::metal_temperature::Row;
use crate::sandbox::{explain_fly, finite, fly_below_idle, stall_reading, ts_curves, ts_points, DoesNotRun, FlyOutcome,
                     FlySettings, GasModel, SpoolPoint, Stall};
use crate::visuals::Json;

/// The `cooling` setting's words.
pub fn key(c: Option<Shares>) -> &'static str {
    match c { None => "off", Some(Shares::ReSet) => "reset", Some(Shares::Fixed) => "fixed" }
}

pub fn from_key(k: &str) -> Result<Option<Shares>, String> {
    [None, Some(Shares::ReSet), Some(Shares::Fixed)].into_iter().find(|c| key(*c) == k)
        .ok_or_else(|| format!("unknown cooling-air setting {k:?}"))
}

/// What the cooled engine does not fly yet, in words. Nothing here with the cooling off.
pub fn precheck(s: &FlySettings) -> Result<(), DoesNotRun> {
    if s.cooling.is_none() {
        return Ok(());
    }
    let no = |m: &str| Err(DoesNotRun(m.to_string()));
    if crate::sandbox_two_shaft::two_shafts(s) {
        return no("The turbine's cooling air is charged on the one-shaft engine only so far. Set the fan pressure ratio to 1 \
                   and the bypass ratio to 0 on the Design view, or turn the cooling air off.");
    }
    if s.ab.is_some() {
        return no("The turbine's cooling air is not charged with an afterburner fitted yet. Set the afterburner to \"not \
                   fitted\", or turn the cooling air off.");
    }
    Ok(())
}

/// Why this engine gets no running line — `None`: it gets one.
pub fn no_line(s: &FlySettings) -> Option<&'static str> {
    (s.cooling.is_some() && s.gas == GasModel::Equilibrium && !s.cool_line_full).then_some(
        "no running line: with cooling air on the equilibrium gas each point takes seconds, so only your point is worked \
         out (choose \"the whole line\" to draw it)")
}

/// A refusal of the cooled engine: its own are sentences behind a tag, anything else gets the fly words.
fn words(e: Abort) -> DoesNotRun {
    match e.0.strip_prefix("rung-112: ") {
        Some(m) => {
            let mut c = m.chars();
            DoesNotRun(c.next().map_or(String::new(), |a| a.to_uppercase().chain(c).collect()))
        }
        None => DoesNotRun(format!("{} Model message: {}", explain_fly(&e.0), e.0)),
    }
}

/// The cooled design as hardware: the fly gas, the taps placed by the design's own gas (D36).
pub fn solver(s: &FlySettings) -> Result<FlownCooling, DoesNotRun> {
    let d = s.capture();
    let hw = Hardware { pi_c: d.pi_c, tt4: d.tt4, losses: d.losses(), flight: d.flight(), mdot: d.mdot };
    let shares = s.cooling.expect("the cooled engine is asked for with the cooling air on");
    FlownCooling::try_new(&s.design.gas.gas(), &d.gas.gas(), hw, s.map.map(), s.hp_vane, Charge::default(), shares)
        .map_err(|e| { let DoesNotRun(m) = words(e); DoesNotRun(format!("The cooled design does not run: {m}")) })
}

/// The cooled part of a fly run.
pub struct FlyCooled {
    pub at: CooledInstant,
    pub design_share: f64,
    pub stages: usize,
}

/// Fly the cooled engine at `s`'s throttle and flight (after `sandbox::fly_precheck`).
pub fn fly(s: &FlySettings) -> Result<FlyOutcome, DoesNotRun> {
    let e = solver(s)?;
    let fl = s.flight();
    let cmap = s.map.map().with_phi_surge(s.phi_surge);
    let at = e.try_equilibrium(&fl, s.tt4, Some(&cmap)).map_err(words)?;
    if !(at.inst.thrust > 0.0) {
        return Err(fly_below_idle(at.inst.thrust));
    }
    let stall = stall_reading(&e.st, &at.inst, &cmap);
    let p = e.try_table(&fl, at).map_err(words)?;
    let result = p.result();
    let ts = ts_points(p.at.gas(), &result, &fl);
    let curves = ts_curves(p.at.gas(), &result, &ts);
    let eq = &p.at.inst;
    let point = SpoolPoint {
        nu: eq.nu, n: eq.n, m: eq.m, phi: eq.flowcoef, pi_c: eq.pi_c, eta_c: eq.eta_c, eta_t: eq.eta_t,
        mdot_air: eq.mdot_air, thrust: eq.thrust, choked: eq.branch == Branch::Choked,
    };
    let d = &e.design;
    let design = EngineResult { stations: d.stations.clone(), performance: d.performance, v0: d.v0, v9: d.v9, m9: d.m9,
                                t9: d.t9, p9: d.p9 };
    let cooled = FlyCooled { design_share: d.total_share, stages: e.charge.stages, at: p.at };
    Ok(FlyOutcome { settings: *s, design, result, point, stall, ts, curves, ab: None, cooled: Some(cooled) })
}

/// The reply's `cooling` object: every row's air, where it comes from, its metal and its limit.
pub fn json(s: &FlySettings, c: &FlyCooled) -> Result<Json, DoesNotRun> {
    let mut rows = Vec::new();
    for (k, r) in c.at.rows.iter().enumerate() {
        rows.push(jobj! {
            "stage" => Json::Int(r.stage as i64), "row" => if r.row == Row::Vane { "vane" } else { "blade" },
            "gas_Tt" => finite(r.gas_tt, "gas temperature")?, "air_Tt" => finite(r.coolant_tt, "cooling-air temperature")?,
            "share" => finite(r.share, "air share")?, "metal" => finite(r.metal, "metal temperature")?, "limit" => r.limit,
            // The compressor stage a later vane is tapped from; null: compressor-exit air (always, or switched to: D35).
            "tap" => match r.tap { Some(t) if !c.at.open[k] => Json::Int(t as i64), _ => Json::Null },
            "switched" => Json::Int(c.at.open[k] as i64),
        });
    }
    Ok(jobj! {
        "mode" => key(s.cooling), "total" => c.at.total_share(), "design_total" => c.design_share,
        "stages" => Json::Int(c.stages as i64), "rows" => Json::List(rows),
    })
}

/// One running-line point. Like the uncooled one's, a throttle that does not run ends the line there.
pub fn running_point_json(s: &FlySettings) -> Json {
    let cmap = s.map.map().with_phi_surge(s.phi_surge);
    let run = || -> Result<Json, DoesNotRun> {
        let e = solver(s)?;
        let c = e.try_equilibrium(&s.flight(), s.tt4, Some(&cmap)).map_err(words)?;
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
    out.push(ask("fly", FlySettings { cooling: Some(Shares::ReSet), ..FlySettings::defaults() }));   // two shafts
    out
}
