//! RUNG 112 on the page: *Fly it* with the turbine's cooling air charged (`src/sandbox_cooled_fly.rs`), one shaft and two, and
//! D46's running line on the equilibrium gas: the chosen point only by default, the whole line when asked.

use turbojet::flown_cooling::Shares;
use turbojet::afterburner::AbMode;
use turbojet::sandbox::{call, fly, DoesNotRun, FlySettings, GasModel, Settings, RUNNING_LINE_POINTS};
use turbojet::sandbox_transient::{slam, SlamSettings};
use turbojet::visuals::Json;

fn on(shares: Shares) -> FlySettings { FlySettings { cooling: Some(shares), ..FlySettings::one_shaft() } }
fn num(j: &Json, k: &str) -> f64 {
    match j.get(k) { Some(Json::Float(x)) => *x, Some(Json::Int(n)) => *n as f64, o => panic!("{k}: {o:?}") }
}
/// How far the hottest row is past its limit, K, as the page reads it.
fn over(r: &Json) -> f64 {
    let Some(Json::List(rows)) = r.get("cooling").unwrap().get("rows") else { panic!() };
    rows.iter().map(|q| num(q, "metal") - num(q, "limit")).fold(f64::NEG_INFINITY, f64::max)
}
fn ask(op: &str, s: &FlySettings) -> Json {
    Json::parse(&call(&format!("{{\"op\":\"{op}\",\"fly\":{}}}", s.to_json().dump_compact())))
}

#[test]
fn off_is_the_default_and_leaves_no_trace() {
    for s in [FlySettings::defaults(), FlySettings::one_shaft()] {
        assert!(s.cooling.is_none() && !s.cool_line_full);
        assert!(!s.to_json().dump_compact().contains("cool"));
    }
    let r = ask("fly", &FlySettings::one_shaft());
    assert!(num(&r, "ok") == 1.0 && r.get("cooling").is_none());
    for shares in [Shares::ReSet, Shares::Fixed] {
        for cool_line_full in [false, true] {
            let s = FlySettings { cool_line_full, ..on(shares) };
            assert_eq!(FlySettings::from_json(&Json::parse(&s.to_json().dump_compact())).unwrap(), s);
        }
    }
}

/// D46: only the cooled engine on the equilibrium gas goes without its line, and only until it is asked for.
#[test]
fn the_line_is_left_out_on_the_equilibrium_gas_only_and_only_by_default() {
    for gas in GasModel::ALL {
        for cooling in [None, Some(Shares::ReSet), Some(Shares::Fixed)] {
            for cool_line_full in [false, true] {
                let s = FlySettings { gas, cooling, cool_line_full, ..FlySettings::one_shaft() };
                let r = ask("running_grid", &s);
                if gas == GasModel::Equilibrium && cooling.is_some() && !cool_line_full {
                    assert!(matches!(r.get("no_line"), Some(Json::Str(m)) if m.contains("takes seconds") && m.contains("the whole line")));
                } else {
                    assert!(matches!(&r, Json::List(v) if v.len() == RUNNING_LINE_POINTS + 1), "{gas:?} {cooling:?} {cool_line_full}");
                }
            }
        }
    }
    // Two shafts are quick on this gas too, so their line is never left out.
    let r = ask("running_grid", &FlySettings { gas: GasModel::Equilibrium, ..two(0.0, Shares::ReSet) });
    assert!(matches!(&r, Json::List(v) if v.len() == RUNNING_LINE_POINTS + 1));
    // The point itself is worked out either way.
    let r = ask("fly", &FlySettings { gas: GasModel::Equilibrium, ..on(Shares::ReSet) });
    assert!(num(&r, "ok") == 1.0 && num(r.get("cooling").unwrap(), "total") > 0.05);
}

/// D38 through the page: at its own flight and throttle the flown engine is the cooled design the reply names.
#[test]
fn at_its_design_point_it_is_the_cooled_design() {
    for gas in [GasModel::Perfect, GasModel::ThermallyPerfect, GasModel::Reacting, GasModel::Equilibrium] {
        for shares in [Shares::ReSet, Shares::Fixed] {
            let r = ask("fly", &FlySettings { gas, ..on(shares) });
            let (c, d) = (r.get("cooling").unwrap(), r.get("design_point").unwrap());
            assert!((num(&r, "nu") - 1.0).abs() < 1e-5, "{gas:?} {shares:?}");
            assert!((num(&r, "thrust") / num(d, "thrust") - 1.0).abs() < 1e-5);
            assert!((num(&r, "spool_thrust") / num(&r, "thrust") - 1.0).abs() < 1e-9);
            assert!((num(c, "total") - num(c, "design_total")).abs() < 1e-5);
            assert!(over(&r).abs() < 0.1);
            let Some(Json::List(rows)) = c.get("rows") else { panic!() };
            assert_eq!(rows.len(), 6);
            let sum: f64 = rows.iter().map(|q| num(q, "share")).sum();
            assert!((sum - num(c, "total")).abs() < 1e-12);
        }
    }
}

/// Hot, the two settings part: re-set holds the metal, fixed goes over it. Cold, re-set takes no air and the gas readings
/// stay finite.
#[test]
fn hot_and_cold_read_as_the_module_says() {
    let at = |shares, tt4| ask("fly", &FlySettings { tt4, ..on(shares) });
    let (re, fi) = (at(Shares::ReSet, 1650.0), at(Shares::Fixed, 1650.0));
    let air = |r: &Json| num(r.get("cooling").unwrap(), "total");
    println!("1650 K: re-set {:.2} % over {:.2} K, fixed {:.2} % over {:.1} K", 100.0 * air(&re), over(&re), 100.0 * air(&fi), over(&fi));
    assert!(over(&re) < 0.1 && over(&fi) > 50.0 && air(&re) > air(&fi));
    assert!(air(&at(Shares::ReSet, 900.0)) == 0.0 && air(&at(Shares::Fixed, 900.0)) > 0.05);
}

/// The T–s chart reads station 5 on ITS mixture: the cooling air thinned the gas, so the jet's entropy cannot fall
/// below the turbine exit's by the change of mixture (it did, read at the burner's).
#[test]
fn the_entropy_of_the_thinned_gas_is_read_on_its_own_mixture() {
    for gas in [GasModel::ThermallyPerfect, GasModel::Reacting, GasModel::Equilibrium] {
        let o = fly(&FlySettings { gas, ..on(Shares::ReSet) }).unwrap_or_else(|DoesNotRun(m)| panic!("{m}"));
        assert!(o.result.station("5").far < o.result.station("4").far);
        let s = |l: &str| o.ts.iter().find(|p| p.0 == l).unwrap().1;
        // Station 5 to 9: a nozzle with total-pressure ratio π_n and no heat added: Δs = −R ln π_n.
        let ds = s("9") - s("5");
        let want = -287.0 * o.settings.design.pi_n.ln();
        assert!((ds / want - 1.0).abs() < 0.02, "{gas:?}: {ds} against {want}");
    }
}

/// A running-line point is the fly point, and the stall margin the shipped reading.
#[test]
fn a_running_point_is_the_fly_point() {
    let s = FlySettings { tt4: 1300.0, ..on(Shares::ReSet) };
    let (p, f) = (ask("running_point", &s), ask("fly", &s));
    for k in ["nu", "m_corr", "phi"] { assert_eq!(num(&p, k), num(&f, k)); }
    assert_eq!(num(&p, "sm_n"), num(f.get("stall").unwrap(), "sm_n"));
    assert_eq!(num(&p, "air"), num(f.get("cooling").unwrap(), "total"));
    // Rows that would need half the compressor's air end the line in words, not in a crash.
    let hot = ask("running_point", &FlySettings { tt4: 3300.0, m0: 2.0, ..s });
    assert!(num(&hot, "ok") == 0.0 && matches!(hot.get("reason"), Some(Json::Str(m)) if m.contains("needs 50.0 %")
                                               && !m.contains("rung-112")), "{hot:?}");
}

fn two(alpha: f64, shares: Shares) -> FlySettings {
    let d = FlySettings::defaults();
    FlySettings { cooling: Some(shares), design: Settings { alpha, ..d.design }, ..d }
}

/// Two shafts and the turbofan: rung 111's reply with the cooling beside it. At its design point it is the cooled design; hot,
/// re-set holds the metal and fixed does not; a running point is the fly point.
#[test]
fn two_shafts_fly_cooled() {
    for alpha in [0.0, 6.0] {
        for gas in GasModel::ALL {
            for shares in [Shares::ReSet, Shares::Fixed] {
                let s = FlySettings { gas, ..two(alpha, shares) };
                let r = ask("fly", &s);
                let (c, d, t) = (r.get("cooling").unwrap(), r.get("design_point").unwrap(), r.get("two").unwrap());
                assert!((num(&r, "thrust") / num(d, "thrust") - 1.0).abs() < 3e-5, "{alpha} {gas:?} {shares:?}");
                assert!((num(c, "total") - num(c, "design_total")).abs() < 1e-5 && num(c, "total") > 0.04 && over(&r).abs() < 0.1);
                assert!((num(t, "pi_f") / num(d, "pi_f") - 1.0).abs() < 3e-5);
                // The jet's entropy is read on the thinned gas: a nozzle only adds its pressure loss's.
                let o = turbojet::sandbox_cooled_fly::fly_two(&s).unwrap_or_else(|DoesNotRun(m)| panic!("{m}")).1;
                assert!(o.point.station("5").far < o.point.station("4").far && o.gas.is_some());
            }
        }
        let hot = |shares| ask("fly", &FlySettings { tt4: 1650.0, ..two(alpha, shares) });
        assert!(over(&hot(Shares::ReSet)) < 0.1 && over(&hot(Shares::Fixed)) > 50.0);
        let s = FlySettings { tt4: 1300.0, ..two(alpha, Shares::ReSet) };
        let (p, f) = (ask("running_point", &s), ask("fly", &s));
        assert_eq!(num(&p, "air"), num(f.get("cooling").unwrap(), "total"));
        for k in ["m_fan", "pi_f", "m_hp", "pi_hpc"] { assert_eq!(num(p.get("two").unwrap(), k), num(f.get("two").unwrap(), k), "{k}"); }
        // Cold, no row takes air.
        assert_eq!(num(ask("fly", &FlySettings { tt4: 900.0, ..s }).get("cooling").unwrap(), "total"), 0.0);
    }
}

/// A design too cool to need air is, on the page, today's two-shaft reply with a table beside it.
#[test]
fn a_two_shaft_design_that_needs_no_air_replies_as_today() {
    let mut s = two(1.0, Shares::ReSet);
    (s.design.tt4, s.tt4, s.gas) = (950.0, 900.0, GasModel::Reacting);
    let (mut a, b) = (ask("fly", &s), ask("fly", &FlySettings { cooling: None, ..s }));
    let Json::Obj(kv) = &mut a else { panic!() };
    kv.retain(|(k, _)| k != "cooling" && k != "fly");
    let mut b = b;
    let Json::Obj(kv) = &mut b else { panic!() };
    kv.retain(|(k, _)| k != "fly");
    assert_eq!(a.dump_compact(), b.dump_compact());
}

/// What it does not fly yet is refused in words.
#[test]
fn what_is_not_built_is_refused_in_words() {
    let no = |s: &FlySettings| match ask("fly", s).get("reason") { Some(Json::Str(m)) => m.clone(), o => panic!("{o:?}") };
    for s in [on(Shares::ReSet), two(0.0, Shares::ReSet)] {
        assert!(no(&FlySettings { ab: Some(AbMode::Lit), ..s }).contains("afterburner"));
        assert!(matches!(slam(&SlamSettings { fly: s, ..SlamSettings::defaults() }), Err(DoesNotRun(m)) if m.contains("cooling air")));
    }
    // The two-shaft engine's own refusals keep their words; below idle names no rung.
    let vanes = FlySettings { hp_vane: turbojet::hp_vane::HpVane::law(), ..two(6.0, Shares::ReSet) };
    assert_eq!(no(&vanes), no(&FlySettings { cooling: None, ..vanes }));
    let cold = no(&FlySettings { tt4: 750.0, t0: 288.15, p0: 101_325.0, m0: 0.0, ..two(6.0, Shares::Fixed) });
    println!("{cold}");
    assert!(cold.contains("idle") && !cold.contains("rung-"), "{cold}");
    assert!(FlySettings::from_json(&Json::parse(r#"{"cooling":"some"}"#)).is_err());
    assert!(FlySettings::from_json(&Json::parse(r#"{"cool_line":1}"#)).is_err());
}
