//! RUNG 117 — the anchor's frozen predictions (§ 3), scored: one test per bypass ratio and flight, so they run side by side.

#[path = "common/mixed_slam.rs"]
mod common;

use common::*;
use turbojet::engine::FlightCondition;
use turbojet::fan_transient::plant;
use turbojet::flown_mixed::FlownMixed;
use turbojet::flown_turbofan::split_rung109;
use turbojet::fuel_transient::FuelTransientCore;
use turbojet::gas::Gas;
use turbojet::map::ComponentMap;
use turbojet::mixed_slam::STOPS;
use turbojet::two_spool::IdleRule;

/// The same engine and fan with two nozzles, slammed (rung 114's).
fn separate(alpha: f64, fan: f64, m: ComponentMap) -> FuelTransientCore {
    let g = Gas::thermally_perfect();
    let m = m.with_phi_surge(0.65);
    let c = split_rung109(&design(&g, alpha, fan), &cruise(), MDOT).expect("split");
    let p = plant(c.engine(&g, cruise().p0), cruise(), MDOT, m, m, 1.0);
    let b = &p.inner.inner.base;
    b.below_choke.set(true);
    b.standing.set(true);
    b.idle_rule.set(IdleRule::Refuse);
    p
}

/// The running line every 10 K: `Tt4`, both `φ`, the bypass ratio.
type Line = Vec<(f64, [f64; 3])>;
fn line(p: &FuelTransientCore, fl: &FlightCondition) -> Result<Line, String> {
    (0..=40).map(|j| {
        let t = 1100.0 + 10.0 * j as f64;
        let i = p.inner.try_equilibrium(fl, t, None).map_err(|e| format!("steady {t}: {}", e.0))?.0;
        Ok((t, [i.close.phi_lp, i.close.phi_hp, i.close.fan.map_or(0.0, |f| f.alpha)]))
    }).collect()
}
/// The signed extremes of `x(s) − x_steady(Tt4(s))`: fan `φ`, HP `φ`, bypass ratio.
fn excursions(run: &[At], line: &Line) -> [f64; 3] {
    [0, 1, 2].map(|k| run.iter().map(|q| {
        let u = ((q.tt4 - 1100.0) / 10.0).clamp(0.0, 39.999);
        let (j, w) = (u as usize, u.fract());
        [q.phi[0], q.phi[1], q.alpha][k] - ((1.0 - w) * line[j].1[k] + w * line[j + 1].1[k])
    }).fold(0.0, |a: f64, b| if b.abs() > a.abs() { b } else { a }))
}
/// Peak `Tt4`, the time to 90 % of the thrust change (reached for good), the lowest fan `φ`.
fn metered(run: &[At]) -> [f64; 3] {
    // The end of a run 5.5 τ past its ramp is the steady end's to a few parts in a thousand; the goal is the run's own.
    let goal = run[0].thrust + 0.9 * (run.last().unwrap().thrust - run[0].thrust);
    let k = run.iter().rposition(|q| q.thrust < goal).expect("starts below") + 1;
    let (u, v) = (&run[k - 1], &run[k]);
    [run.iter().map(|q| q.tt4).fold(0.0, f64::max), u.s + (v.s - u.s) * (goal - u.thrust) / (v.thrust - u.thrust),
     run.iter().map(|q| q.phi[0]).fold(f64::INFINITY, f64::min)]
}

/// Hits and cells of Q1 to Q10 at one bypass ratio and flight (index 0 unused), held at what was measured.
fn score(alpha: f64, fl: FlightCondition, held: [[usize; 2]; 11]) {
    let mut hit = [[0usize; 2]; 11];
    let fan = best_fan(alpha);
    let still = fl.m0 == 0.0;
    for (name, m) in shapes() {
        let e = mixed(&Gas::thermally_perfect(), alpha, fan, m);
        let (mix, sep) = (e.plant(1.0), separate(alpha, fan, m));
        let lines = [&mix, &sep].map(|p| line(p, &fl));
        let mut mark = |q: usize, ok: bool| { hit[q][0] += ok as usize; hit[q][1] += 1 };
        for up in [true, false] {
            let at = format!("bypass {alpha} (fan {fan:.3}) {name} M{} {}", fl.m0, if up { "up  " } else { "down" });
            let ends = if up { (1100.0, 1500.0) } else { (1500.0, 1100.0) };
            let runs = [&mix, &sep].map(|p| march(p, &fl, ends, false, DS));
            mark(10, !runs[0].as_ref().is_err_and(|e| e.contains(STOPS)));
            let e = [0, 1].map(|k| match (&runs[k], &lines[k]) {
                (Ok(r), Ok(l)) => Some(excursions(r, l)),
                (Err(x), _) | (_, Err(x)) => { println!("{at} {}: VACUOUS, {x}", ["M", "S"][k]); None }
            });
            println!("{at}: fan, HP, bypass  M {:+.4?}  S {:+.4?}", e[0].unwrap_or([f64::NAN; 3]), e[1].unwrap_or([f64::NAN; 3]));
            if let Some(a) = e[0] {
                if !still && up && alpha != 4.0 { mark(3, (a[0] > 0.0) == (alpha == 8.0)) }
                mark(4, (a[1] < 0.0) == up);
                mark(6, (a[2] > 0.0) == up);
            }
            if let ([Some(a), Some(b)], false) = (e, still) {
                if up { mark(1, a[0] < b[0]); mark(5, a[1].abs() > b[1].abs()) } else { mark(2, a[0] > b[0]) }
                mark(7, a[2].abs() > b[2].abs());                               // Q6's second half
            }
        }
        // Fuel metered, up.
        let at = format!("bypass {alpha} {name} M{} fuel", fl.m0);
        let run = |p: &FuelTransientCore| march(p, &fl, (1100.0, 1500.0), true, DS);
        let (a, b) = (run(&mix), run(&sep));
        mark(10, !a.as_ref().is_err_and(|e| e.contains(STOPS)));
        match (&a, &b) {
            (Ok(a), Ok(b)) => {
                let (x, y) = (metered(a), metered(b));
                println!("{at}: peak {:.1} against {:.1} K, 90 % at {:.3} against {:.3}", x[0], y[0], x[1], y[1]);
                mark(8, (x[0] - y[0]).abs() <= 30.0);                           // Q7
                mark(9, (x[1] / y[1] - 1.0).abs() <= 0.15);                     // Q8
            }
            _ => println!("{at}: VACUOUS, {:?} {:?}", a.as_ref().err(), b.as_ref().err()),
        }
        if !still {
            let low = [0.5, 2.0].map(|rho| run(&e.plant(rho)).map(|r| metered(&r)[2]));
            match &low {
                [Ok(p), Ok(q)] => { println!("{at}: lowest fan phi {p:.4} at rho 0.5, {q:.4} at 2"); mark(0, rel(*p, *q) < 0.02) }   // Q9
                x => println!("{at}: VACUOUS, {x:?}"),
            }
        }
    }
    println!("bypass {alpha} M{}: hits/cells: Q1 {:?} Q2 {:?} Q3 {:?} Q4 {:?} Q5 {:?} Q6 {:?} {:?} Q7 {:?} Q8 {:?} Q9 {:?} Q10 {:?}", fl.m0,
             hit[1], hit[2], hit[3], hit[4], hit[5], hit[6], hit[7], hit[8], hit[9], hit[0], hit[10]);
    println!("held: {hit:?}");
    assert_eq!(hit, held);
}
const NONE: [[usize; 2]; 11] = [[0; 2]; 11];
#[test] fn grid_1_cruise() { score(1.0, cruise(), NONE) }
#[test] fn grid_1_standing() { score(1.0, sls(), NONE) }
#[test] fn grid_2_cruise() { score(2.0, cruise(), NONE) }
#[test] fn grid_2_standing() { score(2.0, sls(), NONE) }
#[test] fn grid_4_cruise() { score(4.0, cruise(), NONE) }
#[test] fn grid_4_standing() { score(4.0, sls(), NONE) }
#[test] fn grid_8_cruise() { score(8.0, cruise(), NONE) }
#[test] fn grid_8_standing() { score(8.0, sls(), NONE) }

/// The rates' two eigenvalues at a balance (equal shafts).
fn eigen(p: &FuelTransientCore, fl: &FlightCondition, (l, h): (f64, f64), t: f64) -> Result<[f64; 2], String> {
    let f = |l: f64, h: f64| p.inner.try_instant(fl, l, h, t).map(|i| [i.phi_lp_dot, i.phi_hp_dot]).map_err(|e| e.0);
    let d = 1e-4;
    let (a, b, c, e) = (f(l + d, h)?, f(l - d, h)?, f(l, h + d)?, f(l, h - d)?);
    let j = [0, 1].map(|k| [(a[k] - b[k]) / (2.0 * d), (c[k] - e[k]) / (2.0 * d)]);
    let (tr, det) = (j[0][0] + j[1][1], j[0][0] * j[1][1] - j[0][1] * j[1][0]);
    let root = (0.25 * tr * tr - det).max(0.0).sqrt();
    Ok([0.5 * tr + root, 0.5 * tr - root])
}

/// Q11: near idle, every second balance (rung 116's scan along `M6` finds it) and the running one beside it.
fn second(alpha: f64) {
    let fan = best_fan(alpha);
    let mut found = 0;
    let grid: Vec<f64> = (4..=50).map(|i| 0.01 * i as f64).collect();
    for (name, m) in shapes() {
        let e: FlownMixed = mixed(&Gas::thermally_perfect(), alpha, fan, m);
        let p = e.plant(1.0);
        p.inner.inner.base.idle_rule.set(IdleRule::Accept);
        for fl in [cruise(), sls()] {
            let runs = |t: f64| e.try_point(&fl, t).is_ok();
            let (mut hi, mut lo) = (1100.0, 500.0);
            while hi - lo > 1.0 { let t = 0.5 * (hi + lo); if runs(t) { hi = t } else { lo = t } }
            for t in [hi + 3.0, hi + 40.0] {
                let v: Vec<(f64, f64)> = grid.iter().zip(e.scan(&fl, t, &grid)).map(|(m, x)| (*m, match x { Ok(v) | Err(v) => v })).filter(|x| !x.1.is_nan()).collect();
                let rise = v.windows(2).find(|w| w[0].1 <= 0.0 && w[1].1 > 0.0).map(|w| w[1].0);
                let at = format!("{alpha} {name} M{} {t:.0} K", fl.m0);
                let q = e.try_point(&fl, t).unwrap_or_else(|x| panic!("{at}: {}", x.0)).point;
                let n = (q.n_fan_map, q.n_hp_map);
                let own = eigen(&p, &fl, n, t).unwrap_or_else(|x| panic!("{at}: {x}"));
                assert!(own[0] < 0.0 && own[1] < 0.0, "{at}: the running balance is not held: {own:?}");
                let Some(m6) = rise else { println!("{at}: one balance, {n:.3?}, rates {own:.3?}"); continue };
                // The shafts' own search, from slower and slower starts, until it lands on the balance the scan saw.
                let other = (1..12).flat_map(|a| [0.0, 0.5, 1.0].map(|b| (n.0 * (1.0 - 0.04 * a as f64), n.1 * (1.0 - 0.04 * b * a as f64))))
                    .filter_map(|s| p.inner.try_equilibrium(&fl, t, Some(s)).ok()).map(|x| x.0)
                    .find(|i| (i.nu_lp / n.0 - 1.0).abs() > 1e-4);
                let Some(other) = other else {
                    // Behind the weakest fan in cruise the scan also crosses at a crawl (M6 0.08), where the slam's fan is past its chart.
                    assert!(alpha == 8.0 && fl.m0 > 0.0 && m6 < 0.1, "{at}: the second balance was not found");
                    println!("{at}: running {n:.3?} rates {own:.3?}; the scan's other crossing, M6 {m6:.2}, is not a point the shafts reach");
                    continue;
                };
                let x = other.close.fan.unwrap().pipe.unwrap();
                let two = eigen(&p, &fl, (other.nu_lp, other.nu_hp), t).unwrap_or_else(|x| panic!("{at}: {x}"));
                println!("{at}: running {n:.3?} rates {own:.3?}; second ({:.3}, {:.3}) at M6 {:.3} (scan {m6:.2}) rates {two:.3?}", other.nu_lp, other.nu_hp, x.m6);
                assert!((x.m6 - m6).abs() < 0.0151 && two[0] > 0.0 && two[1] < 0.0);
                found += 1;
            }
        }
    }
    println!("bypass {alpha}: {found} second balances, each run away from");
    assert_eq!(found, 6);
}
#[test] fn second_1() { second(1.0) }
#[test] fn second_2() { second(2.0) }
#[test] fn second_4() { second(4.0) }
#[test] fn second_8() { second(8.0) }
