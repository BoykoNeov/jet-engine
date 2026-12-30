//! RUNG 112 on the page — *Fly it*'s THROTTLE SLAM with the turbine's cooling air charged, on one shaft
//! (`flown_cooling::FlownCooling::slam`) and on two (`flown_two_cooling::FlownTwoCooling::slam`). Anchor:
//! `docs/plans/rung112-anchor-cooling-charged.md` § 15.
//!
//! The request and the reply are the uncooled slams' (`sandbox_transient`, `sandbox_two_slam`), the engine is the one
//! `sandbox_cooled_fly` flies at a steady point, and the reply carries a `cooling` object beside them: the air taken, how
//! far the hottest row is past its limit, and whether a tapped row is on compressor-exit air, at every instant and at both
//! steady ends.
//!
//! **The burner's mixture is not the engine's.** Part of the air skips the burner, so the fuel is `f · (1 − Σε) · ṁ`. The
//! fuel schedule runs between the two ends' FUEL FLOWS; the walls of the fuel-metered solvers are on the BURNER's mixture.

use crate::flown_cooling::{CooledInstant, Shares, SlamStop, Throttle};
use crate::flown_two_cooling::{TwoCooledInstant, TwoCooledPoint};
use crate::fuel_transient::FuelTransientCore;
use crate::jobj;
use crate::sandbox::{DoesNotRun, FlySettings, GasModel, Settings};
use crate::sandbox_cooled_fly::{key, solver, two_solver, two_words, words};
use crate::sandbox_transient as one;
use crate::sandbox_transient::{end_words, ramp, slam_precheck, SlamSettings, ThrottleMode, DS};
use crate::sandbox_two_slam as two;
use crate::spool::TransientPoint;
use crate::visuals::Json;

/// What the cooling does at one instant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoolAt {
    /// Share of the compressor's air taken by the turbine.
    pub air: f64,
    /// The hottest row's metal over its limit, K (negative: every row inside it).
    pub over: f64,
    /// A tapped row is taking its air from the compressor exit instead: its tap is short of pressure (D35).
    pub switched: bool,
}

fn cool_at(rows: &[crate::charged_cooling::RowReading], open: &[bool]) -> CoolAt {
    CoolAt { air: rows.iter().map(|r| r.share).sum(),
             over: rows.iter().map(|r| r.metal - r.limit).fold(f64::NEG_INFINITY, f64::max),
             switched: rows.iter().zip(open).any(|(r, o)| *o && r.share > 0.0) }
}

/// The `cooling` object of a slam's reply.
pub struct CoolRun { pub design_air: f64, pub start: CoolAt, pub end: CoolAt, pub points: Vec<CoolAt> }

/// One cooled slam, in the uncooled one's shape with the cooling beside it.
pub enum Cooled { One(one::SlamOutcome, CoolRun), Two(two::TwoSlamOutcome, CoolRun) }

/// The stop's message: a cooled refusal without its tag, any other as the model gave it.
fn message(m: &str, plain: impl Fn() -> DoesNotRun) -> String {
    if m.starts_with("rung-112: ") { plain().0 } else { m.to_string() }
}

/// Run one cooled slam.
pub fn run(s: &SlamSettings) -> Result<Cooled, DoesNotRun> {
    slam_precheck(s)?;
    if crate::sandbox_two_shaft::two_shafts(&s.fly) { two_shafts(s) } else { one_shaft(s) }
}

/// A commanded temperature within 2 % of the compressors' exit asks the burner for next to no fuel.
const NO_FUEL: f64 = 1.02;

fn throttle(s: &SlamSettings, fuel: (f64, f64)) -> impl Fn(f64) -> Throttle {
    let metered = s.mode == ThrottleMode::Fuel;
    let (lo, hi) = if metered { fuel } else { (s.from, s.to) };
    let at = ramp(lo, hi, s.ramp);
    move |t| if metered { Throttle::Fuel(at(t)) } else { Throttle::Tt4(at(t)) }
}

fn one_shaft(s: &SlamSettings) -> Result<Cooled, DoesNotRun> {
    let e = solver(&s.fly)?;
    let fl = s.fly.flight();
    let cmap = s.fly.map.map().with_phi_surge(s.fly.phi_surge);
    let end_at = |which: &str, tt4: f64| e.try_equilibrium(&fl, tt4, Some(&cmap)).map_err(|x| end_words(which, tt4, words(x)));
    let (a, b) = (end_at("starting", s.from)?, end_at("final", s.to)?);
    let steady = |c: &CooledInstant| one::Steady { fuel: c.fuel, ..one::Steady::of(&c.inst) };
    let (start, end) = (steady(&a), steady(&b));
    one::fuel_reach(s.mode, start, end)?;
    let run = e.slam(&fl, throttle(s, (a.fuel, b.fuel)), a.inst.nu, &a.open, s.s_end(), DS, Some(&cmap));
    let of = |c: &CooledInstant| cool_at(&c.rows, &c.open);
    let points = run.points.iter().map(|p| {
        let i = &p.at.inst;
        // `f` is all the fuel over all the face air here, as the reply's fuel column reads it.
        let f = if p.at.uncooled { i.f } else { p.at.fuel / i.mdot_air };
        TransientPoint { s: p.s, nu: i.nu, tt4: i.tt4, branch: i.branch, pi_c: i.pi_c, tau_c: i.tau_c, mdot_air: i.mdot_air, f,
                         tau_t: i.tau_t, phi: i.phi, sp_thrust: i.sp_thrust, m9: i.m9, pt9_over_p0: i.pt9_over_p0 }
    }).collect();
    let stop = run.stop.map(|SlamStop { s, nu, why }| {
        let f = one::Failure { message: why.0.clone(), nu, s };
        one::Stop { kind: one::classify_failure(&f), failure: one::Failure { message: message(&why.0, || words(why.clone())), ..f } }
    });
    let cool = CoolRun { design_air: e.design.total_share, start: of(&a), end: of(&b),
                         points: run.points.iter().map(|p| of(&p.at)).collect() };
    let m = &e.st.inner;
    Ok(Cooled::One(one::SlamOutcome { settings: *s, start, end, points, stop, tt2: a.inst.tt2, pt2: a.inst.pt2, tt2_d: m.tt2_d,
                                      mdot_corr_d: m.mdot_corr_d }, cool))
}

/// A mixed engine's steady point, refused where its drag beats its thrust (as *Fly it* does).
fn running(p: TwoCooledPoint) -> Result<TwoCooledPoint, DoesNotRun> {
    if p.point.thrust > 0.0 { Ok(p) } else { Err(crate::sandbox::fly_below_idle(p.point.thrust)) }
}

fn two_shafts(s: &SlamSettings) -> Result<Cooled, DoesNotRun> {
    let mixed = crate::sandbox_mixed_fly::mixed(&s.fly);
    let mut e = if mixed { crate::sandbox_mixed_fly::cooled_engine(&s.fly)? } else { two_solver(&s.fly)? };
    let rho = two::slam_rho(s)?;
    e.plant.inner.rho = rho;
    let fl = s.fly.flight();
    let end_at = |which: &str, tt4: f64| {
        let p = if mixed { e.try_mixed_point(&fl, tt4).map_err(crate::sandbox_mixed_fly::words).and_then(running) } else { e.try_point(&fl, tt4).map_err(two_words) };
        p.map_err(|x| end_words(which, tt4, x))
    };
    let (a, b) = (end_at("starting", s.from)?, end_at("final", s.to)?);
    let steady = |p: &TwoCooledPoint| {
        let (x, far) = (&p.point, p.point.station("4").far);
        two::TwoAt { tt4: x.tt4, nu_lp: x.n_fan_map, nu_hp: x.n_hp_map, pi_lpc: x.pi_f, pi_hpc: x.pi_hpc, phi_lp: x.phi_fan,
                     phi_hp: x.phi_hp, m_lp: x.n_fan_corr * x.phi_fan, m_hp: x.n_hp_corr * x.phi_hp, thrust: x.thrust,
                     mdot_air: x.mdot_core, alpha: x.alpha, fuel: (1.0 - p.total_share()) * far * x.mdot_core, far,
                     choked: x.core_exit.p9 > fl.p0 + 1e-6,
                     met: p.mixed.as_ref().map(|m| two::Met { pressure_ratio: m.pressure_ratio(), m6: m.detail.m_core, m16: m.detail.m_bypass }) }
    };
    let (start, end) = (steady(&a), steady(&b));
    two::fuel_reach(s.mode, start, end)?;
    // Rung 43's lean wall follows the run's leaner end, as on the uncooled slam (plan § 40): on the burner's mixture.
    let wall = 0.5 * start.far.min(end.far);
    let base = &e.plant.inner.inner.base;
    if s.mode == ThrottleMode::Fuel && wall < FuelTransientCore::F_FLOOR {
        base.lean_wall.set(Some(wall));
    }
    let schedule = throttle(s, (start.fuel, end.fuel));
    let run = e.slam(&fl, &schedule, &a, s.s_end(), DS);
    let at = |i: &TwoCooledInstant| two::TwoAt {
        tt4: i.tt4, nu_lp: i.nu[1], nu_hp: i.nu[0], pi_lpc: i.pi[1], pi_hpc: i.pi[0], phi_lp: i.phi[1], phi_hp: i.phi[0],
        m_lp: i.n[1] * i.phi[1], m_hp: i.n[0] * i.phi[0], thrust: i.sp_thrust * i.mdot, mdot_air: i.mdot, alpha: i.alpha, fuel: i.fuel, far: i.f,
        choked: i.choked, met: i.pipe.as_ref().map(two::Met::of),
    };
    let stop = run.stop.map(|SlamStop { s: when, nu, why }| {
        let burner_air = run.points.last().map_or((1.0 - a.total_share()) * start.mdot_air, |(_, i)| (1.0 - i.total_share()) * i.mdot);
        let x = match schedule(when) { Throttle::Fuel(w) => w / burner_air, Throttle::Tt4(_) => f64::NAN };
        let mut kind = two::classify_mixture(s.mode, &why.0, x, base.lean_wall.get());
        // Rung 40's closure words a flame-out as a bracket that failed. It is one where the temperature commanded has come
        // down to the air the compressors were just delivering: no fuel is left to burn (measured, anchor § 15).
        let tt3 = run.points.last().map_or(a.point.station("3").tt, |(_, i)| i.tt3);
        if kind == two::StopKind::Other && matches!(schedule(when), Throttle::Tt4(t) if t <= NO_FUEL * tt3) {
            kind = two::StopKind::FlameOut;
        }
        two::Stop { kind,
                    failure: two::Failure { message: message(&why.0, || two_words(why.clone())), nu_lp: nu[1], nu_hp: nu[0], s: when } }
    });
    let cool = CoolRun { design_air: e.design.total_share, start: cool_at(&a.rows, &a.open), end: cool_at(&b.rows, &b.open),
                         points: run.points.iter().map(|(_, i)| cool_at(&i.rows, &i.open)).collect() };
    let points = run.points.iter().map(|(s, i)| (*s, at(i))).collect();
    Ok(Cooled::Two(two::TwoSlamOutcome { settings: *s, start, end, points, stop, rho }, cool))
}

/// The uncooled slam's reply, plus `cooling`.
pub fn slam_json(c: &Cooled) -> Json {
    let (mut j, k, fly) = match c {
        Cooled::One(o, k) => (one::slam_json(o), k, &o.settings.fly),
        Cooled::Two(o, k) => (two::slam_json(o), k, &o.settings.fly),
    };
    let col = |f: &dyn Fn(&CoolAt) -> f64| Json::List(k.points.iter().map(|p| Json::Float(f(p))).collect());
    let end = |p: &CoolAt| jobj! { "air" => p.air, "over" => p.over, "switched" => Json::Int(p.switched as i64) };
    if let Json::Obj(kv) = &mut j {
        kv.push(("cooling".into(), jobj! {
            "mode" => key(fly.cooling), "design_air" => k.design_air, "start" => end(&k.start), "end" => end(&k.end),
            "air" => col(&|p| p.air), "over" => col(&|p| p.over),
            "switched" => Json::List(k.points.iter().map(|p| Json::Int(p.switched as i64)).collect()),
        }));
    }
    j
}

/// Run one cooled slam and reply.
pub fn slam(s: &SlamSettings) -> Result<Json, DoesNotRun> { run(s).map(|c| slam_json(&c)) }

/// The browser check's requests, appended last in `sandbox::check_requests`: both engines, both modes, both air settings, a
/// valve that switches, a run the cooling stops, and a refusal in words.
pub fn check_requests() -> Vec<String> {
    let ask = |s: SlamSettings| jobj! { "op" => "slam", "slam" => s.to_json() }.dump_compact();
    let (one, two) = (FlySettings::one_shaft(), FlySettings::defaults());
    let on = |base: FlySettings, gas, shares, mode, from, to| SlamSettings {
        fly: FlySettings { gas, tt4: to, cooling: Some(shares), ..base }, from, to, ramp: 0.5, settle: 1.0, mode, weights: false };
    let mut out = Vec::new();
    for base in [one, two] {
        for (gas, shares) in [(GasModel::ThermallyPerfect, Shares::ReSet), (GasModel::Reacting, Shares::Fixed)] {
            for mode in ThrottleMode::ALL { out.push(ask(on(base, gas, shares, mode, 1100.0, 1500.0))) }
        }
        out.push(ask(on(base, GasModel::Perfect, Shares::ReSet, ThrottleMode::Fuel, 1500.0, 1000.0)));
    }
    out.push(ask(on(two, GasModel::ThermallyPerfect, Shares::ReSet, ThrottleMode::Temperature, 1600.0, 1850.0)));   // its valve
    out.push(ask(SlamSettings { ramp: 0.1, ..on(one, GasModel::ThermallyPerfect, Shares::ReSet, ThrottleMode::Fuel, 900.0, 1700.0) }));
    let fan = FlySettings { design: Settings { alpha: 6.0, ..two.design }, ..two };
    out.push(ask(on(fan, GasModel::Perfect, Shares::ReSet, ThrottleMode::Fuel, 1100.0, 1500.0)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gas::Abort;

    /// A cooled refusal mid-run is its own kind, on both engines and both throttles, and reaches the page without its tag.
    #[test]
    fn a_cooling_stop_is_named_as_one() {
        let why = Abort("rung-112: at 2400 K the vanes need 51 % of the compressor's air".into());
        let f = one::Failure { message: why.0.clone(), nu: 1.0, s: 0.1 };
        assert_eq!(one::classify_failure(&f), one::StopKind::Cooling);
        for mode in ThrottleMode::ALL {
            assert_eq!(two::classify_mixture(mode, &why.0, 0.03, None), two::StopKind::Cooling);
        }
        for m in [message(&why.0, || words(why.clone())), message(&why.0, || two_words(why.clone()))] {
            assert!(!m.contains("rung-112") && m.contains("51 %"), "{m}");
        }
        assert_eq!(message("rung-35 fuel", || unreachable!()), "rung-35 fuel");
    }
}
