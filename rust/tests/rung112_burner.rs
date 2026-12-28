//! RUNG 112, part 11 — the *Burner* view's nozzle reading on the cooled engine (D17; anchor § 20): the gates and the predictions.

use turbojet::engine::build_turbojet;
use turbojet::gas::{equilibrium_composition, m_air};
use turbojet::nox::m_no;
use turbojet::sandbox::{self, call, GasModel, NozzleMode, Settings};
use turbojet::sandbox_cooled_design::exhaust;
use turbojet::turbofan::build_turbofan;
use turbojet::visuals::Json;

const RICH: &str = "{\"phi_p\":1.5,\"J\":25,\"quench\":\"jets\",\"closure\":\"two_stream\"}";

fn num(j: &Json, k: &str) -> f64 {
    match j.get(k) { Some(Json::Float(x)) => *x, Some(Json::Int(n)) => *n as f64, o => panic!("{k}: {o:?} in {j:?}") }
}
fn raw(op: &str, s: &Settings, b: &str) -> String {
    call(&format!("{{\"op\":\"{op}\",\"axis\":\"phi\",\"settings\":{},\"burner\":{b}}}", s.to_json().dump_compact()))
}
fn ask(op: &str, s: &Settings, b: &str) -> Json {
    let j = Json::parse(&raw(op, s, b));
    assert_eq!(num(&j, "ok"), 1.0, "{op}: {j:?}");
    j
}
fn two() -> Settings { Settings { gas: GasModel::Equilibrium, cooling: true, ..Settings::defaults() } }
fn one() -> Settings { Settings { pi_f: 1.0, ..two() } }
fn close(a: f64, b: f64, tol: f64, what: &str) { assert!((a - b).abs() <= tol * b.abs(), "{what}: {a} against {b}") }

/// N3's size with the term § 20.4 left out: the equilibrium NO also follows `√(x_N2·x_O2)`, and the diluted gas holds more oxygen.
fn full_guess(s: &Settings, t9_uncooled: f64, t9_cooled: f64) -> f64 {
    let x = exhaust(s).unwrap();
    let burner = Json::parse(&raw("burner_inlet", s, "{}"));
    let root = |far, t, p| {
        let c = equilibrium_composition(far, t, p);
        let n: f64 = c.iter().map(|q| q.1).sum();
        let of = |k: &str| c.iter().find(|q| q.0 == k).unwrap().1 / n;
        (of("N2") * of("O2")).sqrt()
    };
    let (m, u) = (&x.mixed_at, (num(&burner, "far"), num(&burner, "Tt4"), num(&burner, "pt4")));
    (1.0 - x.total) * (10_900.0 * (t9_uncooled - t9_cooled) / (t9_uncooled * t9_cooled)).exp() * root(u.0, u.1, u.2) / root(m.far, m.tt, m.pt)
}

fn engines() -> [Settings; 6] {
    [one(), two(), Settings { alpha: 6.0, ..two() }, Settings { nozzle: NozzleMode::Convergent, tt4: 1900.0, ..two() },
     Settings { nozzle: NozzleMode::Convergent, ..one() }, Settings { cool_stages: 5.0, tt4: 1800.0, pi_c: 20.0, ..one() }]
}

/// N1: the frozen branch is the cooled engine's own nozzle — a wrong mixture, station or exit pressure would show here.
#[test]
fn the_frozen_jet_is_the_cooled_designs_own() {
    for s in engines() {
        let j = ask("burner_nozzle", &s, "{}");
        let o = sandbox::run(&s).unwrap();
        close(num(&j, "v9_frozen"), o.result.v9, 1e-6, "jet speed");
        close(num(&j, "t9_frozen"), o.result.t9, 1e-6, "jet temperature");
        close(num(&j, "air_share"), o.cooled.as_ref().unwrap().total, 1e-12, "air share");
        // Fitted or lit, an afterburner stands behind this reading.
        if s.alpha == 0.0 { assert_eq!(raw("burner_nozzle", &Settings { afterburner: true, ..s }, "{}"), raw("burner_nozzle", &s, "{}")) }
    }
}

/// The NO's moles survive the mixers: the emission index worked back from the exhaust is the burner's.
#[test]
fn the_exhaust_carries_the_burners_no_and_its_fuel() {
    for s in engines() {
        for b in ["{}", RICH] {
            let (z, x) = (ask("burner_nozzle", &s, b), exhaust(&s).unwrap());
            let m = &x.mixed_at;
            let n: f64 = equilibrium_composition(m.far, m.tt, m.pt).iter().map(|&(_, n)| n).sum();
            let ei = 1e6 * num(&z, "x_no_exhaust") * n * m_no() / (m.far * m_air());
            let burner = ask("burner", &s, b);
            close(ei, num(&burner, "ei_thermal"), 1e-9, "emission index");
            let a = ask("burner_air", &s, "{}");
            let burned = num(burner.get("inlet").unwrap(), "fuel_flow") * (1.0 - num(&a, "air_share"));
            close(num(&a, "fuel_flow"), burned, 1e-9, "fuel flow");
        }
    }
}

/// The burner does not hear the switch, even one whose cooled design is refused; a design that needs no air reads as today.
#[test]
fn the_burner_itself_never_moves_and_no_air_is_todays_reading() {
    let refused = Settings { cool_stages: 1.0, ..two() };
    for s in engines().into_iter().chain([refused]) {
        for op in ["burner", "burner_path", "burner_inlet", "burner_grid"] {
            assert_eq!(raw(op, &s, RICH), raw(op, &Settings { cooling: false, ..s }, RICH), "{op}");
        }
    }
    for op in ["burner_air", "burner_nozzle"] {
        let r = raw(op, &refused, "{}");
        assert!(r.contains("\"ok\":0") && r.contains("one turbine stage on each shaft"), "{r}");
    }
    let cool = Settings { tt4: 950.0, pi_c: 4.0, ..two() };
    let today = raw("burner_nozzle", &Settings { cooling: false, ..cool }, "{}");
    assert!(today.contains("\"ok\":1"), "{today}");
    assert_eq!(raw("burner_nozzle", &cool, "{}"), format!("{},\"air_share\":0.0}}", today.strip_suffix('}').unwrap()));
}

/// Uncooled: with bypass air the core nozzle is the turbofan's own, without any it is the plain turbojet's as ever.
#[test]
fn an_uncooled_turbofan_reads_its_own_core_nozzle() {
    let fan = Settings { cooling: false, alpha: 6.0, ..two() };
    let tf = build_turbofan(fan.gas.gas(), fan.pi_c, fan.tt4, fan.p0, fan.losses(), fan.fan()).try_run(&fan.flight(), fan.mdot).unwrap();
    let j = ask("burner_nozzle", &fan, "{}");
    close(num(&j, "v9_frozen"), tf.core.v9, 1e-6, "core jet");
    assert!(j.get("air_share").is_none());
    let none = Settings { alpha: 0.0, ..fan };
    let tj = build_turbojet(none.gas.gas(), none.pi_c, none.tt4, none.p0, none.losses()).run(&none.flight(), none.mdot);
    let k = ask("burner_nozzle", &none, "{}");
    close(num(&k, "v9_frozen"), tj.v9, 1e-6, "turbojet");
    assert!(tf.core.v9 < 0.8 * tj.v9, "the fan takes its work out of the core's jet: {} against {}", tf.core.v9, tj.v9);
}

/// Anchor § 20.4, N2–N5, scored as written.
#[test]
fn the_predictions() {
    let mut widen = Vec::new();
    for (name, base) in [("two", two()), ("one", one())] {
        let mut by_t = Vec::new();
        for tt4 in [1500.0, 1900.0] {
            let s = Settings { tt4, ..base };
            let (c, u) = (ask("burner_nozzle", &s, "{}"), ask("burner_nozzle", &Settings { cooling: false, ..s }, "{}"));
            let r = |k: &str| num(&c, k) / num(&u, k);
            let e = num(&c, "air_share");
            let (tc, tu) = (num(&c, "t9_frozen"), num(&u, "t9_frozen"));
            let guess = (1.0 - e) * (10_900.0 * (tu - tc) / (tu * tc)).exp();
            println!("{name} {tt4}: air {:.2} %, NO x{:.4} (1-e {:.4}), T9 {tu:.1}->{tc:.1}, max_a {:.3}->{:.3} x{:.3} (guess {guess:.3}), re-reacting {:.2e}->{:.2e} %, CO {:.2e}->{:.2e}",
                     100.0 * e, r("x_no_exhaust"), 1.0 - e, num(&u, "max_a"), num(&c, "max_a"), r("max_a"),
                     100.0 * num(&u, "dv9_frac"), 100.0 * num(&c, "dv9_frac"), num(&u, "co_fraction_entry"), num(&c, "co_fraction_entry"));
            // N2 as written missed at 1900 K (0.6 points, not 0.3). Its reason was the moles: burning CH2 adds half a mole of gas
            // per carbon, 0.5·28.96/14.03 per kg/kg of fuel, so the leaner gas has fewer moles per mole of air by that much.
            let f = num(ask("burner", &s, "{}").get("inlet").unwrap(), "far");
            let (over, law) = (r("x_no_exhaust") - (1.0 - e), 1.032 * f * e * (1.0 - e));
            println!("    N2 within 0.3 points: {}; over 1-e by {over:.5}, the fuel's own moles give {law:.5}", over.abs() < 0.003);
            assert!((over / law - 1.0).abs() < 0.1, "{over} against {law}");
            let full = full_guess(&s, tu, tc);
            println!("    N3 with the oxygen: {full:.3}");
            assert!(r("max_a") > 1.0, "N3 sign");
            assert!((r("max_a") / full - 1.0).abs() < 0.03, "{} against {full}", r("max_a"));
            assert!((r("max_a") / guess - 1.0).abs() < 1.0 / 3.0, "N3 size");
            if tt4 == 1900.0 { assert!(r("dv9_frac") < 0.5 && r("co_fraction_entry") < 0.5, "N4") }
            by_t.push((r("max_a"), e));
        }
        widen.push(by_t[1].0 > by_t[0].0 && by_t[1].1 > by_t[0].1);
    }
    println!("N5 (hotter widens both): {widen:?}");
}

/// Every design either reads or refuses in words; the readout's own limits (its 500 K floor) are the only traps, and each is
/// one the page has words for.
#[test]
fn random_designs_read_or_say_why() {
    let mut z = 0x9E37_79B9_7F4A_7C15u64;
    let mut u = |a: f64, b: f64| { z ^= z << 13; z ^= z >> 7; z ^= z << 17; a + (b - a) * (z >> 11) as f64 / (1u64 << 53) as f64 };
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let (mut ran, mut no, mut trap, mut bad) = (0, 0, 0, Vec::new());
    let (mut further, mut both, mut off) = (0, 0, 0.0f64);
    let mut air_no = 0;
    for k in 0..400 {
        let mut s = Settings { pi_c: u(3.0, 45.0), tt4: u(900.0, 2200.0), m0: u(0.0, 2.2), t0: u(216.0, 300.0), p0: u(12e3, 101e3),
                               pi_f: u(1.05, 2.5), cool_stages: u(2.0, 6.99).floor(), cool_loading: u(1.0, 2.5), cool_pre_swirl: u(0.0, 1.0), ..two() };
        if k % 3 == 0 { s.pi_f = 1.0 } else if k % 3 == 1 { s.alpha = u(0.0, 9.0) }
        if k % 2 == 0 { s.nozzle = NozzleMode::Convergent }
        // The cooled design itself never panics, so a trap below is the readout's own.
        let air = std::panic::catch_unwind(|| raw("burner_air", &s, "{}"));
        match &air { Ok(a) => air_no += a.contains("\"ok\":0") as i32, Err(_) => bad.push(format!("burner_air trapped: {s:?}")) }
        let sentence = |r: &str| r.contains("\"ok\":1") || r.contains("\"reason\":\"");
        match std::panic::catch_unwind(|| raw("burner_nozzle", &s, "{}")) {
            Ok(r) if !sentence(&r) || r.contains("NaN") => bad.push(r),
            Ok(r) if r.contains("\"ok\":1") => {
                ran += 1;
                let c = Json::parse(&r);
                let u = std::panic::catch_unwind(|| ask("burner_nozzle", &Settings { cooling: false, ..s }, "{}"));
                if let (true, Ok(u)) = (num(&c, "air_share") > 0.0, u) {
                    both += 1;
                    let more = num(&c, "max_a") > num(&u, "max_a");
                    further += more as i32;
                    // What decides: the dilution and the added oxygen against the colder jet's lower equilibrium.
                    let (tc, tu) = (num(&c, "t9_frozen"), num(&u, "t9_frozen"));
                    let (full, a) = (full_guess(&s, tu, tc), num(&c, "max_a") / num(&u, "max_a"));
                    off = off.max((a / full - 1.0).abs());
                    if !more { println!("closer: pi_c {:.1} T9 {tu:.0}->{tc:.0} air {:.3}: x{a:.3}, formula {full:.3}", s.pi_c, num(&c, "air_share")) }
                }
            }
            Ok(_) => no += 1,
            Err(e) => {
                let m = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|m| m.to_string())).unwrap_or_default();
                let words = turbojet::sandbox_burner::explain_burner(&m);
                // The same trap uncooled is today's; one only the cooled engine meets must be the readout's own floor.
                let today = std::panic::catch_unwind(|| raw("burner_nozzle", &Settings { cooling: false, ..s }, "{}")).is_err();
                if today || words.starts_with("The nozzle readout") { trap += 1 } else { bad.push(m) }
            }
        }
    }
    std::panic::set_hook(hook);
    println!("{ran} read, {no} refused, {trap} at the readout's own limits");
    println!("the air alone: {air_no} refused; N3's full formula is off by at most {:.1} %", 100.0 * off);
    println!("cooled, the exhaust NO is further above its equilibrium in {further} of {both}");
    assert!(bad.is_empty(), "{bad:#?}");
    // Not always: at a high pressure ratio the air costs so much turbine pressure that the jet comes out no colder.
    assert!(further < both && 10 * further > 9 * both, "the page says: usually");
    assert!(ran > 150, "{ran}");
}
