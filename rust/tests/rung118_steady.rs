//! RUNG 118, *Fly it* steady — two-shaft engines on NASA's measured charts (`docs/plans/rung118-anchor-measured-charts.md`): gates 2,
//! 5, 6 and 7, and predictions T1 to T8 scored as they were frozen (§ 4; what each came to is § 5.2).
#[path = "common/fan_charts.rs"]
mod charts;
use charts::*;
use turbojet::engine::FlightCondition;
use turbojet::flown_turbofan::{split_rung109, FlownStall, FlownTurbofan, StallMargin, OFF_CHART};
use turbojet::gas::{Abort, Gas};
use turbojet::map::ComponentMap;
use turbojet::measured_chart::{MeasuredChart, Pairing};

/// § 4's designs.
const GRID: [(f64, f64); 4] = [(0.0, 1.6), (2.0, 1.6), (6.0, 1.6), (2.0, 2.4)];
const THROTTLES: [f64; 7] = [1500.0, 1400.0, 1300.0, 1200.0, 1100.0, 1000.0, 900.0];

fn on(alpha: f64, pi_f: f64, fan: ComponentMap, hp: ComponentMap) -> FlownTurbofan {
    let tf = turbofan(Gas::thermally_perfect, alpha, pi_f);
    let c = split_rung109(&tf, &cruise(), MDOT).expect("split");
    FlownTurbofan::with_charts(&tf.engine.gas, c, &cruise(), MDOT, fan, hp)
}
fn measured(alpha: f64, pi_f: f64) -> FlownTurbofan {
    on(alpha, pi_f, ComponentMap::measured(MeasuredChart::fan()), ComponentMap::measured(MeasuredChart::core()))
}
fn invented(alpha: f64, pi_f: f64) -> FlownTurbofan {
    let v = ComponentMap::surge_flow().with_phi_surge(PHI_STALL);
    on(alpha, pi_f, v, v)
}
fn flights() -> [(&'static str, FlightCondition); 2] { [("cruise", cruise()), ("standing", sls())] }

/// One grid point: on the measured charts, on the invented ones, and prediction T8's arrow on the measured ones.
struct Cell { r: Result<FlownStall, String>, v: Result<FlownStall, String>, arrow: Option<f64> }

/// `[design][flight][throttle]`, a thread to each design.
fn grid(hp: fn() -> ComponentMap) -> Vec<Vec<Vec<Cell>>> {
    let one = move |(a, pf): (f64, f64)| {
        let make = || on(a, pf, ComponentMap::measured(MeasuredChart::fan()), hp());
        let (r, v, mut weak) = (make(), invented(a, pf), make());
        weak.core_mut().expect("two shafts").eta_lpc -= 0.01;
        flights().iter().map(|(_, fl)| THROTTLES.iter().map(|&t| {
            let words = |x: Result<FlownStall, Abort>| x.map_err(|e| e.0);
            let at = words(r.try_stall(fl, t));
            let arrow = at.as_ref().ok().and_then(|s| p1_isolation(&r, &weak, &s.point, fl, t));
            Cell { r: at, v: words(v.try_stall(fl, t)), arrow }
        }).collect()).collect()
    };
    std::thread::scope(|s| {
        let runs: Vec<_> = GRID.into_iter().map(|d| s.spawn(move || one(d))).collect();
        runs.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

fn line(x: &Result<FlownStall, String>) -> String {
    match x {
        Err(e) => e.clone(),
        Ok(s) => {
            let p = &s.point;
            format!("fan n {:.3} phi {:.3} margin {:+.4} | HP n {:.3} phi {:.3} margin {:+.4} | bypass {:.3}, ratios {:.3} {:.3}, thrust {:.0}, fuel {:.3}",
                p.n_fan_corr, p.phi_fan, s.fan.value(), p.n_hp_corr, p.phi_hp, s.hp.value(), p.alpha, p.pi_f, p.pi_hpc, p.thrust, p.performance.tsfc * 1e6)
        }
    }
}

/// T1 to T8's verdicts on a grid, and the evidence in words. `None`: no point to score.
fn score(g: &[Vec<Vec<Cell>>]) -> Vec<(&'static str, Option<bool>, String)> {
    let ok = |d: usize, f: usize, k: usize| g[d][f][k].r.as_ref().ok();
    let vv = |d: usize, f: usize, k: usize| g[d][f][k].v.as_ref().ok();
    let mut out = Vec::new();
    let (mut t1, mut w1) = (true, String::new());
    for d in 0..4 {
        let (r, v) = (ok(d, 0, 0).expect("the design"), vv(d, 0, 0).expect("the design"));
        t1 &= r.fan.value() < v.fan.value() && r.hp.value() < v.hp.value() && r.fan.value() < 0.05;
        w1 += &format!("{:?} fan {:.3} for {:.3}, HP {:.3} for {:.3}; ", GRID[d], r.fan.value(), v.fan.value(), r.hp.value(), v.hp.value());
    }
    out.push(("T1", Some(t1), w1));
    // T2: standing, bypass 6, the HP margin falls at each step while it runs, and is gone (zero, or past the line) by 900 K.
    let hp: Vec<Option<f64>> = (0..7).map(|k| ok(2, 1, k).map(|s| s.hp.value())).collect();
    let first_gone = (0..7).find(|&k| hp[k].map_or_else(|| g[2][1][k].r.as_ref().unwrap_err().contains("past the stall line"), |m| m <= 0.0));
    out.push(("T2", Some(hp[0] > hp[1] && first_gone.is_some()), format!("{hp:.4?}, gone at {:?}", first_gone.map(|k| THROTTLES[k]))));
    // T3: in cruise the fan's margin grows 1500 to 1100 K on R, falls on V.
    let row = |f: &dyn Fn(usize) -> Option<f64>| (0..5).map(f).collect::<Vec<_>>();
    let (r, v) = (row(&|k| ok(2, 0, k).map(|s| s.fan.value())), row(&|k| vv(2, 0, k).map(|s| s.fan.value())));
    let rises = |x: &[Option<f64>], up: bool| { let x: Vec<f64> = x.iter().flatten().copied().collect(); x.windows(2).all(|w| (w[1] > w[0]) == up) };
    out.push(("T3", Some(rises(&r, true) && rises(&v, false)), format!("{r:.4?} for {v:.4?}")));
    let top = (0..7).filter_map(|k| ok(2, 0, k)).map(|s| s.point.phi_fan).fold(0.0, f64::max);
    out.push(("T4, the flow", Some(top <= 1.01), format!("largest phi {top:.4}")));
    let gap = ok(2, 0, 5).zip(vv(2, 0, 5)).map(|(r, v)| r.point.n_fan_corr - v.point.n_fan_corr);
    out.push(("T4, the speed at 1000 K", gap.map(|x| x >= 0.05), format!("{gap:?}")));
    let fuel = |f: usize, ks: [usize; 2]| ks.iter().filter_map(|&k| ok(2, f, k).zip(vv(2, f, k)))
        .map(|(r, v)| r.point.performance.tsfc / v.point.performance.tsfc - 1.0).collect::<Vec<_>>();
    let (t5, t6) = (fuel(1, [2, 3]), fuel(0, [5, 6]));
    out.push(("T5", (!t5.is_empty()).then(|| t5.iter().all(|x| *x < 0.0)), format!("{t5:.4?}")));
    out.push(("T6", (!t6.is_empty()).then(|| t6.iter().all(|x| *x > 0.0)), format!("{t6:.4?}")));
    let mut t7 = true;
    let mut w7 = String::new();
    for f in 0..2 {
        let m: Vec<Option<f64>> = (0..7).map(|k| ok(0, f, k).map(|s| s.fan.value())).collect();
        t7 &= rises(&m, false) && m.iter().flatten().count() > 1;
        w7 += &format!("{m:.4?} ");
    }
    out.push(("T7", Some(t7), w7));
    let arrows = |d: usize| g[d].iter().flatten().filter_map(|c| c.arrow).collect::<Vec<_>>();
    let all: Vec<f64> = (1..4).flat_map(arrows).collect();
    let ppm = |x: &[f64]| x.iter().fold((f64::MAX, f64::MIN), |a, &b| (a.0.min(b * 1e6), a.1.max(b * 1e6)));
    out.push(("T8", Some(all.iter().all(|x| *x < 0.0)), format!("{} points, in millionths {:.2?}; bypass 0 {:.2?}", all.len(), ppm(&all), ppm(&arrows(0)))));
    out
}

/// Gates 2 and 7, and the scores.
#[test]
fn the_grid_and_the_predictions() {
    let g = grid(|| ComponentMap::measured(MeasuredChart::core()));
    let mut runs = 0;
    for (d, &(a, pf)) in GRID.iter().enumerate() {
        for (f, (name, _)) in flights().iter().enumerate() {
            for (k, t) in THROTTLES.iter().enumerate() {
                let c = &g[d][f][k];
                println!("bypass {a} fan {pf} {name} {t}\n  R {}\n  V {}  {}", line(&c.r), line(&c.v), c.arrow.map_or(String::new(), |x| format!("arrow {x:+.2e}")));
                // Every point runs or says why: off a chart by its edge, or the engine's own end.
                match &c.r { Ok(_) => runs += 1, Err(e) => assert!(e.starts_with(OFF_CHART) || e.starts_with("rung-97"), "{e}") }
            }
        }
        // Gate 2: the design point is the reference reading.
        let p = &g[d][0][0].r.as_ref().unwrap().point;
        for x in [p.n_fan_corr, p.phi_fan, p.n_hp_corr, p.phi_hp, p.pi_f / pf, p.pi_f * p.pi_hpc / 10.0] { assert!((x - 1.0).abs() < 1e-8, "{a} {pf}: {x}"); }
        if a > 0.0 { assert!((p.alpha / a - 1.0).abs() < 1e-8); }
    }
    println!("{runs} of 56 run");
    let want = [("T1", Some(true)), ("T2", Some(true)), ("T3", Some(true)), ("T4, the flow", Some(true)), ("T4, the speed at 1000 K", None),
                ("T5", Some(false)), ("T6", None), ("T7", Some(true)), ("T8", Some(true))];
    let got = score(&g);
    for (n, v, w) in &got { println!("{n}: {v:?}: {w}"); }
    for (x, w) in got.iter().zip(want) { assert_eq!((x.0, x.1), w); }

    // Gate 7: 74A's two plots paired the two simpler ways.
    for other in [Pairing::Length, Pairing::Flow] {
        let hp: fn() -> ComponentMap = match other {
            Pairing::Length => || ComponentMap::measured(Box::leak(Box::new(MeasuredChart::core_paired(Pairing::Length)))),
            _ => || ComponentMap::measured(Box::leak(Box::new(MeasuredChart::core_paired(Pairing::Flow)))),
        };
        for (a, b) in got.iter().zip(score(&grid(hp))) {
            println!("{other:?}: {} {:?}{}", b.0, b.1, if a.1 == b.1 { "" } else { "   CHANGED" });
            println!("    {}", b.2);
        }
    }
}

/// Gate 5: rung 34's flow shape, sampled as if it had been a test and read through the same device, flies rung 111's engine, and
/// closes on it as the sampling is refined.
#[test]
fn a_formula_sampled_as_a_test_flies_the_same_engine() {
    let f = ComponentMap::surge_flow();
    let want = invented(2.0, 1.6);
    let asks = [(cruise(), 1500.0), (cruise(), 1400.0), (cruise(), 1200.0), (sls(), 1400.0), (sls(), 1200.0)];
    let mut last = f64::MAX;
    for k in [8usize, 16, 32] {
        let lines = (0..=k).map(|j| {
            let n = 0.45 + 0.6 * j as f64 / k as f64;
            (n, (0..=2 * k).map(|i| { let phi = PHI_STALL + 0.75 * i as f64 / (2 * k) as f64; (phi, f.psi(phi), f.eta_c_at(0.0, phi, n)) }).collect())
        }).collect();
        let c: &'static MeasuredChart = Box::leak(Box::new(MeasuredChart::from_lines("sampled", lines)));
        let got = on(2.0, 1.6, ComponentMap::measured(c), ComponentMap::measured(c));
        let mut worst = 0.0f64;
        for (fl, t) in &asks {
            let (a, b) = (got.try_stall(fl, *t).unwrap_or_else(|e| panic!("{k} {t}: {}", e.0)), want.try_stall(fl, *t).unwrap());
            let (p, q) = (&a.point, &b.point);
            for (x, y) in [(p.thrust, q.thrust), (p.performance.tsfc, q.performance.tsfc), (p.pi_f, q.pi_f), (p.pi_hpc, q.pi_hpc), (p.alpha, q.alpha),
                           (p.n_fan_corr, q.n_fan_corr), (p.n_hp_corr, q.n_hp_corr), (1.0 + a.fan.value(), 1.0 + b.fan.value()),
                           (1.0 + a.hp.value(), 1.0 + b.hp.value())] { worst = worst.max((x / y - 1.0).abs()); }
        }
        println!("{k} gaps: within {worst:.2e}");
        assert!(worst < 0.4 * last, "{worst:.2e} after {last:.2e}");
        last = worst;
    }
    assert!(last < 1e-3, "{last:.2e}");
}

/// Gate 6, and the one reading that looks odd: a compressor a little right of its stall line whose margin (rung 41's: the pressure ratio
/// at stall over the present one, at one speed) is a hair BELOW zero. 74A's pressure peaks inside its line, not at the stall end: its
/// temperature rise is nearly level there while its efficiency is still climbing out of stall. The table says so itself.
#[test]
fn a_margin_a_hair_below_zero_is_not_past_the_line() {
    let c = MeasuredChart::core();
    let e = measured(2.0, 1.6);
    let s = e.try_stall(&cruise(), 1200.0).unwrap();
    let p = &s.point;
    let wall = c.stall(p.n_hp_corr).unwrap();
    println!("margin {:+.4} at phi {:.4}, stall at {:.4}", s.hp.value(), p.phi_hp, wall.phi);
    assert!(matches!(s.hp, StallMargin::Margin(m) if m < 0.0 && m > -0.006) && p.phi_hp > wall.phi + 0.005);
    let m = e.map_core().unwrap();
    let g = Gas::thermally_perfect();
    let tt = p.station("25").tt;
    let pi = |beta: f64| {
        let q = c.at(beta, p.n_hp_corr).unwrap();
        let (h, h3) = (g.h_c(tt), g.h_c(tt * (1.0 + (m.tau_hpc_d - 1.0) * q.rise())));
        g.pr_c(g.t_from_h_c(h + (m.base.eta_hpc + q.deta) * (h3 - h))) / g.pr_c(tt)
    };
    let peak = (0..=100).map(|i| i as f64 / 100.0).max_by(|a, b| pi(*a).total_cmp(&pi(*b))).unwrap();
    println!("pressure peaks at beta {peak}, {:+.4} over stall's", pi(peak) / pi(0.0) - 1.0);
    assert!(peak > 0.0 && (pi(0.0) / p.pi_hpc - 1.0 - s.hp.value()).abs() < 1e-6);
    // NASA's own readings at 90 %: the third is the highest.
    let at90: Vec<f64> = include_str!("../data/nasa_74a_three_stage.tsv").lines().filter_map(|l| l.strip_prefix("90\tpr\t"))
        .map(|l| l.split('\t').nth(1).unwrap().parse().unwrap()).collect();
    assert!(at90[2] > at90[0] && at90[2] > *at90.last().unwrap());
}
