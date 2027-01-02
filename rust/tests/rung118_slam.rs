//! RUNG 118, the slam — two-shaft engines marched on NASA's measured charts (`docs/plans/rung118-anchor-measured-charts.md` § 5.3): the
//! gates, and predictions T9 and T10 scored as they were frozen (§ 4).
#[path = "common/mixed_slam.rs"]
mod common;

use common::*;
use turbojet::chart_forward::{off_chart, stand};
use turbojet::components::choked_mfp;
use turbojet::engine::FlightCondition;
use turbojet::fan_transient::plant;
use turbojet::flown_mixed::FlownMixed;
use turbojet::flown_turbofan::{split_rung109, FlownTurbofan, OFF_CHART};
use turbojet::fuel_transient::FuelTransientCore;
use turbojet::gas::Gas;
use turbojet::map::ComponentMap;
use turbojet::measured_chart::{MeasuredChart, Pairing};
use turbojet::mixer::Mixer;
use turbojet::two_spool::IdleRule;

fn nasa() -> (ComponentMap, ComponentMap) { (ComponentMap::measured(MeasuredChart::fan()), ComponentMap::measured(MeasuredChart::core())) }
fn flow() -> (ComponentMap, ComponentMap) { let v = ComponentMap::surge_flow().with_phi_surge(0.65); (v, v) }

/// Two nozzles (or no bypass): the slam's plant and the steady engine, on one pair of charts.
fn two(alpha: f64, fan: f64, (l, h): (ComponentMap, ComponentMap)) -> (FuelTransientCore, FlownTurbofan) {
    let g = Gas::thermally_perfect();
    let c = split_rung109(&design(&g, alpha, fan), &cruise(), MDOT).expect("split");
    let p = plant(c.engine(&g, cruise().p0), cruise(), MDOT, l, h, 1.0);
    let b = &p.inner.inner.base;
    b.below_choke.set(true);
    b.standing.set(true);
    b.idle_rule.set(IdleRule::Refuse);
    (p, FlownTurbofan::with_charts(&g, c, &cruise(), MDOT, l, h))
}
fn one(alpha: f64, fan: f64, (l, h): (ComponentMap, ComponentMap)) -> FlownMixed {
    FlownMixed::try_new(&design(&Gas::thermally_perfect(), alpha, fan), &Mixer::default(), &cruise(), MDOT, l, h).unwrap_or_else(|e| panic!("{}", e.0))
}

/// The steady end is *Fly it*'s point, which was found by reading the charts the other way.
#[test]
fn the_steady_ends_are_the_steady_engines_points() {
    let mut worst = 0.0f64;
    for (alpha, fan, t) in [(0.0, 1.6, [1480.0, 1450.0]), (2.0, 1.6, [1480.0, 1200.0]), (2.0, 2.4, [1400.0, 1100.0]), (6.0, 1.6, [1400.0, 1150.0])] {
        let (p, e) = two(alpha, fan, nasa());
        for t in t {
            let (i, q) = (p.inner.try_equilibrium(&cruise(), t, None).unwrap().0, e.try_match(&cruise(), t).unwrap());
            let c = &i.close;
            let fuel = p.try_instant_fuel(&cruise(), i.nu_lp, i.nu_hp, c.f * c.mdot_air).unwrap().base;
            let w = [rel(i.nu_lp, q.n_fan_map), rel(i.nu_hp, q.n_hp_map), rel(c.phi_lp, q.phi_fan), rel(c.phi_hp, q.phi_hp), rel(c.pi_hpc, q.pi_hpc),
                     rel(i.sp_thrust * c.mdot_air, q.thrust), rel(fuel.tt4, t)].into_iter().fold(0.0, f64::max);
            println!("bypass {alpha} fan {fan} {t}: {w:.1e}");
            assert!(off_chart(&p.inner.inner, c.gas(&p.inner.inner), c).is_none());
            worst = worst.max(w);
        }
    }
    let e = one(2.0, best_fan(2.0), nasa());
    let (p, t) = (e.plant(1.0), 1350.0);
    let (i, q) = (p.inner.try_equilibrium(&cruise(), t, None).unwrap().0, e.try_point(&cruise(), t).unwrap());
    let w = [rel(i.nu_lp, q.point.n_fan_map), rel(i.nu_hp, q.point.n_hp_map), rel(i.sp_thrust * i.close.mdot_air, q.point.thrust)].into_iter().fold(0.0, f64::max);
    println!("mixed {t}: {w:.1e}; the rest {worst:.1e}");
    assert!(w < 1e-7 && worst < 1e-7);
}

/// Instants no shaft balance holds, written out again with no bypass and nothing but halvings: the same flow. And the census: how often the
/// balance changes sign along the HP compressor's whole line, at each pair of speeds: once.
#[test]
fn by_hand_and_how_many_roots() {
    let (p, _) = two(0.0, 1.6, nasa());
    let (c, g, fl) = (&p.inner.inner, Gas::thermally_perfect(), cruise());
    let (tt2, pt2, _) = p.inner.inlet(&fl);
    let (ml, mh) = (c.map_lp(), c.map_hp());
    let squeeze = |t: f64, tau: f64, eta: f64| { let h = g.h_c(t); g.pr_c(g.t_from_h_c(h + eta * (g.h_c(t * tau) - h))) / g.pr_c(t) };
    let (mut worst, mut many, mut n) = (0.0f64, Vec::new(), 0);
    for (nl, nh) in [(1.0, 1.0), (0.99, 0.995), (0.97, 0.98), (0.95, 0.97), (0.9, 0.95), (0.85, 0.93), (0.8, 0.85), (0.7, 0.8)] {
        for tt4 in [1100.0, 1300.0, 1500.0] {
            let front = |b: f64| {
                let s = stand(&ml, b, nl);
                let tau = 1.0 + (c.tau_lpc_d - 1.0) * s.rise;
                let (t25, pi) = (tt2 * tau, squeeze(tt2, tau, c.base.eta_lpc + s.deta));
                let m = s.phi * nl;
                let nhc = nh * (c.tt25_d / t25).sqrt();
                (m, t25, pi, nhc, m * c.mcorr_lp_d * (t25 / tt2).sqrt() / pi / c.mcorr_hp_d / nhc)
            };
            let over = |bh: f64| -> Option<(f64, f64)> {
                let (mut a, mut b) = (-0.999999, 2.0);
                let gap = |x: f64| { let f = front(x); f.4 - stand(&mh, bh, f.3).phi };
                if gap(b) < 0.0 { return None }
                for _ in 0..60 { let m = 0.5 * (a + b); if gap(m) < 0.0 { a = m } else { b = m } }
                let (m, t25, pi, nhc, _) = front(a);
                let s = stand(&mh, bh, nhc);
                let tau = 1.0 + (c.tau_hpc_d - 1.0) * s.rise;
                let p4 = c.base.pi_b * squeeze(t25, tau, c.base.eta_hpc + s.deta) * pi * pt2;
                let f = c.base.try_solve_f(t25 * tau, p4, tt4).ok()?;
                Some((m - c.base.a4 * p4 * choked_mfp(&g, tt4, f) / tt4.sqrt() / (1.0 + f) * tt2.sqrt() / pt2 / c.mcorr_lp_d, m))
            };
            const K: usize = 600;
            let at: Vec<(f64, f64)> = (0..=K).map(|k| -0.95 + 2.94 * k as f64 / K as f64).filter_map(|b| Some((b, over(b)?.0))).collect();
            let roots: Vec<f64> = at.windows(2).filter(|w| (w[0].1 < 0.0) != (w[1].1 < 0.0)).map(|w| {
                let (mut a, mut b) = (w[0].0, w[1].0);
                let low = w[0].1 < 0.0;
                for _ in 0..50 { let m = 0.5 * (a + b); if (over(m).unwrap().0 < 0.0) == low { a = m } else { b = m } }
                over(a).unwrap().1
            }).collect();
            let got = p.inner.try_instant(&fl, nl, nh, tt4).unwrap_or_else(|e| panic!("({nl},{nh}) {tt4}: {}", e.0)).close.m_lp;
            let near = roots.iter().map(|r| rel(got, *r)).fold(f64::MAX, f64::min);
            if roots.len() != 1 { many.push((nl, nh, tt4, roots.clone())) }
            (n, worst) = (n + 1, worst.max(near));
        }
    }
    println!("{n} instants by hand: {worst:.1e}; more than one root at {many:.5?}");
    assert!(worst < 1e-9);
    assert!(many.is_empty(), "{many:?}");
}

/// Gate 5: rung 34's flow shape sampled as a test, and read along its lines, slams rung 114's engine, closing on it as the sampling is refined.
#[test]
fn a_formula_sampled_as_a_test_slams_the_same_engine() {
    let f = ComponentMap::surge_flow();
    let (want, _) = two(2.0, 1.6, flow());
    let go = (1100.0, 1500.0);
    let base = [false, true].map(|fuel| march(&want, &cruise(), go, fuel, 0.04).unwrap());
    let mut last = f64::MAX;
    for k in [8usize, 16, 32] {
        let lines = (0..=k).map(|j| {
            let n = 0.45 + 0.7 * j as f64 / k as f64;
            (n, (0..=2 * k).map(|i| { let phi = 0.65 + 0.75 * i as f64 / (2 * k) as f64; (phi, f.psi(phi), f.eta_c_at(0.0, phi, n)) }).collect())
        }).collect();
        let c: &'static MeasuredChart = Box::leak(Box::new(MeasuredChart::from_lines("sampled", lines)));
        let (got, _) = two(2.0, 1.6, (ComponentMap::measured(c), ComponentMap::measured(c)));
        let mut worst = 0.0f64;
        for (fuel, b) in [false, true].into_iter().zip(&base) {
            let a = march(&got, &cruise(), go, fuel, 0.04).unwrap();
            for (x, y) in a.iter().zip(b) {
                worst = worst.max(rel(x.tt4, y.tt4)).max(rel(x.phi[0], y.phi[0])).max(rel(x.phi[1], y.phi[1])).max(rel(x.alpha, y.alpha)).max(rel(x.thrust, y.thrust));
            }
        }
        println!("{k} gaps: within {worst:.2e}");
        assert!(worst < 0.4 * last, "{worst:.2e} after {last:.2e}");
        last = worst;
    }
    assert!(last < 1e-3);
}

/// Read backwards and forwards the chart is one chart; past each edge the edge is named.
#[test]
fn forward_is_backward_and_the_edges_have_names() {
    for c in [MeasuredChart::fan(), MeasuredChart::core()] {
        for i in 0..40 {
            for j in 0..40 {
                let (b, n) = (0.001 + 0.998 * i as f64 / 39.0, 0.51 + 0.43 * j as f64 / 39.0);
                let p = c.forward(b, n);
                assert!(c.within(n, p.phi, p.rise()).is_ok(), "{} {b} {n}", c.name);
                let q = c.find(p.m(), p.rise()).unwrap();
                assert!(rel(q.n, n) < 1e-6 && (q.deta - p.deta).abs() < 1e-4, "{}: {p:?} {q:?}", c.name);
            }
        }
        for (b, n, want) in [(-0.01, 0.8, "past the stall line"), (1.01, 0.8, "where the blades choke"), (0.5, 1.01, "faster than"), (0.5, 0.4, "slower than")] {
            let p = c.forward(b, n);
            let e = c.within(n, p.phi, p.rise()).unwrap_err().0;
            assert!(e.contains(want), "{e}");
        }
        // No step at an edge.
        for (b, n) in [(0.0, 0.8), (1.0, 0.8), (0.5, 1.0), (0.5, c.speeds().0)] {
            let (p, q) = (c.forward(b - 1e-9, n - 1e-9), c.forward(b + 1e-9, n + 1e-9));
            assert!((p.phi - q.phi).abs() < 1e-7 && (p.psi - q.psi).abs() < 1e-6);
        }
    }
}

/// A run up to its stop: how far each compressor stood from its stall line (on a measured chart at its own speed), and how the run ended.
struct Run { pts: Vec<(f64, [f64; 2])>, end: Option<(f64, String)> }
fn run(p: &FuelTransientCore, fl: &FlightCondition, (from, to): (f64, f64), fuel: bool) -> Result<Run, String> {
    let c = &p.inner.inner;
    let steady = |t: f64| p.inner.try_equilibrium(fl, t, None).map_err(|e| format!("steady {t}: {}", e.0)).map(|x| x.0).and_then(|i| {
        off_chart(c, i.close.gas(c), &i.close).map_or(Ok(i), |e| Err(format!("steady {t}: {}", e.0)))
    });
    let a = steady(from)?;
    // At the design throttle the end is the design, which the marches need only the fuel of.
    let d = &c.base.reference;
    let fuels = [a.close.f * a.close.mdot_air, if to == 1500.0 { d.station("4").far * MDOT } else { let b = steady(to)?; b.close.f * b.close.mdot_air }];
    let (x, y) = if fuel { (fuels[0], fuels[1]) } else { (from, to) };
    let at = |s: f64| x + (y - x) * f64::min(s / 0.5, 1.0);
    let nu = (a.nu_lp, a.nu_hp);
    let states: Vec<(f64, f64, f64)> = if fuel {
        p.integrate_fuel(fl, at, nu, 3.0, DS, &turbojet::fuel_transient::FuelLimiters::default()).iter().map(|q| (q.s, q.nu_lp, q.nu_hp)).collect()
    } else { p.inner.integrate(fl, at, nu, 3.0, DS).iter().map(|q| (q.s, q.nu_lp, q.nu_hp)).collect() };
    let mut r = Run { pts: Vec::new(), end: None };
    for (s, l, h) in states {
        let i = if fuel { p.try_instant_fuel(fl, l, h, at(s)).map(|i| i.base) } else { p.inner.try_instant(fl, l, h, at(s)) }.unwrap();
        if let Some(e) = off_chart(c, i.close.gas(c), &i.close) { r.end = Some((s, e.0)); break }
        let wall = |m: ComponentMap, n: f64| m.measured.map_or(m.phi_surge, |x| x.forward(0.0, n).phi);
        r.pts.push((i.tt4, [i.close.phi_lp, i.close.phi_hp]));
        if i.close.phi_lp < wall(c.map_lp(), i.close.n_lp) || i.close.phi_hp < wall(c.map_hp(), i.close.n_hp) {
            r.end = Some((s, "an invented stall line".into()));
            break;
        }
    }
    Ok(r)
}

/// T9, as frozen: 1100 to 1500 K in 0.5 τ, cruise, bypass 2, two nozzles. On the measured charts a compressor crosses its stall line; on the
/// invented ones none does. And what it takes to get through.
#[test]
fn t9_a_fast_slam_stalls() {
    for fan in [1.6, 2.4] {
        let ((r, _), (v, _)) = (two(2.0, fan, nasa()), two(2.0, fan, flow()));
        for fuel in [false, true] {
            let (a, b) = (run(&r, &cruise(), (1100.0, 1500.0), fuel).unwrap(), run(&v, &cruise(), (1100.0, 1500.0), fuel).unwrap());
            println!("fan {fan}, fuel {fuel}: measured {:?}; invented {:?}", a.end, b.end);
            let end = a.end.expect("it stops");
            assert!(end.1.starts_with(OFF_CHART) && end.1.contains("high-pressure compressor") && end.1.contains("past the stall line") && end.0 < 0.5);
            assert!(b.end.is_none());
        }
    }
    let (r, _) = two(2.0, 1.6, nasa());
    for from in [1200.0, 1300.0, 1350.0, 1400.0] { println!("from {from}: {:?}", run(&r, &cruise(), (from, 1480.0), false).unwrap().end) }
    assert!(run(&r, &cruise(), (1400.0, 1480.0), false).unwrap().end.is_none());
}

/// The signed extremes of `φ(s) − φ_steady(Tt4(s))` (rung 44's), fan and HP, over a run's first points.
fn strays(p: &FuelTransientCore, pts: &[(f64, [f64; 2])]) -> [f64; 2] {
    let (from, to) = (pts[0].0, pts.iter().map(|q| q.0).fold(0.0, f64::max));
    let line: Vec<[f64; 2]> = (0..=10).map(|k| {
        let c = p.inner.try_equilibrium(&cruise(), from + (to - from) * k as f64 / 10.0, None).unwrap().0.close;
        [c.phi_lp, c.phi_hp]
    }).collect();
    [0, 1].map(|k| pts.iter().map(|q| {
        let u = ((q.0 - from) / (to - from) * 10.0).clamp(0.0, 9.999);
        let (j, w) = (u as usize, u.fract());
        q.1[k] - ((1.0 - w) * line[j][k] + w * line[j + 1][k])
    }).fold(0.0, |a: f64, b| if b.abs() > a.abs() { b } else { a }))
}

/// T10: rung 117's move, 1100 to 1500 K, as far as both engines get before the HP compressor stalls; and two moves both finish.
#[test]
fn t10_the_mixers_shift() {
    let fan = best_fan(2.0);
    let (mix, (sep, _)) = (one(2.0, fan, nasa()).plant(1.0), two(2.0, fan, nasa()));
    for (from, to) in [(1100.0, 1500.0), (1350.0, 1450.0), (1400.0, 1480.0)] {
        let r = [&mix, &sep].map(|p| run(p, &cruise(), (from, to), false).unwrap());
        for (x, name) in r.iter().zip(["mixed", "two nozzles"]) { println!("fan {fan:.3}, {from} to {to}, {name}: {} points, {:?}", x.pts.len(), x.end) }
        if from == 1100.0 {
            assert!(r.iter().all(|x| x.end.as_ref().is_some_and(|e| e.1.contains("high-pressure compressor") && e.1.contains("past the stall line"))));
            assert!(r[0].pts.len() < r[1].pts.len(), "behind a mixer the HP compressor stalls sooner");
        } else { assert!(r.iter().all(|x| x.end.is_none())) }
        let n = r[0].pts.len().min(r[1].pts.len());
        let e = [strays(&mix, &r[0].pts[..n]), strays(&sep, &r[1].pts[..n])];
        println!("    fan, HP: mixed {:+.4?}, two nozzles {:+.4?}", e[0], e[1]);
        assert!(e[0][1] < e[1][1] && e[1][1] < 0.0, "the HP compressor strays further behind a mixer");
        assert!(e[0][0] > e[1][0], "and the fan less");
    }
}

/// Half the step moves no point of a run by more than the charts' straight pieces let it.
#[test]
fn half_the_step_is_the_same_run() {
    let (p, _) = two(2.0, 1.6, nasa());
    for fuel in [false, true] {
        let [a, b] = [0.04, 0.02].map(|ds| march(&p, &cruise(), (1350.0, 1450.0), fuel, ds).unwrap());
        let worst = a.iter().enumerate().map(|(k, x)| {
            let y = &b[2 * k];
            assert!((x.s - y.s).abs() < 1e-9);
            rel(x.phi[0], y.phi[0]).max(rel(x.phi[1], y.phi[1])).max(rel(x.thrust, y.thrust)).max(rel(x.tt4, y.tt4))
        }).fold(0.0, f64::max);
        println!("fuel {fuel}: {worst:.1e}");
        assert!(worst < 2e-4);
    }
}

/// Gate 7: 74A's two plots paired the two simpler ways. T9 and T10 keep their verdicts.
#[test]
fn the_pairing_changes_no_verdict() {
    let wide = best_fan(2.0);
    for (name, pairing) in [("length", Pairing::Length), ("flow", Pairing::Flow)] {
        let c: &'static MeasuredChart = Box::leak(Box::new(MeasuredChart::core_paired(pairing)));
        let charts = (nasa().0, ComponentMap::measured(c));
        for fan in [1.6, 2.4] {
            let end = run(&two(2.0, fan, charts).0, &cruise(), (1100.0, 1500.0), false).unwrap().end.expect("it stops");
            println!("by {name}, fan {fan}: {end:?}");
            assert!(end.1.contains("high-pressure compressor") && end.1.contains("past the stall line"));
        }
        let (mix, (sep, _)) = (one(2.0, wide, charts).plant(1.0), two(2.0, wide, charts));
        let e = [&mix, &sep].map(|p| strays(p, &run(p, &cruise(), (1350.0, 1450.0), false).unwrap().pts));
        println!("by {name}: fan, HP: mixed {:+.4?}, two nozzles {:+.4?}", e[0], e[1]);
        assert!(e[0][1] < e[1][1] && e[1][1] < 0.0 && e[0][0] > e[1][0]);
    }
}
