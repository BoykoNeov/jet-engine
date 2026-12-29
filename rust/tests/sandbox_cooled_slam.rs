//! RUNG 112, part 6 on the page: *Fly it*'s slam with the turbine's cooling air charged (`sandbox_cooled_slam`; anchor § 15).

use turbojet::flown_cooling::Shares;
use turbojet::sandbox::{call, FlySettings, GasModel, Settings};
use turbojet::sandbox_transient::{SlamSettings, ThrottleMode};
use turbojet::jobj;
use turbojet::visuals::Json;

fn slam(s: &SlamSettings) -> Json { Json::parse(&call(&jobj! { "op" => "slam", "slam" => s.to_json() }.dump_compact())) }
fn num(j: &Json, path: &str) -> f64 {
    let mut at = j;
    for k in path.split('.') { at = at.get(k).unwrap_or_else(|| panic!("no {path}")); }
    match at { Json::Float(x) => *x, Json::Int(n) => *n as f64, o => panic!("{path}: {o:?}") }
}
fn col(j: &Json, path: &str) -> Vec<f64> {
    let mut at = j;
    for k in path.split('.') { at = at.get(k).unwrap_or_else(|| panic!("no {path}")); }
    let Json::List(v) = at else { panic!("{path}") };
    v.iter().map(|x| match x { Json::Float(x) => *x, Json::Int(n) => *n as f64, o => panic!("{o:?}") }).collect()
}
fn text(j: &Json, path: &str) -> String {
    let mut at = j;
    for k in path.split('.') { at = at.get(k).unwrap_or_else(|| panic!("no {path} in {}", j.dump_compact())); }
    match at { Json::Str(s) => s.clone(), o => panic!("{path}: {o:?}") }
}
fn top(v: &[f64]) -> f64 { v.iter().copied().fold(f64::NEG_INFINITY, f64::max) }
fn engines() -> [FlySettings; 2] { [FlySettings::one_shaft(), FlySettings::defaults()] }
fn on(base: FlySettings, gas: GasModel, air: Shares, mode: ThrottleMode) -> SlamSettings {
    SlamSettings { fly: FlySettings { gas, cooling: Some(air), ..base }, mode, ..SlamSettings::defaults() }
}

/// Both engines, both modes, both air settings: the run starts at its steady start and heads for its steady end, those ends are
/// *Fly it*'s own points, the metal is held or not, and the fuel column runs between the two steady fuel flows.
#[test]
fn the_cooled_slam_runs_between_fly_its_own_points() {
    for base in engines() {
        for gas in [GasModel::ThermallyPerfect, GasModel::Reacting] {
            for air in [Shares::ReSet, Shares::Fixed] {
                for mode in ThrottleMode::ALL {
                    let s = on(base, gas, air, mode);
                    let r = slam(&s);
                    let tag = format!("{gas:?} {air:?} {mode:?}");
                    assert_eq!((num(&r, "ok"), num(&r, "stopped")), (1.0, 0.0), "{tag}");
                    let (n, over) = (num(&r, "expected_points") as usize, top(&col(&r, "cooling.over")));
                    for k in ["s", "Tt4", "thrust", "fuel", "cooling.air", "cooling.over", "cooling.switched"] {
                        assert_eq!(col(&r, k).len(), n, "{tag} {k}");
                    }
                    for (which, tt4, i) in [("start", s.from, 0), ("end", s.to, n - 1)] {
                        let f = Json::parse(&call(&jobj! { "op" => "fly", "fly" => FlySettings { tt4, ..s.fly }.to_json() }.dump_compact()));
                        assert!((num(&r, &format!("{which}.thrust")) / num(&f, "thrust") - 1.0).abs() < 1e-9);
                        assert!((num(&r, &format!("cooling.{which}.air")) - num(&f, "cooling.total")).abs() < 1e-9);
                        // TSFC times thrust is the fuel: the table's own books, not the slam's.
                        let fuel = num(&f, "tsfc") * num(&f, "thrust");
                        assert!((num(&r, &format!("{which}.fuel")) / fuel - 1.0).abs() < 1e-9, "{tag} {which}: {fuel}");
                        let bar = if i == 0 { 2e-5 } else { 0.03 };
                        assert!((col(&r, "thrust")[i] / num(&r, &format!("{which}.thrust")) - 1.0).abs() < bar, "{tag} {which}");
                    }
                    if mode == ThrottleMode::Fuel {
                        let fuel = col(&r, "fuel");
                        assert!((fuel[0] / num(&r, "start.fuel") - 1.0).abs() < 1e-9 && (fuel[n - 1] / num(&r, "end.fuel") - 1.0).abs() < 1e-9);
                        assert!(top(&col(&r, "Tt4")) > s.to + 50.0);
                        assert!(if air == Shares::ReSet { over < 0.1 } else { over > 30.0 }, "{tag}: {over}");
                    } else {
                        assert!(top(&col(&r, "Tt4")) <= s.to && over < 0.1, "{tag}: {over}");
                    }
                }
            }
        }
    }
}

/// THE REDUCE: a design that needs no air replies as today's slam (bit for bit on one shaft; on two the steady ends come from
/// *Fly it*'s solver instead of rung 40's, whose speeds differ in the tenth figure).
#[test]
fn a_design_that_needs_no_air_slams_as_today() {
    for base in engines() {
        for mode in ThrottleMode::ALL {
            let fly = FlySettings { cooling: Some(Shares::ReSet), design: Settings { tt4: 950.0, ..base.design }, ..base };
            let s = SlamSettings { fly, from: 850.0, to: 950.0, mode, settle: 1.0, ..SlamSettings::defaults() };
            let (a, b) = (slam(&s), slam(&SlamSettings { fly: FlySettings { cooling: None, ..fly }, ..s }));
            assert_eq!(top(&col(&a, "cooling.air")), 0.0);
            let shaft: &[&str] = if a.get("two").is_some() { &["two.nu_lp", "two.nu_hp", "two.phi_lp", "two.m_hp"] } else { &["nu", "phi", "m_corr", "M9"] };
            let bar = if a.get("two").is_some() { 1e-8 } else { 0.0 };
            for k in ["s", "Tt4", "thrust", "fuel", "mdot_air", "choked"].iter().chain(shaft) {
                let (x, y) = (col(&a, k), col(&b, k));
                assert!(x.len() == y.len() && x.iter().zip(&y).all(|(p, q)| (p - q).abs() <= bar * q.abs()), "{mode:?} {k}");
            }
        }
    }
}

/// A run that ends early keeps its points and says why; an end that does not run is named; what is not built is refused.
/// (The cooling itself never stopped one in 576 hot slams of the opening technology: the fuel wall comes first. Its own
/// kind is a safety net, gated in `sandbox_cooled_slam`'s unit test.)
#[test]
fn stops_and_refusals_are_in_words() {
    for (base, kind) in engines().into_iter().zip(["fuel_cap", "rich"]) {
        let r = slam(&SlamSettings { from: 900.0, to: 1700.0, ramp: 0.02,
                                     ..on(base, GasModel::Perfect, Shares::ReSet, ThrottleMode::Fuel) });
        assert_eq!((num(&r, "ok"), num(&r, "stopped"), text(&r, "stop.kind").as_str()), (1.0, 1.0, kind));
        assert_eq!(col(&r, "s").len(), col(&r, "cooling.air").len());
        let eq = slam(&on(base, GasModel::Equilibrium, Shares::ReSet, ThrottleMode::Temperature));
        assert!(text(&eq, "reason").contains("equilibrium gas"));
    }
    // Rung 40 words a flame-out as a bracket that failed; the page names it (the temperature commanded is the compressors' own).
    let cut = FlySettings { gas: GasModel::Perfect, t0: 216.65, p0: 12_000.0, m0: 2.2, cooling: Some(Shares::Fixed),
                            design: Settings { pi_c: 25.0, tt4: 1800.0, ..FlySettings::defaults().design }, ..FlySettings::defaults() };
    let r = slam(&SlamSettings { fly: cut, from: 1500.0, to: 800.0, ramp: 0.02, settle: 2.0, mode: ThrottleMode::Temperature, weights: false });
    assert_eq!(text(&r, "stop.kind"), "flame_out");
    let d = FlySettings::defaults();
    // Hotter than two shafts can cool: refused at the end it belongs to, without the model's tag.
    let r = slam(&SlamSettings { from: 1500.0, to: 3000.0, ..on(d, GasModel::Perfect, Shares::ReSet, ThrottleMode::Temperature) });
    assert!(text(&r, "reason").starts_with("At the final throttle (3000 K)") && !text(&r, "reason").contains("rung-112"));
}

/// RUNG 114: a cooled turbofan slams, its bypass ratio beside the cooling; an engine without a fan gains no key.
#[test]
fn a_cooled_turbofan_slams() {
    let d = FlySettings::defaults();
    let fan = FlySettings { design: Settings { alpha: 6.0, ..d.design }, ..d };
    for mode in ThrottleMode::ALL {
        let r = slam(&on(fan, GasModel::Perfect, Shares::ReSet, mode));
        assert_eq!((num(&r, "ok"), num(&r, "stopped")), (1.0, 0.0), "{:.300}", r.dump_compact());
        let n = col(&r, "s").len();
        assert!(col(&r, "alpha").len() == n && col(&r, "cooling.air").len() == n && num(&r, "start.alpha") > num(&r, "end.alpha"));
        let (a, end) = (col(&r, "thrust"), num(&r, "end.thrust"));
        assert!((a[0] / num(&r, "start.thrust") - 1.0).abs() < 1e-6, "the run starts on Fly it's steady point: {} {}", a[0], num(&r, "start.thrust"));
        assert!((a[n - 1] / end - 1.0).abs() < 0.02, "{} -> {end}", a[n - 1]);
    }
    assert!(slam(&on(d, GasModel::Perfect, Shares::ReSet, ThrottleMode::Fuel)).get("alpha").is_none());
}

/// Two cooled slams that PANICKED until 2026-12-27: a fuel-metered trial burning past the gas tables' 4000 K (it runs),
/// and a design with next to no thrust (refused in words).
#[test]
fn a_cooled_slam_whose_trial_point_leaves_the_tables_runs_and_a_thrustless_design_is_refused() {
    let reply = |s: &SlamSettings| turbojet::sandbox::call(&turbojet::jobj! { "op" => "slam", "slam" => s.to_json() }.dump_compact());
    let d = |pi_c, tt4, pi_f| Settings { pi_c, tt4, pi_f, ..Settings::defaults() };
    let fly = FlySettings { gas: GasModel::Reacting, design: d(38.03588178001821, 1075.0206545630647, 1.905904881213512),
                            t0: 219.83440491339744, p0: 97641.87514300543, m0: 1.725394780481829,
                            cooling: Some(Shares::Fixed), ..FlySettings::defaults() };
    let s = SlamSettings { fly, from: 2275.9373672586976, to: 2082.505504578254, ramp: 0.98, settle: 0.5, mode: ThrottleMode::Fuel, weights: false };
    assert!(reply(&s).starts_with("{\"ok\":1"), "{:.300}", reply(&s));
    let fly = FlySettings { gas: GasModel::Perfect, design: d(37.94703313112846, 1003.2606386572139, 1.0),
                            t0: 226.2274833778746, p0: 32265.694068711877, m0: 0.0, cooling: Some(Shares::ReSet), ..fly };
    let r = reply(&SlamSettings { fly, from: 1813.5, to: 1936.5, mode: ThrottleMode::Temperature, ..s });
    assert!(r.starts_with("{\"ok\":0,\"reason\":\"The cooled design does not run: The efficiency bookkeeping failed"), "{r:.300}");
}
