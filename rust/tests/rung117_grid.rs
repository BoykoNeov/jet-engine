//! RUNG 117 — the anchor's frozen predictions (§ 3), scored: one test per bypass ratio and flight, so they run side by side.

#[path = "common/mixed_slam.rs"]
mod common;

use common::*;
use turbojet::engine::FlightCondition;
use turbojet::fan_transient::plant;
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

/// Hits and cells of Q1 to Q10 at one bypass ratio and flight, held at what was measured.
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
// Hits and cells, in the order Q9, Q1 to Q5, Q6, Q6's second half, Q7, Q8, Q10.
#[test] fn grid_1_cruise() { score(1.0, cruise(), [[0, 3], [1, 3], [0, 3], [3, 3], [6, 6], [3, 3], [6, 6], [6, 6], [0, 3], [3, 3], [9, 9]]) }
#[test] fn grid_1_standing() { score(1.0, sls(), [[0, 0], [0, 0], [0, 0], [0, 0], [6, 6], [0, 0], [6, 6], [0, 0], [0, 3], [3, 3], [9, 9]]) }
#[test] fn grid_2_cruise() { score(2.0, cruise(), [[0, 3], [0, 3], [0, 3], [3, 3], [6, 6], [3, 3], [6, 6], [6, 6], [0, 3], [3, 3], [9, 9]]) }
#[test] fn grid_2_standing() { score(2.0, sls(), [[0, 0], [0, 0], [0, 0], [0, 0], [6, 6], [0, 0], [6, 6], [0, 0], [0, 3], [3, 3], [9, 9]]) }
#[test] fn grid_4_cruise() { score(4.0, cruise(), [[3, 3], [0, 3], [0, 3], [0, 0], [6, 6], [3, 3], [6, 6], [6, 6], [0, 3], [3, 3], [9, 9]]) }
#[test] fn grid_4_standing() { score(4.0, sls(), [[0, 0], [0, 0], [0, 0], [0, 0], [6, 6], [0, 0], [6, 6], [0, 0], [0, 3], [3, 3], [9, 9]]) }
#[test] fn grid_8_cruise() { score(8.0, cruise(), [[3, 3], [0, 3], [0, 3], [3, 3], [6, 6], [3, 3], [6, 6], [6, 6], [0, 3], [3, 3], [9, 9]]) }
#[test] fn grid_8_standing() { score(8.0, sls(), [[0, 0], [0, 0], [0, 0], [0, 0], [6, 6], [0, 0], [6, 6], [0, 0], [3, 3], [3, 3], [9, 9]]) }

/// Q7's miss, explained: the overshoot is fuel burnt in core air that has not arrived yet, and between the same two temperatures the mixed
/// engine's core air has further to go. Start the two-nozzle engine lower, where its core air must rise by the same factor: what is left?
fn hotter(alpha: f64) {
    let (fan, m, fl) = (best_fan(alpha), shapes()[0].1, cruise());
    let (mix, sep) = (mixed(&Gas::thermally_perfect(), alpha, fan, m).plant(1.0), separate(alpha, fan, m));
    let at = |p: &FuelTransientCore, t: f64| { let c = p.inner.try_equilibrium(&fl, t, None).unwrap().0.close; [c.mdot_air, c.f * c.mdot_air] };
    let factor = |p: &FuelTransientCore, t: f64, k: usize| at(p, 1500.0)[k] / at(p, t)[k];
    let peak = |p: &FuelTransientCore, t: f64| metered(&march(p, &fl, (t, 1500.0), true, DS).unwrap())[0];
    let (x, y) = (peak(&mix, 1100.0), peak(&sep, 1100.0));
    let left = ["core air", "fuel"].map(|what| {
        let k = (what == "fuel") as usize;
        let (a, b) = (factor(&mix, 1100.0, k), factor(&sep, 1100.0, k));
        let (mut lo, mut hi) = (850.0, 1100.0);
        while hi - lo > 0.1 { let t = 0.5 * (lo + hi); if factor(&sep, t, k) > a { lo = t } else { hi = t } }
        let z = peak(&sep, lo);
        println!("bypass {alpha}: {what} x{a:.3} against x{b:.3}; peak {x:.1} against {y:.1} K; the two-nozzle engine from {lo:.0} K (same factor): {z:.1} K");
        (x - z) / (x - y)
    });
    println!("bypass {alpha}: left {left:.3?}");
    // The two measures of "the same move" stand on either side of the mixed engine: by core air it is all explained and more, by fuel a third.
    assert!(left[0] < 0.0 && left[0] > -0.5 && left[1] > 0.5 && left[1] < 0.75, "{left:?}");
}
#[test] fn the_bigger_move_explains_the_hotter_run() { for a in [1.0, 2.0, 8.0] { hotter(a) } }

/// Why the HP compressor pays: with rung 104's flow law swapped for the old pin (the LP turbine's throat always choked), does its excess go?
#[test]
fn the_flow_law_charges_the_hp_compressor() {
    use turbojet::turbine_law::TurbineLaw;
    for alpha in [1.0, 2.0] {
        let (fan, m, fl) = (best_fan(alpha), shapes()[0].1, cruise());
        let (mix, sep) = (mixed(&Gas::thermally_perfect(), alpha, fan, m).plant(1.0), separate(alpha, fan, m));
        let excess = [None, Some(TurbineLaw::Pin)].map(|law| {
            let e = [&mix, &sep].map(|p| {
                if let Some(l) = law { p.inner.inner.base.turbine_law.set(l) }
                excursions(&march(p, &fl, (1100.0, 1500.0), false, DS).unwrap(), &line(p, &fl).unwrap())
            });
            println!("bypass {alpha} {law:?}: fan, HP, bypass  M {:+.4?}  S {:+.4?}", e[0], e[1]);
            assert!(e[0][0] > e[1][0], "the fan's relief is not the flow law's");
            e[1][1] - e[0][1]
        });
        assert!(excess[0] > 0.02 && excess[1] < 0.2 * excess[0], "{excess:?}");
    }
}
