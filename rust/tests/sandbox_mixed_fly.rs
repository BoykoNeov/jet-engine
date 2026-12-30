//! RUNG 116 on the page: *Fly it* with a mixed exhaust — the design comes back at its own point, the reply is the model's, the engine
//! with two nozzles beside it is the page's own, the views that cannot fly it say so, and every request the browser check asks answers.

use turbojet::afterburner::AbMode;
use turbojet::flown_cooling::Shares;
use turbojet::sandbox::{call, run, DoesNotRun, FlySettings, GasModel, NozzleMode, Settings};
use turbojet::sandbox_mixed_fly::{check_requests, engine, fly_json};
use turbojet::sandbox_transient::{SlamSettings, ThrottleMode};
use turbojet::visuals::Json;

fn design() -> Settings { Settings { alpha: 2.0, pi_f: 2.25, mixed: true, ..Settings::defaults() } }
fn on() -> FlySettings { FlySettings::at_design(design()) }

fn num(j: &Json, path: &[&str]) -> f64 {
    let at = path.iter().fold(Some(j), |j, k| j.and_then(|j| j.get(k)));
    match at { Some(Json::Float(x)) => *x, Some(Json::Int(n)) => *n as f64, o => panic!("{path:?}: {o:?}") }
}
fn reply(s: &FlySettings) -> Json { fly_json(s).unwrap_or_else(|DoesNotRun(m)| panic!("{m}")) }
fn rel(a: f64, b: f64) -> f64 { (a - b).abs() / b.abs() }

#[test]
fn at_the_design_it_is_the_design_views_engine() {
    for gas in [GasModel::Perfect, GasModel::ThermallyPerfect, GasModel::Equilibrium] {
        for cooling in [None, Some(Shares::ReSet)] {
            // The Design view on the same gas and nozzle; with the cooling air, the turbine that needs it charged.
            let d = Settings { gas, nozzle: NozzleMode::Convergent, cooling: cooling.is_some(), ..design() };
            let o = run(&d).unwrap_or_else(|DoesNotRun(m)| panic!("{m}"));
            let j = reply(&FlySettings { gas, cooling, design: Settings { gas, ..design() }, ..on() });
            let p = &o.result.performance;
            let off = [rel(num(&j, &["tsfc"]), p.tsfc), rel(num(&j, &["thrust"]), p.specific_thrust * o.air()), rel(num(&j, &["mixer", "alpha"]), 2.0),
                       rel(num(&j, &["mixer", "M6"]), 0.4), rel(num(&j, &["mixer", "pressure_ratio"]), num(&j, &["mixer", "design", "pressure_ratio"]))];
            println!("{gas:?} {cooling:?}: {off:?}");
            // (The Design view settles its cooling air to 1e-6 of a share; the flown engine's own design, to 1e-10.)
            assert!(off.iter().all(|x| *x < if cooling.is_some() { 2e-6 } else { 1e-7 }));
            // The diagram's own stations are there: the bypass air's two and the mixed gas.
            let Some(Json::List(st)) = j.get("stations") else { panic!() };
            let names: Vec<_> = st.iter().filter_map(|s| match s.get("label") { Some(Json::Str(l)) => Some(l.as_str()), _ => None }).collect();
            assert_eq!(names, ["0", "2", "25", "3", "4", "45", "5", "6A", "9", "13", "16"]);
        }
    }
}

#[test]
fn throttled_back_the_reply_is_the_model_and_the_bypass_air_takes_the_room() {
    for cooling in [None, Some(Shares::ReSet)] {
        let s = FlySettings { tt4: 1250.0, cooling, ..on() };
        let (j, e) = (reply(&s), engine(&s).unwrap_or_else(|DoesNotRun(m)| panic!("{m}")));
        let p = e.fly(&s).unwrap_or_else(|DoesNotRun(m)| panic!("{m}")).point;
        assert!(rel(num(&j, &["thrust"]), p.point.thrust) < 1e-13 && num(&j, &["mixer", "M16"]) == p.detail.m_bypass);
        let two = FlySettings { design: Settings { mixed: false, ..design() }, ..s };
        let two = Json::parse(&call(&format!("{{\"op\":\"fly\",\"fly\":{}}}", two.to_json().dump_compact())));
        for (a, b) in [("thrust", vec!["thrust"]), ("tsfc", vec!["tsfc"]), ("alpha", vec!["two", "alpha"]), ("sm_fan", vec!["two", "stall_fan", "sm_n"])] {
            assert_eq!(num(&j, &["mixer", "two_nozzles", a]), num(&two, &b), "{a}");
        }
        assert!(num(&j, &["mixer", "alpha"]) > num(&two, &["two", "alpha"]) && num(&two, &["two", "alpha"]) > 2.0);
    }
}

#[test]
fn an_afterburner_lights_on_every_gas() {
    for gas in GasModel::ALL {
        let s = FlySettings { gas, tt4: 1350.0, ab: Some(AbMode::Lit), a8_match: true, ..on() };
        let j = reply(&s);
        let gain = num(&j, &["thrust"]) / num(&j, &["afterburner", "dry", "thrust"]);
        println!("{gas:?}: thrust x{gain:.3} throat x{:.3}", num(&j, &["afterburner", "a8_ratio"]));
        assert!(gain > 2.0 && num(&j, &["afterburner", "a8_ratio"]) > 2.0);
        // Opened by the rule, nothing ahead of the duct moves; the fuel split adds to the jet's.
        let dry = reply(&FlySettings { ab: Some(AbMode::Unlit), a8_match: false, ..s });
        assert_eq!(num(&j, &["mixer", "alpha"]), num(&dry, &["mixer", "alpha"]));
        let far = num(&j, &["afterburner", "f_main"]) + num(&j, &["afterburner", "f_ab"]);
        assert!(rel(far * num(&j, &["mixer", "mdot_total"]), num(&j, &["fuel_flow"])) < 1e-12);
    }
}

/// RUNG 117: the slam runs, both throttles, cooled and not; it starts and ends at *Fly it*'s own points; how the streams meet comes with it.
#[test]
fn the_slam_runs_from_and_to_fly_its_points() {
    let work = |cooling: Option<Shares>, mode: ThrottleMode| {
        let s = SlamSettings { fly: FlySettings { cooling, ..on() }, mode, ramp: 0.5, settle: 4.0, ..SlamSettings::defaults() };
        let a = Json::parse(&call(&format!("{{\"op\":\"slam\",\"slam\":{}}}", s.to_json().dump_compact())));
        assert_eq!(a.get("stopped"), Some(&Json::Int(0)), "{:?}", a.get("reason"));
        for (end, tt4) in [("start", s.from), ("end", s.to)] {
            let f = reply(&FlySettings { tt4, ..s.fly });
            let w = [rel(num(&a, &[end, "thrust"]), num(&f, &["thrust"])), rel(num(&a, &[end, "alpha"]), num(&f, &["mixer", "alpha"])),
                     rel(num(&a, &[end, "mixer", "M6"]), num(&f, &["mixer", "M6"])),
                     rel(num(&a, &[end, "mixer", "pressure_ratio"]), num(&f, &["mixer", "pressure_ratio"]))].into_iter().fold(0.0, f64::max);
            assert!(w < 1e-6, "{cooling:?} {mode:?} {end}: {w:e}");
        }
        let last = |k: &[&str]| match k.iter().try_fold(&a, |j, k| j.get(k)).unwrap() { Json::List(v) => match v.last().unwrap() { Json::Float(x) => *x, _ => f64::NAN }, _ => f64::NAN };
        assert!(rel(last(&["thrust"]), num(&a, &["end", "thrust"])) < 0.02 && rel(last(&["mixer", "M16"]), num(&a, &["end", "mixer", "M16"])) < 0.02);
    };
    std::thread::scope(|sc| for cooling in [None, Some(Shares::ReSet)] { for mode in ThrottleMode::ALL { sc.spawn(move || work(cooling, mode)); } });
}

/// The rotors stand ahead of the pipe: weighed with it, cooled or not. The afterburner stays refused in a slam.
#[test]
fn the_rotors_are_weighed_and_a_lit_slam_is_refused() {
    let ask = |op: &str, k: &str, j: Json| Json::parse(&call(&format!("{{\"op\":\"{op}\",\"{k}\":{}}}", j.dump_compact())));
    for cooling in [None, Some(Shares::ReSet)] {
        let a = ask("rotors", "fly", FlySettings { cooling, ..on() }.to_json());
        assert!(num(&a, &["rho"]) > 1.0);
    }
    let lit = SlamSettings { fly: FlySettings { ab: Some(AbMode::Lit), ..on() }, ..SlamSettings::defaults() };
    match ask("slam", "slam", lit.to_json()).get("reason") { Some(Json::Str(m)) => assert!(m.contains("without an afterburner"), "{m}"), x => panic!("{x:?}") }
}

#[test]
fn every_check_request_answers() {
    let all = check_requests();
    let mut why = vec![];
    std::thread::scope(|sc| {
        let h: Vec<_> = all.chunks(all.len().div_ceil(4)).map(|c| sc.spawn(move || c.iter().map(|q| call(q)).collect::<Vec<_>>())).collect();
        for (q, a) in all.iter().zip(h.into_iter().flat_map(|h| h.join().unwrap())) {
            let j = Json::parse(&a);
            assert!(!a.contains("panick") && !a.contains("rung-116"), "{q}\n{a}");
            if let Some(Json::Str(m)) = j.get("reason") { why.push(m.clone()) }
        }
    });
    for m in &why { println!("{m}") }
    assert_eq!(why.len(), 4);
}
