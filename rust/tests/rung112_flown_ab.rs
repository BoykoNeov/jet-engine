//! RUNG 112, part 10 — THE AFTERBURNER ON THE COOLED ENGINE, FLOWN (`src/cooled_afterburner.rs` behind `src/flown_cooling.rs`
//! and `src/flown_two_cooling.rs`). Anchor: `docs/plans/rung112-anchor-cooling-charged.md` § 19.

use turbojet::afterburner::{AbMode, Throat, TwoShaftFit};
use turbojet::charged_cooling::Charge;
use turbojet::flown_two_cooling::{FlownTwoCooling, TwoCooledPoint};
use turbojet::flown_cooling::{CooledInstant, FlownCooling, Hardware, Shares};
use turbojet::hp_vane::HpVane;
use turbojet::sandbox::{call, FlySettings, GasModel, MapShape, NozzleMode, Settings};
use turbojet::visuals::Json;

fn design(gas: GasModel, pi_c: f64, tt4: f64) -> Settings {
    Settings { gas, pi_c, tt4, pi_f: 1.0, nozzle: NozzleMode::Convergent, ..Settings::defaults() }
}
fn one(s: &Settings, ch: Charge, shares: Shares) -> FlownCooling {
    let hw = Hardware { pi_c: s.pi_c, tt4: s.tt4, losses: s.losses(), flight: s.flight(), mdot: s.mdot };
    FlownCooling::try_new(&GasModel::Equilibrium.gas(), &s.gas.gas(), hw, MapShape::Flow.map(), HpVane::Pin, ch, shares).unwrap()
        .with_afterburner(s.ab())
}
fn two(s: &Settings, ch: Charge, shares: Shares, throat: impl Fn(&FlownTwoCooling) -> Throat) -> FlownTwoCooling {
    let hw = Hardware { pi_c: s.pi_c, tt4: s.tt4, losses: s.losses(), flight: s.flight(), mdot: s.mdot };
    let map = MapShape::Flow.map().with_phi_surge(0.6);
    let e = FlownTwoCooling::try_new(&GasModel::Equilibrium.gas(), &s.gas.gas(), hw, s.fan(), map, map, HpVane::Pin, ch, shares).unwrap();
    let throat = throat(&e);
    e.with_afterburner(&s.flight(), TwoShaftFit { ab: s.ab(), throat, light_at: None })
}
fn thrust(p: &TwoCooledPoint) -> f64 { p.point.performance.specific_thrust }
fn tight() -> Charge { Charge { tol: 1e-10, ..Charge::default() } }
fn rel(a: f64, b: f64) -> f64 { a / b - 1.0 }
fn tsfc(p: &CooledInstant) -> f64 {
    let far = p.burnt.map_or(p.fuel / p.inst.mdot_air, |b| b.s7.far);
    far / p.inst.sp_thrust
}

/// At the design's own flight and throttle the flown engine IS the charged Design view's lit engine: thrust, fuel, both
/// Mach numbers — every gas, both share modes. *Held* at the area that engine's jet needs, solved from scratch, choked or
/// not; and *matched*, which finds that area itself while the nozzle chokes. (Below choke rung 102's dry throat, the core's
/// over `π_fh`, passes less than the core's: its unlit engine leaves the design point too, cooled or not.)
#[test]
fn at_its_design_point_it_is_the_lit_cooled_design() {
    for (gas, ch) in [(GasModel::Perfect, tight()), (GasModel::ThermallyPerfect, tight()), (GasModel::Reacting, tight()),
                      (GasModel::Equilibrium, Charge::default())] {
        for shares in [Shares::ReSet, Shares::Fixed] {
            for (standing, pi_c, tt4) in [(false, 10.0, 1500.0), (true, 2.4, 1250.0)] {
                let mut s = design(gas, pi_c, tt4);
                if standing { (s.t0, s.p0, s.m0, s.p_exit) = (288.15, 101_325.0, 0.0, 101_325.0) }
                let e = one(&s, ch, shares);
                let l = e.design.try_afterburn(&s.ab(), AbMode::Lit).unwrap();
                let x = &l.exit;
                let area = l.s7.mdot / (x.p9 / (e.design.gas.r_t_at(l.s7.far) * x.t9) * x.v9);
                let held = Throat::Held(area / e.fit.unwrap().a8_dry);
                for throat in [held, Throat::Match] {
                    if standing && throat == Throat::Match { continue }
                    let t0 = std::time::Instant::now();
                    let (p, _) = e.try_fitted(&s.flight(), tt4, None, AbMode::Lit, throat).unwrap();
                    let tol = if gas == GasModel::Equilibrium { 2e-5 } else { 2e-7 };
                    let b = p.burnt.unwrap();
                    let why = format!("{gas:?} {shares:?} standing {standing} {throat:?}: {:e} {:e} M6 {} {} throat {} [{} ms]",
                        rel(p.inst.sp_thrust, l.performance.specific_thrust), rel(tsfc(&p), l.performance.tsfc), b.detail.m6,
                        b.detail.m7, p.throat, t0.elapsed().as_millis());
                    println!("{why}");
                    assert!(rel(p.inst.sp_thrust, l.performance.specific_thrust).abs() < tol, "{why}");
                    assert!(rel(tsfc(&p), l.performance.tsfc).abs() < tol && rel(p.inst.mdot_air, s.mdot).abs() < tol, "{why}");
                    assert!((b.detail.m6 - s.m6).abs() < 1e-5 && (b.detail.m7 - l.detail.m7).abs() < 1e-5, "{why}");
                    let t = e.try_table(&s.flight(), p.clone()).unwrap();
                    assert!(t.stations.iter().any(|(n, x)| *n == "7" && x.tt == s.tt7), "{why}");
                    assert!(rel(t.performance.specific_thrust, p.inst.sp_thrust).abs() < 1e-10, "{why}");
                    assert!(rel(t.performance.tsfc, tsfc(&p)).abs() < 1e-10, "{why}");
                }
            }
        }
    }
}

/// The same on two shafts (the equilibrium gas is refused there, as without the cooling air).
#[test]
fn on_two_shafts_it_is_the_lit_cooled_design_too() {
    for gas in [GasModel::Perfect, GasModel::ThermallyPerfect, GasModel::Reacting] {
        for shares in [Shares::ReSet, Shares::Fixed] {
            for standing in [false, true] {
                let mut s = Settings { pi_f: 1.6, ..design(gas, 10.0, 1500.0) };
                if standing { (s.t0, s.p0, s.m0, s.p_exit, s.pi_c, s.pi_f, s.tt4) = (288.15, 101_325.0, 0.0, 101_325.0, 2.4, 1.2, 1250.0) }
                let lit = |e: &FlownTwoCooling| e.design.try_afterburn(&s.ab(), AbMode::Lit).unwrap();
                let held = |e: &FlownTwoCooling| {
                    let l = lit(e);
                    let area = l.s7.mdot / (l.exit.p9 / (e.design.gas.r_t_at(l.s7.far) * l.exit.t9) * l.exit.v9);
                    Throat::Held(area * s.ab().pi_fh / e.ft.map_core().unwrap().base.a8)
                };
                for matched in [false, true] {
                    if standing && matched { continue }
                    let e = two(&s, tight(), shares, |e| if matched { Throat::Match } else { held(e) });
                    let l = lit(&e);
                    let t0 = std::time::Instant::now();
                    let (p, dry) = e.try_fitted(&s.flight(), s.tt4, AbMode::Lit).unwrap();
                    let why = format!("{gas:?} {shares:?} standing {standing} matched {matched}: {:e} {:e} throat {} nu {} {} [{} ms]",
                        rel(thrust(&p), l.performance.specific_thrust), rel(p.point.performance.tsfc, l.performance.tsfc), p.throat,
                        p.point.n_hp_map, p.point.n_fan_map, t0.elapsed().as_millis());
                    println!("{why}");
                    assert!(e.design.total_share > 0.0 && dry.throat == 1.0, "{why}");
                    assert!(rel(thrust(&p), l.performance.specific_thrust).abs() < 2e-7, "{why}");
                    assert!(rel(p.point.performance.tsfc, l.performance.tsfc).abs() < 2e-7, "{why}");
                    assert!(rel(p.point.mdot_core, s.mdot).abs() < 2e-7 && (p.point.n_fan_map - 1.0).abs() < 2e-7, "{why}");
                    let b = p.burnt.unwrap();
                    assert!((b.detail.m6 - s.m6).abs() < 1e-6 && (b.detail.m7 - l.detail.m7).abs() < 1e-6, "{why}");
                }
            }
        }
    }
}

// ---------------------------------------------------------------- the page's engine: gates and predictions B1-B5

fn ask(s: &FlySettings) -> Json {
    let j = Json::parse(&call(&format!("{{\"op\":\"fly\",\"fly\":{}}}", s.to_json().dump_compact())));
    assert!(j.get("reason").is_none(), "{}", j.dump_compact());
    j
}
fn num(j: &Json, k: &str) -> f64 {
    match j.get(k) { Some(Json::Float(x)) => *x, Some(Json::Int(n)) => *n as f64, o => panic!("{k}: {o:?}") }
}
fn sub<'a>(j: &'a Json, k: &str) -> &'a Json { j.get(k).unwrap() }
fn rows(j: &Json) -> &[Json] { match sub(j, "cooling").get("rows") { Some(Json::List(r)) => r, _ => panic!() } }
fn shafts() -> [FlySettings; 2] {
    [FlySettings::one_shaft(), FlySettings::defaults()].map(|s| FlySettings { gas: GasModel::ThermallyPerfect, ..s })
}
fn lit(s: FlySettings, tt4: f64, tt7: f64, cooling: Option<Shares>, matched: bool) -> Json {
    ask(&FlySettings { tt4, tt7, cooling, ab: Some(AbMode::Lit), a8_match: matched, ..s })
}
/// Predictions B1-B5 (anchor § 19.2), registered before the code ran.
#[test]
fn the_predictions() {
    let mut met = [0; 5];
    let re = Some(Shares::ReSet);
    for (k, s) in shafts().into_iter().enumerate() {
        for tt4 in [1500.0, 1600.0, 1700.0] {
            let (c, u) = (lit(s, tt4, 2000.0, re, true), lit(s, tt4, 2000.0, None, true));
            println!("B1 {} shaft, {tt4}: {:+.2} %", k + 1, 100.0 * rel(num(&c, "tsfc"), num(&u, "tsfc")));
            met[0] += (num(&c, "tsfc") > num(&u, "tsfc")) as i32;
        }
        for tt7 in [1700.0, 1900.0, 2000.0] {
            for tt4 in [1500.0, 1700.0] {
                let [c, u] = [re, None].map(|c| num(sub(&lit(s, tt4, tt7, c, true), "afterburner"), "a8_ratio"));
                println!("B2 {} shaft, {tt4}/{tt7}: {c:.4} against {u:.4}", k + 1);
                met[1] += (c > u) as i32;
            }
            let [c, u] = [re, None].map(|c| lit(s, 1500.0, tt7, c, false));
            // The jet's push alone, the drag of the air taken in added back: why B3 misses where it does.
            let push = |r: &Json| {
                let (d, v0) = (sub(sub(r, "afterburner"), "dry"), num(r, "V0"));
                (num(r, "thrust") + num(r, "thrust") / num(r, "specific_thrust") * v0) / (num(d, "thrust") + num(d, "mdot") * v0)
            };
            println!("   push {:.4} against {:.4}", push(&c), push(&u));
            let gain = |r: &Json| num(r, "thrust") / num(sub(sub(r, "afterburner"), "dry"), "thrust");
            println!("B3 {} shaft, {tt7}: {:.4} against {:.4}", k + 1, gain(&c), gain(&u));
            met[2] += (gain(&c) < gain(&u)) as i32;
            let dry = ask(&FlySettings { tt4: 1500.0, cooling: re, ab: Some(AbMode::Unlit), ..s });
            let (a, b): (Vec<f64>, Vec<f64>) = rows(&c).iter().zip(rows(&dry)).map(|(a, b)| (num(a, "share"), num(b, "share"))).unzip();
            let last = b.iter().rposition(|e| *e > 0.0).unwrap();
            println!("B4 {} shaft, {tt7}: vane 1 {:.3} -> {:.3} %, row {last} {:.3} -> {:.3} %", k + 1, 100.0 * b[0], 100.0 * a[0], 100.0 * b[last], 100.0 * a[last]);
            met[3] += (a[0] < b[0]) as i32 + (a[last] > b[last]) as i32;
            let on = lit(s, 1500.0, tt7, Some(Shares::Fixed), false);
            let off = ask(&FlySettings { tt4: 1500.0, cooling: Some(Shares::Fixed), ab: Some(AbMode::Unlit), ..s });
            let metal = |r: &Json, k: usize| num(&rows(r)[k], "metal");
            let v = rows(&on).len() - 2;
            println!("B5 {} shaft, {tt7}: vane 1 {:.1} -> {:.1} K, last vane {:.1} -> {:.1} K", k + 1, metal(&off, 0), metal(&on, 0), metal(&off, v), metal(&on, v));
            met[4] += (metal(&on, 0) < metal(&off, 0)) as i32 + (metal(&on, v) > metal(&off, v)) as i32;
        }
    }
    println!("met: {met:?} of [6, 12, 6, 12, 12]");
    // B3 misses on one shaft at 1900 and 2000 K: the airflow falls more than the free-cooled engine's in every cell, but there
    // the jet's push falls by as much as its (within 0.3 %), and less air taken in is less drag. Held as measured.
    assert_eq!(met, [6, 12, 4, 12, 12]);
}

/// Unlit behind a choked nozzle the afterburner is a pressure loss the dry throat was sized for: today's cooled core, bit by
/// bit nearly. And the matched throat, held, gives that core back — so *match* moves nothing in it (every gas that is quick).
#[test]
fn unlit_it_is_todays_core_and_matched_it_stays_that_core() {
    for s in shafts() {
        for gas in [GasModel::Perfect, GasModel::ThermallyPerfect, GasModel::Reacting] {
            for shares in [Shares::ReSet, Shares::Fixed] {
                let s = FlySettings { gas, tt4: 1450.0, tt7: 1900.0, cooling: Some(shares), ..s };
                let core = |r: &Json| {
                    let mut v: Vec<f64> = rows(r).iter().map(|x| num(x, "share")).collect();
                    v.push(num(r, "thrust") / num(r, "specific_thrust"));
                    v
                };
                let near = |a: &Json, b: &Json, tol: f64| for (x, y) in core(a).iter().zip(core(b)) { assert!((x - y).abs() <= tol * y.max(0.01), "{x} {y}") };
                let today = ask(&s);
                let unlit = ask(&FlySettings { ab: Some(AbMode::Unlit), ..s });
                near(&unlit, &today, 3e-5);
                let m = ask(&FlySettings { ab: Some(AbMode::Lit), a8_match: true, ..s });
                near(&m, &unlit, 1e-12);
                let held = ask(&FlySettings { ab: Some(AbMode::Lit), a8_ratio: num(sub(&m, "afterburner"), "a8_ratio"), ..s });
                near(&held, &m, 3e-5);
                assert!(rel(num(&held, "thrust"), num(&m, "thrust")).abs() < 3e-5);
            }
        }
    }
}

/// No row takes air: the uncooled afterburning engine, on these throats, to the arithmetic's last digits.
#[test]
fn where_no_row_takes_air_it_is_the_uncooled_engines_reply() {
    for s in shafts() {
        let mut s = FlySettings { tt4: 900.0, tt7: 1500.0, ab: Some(AbMode::Lit), a8_ratio: 1.3, ..s };
        s.design.tt4 = 950.0;
        for (mode, matched) in [(AbMode::Unlit, false), (AbMode::Lit, false), (AbMode::Lit, true)] {
            let s = FlySettings { ab: Some(mode), a8_match: matched, a8_ratio: if mode == AbMode::Lit { 1.3 } else { 1.0 }, ..s };
            let (a, b) = (ask(&FlySettings { cooling: Some(Shares::ReSet), ..s }), ask(&s));
            for k in ["thrust", "tsfc", "fuel_flow", "V9", "p9"] { assert!(rel(num(&a, k), num(&b, k)).abs() < 1e-11, "{mode:?} {matched} {k}") }
            for k in ["f_ab", "M6", "a8_ratio"] {
                if mode == AbMode::Unlit { continue }                                   // null: nothing burns
                assert!(rel(num(sub(&a, "afterburner"), k), num(sub(&b, "afterburner"), k)).abs() < 1e-11, "{mode:?} {matched} {k}");
            }
            assert_eq!(num(sub(&a, "cooling"), "total"), 0.0);
        }
    }
}

/// Random engines, throttles, flights and throats above 1000 K, one shaft and two: nothing panics, and every stop is a sentence
/// about the engine or its chart, never the solver giving up. (7 500 more were run by hand when this was built.)
#[test]
fn no_random_engine_makes_the_solver_give_up() {
    let mut x = 0x9E37_79B9_u64;
    let mut u = move |a: f64, b: f64| {
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        a + (b - a) * ((x >> 11) as f64 / (1u64 << 53) as f64)
    };
    let engines: Vec<FlySettings> = (0..300).map(|_| {
        let two = u(0.0, 1.0) < 0.5;
        let pi_c = u(3.0, 30.0);
        let design = Settings { pi_c, tt4: u(1150.0, 2100.0), tt7: 2000.0, m6: u(0.05, 0.35), cool_stages: u(2.0, 5.0).floor(),
                                pi_f: if two { u(1.1, 3.0).min(0.8 * pi_c) } else { 1.0 }, ..Settings::defaults() };
        let lit = u(0.0, 1.0) < 0.8;
        FlySettings {
            design, gas: [GasModel::Perfect, GasModel::ThermallyPerfect, GasModel::Reacting][u(0.0, 3.0) as usize], tt4: u(1000.0, 2200.0),
            tt7: u(1700.0, 2300.0), ab: Some(if lit { AbMode::Lit } else { AbMode::Unlit }), m0: u(0.0, 1.8),
            cooling: Some(if u(0.0, 1.0) < 0.6 { Shares::ReSet } else { Shares::Fixed }),
            a8_ratio: if lit { u(1.0, 1.7) } else { 1.0 }, a8_match: lit && u(0.0, 1.0) < 0.35,
            ..if two { FlySettings::defaults() } else { FlySettings::one_shaft() }
        }
    }).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let ran = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|t| for _ in 0..4 {
        t.spawn(|| while let Some(s) = engines.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            let q = s.to_json().dump_compact();
            let j = Json::parse(&call(&format!("{{\"op\":\"fly\",\"fly\":{q}}}")));
            match j.get("reason") {
                Some(Json::Str(m)) => assert!(!["not settle", "non-finite", "not converge"].iter().any(|w| m.contains(w)), "{m}\n{q}"),
                _ => { ran.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }
            }
        });
    });
    println!("{ran:?} of 300 ran");
    assert!(ran.into_inner() > 250);
}

/// Closing the lit throat, the engine runs right up to a fold: each quarter of the way in, the shaft speed's distance to its last
/// value halves (a square root), and past it the reply says why. The loop used to run out of passes 0.3 % early here, still converging.
#[test]
fn a_closing_throat_runs_up_to_its_true_edge() {
    let d = Settings { pi_c: 27.101373142334246, tt4: 2013.407857598269, tt7: 2025.5273434109517, m6: 0.08051650689291362,
                       pi_f: 2.9167140444632498, cool_stages: 2.0, ..Settings::defaults() };
    let s = FlySettings { design: d, gas: GasModel::Reacting, tt4: 779.8898894613505, t0: 288.15, p0: 101_325.0, m0: 0.0, ab: Some(AbMode::Lit),
                          tt7: 2205.8622506484116, cooling: Some(Shares::Fixed), ..FlySettings::defaults() };
    let edge = 1.58870;
    let nu = |d: f64| num(sub(&ask(&FlySettings { a8_ratio: edge + d, ..s }), "two"), "nu_fan");
    let v: Vec<f64> = [0.032, 0.008, 0.002, 0.0005].map(nu).to_vec();
    let halves: Vec<f64> = v.windows(3).map(|w| (w[1] - w[2]) / (w[0] - w[1])).collect();
    println!("{v:?} {halves:?}");
    assert!(halves.iter().all(|h| (0.42..0.55).contains(h)), "{halves:?}");
    let q = FlySettings { a8_ratio: edge - 0.001, ..s }.to_json().dump_compact();
    assert!(call(&format!("{{\"op\":\"fly\",\"fly\":{q}}}")).contains("cannot get out"));
}
