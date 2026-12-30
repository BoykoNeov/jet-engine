//! RUNG 116 on the page — *Fly it* with one exhaust (`crate::flown_mixed`): the design's mixed engine frozen and flown, its
//! turbine charged for its cooling air or not, an afterburner behind the mixer lit or not.
//!
//! The reply is rung 111's two-shaft one (`sandbox_two_shaft::point_json_on`: one jet, thrust and fuel over ALL the air) and adds
//! `mixer`: how the two streams meet here, how they met at the design, and the same engine with two nozzles at this throttle.
//! Its throttle slam is rung 117's, asked and answered as the two-nozzle engine's (`sandbox_two_slam`, `sandbox_cooled_slam`).

use crate::afterburner::AbMode;
use crate::flown_mixed::{is_refusal, FlownMixed, MixedPoint};
use crate::flown_turbofan::{FlownStall, FlownTurbofan, StallMargin, EDGE_TAG};
use crate::flown_two_cooling::{FlownTwoCooling, TwoCooledPoint};
use crate::gas::{Abort, Gas};
use crate::jobj;
use crate::mixer::MixedRun;
use crate::sandbox::{cold_entropy, finite, fly_below_idle, or_null, DoesNotRun, FlySettings, GasModel, MapShape, Settings};
use crate::sandbox_cooled_fly::{charge, hardware, no_design, rows_json, two_words};
use crate::sandbox_two_slam::{push_ab, ts_gas, AbReply};
use crate::turbofan::build_turbofan;
use crate::visuals::Json;

/// The mixed engine as designed, frozen.
pub enum Engine { Plain(FlownMixed), Cooled(FlownTwoCooling) }

/// A flown point, the engine unlit beside it where an afterburner is fitted, and the cooled engine's rows.
pub struct Flown { pub point: MixedPoint, pub dry: Option<MixedPoint>, pub cooled: Option<TwoCooledPoint> }

/// Is this *Fly it* the mixed engine's?
pub fn mixed(s: &FlySettings) -> bool { s.design.mixer().is_some() }

/// A refusal off the design in words: the rung's own (with where the edge of running was found), else the two-shaft engine's.
pub(crate) fn words(e: Abort) -> DoesNotRun {
    if !is_refusal(&e) { return two_words(e) }
    match e.0.split_once(&format!(" [{EDGE_TAG}")) {
        None => DoesNotRun(e.0),
        Some((m, tag)) => {
            let k = tag.split("for this reason ").nth(1).and_then(|r| r.split(" K below").next()).unwrap_or("?");
            DoesNotRun(format!("{m} (Found {k} K below this throttle: at this throttle itself the solve stopped settling, at the very edge of running.)"))
        }
    }
}

/// The design's own refusal: rung 115's words, with the fan ratios that would run.
fn no_run(s: &Settings, e: Abort) -> DoesNotRun {
    let DoesNotRun(m) = if crate::mixer::is_refusal(&e) { crate::sandbox_mixed::words(s, e) } else { two_words(e) };
    DoesNotRun(format!("The design does not run: {m}"))
}

/// Capture the design's hardware (its convergent nozzle, the fly gas) and freeze it on the two charts.
pub fn engine(s: &FlySettings) -> Result<Engine, DoesNotRun> {
    let mx = s.design.mixer().expect("a mixed exhaust");
    let (fan_map, hp_map) = (s.fan_map.map().with_phi_surge(s.phi_surge_fan), s.map.map().with_phi_surge(s.phi_surge));
    let d = s.capture();
    if s.cooling.is_some() {
        let (_, hw, shares) = hardware(s);
        let e = FlownTwoCooling::try_new_mixed(&s.design.gas.gas(), &d.gas.gas(), hw, d.fan(), fan_map, hp_map, charge(s)?, shares, &mx)
            .map_err(|e| if crate::mixer::is_refusal(&e) { no_run(&Settings { cooling: true, ..d }, e) } else { no_design(two_words(e)) })?;
        return Ok(Engine::Cooled(if s.ab.is_some() { e.with_mixed_afterburner(s.afterburner()) } else { e }));
    }
    let tf = build_turbofan(d.gas.gas(), d.pi_c, d.tt4, d.p0, d.losses(), d.fan());
    let e = FlownMixed::try_new(&tf, &mx, &d.flight(), d.mdot, fan_map, hp_map).map_err(|e| no_run(&d, e))?;
    Ok(Engine::Plain(if s.ab.is_some() { e.with_afterburner(s.afterburner()) } else { e }))
}

/// RUNG 117: the engine a slam marches, its turbine's air not charged.
pub(crate) fn plain_engine(s: &FlySettings) -> Result<FlownMixed, DoesNotRun> {
    match engine(&FlySettings { cooling: None, ab: None, ..*s })? { Engine::Plain(e) => Ok(e), Engine::Cooled(_) => unreachable!("not charged") }
}

/// RUNG 117: the engine a slam marches, its turbine's air charged.
pub(crate) fn cooled_engine(s: &FlySettings) -> Result<FlownTwoCooling, DoesNotRun> {
    match engine(&FlySettings { ab: None, ..*s })? { Engine::Cooled(e) => Ok(e), Engine::Plain(_) => unreachable!("charged") }
}

impl Engine {
    pub fn ft(&self) -> &FlownTurbofan { match self { Engine::Plain(e) => &e.ft, Engine::Cooled(e) => &e.ft } }

    /// The captured design's own run.
    pub fn design(&self) -> &MixedRun {
        match self { Engine::Plain(e) => &e.design, Engine::Cooled(e) => e.design.mixed.as_ref().expect("a mixed design") }
    }

    fn solve(&self, s: &FlySettings) -> Result<Flown, Abort> {
        let (fl, lit) = (s.flight(), s.ab == Some(AbMode::Lit));
        let inside = |p: &TwoCooledPoint| p.mixed.clone().expect("a mixed point");
        Ok(match self {
            Engine::Plain(e) if lit => { let (point, dry) = e.try_lit(&fl, s.tt4, s.throat())?; Flown { point, dry: Some(dry), cooled: None } }
            Engine::Plain(e) => { let point = e.try_point(&fl, s.tt4)?; Flown { dry: s.ab.map(|_| point.clone()), point, cooled: None } }
            Engine::Cooled(e) if lit => {
                let (p, dry) = e.try_mixed_lit(&fl, s.tt4, s.throat())?;
                Flown { point: inside(&p), dry: Some(inside(&dry)), cooled: Some(p) }
            }
            Engine::Cooled(e) => { let p = e.try_mixed_point(&fl, s.tt4)?; Flown { point: inside(&p), dry: s.ab.map(|_| inside(&p)), cooled: Some(p) } }
        })
    }

    /// The point at `s`'s throttle and flight.
    pub fn fly(&self, s: &FlySettings) -> Result<Flown, DoesNotRun> {
        let f = self.solve(s).map_err(words)?;
        if f.point.point.thrust > 0.0 { Ok(f) } else { Err(fly_below_idle(f.point.point.thrust)) }
    }
}

/// The same engine and fan with two nozzles, unlit, at the same throttle and flight: `null` where it does not run.
fn two_nozzles(s: &FlySettings) -> Json {
    let t = FlySettings { design: Settings { mixed: false, ..s.design }, ab: None, ..*s };
    let st: Result<FlownStall, DoesNotRun> = if s.cooling.is_some() { crate::sandbox_cooled_fly::fly_two(&t).map(|x| x.2) }
                                             else { crate::sandbox_two_shaft::fly(&t).map(|x| x.1) };
    let sm = |m: StallMargin| match m { StallMargin::Margin(x) => Json::Float(x), _ => Json::Null };
    st.map_or(Json::Null, |st| jobj! {
        "alpha" => st.point.alpha, "pi_f" => st.point.pi_f, "thrust" => or_null(st.point.thrust), "tsfc" => or_null(st.point.performance.tsfc),
        "sm_fan" => sm(st.fan), "sm_hp" => sm(st.hp),
    })
}

fn mixer_json(s: &FlySettings, e: &Engine, m: &MixedPoint, gas: &Gas) -> Result<Json, DoesNotRun> {
    let (d, p, was, fl) = (&m.detail, &m.point, e.design(), s.flight());
    let ts = [("13", m.s13), ("16", d.s16)].iter()
        .map(|(l, q)| Ok(jobj! { "label" => *l, "s" => finite(cold_entropy(gas, &fl, q.tt, q.pt), "entropy")?, "T" => finite(q.tt, "temperature")? }))
        .collect::<Result<Vec<_>, DoesNotRun>>()?;
    let n = |x: f64, what: &str| finite(x, what);
    Ok(jobj! {
        "alpha" => p.alpha, "mdot_bypass" => p.alpha * p.mdot_core, "mdot_total" => p.mdot_total(),
        "Tt13" => n(m.s13.tt, "temperature")?, "pt13" => n(m.s13.pt, "pressure")?, "pt16" => n(d.s16.pt, "pressure")?,
        "pressure_ratio" => n(m.pressure_ratio(), "pressure ratio")?, "p_meet" => n(d.p_meet, "pressure")?,
        "M6" => n(d.m_core, "Mach number")?, "M16" => n(d.m_bypass, "Mach number")?, "M6A" => n(d.m_mixed, "Mach number")?,
        "area_ratio" => n(d.area_ratio, "area ratio")?, "pi_mix" => n(d.pi_mix, "pressure ratio")?,
        "thrust_per_core" => p.core_thrust,
        "design" => jobj! { "alpha" => s.design.alpha, "pressure_ratio" => was.pressure_ratio(), "M6" => was.detail.m_core, "M16" => was.detail.m_bypass },
        "two_nozzles" => two_nozzles(s), "ts" => Json::List(ts),
    })
}

/// The page's view of a mixed fly run, FULL precision.
pub fn fly_json(s: &FlySettings) -> Result<Json, DoesNotRun> {
    let e = engine(s)?;
    let f = e.fly(s)?;
    let st = e.ft().stall_of(f.point.point.clone());
    let own;
    let gas = match f.cooled.as_ref().and_then(|c| c.gas.as_ref()) {
        Some(g) => g.as_ref(),
        None => { own = ts_gas(s, &f.point.point)?; &own }
    };
    let mut j = crate::sandbox_two_shaft::point_json_on(s, e.ft(), &e.design().result, &st, gas, &f.point.gas)?;
    if let Json::Obj(kv) = &mut j {
        if let Some(Json::List(rows)) = kv.iter_mut().find(|(k, _)| k == "stations").map(|(_, v)| v) {
            for (l, q) in [("13", &f.point.s13), ("16", &f.point.detail.s16)] {
                rows.push(jobj! { "label" => l, "Tt" => finite(q.tt, "temperature")?, "pt" => finite(q.pt, "pressure")?, "far" => 0.0 });
            }
        }
    }
    if let Some(d) = &f.dry {
        // The page's fuel split is over the air that burns it: ALL of it, here (as rung 115's design reply).
        let far = |p: &MixedPoint| p.point.station("6A").far;
        push_ab(s, &mut j, gas, &f.point.gas, &AbReply {
            st: &st, dry: &e.ft().stall_of(d.point.clone()), f_main: far(&f.point),
            detail: f.point.burnt.filter(|_| s.ab == Some(AbMode::Lit)).map(|b| b.detail),
            a8_ratio: f.point.throat, dry_tsfc: d.point.performance.tsfc, dry_fuel: far(d) * d.point.mdot_total(),
        })?;
    }
    let mixer = mixer_json(s, &e, &f.point, gas)?;
    if let Json::Obj(kv) = &mut j {
        if let (Engine::Cooled(e), Some(c)) = (&e, &f.cooled) {
            kv.push(("cooling".into(), rows_json(s, &c.rows, &c.open, e.design.total_share, e.charge.stages)?));
        }
        kv.push(("mixer".into(), mixer));
    }
    Ok(j)
}

/// One running-line point on both charts; a throttle that does not run ends the line there.
pub fn running_point_json(s: &FlySettings) -> Json {
    match engine(s).and_then(|e| e.fly(s).map(|f| (e, f))) {
        Err(DoesNotRun(m)) => jobj! { "ok" => Json::Int(0), "reason" => m },
        Ok((e, f)) => {
            let mut j = crate::sandbox_two_shaft::running_json(s, &e.ft().stall_of(f.point.point.clone()));
            if let (Json::Obj(kv), Some(c)) = (&mut j, &f.cooled) { kv.push(("air".into(), Json::Float(c.total_share()))) }
            j
        }
    }
}

/// The browser check's requests, appended LAST: each gas, cooled and not; throttled back; standing; other charts; lit three ways;
/// running-line points; the charts; each refusal in words; and a slam.
pub fn check_requests() -> Vec<String> {
    use crate::flown_cooling::Shares;
    let d = Settings { alpha: 2.0, pi_f: 2.25, mixed: true, ..Settings::defaults() };
    let on = FlySettings::at_design(d);
    let back = FlySettings { tt4: 1250.0, ..on };
    let sea = FlySettings { t0: 288.15, p0: 101_325.0, m0: 0.0, tt4: 1350.0, ..on };
    let lit = |s: FlySettings, a8_ratio: f64, a8_match: bool| FlySettings { ab: Some(AbMode::Lit), a8_ratio, a8_match, ..s };
    let cool = |s: FlySettings| FlySettings { cooling: Some(Shares::ReSet), ..s };
    let ask = |op: &str, s: FlySettings| jobj! { "op" => op, "fly" => s.to_json() }.dump_compact();
    let mut out: Vec<String> = GasModel::ALL.iter().flat_map(|&gas| [back, cool(back)].map(|s| ask("fly", FlySettings { gas, ..s }))).collect();
    out.extend([
        on, cool(on), sea, cool(sea), FlySettings { cooling: Some(Shares::Fixed), ..sea },
        FlySettings { map: MapShape::ALL[0], fan_map: MapShape::ALL[0], phi_surge_fan: 0.7, ..back },
        lit(back, 1.0, true), lit(sea, 2.0, false), lit(cool(back), 1.0, true), FlySettings { ab: Some(AbMode::Unlit), ..back },
        lit(on, 1.0, false),                                                                                      // the throat too small
        FlySettings { tt4: 750.0, ..sea }, cool(FlySettings { tt4: 800.0, ..sea }),                               // below idle
        FlySettings { design: Settings { pi_f: 1.6, ..d }, ..on },                                                // no meeting at the design
        lit(FlySettings { gas: GasModel::Equilibrium, ..on }, 1.0, true),
    ].map(|s| ask("fly", s)));
    out.extend([ask("running_point", back), ask("running_point", cool(back)), ask("running_point", FlySettings { tt4: 600.0, ..sea }),
                ask("map_lines", on)]);
    let slam = crate::sandbox_transient::SlamSettings { fly: on, ..crate::sandbox_transient::SlamSettings::defaults() };
    out.push(jobj! { "op" => "slam", "slam" => slam.to_json() }.dump_compact());
    out
}

/// RUNG 117's requests, appended after every other: the mixed engine slammed both ways, cut, on the reacting gas standing still, cooled
/// at its rotors' own ratio; its rotors; and a slam with the afterburner lit, refused.
pub fn check_slam_requests() -> Vec<String> {
    use crate::flown_cooling::Shares;
    use crate::sandbox_transient::{SlamSettings, ThrottleMode};
    let fly = FlySettings::at_design(Settings { alpha: 2.0, pi_f: 2.25, mixed: true, ..Settings::defaults() });
    let base = SlamSettings { fly, settle: 1.0, ..SlamSettings::defaults() };
    let ask = |s: SlamSettings| jobj! { "op" => "slam", "slam" => s.to_json() }.dump_compact();
    let still = FlySettings { gas: GasModel::Reacting, t0: 288.15, p0: 101_325.0, m0: 0.0, ..fly };
    let cool = FlySettings { cooling: Some(Shares::ReSet), ..fly };
    let mut out: Vec<String> = ThrottleMode::ALL.iter().map(|&mode| ask(SlamSettings { mode, ..base })).collect();
    out.push(ask(SlamSettings { from: 1500.0, to: 1200.0, mode: ThrottleMode::Fuel, ..base }));
    out.push(ask(SlamSettings { fly: still, ..base }));
    out.push(ask(SlamSettings { fly: cool, weights: true, mode: ThrottleMode::Fuel, settle: 0.5, ..base }));
    out.extend([fly, cool].map(|s| jobj! { "op" => "rotors", "fly" => s.to_json() }.dump_compact()));
    out.push(ask(SlamSettings { fly: FlySettings { ab: Some(AbMode::Lit), ..fly }, ..base }));
    out
}
