//! RUNG 111 — *Fly it* on two shafts (`rust/src/sandbox_two_shaft.rs`; `docs/rung111-spec.md`, the page half).

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::Instant;

use turbojet::sandbox::{call, FlySettings, GasModel, Settings};
use turbojet::visuals::Json;

fn quiet<T>(f: impl FnOnce() -> T) -> std::thread::Result<T> {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let r = catch_unwind(AssertUnwindSafe(f));
    std::panic::set_hook(hook);
    r
}

fn str_of(j: &Json, k: &str) -> String {
    match j.get(k) { Some(Json::Str(s)) => s.clone(), _ => String::new() }
}

/// The census the advisor asked for before any page work (2026-12-03): every two-shaft design the page offers by
/// default and rung 109's best fans, built at cruise and standing, on three gases, at five flights, over the whole
/// throttle slider — through the page's own request handler. Classifies every reply; asserts nothing yet.
#[test]
#[ignore]
fn probe_fly_two_census() {
    let d = Settings::defaults();
    let designs = [(0.0, 1.6), (2.0, 3.46), (6.0, 1.81), (10.0, 1.48), (6.0, 1.6)];
    let flights = [("design", d.t0, d.p0, d.m0), ("standing", 288.15, 101_325.0, 0.0), ("climb", 268.65, 70_108.0, 0.5),
                   ("high", 220.0, 25_000.0, 0.9), ("supersonic", 216.65, 22_632.1, 1.6)];
    let mut jobs = Vec::new();
    for g in [GasModel::Perfect, GasModel::ThermallyPerfect, GasModel::Equilibrium] {
        for built in ["cruise", "standing"] {
            for &(alpha, pi_f) in &designs {
                jobs.push((g, built, alpha, pi_f));
            }
        }
    }
    let tally = std::sync::Mutex::new(std::collections::BTreeMap::<String, (usize, f64)>::new());
    let slow = std::sync::Mutex::new(Vec::<(f64, String)>::new());
    std::thread::scope(|sc| {
        for chunk in jobs.chunks(jobs.len().div_ceil(14)) {
            let (tally, slow) = (&tally, &slow);
            sc.spawn(move || for &(g, built, alpha, pi_f) in chunk {
                let mut design = Settings { gas: g, alpha, pi_f, ..d };
                if built == "standing" { design = Settings { t0: 288.15, p0: 101_325.0, m0: 0.0, ..design } }
                let step = if g == GasModel::Equilibrium { 200.0 } else { 100.0 };
                let mut lines = Vec::new();
                for &(fname, t0, p0, m0) in &flights {
                    let mut tt4 = 600.0;
                    let mut line = format!("{g:?} {built}-built ({alpha},{pi_f}) {fname}:");
                    while tt4 <= 2400.0 {
                        let s = FlySettings { gas: g, t0, p0, m0, tt4, ..FlySettings::at_design(design) };
                        let req = format!(r#"{{"op":"fly","fly":{}}}"#, s.to_json().dump_compact());
                        let t = Instant::now();
                        let r = quiet(|| call(&req));
                        let secs = t.elapsed().as_secs_f64();
                        let class = match &r {
                            Err(_) => "PANIC".to_string(),
                            Ok(txt) if txt.contains("inf") || txt.contains("NaN") => "NONFINITE".to_string(),
                            Ok(txt) => {
                                let j = Json::parse(txt);
                                if matches!(j.get("ok"), Some(Json::Int(1))) {
                                    let two = j.get("two").cloned().unwrap_or(Json::Null);
                                    let k = |x: &str| str_of(two.get(x).unwrap_or(&Json::Null), "kind");
                                    format!("ok fan:{} hp:{}", k("stall_fan"), k("stall_hp"))
                                } else {
                                    let m = str_of(&j, "reason");
                                    let m = if m.is_empty() { str_of(&j, "error") } else { m };
                                    let head: String = m.chars().take(60).collect();
                                    let edge = if m.contains("rung-111:") { " [edge]" } else { "" };
                                    format!("refused {head}{edge}")
                                }
                            }
                        };
                        line.push_str(&format!(" {tt4:.0}:{}", &class[..class.len().min(12)]));
                        slow.lock().unwrap().push((secs, format!("{g:?} {built}-built ({alpha},{pi_f}) {fname} {tt4:.0}: {class}")));
                        let mut t = tally.lock().unwrap();
                        let e = t.entry(format!("{:<16} {class}", format!("{g:?}"))).or_insert((0, 0.0));
                        e.0 += 1;
                        e.1 = e.1.max(secs);
                        tt4 += step;
                    }
                    lines.push(line);
                }
                println!("{}", lines.join("\n"));
            });
        }
    });
    let mut sl = slow.into_inner().unwrap();
    sl.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("\nSLOWEST:");
    for (t, k) in sl.iter().take(25) { println!("  {t:>6.2} s  {k}") }
    let n = sl.len();
    let tp: Vec<f64> = sl.iter().filter(|(_, k)| k.starts_with("ThermallyPerfect")).map(|(t, _)| *t).collect();
    println!("thermally perfect: {} requests, {} over 1 s, {} over 0.5 s; all gases {n}", tp.len(),
             tp.iter().filter(|&&t| t > 1.0).count(), tp.iter().filter(|&&t| t > 0.5).count());
    println!("\nCENSUS (class: count, slowest s):");
    for (k, (n, s)) in tally.into_inner().unwrap() {
        println!("  {n:>5}  {s:>6.2}  {k}");
    }
}

/// The census again, one line per request to `CENSUS_OUT` (key, class, thrust, TSFC, seconds) — to compare two builds
/// (how `fast_joint` was measured against the plain loop: `sandbox_two_shaft::build`'s note).
#[test]
#[ignore]
fn probe_census_dump() {
    let out = std::env::var("CENSUS_OUT").expect("CENSUS_OUT");
    let d = Settings::defaults();
    let designs = [(0.0, 1.6), (2.0, 3.46), (6.0, 1.81), (10.0, 1.48), (6.0, 1.6)];
    let flights = [("design", d.t0, d.p0, d.m0), ("standing", 288.15, 101_325.0, 0.0), ("climb", 268.65, 70_108.0, 0.5),
                   ("high", 220.0, 25_000.0, 0.9), ("supersonic", 216.65, 22_632.1, 1.6)];
    let mut jobs = Vec::new();
    for g in [GasModel::Perfect, GasModel::ThermallyPerfect, GasModel::Equilibrium] {
        for built in ["cruise", "standing"] {
            for &(alpha, pi_f) in &designs {
                jobs.push((g, built, alpha, pi_f));
            }
        }
    }
    let rows = std::sync::Mutex::new(Vec::<String>::new());
    std::thread::scope(|sc| {
        for chunk in jobs.chunks(jobs.len().div_ceil(14)) {
            let rows = &rows;
            sc.spawn(move || for &(g, built, alpha, pi_f) in chunk {
                let mut design = Settings { gas: g, alpha, pi_f, ..d };
                if built == "standing" { design = Settings { t0: 288.15, p0: 101_325.0, m0: 0.0, ..design } }
                let step = if g == GasModel::Equilibrium { 200.0 } else { 100.0 };
                for &(fname, t0, p0, m0) in &flights {
                    let mut tt4 = 600.0;
                    while tt4 <= 2400.0 {
                        let s = FlySettings { gas: g, t0, p0, m0, tt4, ..FlySettings::at_design(design) };
                        let req = format!(r#"{{"op":"fly","fly":{}}}"#, s.to_json().dump_compact());
                        let t = Instant::now();
                        let r = quiet(|| call(&req));
                        let secs = t.elapsed().as_secs_f64();
                        let (class, thrust, tsfc) = match &r {
                            Err(_) => ("PANIC".to_string(), f64::NAN, f64::NAN),
                            Ok(txt) => {
                                let j = Json::parse(txt);
                                if matches!(j.get("ok"), Some(Json::Int(1))) {
                                    let two = j.get("two").cloned().unwrap_or(Json::Null);
                                    let k = |x: &str| str_of(two.get(x).unwrap_or(&Json::Null), "kind");
                                    (format!("ok fan:{} hp:{}", k("stall_fan"), k("stall_hp")), num(&j, "thrust"),
                                     num(&j, "tsfc"))
                                } else {
                                    let m = str_of(&j, "reason");
                                    let head: String = m.chars().take(70).collect();
                                    (format!("refused {head}"), f64::NAN, f64::NAN)
                                }
                            }
                        };
                        rows.lock().unwrap().push(format!("{g:?}|{built}|{alpha}|{pi_f}|{fname}|{tt4:.0}\t{class}\t{thrust:e}\t{tsfc:e}\t{secs:.3}"));
                        tt4 += step;
                    }
                }
            });
        }
    });
    let mut rows = rows.into_inner().unwrap();
    rows.sort();
    std::fs::write(&out, rows.join("\n") + "\n").unwrap();
    println!("{} rows to {out}", rows.len());
}

/// One request, timed, from `PROBE_POINT` = "alpha pi_f built(cruise|standing) t0 p0 m0 tt4" on the thermally perfect gas.
#[test]
#[ignore]
fn probe_one_point() {
    let v: Vec<String> = std::env::var("PROBE_POINT").expect("PROBE_POINT").split_whitespace().map(String::from).collect();
    let x = |i: usize| v[i].parse::<f64>().unwrap();
    let mut d = Settings { gas: GasModel::ThermallyPerfect, alpha: x(0), pi_f: x(1), ..Settings::defaults() };
    if v[2] == "standing" { d = Settings { t0: 288.15, p0: 101_325.0, m0: 0.0, ..d } }
    let s = FlySettings { gas: GasModel::ThermallyPerfect, t0: x(3), p0: x(4), m0: x(5), tt4: x(6), ..FlySettings::at_design(d) };
    turbojet::two_spool::counters::reset();
    let t = Instant::now();
    let r = call(&format!(r#"{{"op":"fly","fly":{}}}"#, s.to_json().dump_compact()));
    if let Ok(o) = std::env::var("PROBE_OUT") { std::fs::write(o, &r).unwrap() }
    println!("{:.0} ms, joint passes {}: {}", 1e3 * t.elapsed().as_secs_f64(),
             turbojet::two_spool::counters::cascade_calls(), &r[..r.len().min(400)]);
}

#[test]
#[ignore]
fn probe_one_equilibrium_point() {
    let d = Settings { gas: GasModel::Equilibrium, alpha: 6.0, pi_f: 1.6, ..Settings::defaults() };
    let s = FlySettings { tt4: 1200.0, ..FlySettings::at_design(d) };
    let s = FlySettings { gas: GasModel::Equilibrium, ..s };
    println!("{}", call(&format!(r#"{{"op":"fly","fly":{}}}"#, s.to_json().dump_compact())));
}

#[test]
#[ignore]
fn probe_timing_single_thread() {
    for (alpha, pi_f) in [(0.0, 1.6), (6.0, 1.6)] {
        let d = Settings { gas: GasModel::ThermallyPerfect, alpha, pi_f, ..Settings::defaults() };
        for (fname, t0, p0, m0) in [("design", d.t0, d.p0, d.m0), ("standing", 288.15, 101_325.0, 0.0)] {
            let mut line = format!("({alpha},{pi_f}) {fname}:");
            for tt4 in [1500.0, 1300.0, 1100.0, 1000.0, 900.0, 800.0, 700.0] {
                let s = FlySettings { gas: GasModel::ThermallyPerfect, t0, p0, m0, tt4, ..FlySettings::at_design(d) };
                let req = format!(r#"{{"op":"fly","fly":{}}}"#, s.to_json().dump_compact());
                let t = Instant::now();
                let r = call(&req);
                line.push_str(&format!(" {tt4:.0}:{:.0}ms{}", 1e3 * t.elapsed().as_secs_f64(),
                                       if r.contains("\"ok\":1") { "" } else { "(refused)" }));
            }
            println!("{line}");
        }
    }
    let s = FlySettings { gas: GasModel::ThermallyPerfect, ..FlySettings::at_design(Settings { gas: GasModel::ThermallyPerfect, pi_f: 1.0, ..Settings::defaults() }) };
    let t = Instant::now();
    let r = call(&format!(r#"{{"op":"fly","fly":{}}}"#, s.to_json().dump_compact()));
    println!("one shaft at design: {:.0} ms ok={}", 1e3 * t.elapsed().as_secs_f64(), r.contains("\"ok\":1"));
}

fn num(j: &Json, k: &str) -> f64 {
    match j.get(k) { Some(Json::Float(x)) => *x, Some(Json::Int(n)) => *n as f64, o => panic!("{k}: {o:?}") }
}
fn fly_reply(s: &FlySettings) -> Json { Json::parse(&call(&format!(r#"{{"op":"fly","fly":{}}}"#, s.to_json().dump_compact()))) }

/// Gate 11 (anchor § 2): *Fly it* opens on the Design run's point — the two-shaft engine flown at its own design flight
/// and throttle returns the design (convergent nozzle, the fly gas) to 1e-6 relative: thrust, TSFC, every station the
/// Design view shows; both charts at speed 1 and flow coefficient 1.
#[test]
fn gate11_two_shafts_open_on_the_design_point() {
    use turbojet::sandbox::NozzleMode;
    let rel = |a: f64, b: f64| (a - b).abs() / b.abs().max(1e-300);
    let mut n = 0;
    for g in [GasModel::Perfect, GasModel::ThermallyPerfect, GasModel::Equilibrium] {
        for (alpha, pi_f) in [(0.0, 1.6), (6.0, 1.6), (2.0, 3.46)] {
            let d = Settings { gas: g, alpha, pi_f, ..Settings::defaults() };
            let s = FlySettings { gas: g, ..FlySettings::at_design(d) };
            let r = fly_reply(&s);
            assert!(matches!(r.get("ok"), Some(Json::Int(1))), "({alpha},{pi_f}) {g:?}: {}", str_of(&r, "reason"));
            let run = Json::parse(&call(&format!(r#"{{"op":"run","settings":{}}}"#,
                                               Settings { nozzle: NozzleMode::Convergent, ..d }.to_json().dump_compact())));
            let dp = r.get("design_point").unwrap();
            let mut w: f64 = 0.0;
            for k in ["thrust", "tsfc"] {
                w = w.max(rel(num(&r, k), num(&run, k))).max(rel(num(dp, k), num(&run, k)));
            }
            let st = |j: &Json| match j.get("stations") { Some(Json::List(v)) => v.clone(), _ => vec![] };
            let (a, b) = (st(&r), st(&run));
            let mut shared = 0;
            for x in &b {
                let l = str_of(x, "label");
                if let Some(y) = a.iter().find(|y| str_of(y, "label") == l) {
                    w = w.max(rel(num(y, "Tt"), num(x, "Tt"))).max(rel(num(y, "pt"), num(x, "pt")));
                    shared += 1;
                }
            }
            assert_eq!(shared, b.len(), "every Design-view station is in the fly reply");
            let two = r.get("two").unwrap();
            for k in ["n_fan", "phi_fan", "n_hp", "phi_hp", "nu_fan", "nu_hp"] { w = w.max((num(two, k) - 1.0).abs()) }
            println!("gate 11: {g:?} ({alpha},{pi_f}): worst {w:.2e} over {shared} stations");
            assert!(w <= 1e-6, "{g:?} ({alpha},{pi_f}): {w:e}");
            n += 1;
        }
    }
    assert_eq!(n, 9);
}

/// Gate 10 (anchor § 2, D9): the two-shaft engine's refusals, in words, each through the page's own request.
#[test]
fn gate10_two_shaft_refusals_in_words() {
    use turbojet::afterburner::AbMode;
    use turbojet::hp_vane::HpVane;
    let d = Settings::defaults();
    let fan = Settings { alpha: 6.0, ..d };
    // Rung 111 step 4: the afterburner at bypass 0 flies (`tests/sandbox_two_slam.rs`); its two refusals take the old
    // "not wired yet" case's place.
    let cases: [(FlySettings, &str); 5] = [
        (FlySettings { ab: Some(AbMode::Lit), ..FlySettings::at_design(fan) }, "not modelled on a turbofan"),
        (FlySettings { ab: Some(AbMode::Lit), gas: GasModel::Equilibrium, ..FlySettings::at_design(d) },
         "not modelled on the equilibrium gas"),
        (FlySettings { ab: Some(AbMode::Unlit), a8_ratio: 1.3, ..FlySettings::at_design(d) }, "together with the afterburner's light-off"),
        (FlySettings { hp_vane: HpVane::law(), ..FlySettings::at_design(fan) }, "not built with a fan"),
        (FlySettings { phi_surge_fan: 1.2, ..FlySettings::at_design(fan) }, "fan's stall line must sit"),
    ];
    for (s, words) in cases {
        let r = fly_reply(&s);
        let m = str_of(&r, "reason");
        println!("gate 10: {m}");
        assert!(matches!(r.get("ok"), Some(Json::Int(0))) && m.contains(words), "{m}");
    }
}

/// A point past the fan's stall line goes out as words, never a number (the advisor's `-inf` trap): the census's one
/// case, design (10, 1.48) built at cruise, flown standing at 900 K on the thermally perfect gas.
#[test]
fn a_fan_past_its_stall_line_is_a_word() {
    let d = Settings { gas: GasModel::ThermallyPerfect, alpha: 10.0, pi_f: 1.48, ..Settings::defaults() };
    let s = FlySettings { gas: GasModel::ThermallyPerfect, t0: 288.15, p0: 101_325.0, m0: 0.0, tt4: 900.0,
                          ..FlySettings::at_design(d) };
    let txt = call(&format!(r#"{{"op":"fly","fly":{}}}"#, s.to_json().dump_compact()));
    assert!(!txt.contains("inf") && !txt.contains("NaN"), "a non-finite number in the reply");
    let r = Json::parse(&txt);
    let two = r.get("two").expect("flies");
    assert_eq!(str_of(two.get("stall_fan").unwrap(), "kind"), "past_stall_line");
}

#[test]
#[ignore]
fn probe_where_the_time_goes() {
    use turbojet::sandbox_two_shaft::build;
    for (alpha, pi_f, t0, p0, m0, tt4) in [(6.0, 1.6, None, None, None, 1300.0), (6.0, 1.6, Some(288.15), Some(101_325.0), Some(0.0), 900.0),
                                           (0.0, 1.6, Some(288.15), Some(101_325.0), Some(0.0), 700.0)] {
        let d = Settings { gas: GasModel::ThermallyPerfect, alpha, pi_f, ..Settings::defaults() };
        let b = FlySettings { gas: GasModel::ThermallyPerfect, tt4, ..FlySettings::at_design(d) };
        let s = FlySettings { t0: t0.unwrap_or(b.t0), p0: p0.unwrap_or(b.p0), m0: m0.unwrap_or(b.m0), ..b };
        let t = Instant::now();
        let fb = build(&s).unwrap();
        let tb = t.elapsed().as_secs_f64();
        turbojet::two_spool::counters::reset();
        let t = Instant::now();
        let st = fb.ft.try_stall(&s.flight(), s.tt4);
        let ts = t.elapsed().as_secs_f64();
        println!("  joint passes {}, turbine passes {}..{}", turbojet::two_spool::counters::cascade_calls(),
                 turbojet::two_spool::counters::turb_passes_min(), turbojet::two_spool::counters::turb_passes_max());
        let t = Instant::now();
        let st2 = fb.ft.try_stall(&s.flight(), s.tt4);
        let ts2 = t.elapsed().as_secs_f64();
        let t = Instant::now();
        let _ = call(&format!(r#"{{"op":"fly","fly":{}}}"#, s.to_json().dump_compact()));
        let tc = t.elapsed().as_secs_f64();
        println!("({alpha},{pi_f}) {tt4}: build {:.0} ms, stall {:.0} ms (again {:.0} ms), whole call {:.0} ms; ok {} {}",
                 tb * 1e3, ts * 1e3, ts2 * 1e3, tc * 1e3, st.is_ok(), st2.is_ok());
    }
}
