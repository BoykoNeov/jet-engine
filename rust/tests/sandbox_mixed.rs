//! RUNG 115 on the page (`sandbox_mixed`): the Design and Engine views with one exhaust.

use turbojet::mixer::{try_mixed, Mixer};
use turbojet::sandbox::{call, fly_precheck, run, DoesNotRun, FlySettings, GasModel, Settings};
use turbojet::sandbox_cutaway::cutaway;
use turbojet::sandbox_mixed::{check_requests, DESIGN_ONLY};
use turbojet::turbofan::build_turbofan;
use turbojet::visuals::Json;

fn mixed() -> Settings { Settings { alpha: 2.0, pi_f: 2.25, mixed: true, gas: GasModel::ThermallyPerfect, ..Settings::defaults() } }
fn num(j: &Json, path: &[&str]) -> f64 {
    let mut j = j;
    for k in path { j = j.get(k).unwrap_or_else(|| panic!("no {k}")) }
    match j { Json::Float(x) => *x, Json::Int(n) => *n as f64, o => panic!("{path:?}: {o:?}") }
}
fn ask(op: &str, s: &Settings) -> Json {
    Json::parse(&call(&format!(r#"{{"op":"{op}","settings":{}}}"#, s.to_json().dump_compact())))
}
fn why(s: &Settings) -> String { run(s).err().expect("refused").0 }

#[test]
fn the_switch_does_nothing_without_bypass_air_and_nothing_when_off() {
    let d = Settings::defaults();
    let (a, b) = (ask("run", &d), ask("run", &Settings { mixed: true, ..d }));
    for k in ["thrust", "tsfc", "V9"] { assert_eq!(num(&a, &[k]).to_bits(), num(&b, &[k]).to_bits()) }
    assert!(b.get("mixer").is_none());
    assert_eq!(ask("run", &Settings { mix_mach: 0.2, alpha: 2.0, ..d }).get("fan").unwrap().dump_compact(),
               ask("run", &Settings { alpha: 2.0, ..d }).get("fan").unwrap().dump_compact());
}

#[test]
fn the_view_shows_the_mixers_own_run() {
    for gas in GasModel::ALL {
        let s = Settings { gas, ..mixed() };
        let tf = build_turbofan(gas.gas(), s.pi_c, s.tt4, s.p0, s.losses(), s.fan());
        let r = try_mixed(&tf, &tf.core_to_4(&s.flight(), s.mdot), s.fan(), &Mixer::default()).unwrap();
        let j = ask("run", &s);
        let near = |x: f64, y: f64| assert!((x / y - 1.0).abs() < 1e-12, "{gas:?} {x} {y}");
        near(num(&j, &["tsfc"]), r.performance().tsfc);
        near(num(&j, &["thrust"]), r.performance().specific_thrust * 3.0 * s.mdot);
        near(num(&j, &["mixer", "M16"]), r.detail.m_bypass);
        near(num(&j, &["fuel_flow"]) / num(&j, &["thrust"]), num(&j, &["tsfc"]));
        // The pressure-counting split on one fully expanded jet is the model's own.
        near(num(&j, &["eta_thermal_eq"]), num(&j, &["eta_thermal"]));
        let (m, best) = (num(&j, &["mixer", "matched"]), num(&j, &["mixer", "best", "tsfc"]));
        assert!((2.1..2.4).contains(&m) && best <= num(&j, &["tsfc"]) && best < num(&j, &["mixer", "separate_best", "tsfc"]), "{gas:?}");
        let Some(Json::List(chart)) = j.get("mixer").unwrap().get("chart") else { panic!() };
        assert_eq!(chart.len(), 13);
        near(num(&chart[2], &["mixed", "tsfc"]), best);
        // Its thrust per core air: the best run's own.
        let b = try_mixed(&tf, &tf.core_to_4(&s.flight(), s.mdot), turbojet::turbofan::Fan { pi_f: num(&chart[2], &["mixed", "pi_f"]), ..s.fan() }, &Mixer::default()).unwrap();
        near(num(&chart[2], &["mixed", "st_core"]), 3.0 * b.performance().specific_thrust);
    }
}

#[test]
fn the_ts_diagram_runs_through_the_mixed_gas() {
    for s in [mixed(), Settings { cooling: true, ..mixed() }, Settings { gas: GasModel::Equilibrium, afterburner: true, ..mixed() }] {
        let o = run(&s).unwrap_or_else(|DoesNotRun(m)| panic!("{m}"));
        let labels: Vec<_> = o.ts.iter().map(|p| p.0).collect();
        let want: &[&str] = if s.cooling { &["0", "2", "25", "3", "4", "41", "45", "5", "6A", "9"] }
                            else if s.afterburner { &["0", "2", "3", "4", "5", "6A", "7", "9"] } else { &["0", "2", "3", "4", "5", "6A", "9"] };
        assert_eq!(labels, want);
        // The nozzle only loses pressure: the jet leaves at no less entropy than it had.
        let at = |l: &str| o.ts.iter().find(|p| p.0 == l).unwrap().1;
        assert!(at("9") >= at(if s.afterburner { "7" } else { "6A" }));
        assert_eq!(o.mixed.unwrap().ts_bypass.len(), 2);
    }
}

#[test]
fn the_afterburner_lights_behind_the_mixer_only() {
    let lit = Settings { afterburner: true, ..mixed() };
    for s in [lit, Settings { cooling: true, ..lit }, Settings { gas: GasModel::Equilibrium, ..lit }] {
        let j = ask("run", &s);
        let up = num(&j, &["thrust"]) / num(&j, &["afterburner", "none", "thrust"]);
        println!("lit: thrust x {up:.3}, throat x {:.3}", num(&j, &["afterburner", "a8_ratio"]));
        assert!((1.7..2.6).contains(&up));
        assert!(num(&j, &["afterburner", "a8_ratio"]) > 1.2);
        // One set of books: the fuel per kg of all the air, three times over in kg/s.
        assert!((num(&j, &["fuel_flow"]) / (s.mdot * 3.0) / (num(&j, &["afterburner", "f_main"]) + num(&j, &["afterburner", "f_ab"])) - 1.0).abs() < 1e-12);
    }
    assert!(why(&Settings { mixed: false, ..lit }).contains("Mix the exhaust"));
}

#[test]
fn a_fan_outside_the_window_is_told_the_window() {
    let s = Settings { pi_f: 1.6, ..mixed() };
    let m = why(&s);
    assert!(m.contains("drive it back up the duct") && m.contains("it runs with a fan pressure ratio from"), "{m}");
    println!("{m}\n{}", why(&Settings { pi_f: 3.6, ..s }));
    for s in [s, Settings { cooling: true, ..s }] {
        let j = ask("mixer_fan", &s);
        run(&Settings { pi_f: num(&j, &["matched"]), ..s }).unwrap_or_else(|DoesNotRun(m)| panic!("{m}"));
        run(&Settings { pi_f: num(&j, &["best"]), ..s }).unwrap_or_else(|DoesNotRun(m)| panic!("{m}"));
    }
    assert!(why(&Settings { alpha: 0.1, tt4: 1800.0, ..s }).contains("no fan pressure ratio up to 4"));
}

#[test]
fn the_off_design_views_say_it_is_not_built() {
    for ab in [false, true] {
        let e = fly_precheck(&FlySettings { design: Settings { afterburner: ab, ..mixed() }, ..FlySettings::defaults() });
        assert_eq!(e.unwrap_err().0, DESIGN_ONLY);
    }
    fly_precheck(&FlySettings { design: Settings { mixed: true, ..Settings::defaults() }, ..FlySettings::defaults() }).unwrap();
}

#[test]
fn the_engine_view_draws_no_fan_nozzle() {
    let c = cutaway(&mixed()).unwrap_or_else(|DoesNotRun(m)| panic!("{m}"));
    let f = c.fan.unwrap();
    assert!(f.throat.is_none() && f.r_tip > c.compressor.r_tip);
    // The fan is the one two nozzles would have.
    let sep = cutaway(&Settings { mixed: false, ..mixed() }).unwrap_or_else(|DoesNotRun(m)| panic!("{m}")).fan.unwrap();
    assert_eq!((f.r_tip.to_bits(), f.rpm.to_bits()), (sep.r_tip.to_bits(), sep.rpm.to_bits()));
}

#[test]
fn every_check_request_answers() {
    let mut refused = 0;
    for q in check_requests() {
        let t = std::time::Instant::now();
        let a = call(&q);
        let ok = matches!(Json::parse(&a).get("ok"), Some(Json::Int(1)));
        println!("{:6.0} ms {ok} {} -> {}", t.elapsed().as_secs_f64() * 1e3, &q[..q.len().min(150)], if ok { "" } else { &a });
        refused += !ok as usize;
    }
    assert_eq!(refused, 7);          // two fans outside the window, two knobs, no fan at all, the ideal twin's window, Fly it
}
