//! Rung 112 part 5 — the turbine's cooling air charged on the sandbox's *Design* and *Engine* views
//! (`src/sandbox_cooled_design.rs`, `src/sandbox_cutaway.rs`). Plan: `docs/plans/rung112-anchor-cooling-charged.md` § 14.

use turbojet::charged_cooling::Charge;
use turbojet::sandbox::{self, FlySettings, GasModel, NozzleMode, Settings};
use turbojet::sandbox_cutaway::{self as cut, cooled_check_designs};
use turbojet::visuals::Json;

fn ask(op: &str, s: &Settings) -> Json {
    Json::parse(&sandbox::call(&format!("{{\"op\":\"{op}\",\"settings\":{}}}", s.to_json().dump_compact())))
}
fn num(j: &Json, path: &[&str]) -> f64 {
    let mut v = j;
    for k in path { v = v.get(k).unwrap_or_else(|| panic!("no {path:?} in the reply")); }
    match v { Json::Float(x) => *x, Json::Int(n) => *n as f64, o => panic!("{path:?} is {o:?}, not a number") }
}
fn list<'a>(j: &'a Json, k: &str) -> &'a [Json] {
    match j.get(k) { Some(Json::List(v)) => v, o => panic!("{k} is {o:?}, not a list") }
}
fn reason(j: &Json) -> &str { match j.get("reason") { Some(Json::Str(m)) => m, o => panic!("no reason: {o:?}") } }
fn cooled() -> Settings { Settings { cooling: true, ..Settings::defaults() } }
fn without(j: &Json, drop: &[&str]) -> String {
    let Json::Obj(kv) = j else { panic!("not an object") };
    Json::Obj(kv.iter().filter(|(k, _)| !drop.contains(&k.as_str())).cloned().collect()).dump_compact()
}

/// Off is today's page bit for bit, whatever the three knobs hold — and the switch opens off (D14 waits for the user).
#[test]
fn off_the_charge_and_its_knobs_change_nothing() {
    assert!(!Settings::defaults().cooling);
    for base in [Settings::defaults(), Settings { alpha: 6.0, ..Settings::defaults() }, Settings { afterburner: true, pi_f: 1.0, ..Settings::defaults() }] {
        let odd = Settings { cool_stages: 9.0, cool_loading: 0.1, cool_pre_swirl: 7.0, ..base };
        for op in ["run", "cutaway"] {
            let (a, b) = (ask(op, &base), ask(op, &odd));
            assert_eq!(num(&a, &["ok"]), 1.0);
            let of = |j: &Json| if op == "run" { without(j, &["settings"]) } else { without(j, &["run"]) };
            assert_eq!(of(&a), of(&b), "{op}");
        }
    }
}

/// The knobs' opening values are the charge *Fly it* has flown since its first part.
#[test]
fn the_knobs_open_at_the_charge_already_flown() {
    let (a, b) = (cooled().charge().unwrap(), Charge::default());
    assert_eq!((a.stages, a.loading, a.pre_swirl), (b.stages, b.loading, b.pre_swirl));
}

/// The Design view's charged engine IS the one *Fly it* captures: the same thrust at the design point, on one shaft and on
/// two, WITH THE KNOBS MOVED — so a view that ignored them could not pass.
#[test]
fn the_design_charged_is_the_engine_fly_it_flies() {
    for pi_f in [1.0, 1.6] {
        let mut seen = Vec::new();
        for (cool_stages, cool_loading, cool_pre_swirl) in [(3.0, 2.0, 0.5), (4.0, 1.5, 1.0)] {
            let d = Settings { pi_f, cool_stages, cool_loading, cool_pre_swirl, nozzle: NozzleMode::Convergent,
                               gas: GasModel::ThermallyPerfect, ..cooled() };
            let f = FlySettings::at_design(d).to_json();
            let Json::Obj(mut kv) = f else { panic!() };
            kv.retain(|(k, _)| k != "cooling");
            kv.push(("cooling".into(), Json::Str("reset".into())));
            let flown = Json::parse(&sandbox::call(&format!("{{\"op\":\"fly\",\"fly\":{}}}", Json::Obj(kv).dump_compact())));
            assert_eq!(num(&flown, &["ok"]), 1.0, "{}", flown.dump_compact());
            let f = num(&ask("run", &d), &["thrust"]);
            let g = num(&flown, &["design_point", "thrust"]);
            // Both settle the same shares from different first taps, each stopping inside `Charge::tol` (1e-6 of the air); at
            // four stages that leaves 7e-7 of the thrust.
            assert!((f / g - 1.0).abs() < 2.0 * Charge::default().tol, "fan ratio {pi_f}, {cool_stages} stages: Design {f} N, Fly it {g} N");
            seen.push(f);
        }
        assert!((seen[0] / seen[1] - 1.0).abs() > 1e-4, "the knobs did not move the thrust: {seen:?}");
    }
}

/// Mass and energy over the whole engine, read off the reply alone: the compressor's air less the cooling air burns the fuel;
/// the air mixed back closes the first rotor's and the exit's fuel-air ratios.
#[test]
fn the_air_that_skips_the_burner_comes_back() {
    for s in cooled_check_designs().into_iter().filter(|s| s.tt4 > 1000.0) {
        let r = ask("run", &s);
        let far = |l: &str| match list(&r, "stations").iter().find(|q| matches!(q.get("label"), Some(Json::Str(m)) if m == l)) {
            Some(q) => num(q, &["far"]), None => panic!("no station {l}"),
        };
        let rows = r.get("cooling").unwrap();
        let share = |i: usize| num(&list(rows, "rows")[i], &["share"]);
        let total: f64 = (0..list(rows, "rows").len()).map(share).sum();
        assert!((total / num(rows, &["total"]) - 1.0).abs() < 1e-12);
        let fuel = (1.0 - total) * far("4");                                    // per kg of the compressor's air
        assert!((far("5") / fuel - 1.0).abs() < 1e-9, "station 5: {} vs {fuel}", far("5"));
        assert!((far("41") / (fuel / (1.0 - total + share(0))) - 1.0).abs() < 1e-9, "station 41");
    }
}

/// A design no row of which needs air is the uncooled design, number for number, plus the charge's own report.
#[test]
fn a_design_too_cool_to_need_air_is_the_uncooled_one() {
    for pi_f in [1.0, 1.6] {
        for alpha in [0.0, 2.0] {
            if pi_f == 1.0 && alpha > 0.0 { continue; }
            let s = Settings { tt4: 950.0, pi_f, alpha, ..cooled() };
            let (on, off) = (ask("run", &s), ask("run", &Settings { cooling: false, ..s }));
            assert_eq!(num(&on, &["cooling", "total"]), 0.0);
            assert_eq!(without(&on, &["settings", "cooling"]), without(&off, &["settings"]));
        }
    }
}

/// The charge costs thrust and saves a smaller share of fuel per thrust, dry, on every gas (the anchor's P1).
#[test]
fn dry_the_charge_costs_thrust_and_saves_fuel_per_thrust() {
    for gas in GasModel::ALL {
        for (pi_f, alpha) in [(1.0, 0.0), (1.6, 0.0), (1.6, 6.0)] {
            let c = ask("run", &Settings { gas, pi_f, alpha, ..cooled() });
            let (f, t) = (num(&c, &["thrust"]) / num(&c, &["cooling", "uncooled", "thrust"]),
                          num(&c, &["tsfc"]) / num(&c, &["cooling", "uncooled", "tsfc"]));
            assert!((0.90..0.97).contains(&f) && (0.95..0.9995).contains(&t), "{gas:?} {pi_f} {alpha}: thrust {f}, tsfc {t}");
        }
    }
}

/// Every setting that cannot run is a refusal in words, never the model's own message or a panic.
#[test]
fn what_cannot_be_charged_is_refused_in_words() {
    let d = cooled();
    for (s, words) in [
        (Settings { alpha: 6.0, afterburner: true, ..d }, "not modelled on a turbofan"),
        (Settings { cool_stages: 1.0, ..d }, "one turbine stage on each shaft"),
        (Settings { cool_stages: 9.0, ..d }, "whole number of stages, 1 to 6"),
        (Settings { cool_stages: 2.5, ..d }, "whole number of stages, 1 to 6"),
        // One shaft, compressor air a few kelvin below the blades' limit: the air asked for leaves no gas to do the work.
        (Settings { pi_c: 25.0, pi_f: 1.0, tt4: 1700.0, m0: 2.0, gas: GasModel::ThermallyPerfect, ..d }, "cannot drive the compressor"),
        (Settings { tt4: 2600.0, m0: 2.0, pi_f: 1.0, gas: GasModel::Perfect, ..d }, "the burner is starved"),
    ] {
        for op in ["run", "cutaway"] {
            let r = ask(op, &s);
            assert_eq!(num(&r, &["ok"]), 0.0);
            assert!(reason(&r).contains(words), "{op}: {}", reason(&r));
        }
    }
}

/// The fan's chart, one bypass ratio at a time: at the design's own it is the design; its best burns no more fuel than ANY
/// fan ratio on a grid across the knob.
#[test]
fn the_charged_fan_point_is_the_design_and_its_best_is_the_best() {
    for alpha in [1.0, 6.0] {
        let s = Settings { alpha, gas: GasModel::ThermallyPerfect, ..cooled() };
        let p = Json::parse(&sandbox::call(&format!("{{\"op\":\"cooled_fan_point\",\"settings\":{},\"alpha\":{alpha}}}", s.to_json().dump_compact())));
        let r = ask("run", &s);
        assert_eq!(num(&p, &["current", "tsfc"]), num(&r, &["tsfc"]));
        assert_eq!(num(&p, &["current", "st_core"]), num(&r, &["fan", "thrust_per_core"]));
        let best = num(&p, &["best", "tsfc"]);
        for i in 1..=60 {
            let q = ask("run", &Settings { pi_f: 1.0 + 0.05 * i as f64, ..s });
            if num(&q, &["ok"]) == 1.0 { assert!(best <= num(&q, &["tsfc"]) * (1.0 + 1e-9), "bypass {alpha}: fan ratio {} beats the best", 1.0 + 0.05 * i as f64); }
        }
    }
}

/// The Engine view draws the charged design's own stages: the run is the Design view's reply byte for byte, the counts are the
/// ones its cooling air is tapped from, and each compressor passes the core's air at its own face.
#[test]
fn the_cutaway_draws_the_charged_designs_own_stages() {
    let (mut turbines, mut splits) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
    for s in cooled_check_designs() {
        let r = ask("cutaway", &s);
        assert_eq!(num(&r, &["ok"]), 1.0, "{}", r.dump_compact());
        assert_eq!(r.get("run").unwrap().dump_compact(), ask("run", &s).dump_compact());
        let run = r.get("run").unwrap();
        let count = |k: &str| list(run.get("cooling").unwrap(), k).iter()
            .map(|n| match n { Json::Int(n) => *n as f64, o => panic!("{o:?}") }).collect::<Vec<_>>();
        turbines.insert(num(&r, &["turbine_stages"]) as i64);
        assert_eq!(num(&r, &["turbine_stages"]), count("turbine").iter().sum::<f64>());
        assert_eq!(num(&r, &["turbine_stages"]), s.cool_stages);
        let k = num(&r, &["compressor", "stages"]);
        let split = r.get("lp_compressor").is_some();
        assert_eq!(split, s.two_shafts());
        assert_eq!(count("compressor"), if split { vec![num(&r, &["lp_compressor", "stages"]), k] } else { vec![k] });
        if split { splits.insert(num(&r, &["lp_compressor", "stages"]) as i64); }
        let face = if split { "lp_compressor" } else { "compressor" };
        assert_eq!(num(&r, &["speeds", "vx"]), num(&r, &[face, "vx"]));
        if split { assert!(num(&r, &["compressor", "r_tip"]) < num(&r, &["lp_compressor", "r_tip"]), "denser air needs a smaller face"); }
        // Every tap names a stage of the compressor drawn for it.
        for row in list(run.get("cooling").unwrap(), "rows") {
            if let Some(Json::Int(t)) = row.get("tap") { assert!((1..=k as i64).contains(t), "tap {t} of {k}"); }
        }
    }
    assert!(splits.len() > 1, "the check designs do not move the compressors' split: {splits:?}");
    assert!(turbines.len() > 1, "the check designs do not move the turbine's stage count: {turbines:?}");
}

/// "Every loss at ideal" switches the charge off, as the loss it is; and the burner's flame does not see the switch.
#[test]
fn the_ideal_twin_pays_for_no_cooling_and_the_flame_ignores_it() {
    for s in cooled_check_designs() {
        let i = cut::ideal(&s);
        assert!(!i.cooling);
        let r = Json::parse(&sandbox::call(&format!("{{\"op\":\"cutaway\",\"settings\":{},\"ideal\":1}}", s.to_json().dump_compact())));
        assert!(r.get("run").unwrap().get("cooling").is_none());
        assert_eq!(cut::flame(&s), cut::flame(&Settings { cooling: false, ..s }));
    }
}
