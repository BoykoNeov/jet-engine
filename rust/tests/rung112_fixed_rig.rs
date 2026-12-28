//! RUNG 112, part 9 — the charged engine run hotter (`charged_fixed`), what *Cool the turbine* flies: the model's own gates
//! (anchor § 18) and prediction P5's score. The page's are in `tests/sandbox_cooling.rs`.

use turbojet::charged_fixed::{try_fresh, HotterEngine, HotterPoint, Sizing};
use turbojet::charged_rig::{self as rig, RigCharge};
use turbojet::engine::FlightCondition;
use turbojet::flown_cooling::Shares;
use turbojet::map::ComponentMap;
use turbojet::metal_temperature::{self as mt, FixedEngine, MetalLimit, TECHNOLOGIES};
use turbojet::sandbox_blades::BladeSettings;
use turbojet::sandbox::call;
use turbojet::sandbox_controls::{control_maps, CONTROL_SHAPES};
use turbojet::turbine_cooling::TurbineCooling;
use turbojet::two_spool::TwoSpoolEngine;
use turbojet::visuals::Json;

type Maps = (ComponentMap, ComponentMap);
fn fd() -> FlightCondition { BladeSettings::defaults().flight() }
fn design_at(tt4: f64) -> TwoSpoolEngine { BladeSettings { tt4, ..BladeSettings::defaults() }.design() }
fn lim(factor: f64) -> MetalLimit { MetalLimit::gauntner_1985(factor) }
fn flat() -> Maps { (ComponentMap::flat(), ComponentMap::flat()) }
fn hotter(sizing: Sizing, factor: f64, k: f64, maps: Maps) -> HotterEngine {
    HotterEngine::try_new(design_at(1500.0), sizing, lim(factor), 2.0, k, fd(), 1.0, maps).unwrap()
}
fn fresh(factor: f64, k: f64, tt4: f64) -> TurbineCooling {
    try_fresh(design_at(tt4), RigCharge { limit: lim(factor), loading: 2.0, pre_swirl: k, shares: Shares::ReSet }, &fd(), 1.0).unwrap().1
}
fn close(a: f64, b: f64, tol: f64, what: &str) { assert!((a / b - 1.0).abs() < tol, "{what}: {a} against {b}") }
fn st(p: &HotterPoint) -> f64 { p.run.base.thrust / p.run.base.mdot_air }

/// The spin-up off and rung 93's throats: the new solve against rung 93's own, which shares no loop with it. The page calls
/// rung 93 there, so without this a jump beside `k = 1` would go unseen.
#[test]
fn with_no_spin_up_and_rung93s_throats_it_is_rung93() {
    let mut worst = 0.0f64;
    for shape in CONTROL_SHAPES {
        let maps = control_maps(shape).unwrap();
        for (_, factor) in TECHNOLOGIES {
            let new = hotter(Sizing::Uncooled, factor, 1.0, maps);
            let old = FixedEngine::new(design_at(1500.0), fd(), 1.0, maps.0, maps.1).for_pages();
            for t in [800.0, 1300.0, 1500.0, 1800.0, 2200.0] {
                let (a, b) = (new.try_limited(&fd(), t).unwrap(), old.try_limited(&lim(factor), &fd(), t).unwrap());
                let bs = b.point.base.base.thrust / b.point.base.base.mdot_air;
                for (x, y) in [(1.0 + a.cool.vane, 1.0 + b.vane), (1.0 + a.cool.blade, 1.0 + b.blade), (st(&a), bs),
                               (a.run.n_lp_ratio, b.point.base.n_lp_ratio), (a.run.n_hp_ratio, b.point.base.n_hp_ratio),
                               (a.inputs.tt41, b.inputs.tt41)] {
                    worst = worst.max((x / y - 1.0).abs());
                }
            }
            for cool in [TurbineCooling::new(0.05, 0.03), TurbineCooling::new(0.0, 0.0)] {
                let (a, _) = new.try_hottest(cool, &fd(), 750.0, 2400.0).unwrap();
                worst = worst.max((a / old.try_max_tt4(cool, &lim(factor), &fd(), 750.0, 2400.0).unwrap().tt4 - 1.0).abs());
            }
        }
    }
    for t in [1300.0, 1800.0] {
        let old = mt::try_limited_design(&design_at(t).gas, 3.0, 6.0, t, fd().p0, turbojet::sandbox_blades::rig_losses(), &lim(1.0), &fd(), 1.0).unwrap();
        let new = fresh(1.0, 1.0, t);
        worst = worst.max((new.vane - old.vane).abs()).max((new.blade - old.blade).abs());
    }
    println!("worst gap to rung 93: {worst:.1e}");
    assert!(worst < 1e-9, "{worst:e}");
}

/// Sized cooled, the engine at 1500 K is the design it was cut to; and the design's own air, held, allows exactly 1500 K.
#[test]
fn sized_cooled_it_returns_to_its_design() {
    for (_, factor) in TECHNOLOGIES {
        for shape in CONTROL_SHAPES {
            let e = hotter(Sizing::Cooled, factor, 0.5, control_maps(shape).unwrap());
            let (run, air) = try_fresh(design_at(1500.0), e.cooling().rule, &fd(), 1.0).unwrap();
            let p = e.try_limited(&fd(), 1500.0).unwrap();
            close(p.cool.vane, air.vane, 1e-9, "vane air");
            close(p.cool.blade, air.blade, 1e-9, "blade air");
            close(st(&p), run.performance.specific_thrust, 1e-9, "thrust");
            close(p.run.base.performance.tsfc, run.performance.tsfc, 1e-9, "fuel per thrust");
            close(p.run.n_hp_ratio, 1.0, 1e-9, "HP speed");
            close(e.try_hottest(air, &fd(), 800.0, 2400.0).unwrap().0, 1500.0, 1e-9, "the hottest burner on the design's own air");
        }
    }
}

/// The metal sits at its limit where air is taken, and no air is the uncooled body on the same throats.
#[test]
fn the_metal_is_held_and_no_air_is_the_bare_body() {
    let e = hotter(Sizing::Cooled, 1.0, 0.5, control_maps("flow/press").unwrap());
    for t in [1300.0, 1750.0, 2200.0] {
        let r = e.try_limited(&fd(), t).unwrap().reading;
        assert!((r.vane - r.limit.vane).abs() < 1e-6 && (r.blade - r.limit.blade).abs() < 1e-6, "{t}: {r:?}");
    }
    rig::reset_counts();
    let none = TurbineCooling::new(0.0, 0.0);
    let (bare, cold) = (e.try_held(none, &fd(), 800.0).unwrap(), e.try_limited(&fd(), 800.0).unwrap());
    assert!(rig::counts()[1] >= 2, "both went to the uncooled body: {:?}", rig::counts());
    assert_eq!(cold.cool, none, "800 K needs no air");
    assert_eq!(st(&bare).to_bits(), st(&cold).to_bits());
}

/// An engine the solve once gave up on: it stepped by one measured response, misread it once, and crawled for the rest of its passes.
/// The second swung for ever under a first repair of the first; its answer is a refusal, for the metal's reason.
#[test]
fn a_misread_response_does_not_stall_the_solve() {
    let maps = control_maps("tilted").unwrap();
    let e = HotterEngine::try_new(design_at(1500.0), Sizing::Uncooled, lim(1.5), 2.1858887785598795, 0.27374525547128026, fd(), 1.0, maps).unwrap();
    let c = TurbineCooling::new(0.16235392260496118, 0.13544486392876);
    let tt3 = |t| e.try_held(c, &fd(), t).unwrap().inputs.tt3;
    let (a, m, b) = (tt3(1911.0), tt3(1911.9140625), tt3(1912.8281250));
    assert!((m - 0.5 * (a + b)).abs() < 1e-3, "on the line its neighbours make: {a} {m} {b}");
    let l = MetalLimit::new(2.0, mt::allowable(mt::Row::Vane, 1959.561505389868, 951778.8326325878),
                            mt::allowable(mt::Row::Blade, 1959.561505389868, 951778.8326325878));
    let d = design_at(1500.0).with_hp_vane(turbojet::hp_vane::HpVane::Rows { reaction: 0.44457215851207077 });
    let e = HotterEngine::try_new(d, Sizing::Cooled, l, 3.2117129852545814, 0.05899529662205305, fd(), 1.0, maps).unwrap();
    let words = e.try_limited(&fd(), 1859.090079698647).unwrap_err().0;
    assert!(words.contains("past the 25 % one row may take"), "{words}");
}

/// P5 (anchor § 4.2, frozen 2026-12-08), on rung 93's flat map: 21 of 24, the misses named (§ 18.3 says why). B is this
/// engine's air, A the redesigned one's.
#[test]
fn p5_rung93s_crossings_belong_to_its_uncooled_sizing() {
    let gap = |e: &HotterEngine, factor: f64, t: f64| {
        e.try_limited(&fd(), t).unwrap().cool.total() - fresh(factor, 0.5, t).total()
    };
    let (mut cells, mut missed) = (0, Vec::new());
    let mut score = |ok: bool, what: String| {
        println!("{} {what}", if ok { "HIT " } else { "MISS" });
        cells += 1;
        if !ok { missed.push(what.split(':').next().unwrap().to_string()) }
    };
    let below_above: Vec<f64> = [1300.0, 1400.0].into_iter().chain((16..=22).map(|h| 100.0 * h as f64)).collect();
    // Rung 93's crossings, by technology: convection has none up to 2200 K.
    for ((name, factor), want) in TECHNOLOGIES.into_iter().zip([None, Some(1875.0f64), Some(1672.0), Some(1624.0)]) {
        let e = hotter(Sizing::Cooled, factor, 0.5, flat());
        let at_design = gap(&e, factor, 1500.0);
        assert!(at_design.abs() < 1e-9, "{name}: one engine at 1500 K, gap {at_design:e}");
        for &t in &below_above {
            let g = gap(&e, factor, t);
            // What replaced (b) and (c): sized cooled, every technology goes the same way.
            assert!(g * (t - 1500.0) > 0.0 && g.abs() >= 1e-5, "{name} {t}: {g:e}");
            let what = format!("{name} {t:.0}: B - A = {:+.4} % of the air", 100.0 * g);
            if factor <= 1.0 {
                score(true, format!("(a) {what}"));
            } else if factor == 2.0 && (t == 1400.0 || t == 1600.0) {
                score(g * (t - 1500.0) < 0.0, format!("(b) {what}"));
            }
        }
        let e = hotter(Sizing::Uncooled, factor, 0.5, flat());
        let g = |t: f64| gap(&e, factor, t);
        let crossing = (g(1300.0) < 0.0 && g(2200.0) > 0.0).then(|| {
            let (mut lo, mut hi) = (1300.0, 2200.0);
            while hi - lo > 0.01 { let m = 0.5 * (lo + hi); if g(m) < 0.0 { lo = m } else { hi = m } }
            lo
        });
        let ok = match (crossing, want) { (None, None) => true, (Some(a), Some(b)) => (a - b).abs() < 25.0, _ => false };
        score(ok, format!("(d) {name}: crossing {crossing:?}, rung 93's {want:?}"));
        // Why it moves at all, and the most where the coolant warms slowest: the crossing is where the two engines' cooling air
        // is equally hot.
        if let Some(t) = crossing {
            let run = try_fresh(design_at(t), e.cooling().rule, &fd(), 1.0).unwrap().0;
            let gap_k = e.try_limited(&fd(), t).unwrap().inputs.tt3 - run.station("3").tt;
            println!("     at the crossing the fixed engine's cooling air is {gap_k:+.2} K off the fresh one's");
            assert!(gap_k.abs() < 1.0, "{name}: {gap_k}");
        }
    }
    assert_eq!(cells, 24);
    assert_eq!(missed, ["(b) convection 1400", "(b) convection 1600", "(d) coated convection"]);
}

/// S1 and S2 (anchor § 18.2): experiment 19's numbers, and what the spin-up does to them.
#[test]
fn s1_s2_the_hottest_burner_barely_moves() {
    let maps = control_maps("flow/press").unwrap();
    let (yours, none) = (TurbineCooling::new(0.05, 0.03), TurbineCooling::new(0.0, 0.0));
    let hot = |e: &HotterEngine, c| e.try_hottest(c, &fd(), 800.0, 2400.0).unwrap().0;
    let mut last = 0.0;
    for (name, factor) in TECHNOLOGIES {
        let old = hot(&hotter(Sizing::Uncooled, factor, 1.0, maps), yours);
        let new = hot(&hotter(Sizing::Cooled, factor, 0.5, maps), yours);
        let spun = hot(&hotter(Sizing::Uncooled, factor, 0.0, maps), yours);
        println!("{name}: rung 93 {old:.1}, the view's {new:.1} K, full spin-up {:+.2} K", spun - old);
        assert!((new - old).abs() < 25.0 && new > last, "S1 {name}");
        assert!(spun > old + 1.0, "S2 {name}");
        last = new;
    }
    let (old, new) = (hot(&hotter(Sizing::Uncooled, 1.0, 1.0, maps), none), hot(&hotter(Sizing::Cooled, 1.0, 0.5, maps), none));
    println!("no air: {old:.1} -> {new:.1} K");
    assert!((new - old).abs() < 25.0, "S1, no air");
}

/// The *Controls* engine, its air re-set, holds the shares this one does at both ends of a run: a transient plant's
/// equilibrium, a separate route.
#[test]
fn the_default_engine_is_the_controls_engine() {
    let num = |j: &Json, k: &str| match j.get(k) { Some(Json::Float(x)) => *x, o => panic!("{k}: {o:?}") };
    for shape in CONTROL_SHAPES {
        let e = hotter(Sizing::Cooled, 1.0, 0.5, control_maps(shape).unwrap());
        for (from, to) in [(1000.0, 1400.0), (1300.0, 1700.0)] {
            let r = Json::parse(&call(&format!(
                r#"{{"op":"controls","controls":{{"cooling":"reset","shape":"{shape}","from":{from},"to":{to}}}}}"#)));
            for (end, t) in [("start", from), ("end", to)] {
                let (c, p) = (r.get(end).unwrap_or_else(|| panic!("{}", r.dump_compact())), e.try_limited(&fd(), t).unwrap());
                close(num(c, "Tt4"), t, 1e-9, "the end's burner");
                close(1.0 + num(c, "cool_vane"), 1.0 + p.cool.vane, 1e-7, "vane air");
                close(1.0 + num(c, "cool_blade"), 1.0 + p.cool.blade, 1e-7, "blade air");
                close(num(c, "nu_lp"), p.run.n_lp_ratio, 1e-7, "LP speed");
                close(num(c, "nu_hp"), p.run.n_hp_ratio, 1e-7, "HP speed");
            }
        }
    }
}
