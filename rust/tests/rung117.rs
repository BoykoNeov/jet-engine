//! RUNG 117 — THE MIXED EXHAUST SLAMMED. Anchor `docs/plans/rung117-anchor-mixed-slam.md` § 2 (gates), § 3 (scores).

#[path = "common/mixed_slam.rs"]
mod common;

use common::*;
use turbojet::charged_cooling::Charge;
use turbojet::engine::Losses;
use turbojet::flown_cooling::{Hardware, Shares, Throttle};
use turbojet::flown_two_cooling::{FlownTwoCooling, TwoCooledPoint};
use turbojet::gas::{Gas, GasSpec};
use turbojet::map::ComponentMap;
use turbojet::metal_temperature::MetalLimit;
use turbojet::mixed_slam::Exhaust;
use turbojet::mixer::Mixer;
use turbojet::sandbox::{MapShape, Settings};

/// Gates 1 and 5: the plant's own equilibrium, which never calls rung 116, IS rung 116's point; and the fuel it burns, metered,
/// gives the same instant.
fn steady_end(name: &str, gas: &Gas, alpha: f64) {
    let (mut n, mut worst, mut worst5, mut choked) = (0, 0.0f64, 0.0f64, 0);
    let fan = best_fan(alpha);
    for (shape, m) in shapes() {
        let e = mixed(gas, alpha, fan, m);
        let p = e.plant(1.0);
        for fl in [cruise(), sls()] {
            for tt4 in [1500.0, 1300.0, 1100.0] {
                let at = format!("{name} {alpha} {shape} M{} {tt4}", fl.m0);
                let a = e.try_point(&fl, tt4).unwrap_or_else(|e| panic!("{at}: steady: {}", e.0));
                let (i, _, _) = p.inner.try_equilibrium(&fl, tt4, None).unwrap_or_else(|e| panic!("{at}: {}", e.0));
                let (c, f, q) = (&i.close, i.close.fan.expect("a fan"), &a.point);
                let x = f.pipe.expect("a pipe");
                let w = [rel(f.alpha, q.alpha), rel(f.pi_f, q.pi_f), rel(c.pi_hpc, q.pi_hpc), rel(i.nu_lp, q.n_fan_map), rel(i.nu_hp, q.n_hp_map),
                         rel(f.phi, q.phi_fan), rel(c.phi_hp, q.phi_hp), rel(x.m6, a.detail.m_core), rel(x.p_meet, a.detail.p_meet),
                         rel(i.sp_thrust * c.mdot_air, q.thrust)].into_iter().fold(0.0, f64::max);
                assert!(w <= 1e-7, "{at}: {w:e}");
                let j = p.try_instant_fuel(&fl, i.nu_lp, i.nu_hp, c.f * c.mdot_air).unwrap_or_else(|e| panic!("{at}: {}", e.0)).base;
                let v = [rel(j.tt4, tt4), rel(j.sp_thrust, i.sp_thrust), rel(j.close.phi_lp, c.phi_lp), (j.phi_lp_dot - i.phi_lp_dot).abs(),
                         (j.phi_hp_dot - i.phi_hp_dot).abs()].into_iter().fold(0.0, f64::max);
                assert!(v <= 1e-8, "{at}: fuel metered: {v:e}");
                (n, worst, worst5) = (n + 1, worst.max(w), worst5.max(v));
                choked += x.choked as usize;
            }
        }
    }
    println!("gate 1: {name}, bypass {alpha}: {n} points, worst {worst:.1e}; fuel metered {worst5:.1e}; nozzle choked at {choked}");
    assert!(n == 18 && choked > 0 && choked < n);
}
#[test] fn gate1_perfect_1() { steady_end("perfect", &Gas::default(), 1.0) }
#[test] fn gate1_perfect_8() { steady_end("perfect", &Gas::default(), 8.0) }
#[test] fn gate1_tp_1() { steady_end("tp", &Gas::thermally_perfect(), 1.0) }
#[test] fn gate1_tp_2() { steady_end("tp", &Gas::thermally_perfect(), 2.0) }
#[test] fn gate1_tp_4() { steady_end("tp", &Gas::thermally_perfect(), 4.0) }
#[test] fn gate1_tp_8() { steady_end("tp", &Gas::thermally_perfect(), 8.0) }
#[test] fn gate1_fork_b_2() { steady_end("Fork B", &Gas::reacting_forkb(), 2.0) }
#[test] fn gate1_reacting_2() { steady_end("reacting", &Gas::reacting(), 2.0) }

/// Gate 4: at held shaft speeds "passes over arrives" crosses one once, rising, wherever it crosses.
fn one_root(alpha: f64) {
    let fan = best_fan(alpha);
    let mut n = 0;
    for (shape, m) in shapes() {
        let e = mixed(&Gas::thermally_perfect(), alpha, fan, m);
        let p = e.plant(1.0);
        for fl in [cruise(), sls()] {
            for (nl, nh) in [(1.0, 1.0), (0.5, 0.8), (0.7, 0.9), (0.95, 0.85), (1.05, 0.95), (0.4, 0.7)] {
                for tt4 in [1100.0, 1500.0] {
                    let at = format!("{alpha} {shape} M{} ({nl},{nh}) {tt4}", fl.m0);
                    let p2 = p.inner.inlet(&fl).1;
                    let ps: Vec<f64> = (0..70).map(|k| p2 * 0.3 * (4.0f64 / 0.3).powf(k as f64 / 69.0)).collect();
                    let r = Exhaust::scan(&p.inner, &fl, (nl, nh), tt4, &ps);
                    let sign = |x: &Result<f64, f64>| match x { Ok(v) | Err(v) => v.signum() };
                    let s: Vec<f64> = r.iter().map(sign).collect();
                    assert!(s.iter().all(|v| !v.is_nan()), "{at}: {r:?}");
                    let turns = s.windows(2).filter(|w| w[0] != w[1]).count();
                    p.inner.inner.base.exhaust.as_ref().unwrap().forget();
                    let i = p.inner.try_instant(&fl, nl, nh, tt4).unwrap_or_else(|e| panic!("{at}: {}", e.0));
                    assert_eq!(turns, 1, "{at}: {r:?}");
                    let x = i.close.fan.unwrap().pipe.unwrap().p_meet;
                    let k = s.iter().position(|v| *v > 0.0).unwrap();
                    assert!(ps[k - 1] <= x && x <= ps[k], "{at}: the answer is not at the crossing");
                    n += 1;
                }
            }
        }
    }
    println!("gate 4: bypass {alpha}: {n} scans, one crossing each");
    assert_eq!(n, 72);
}
#[test] fn gate4_one_root_1() { one_root(1.0) }
#[test] fn gate4_one_root_2() { one_root(2.0) }
#[test] fn gate4_one_root_8() { one_root(8.0) }

/// Gate 3: § 1 of the anchor written out again on a consistent perfect gas, in bare arithmetic with its own halvings, at speeds no shaft
/// balance holds. The turbines are on the old pin law (the ellipse is rung 104's, and gate 1 carries it).
#[test]
fn gate3_an_unbalanced_instant_by_hand() {
    use turbojet::turbine_law::TurbineLaw;
    const GC: f64 = 1.4;
    const GT: f64 = 1.33;
    const RC: f64 = 287.0;
    const RT: f64 = 288.5;
    let (cpc, cpt) = (GC * RC / (GC - 1.0), GT * RT / (GT - 1.0));
    let gas = Gas::new(GasSpec { gamma_c: GC, r_c: RC, cp_c: cpc, gamma_t: GT, r_t: RT, cp_t: cpt, ..GasSpec::default() });
    let mfp = |m: f64, g: f64, r: f64| (g / r).sqrt() * m * (1.0 + (g - 1.0) / 2.0 * m * m).powf(-(g + 1.0) / (2.0 * (g - 1.0)));
    let pr = |m: f64, g: f64| (1.0 + (g - 1.0) / 2.0 * m * m).powf(g / (g - 1.0));
    let mach = |x: f64, g: f64| (2.0 / (g - 1.0) * (x.max(1.0).powf((g - 1.0) / g) - 1.0)).sqrt();
    let speed = |m: f64, t: f64, g: f64, r: f64| m * (g * r * t / (1.0 + (g - 1.0) / 2.0 * m * m)).sqrt();
    // The root of a rising function.
    let halve = |mut a: f64, mut b: f64, f: &dyn Fn(f64) -> f64| {
        for _ in 0..100 { let c = 0.5 * (a + b); if f(c) < 0.0 { a = c } else { b = c } }
        0.5 * (a + b)
    };
    let e = (GC - 1.0) / GC;
    let (mut n, mut worst, mut away, mut open) = (0, 0.0f64, 0, 0);
    for alpha_d in [1.0, 4.0, 8.0] {
        for (name, m) in shapes() {
            let m = ComponentMap { a_t: 0.0, ..m };
            let eng = mixed(&gas, alpha_d, best_fan(alpha_d), m);
            let p = eng.plant(1.0);
            p.inner.inner.base.turbine_law.set(TurbineLaw::Pin);
            let (c, mx) = (eng.ft.components, eng.pipe.mixer);
            // The design, from its knobs and its flight alone.
            let (t2d, p2d) = (250.0 * (1.0 + 0.2 * 0.85 * 0.85), 50_000.0 * pr(0.85, GC) * c.pi_d);
            let up = |t: f64, pi: f64, eta: f64| t * (1.0 + (pi.powf(e) - 1.0) / eta);
            let (t25d, t13d) = (up(t2d, c.pi_f, c.eta_root), up(t2d, c.pi_f, c.eta_f));
            let t3d = up(t25d, c.pi_hpc, c.eta_hpc);
            let heat = c.eta_b * gas.hpr();
            let fd = (cpt * c.tt4 - cpc * t3d) / (heat - cpt * c.tt4);
            let p4d = p2d * c.pi_f * c.pi_hpc * c.pi_b;
            let down = |t: f64, eta: f64| (1.0 - (1.0 - t) / eta).max(0.0).powf(GT / (GT - 1.0));
            let t45d = c.tt4 - cpc * (t3d - t25d) / (c.eta_m_hp * (1.0 + fd) * cpt);
            let p45d = p4d * down(t45d / c.tt4, c.eta_hpt);
            let t5d = t45d - cpc * (t25d - t2d + alpha_d * (t13d - t2d)) / (c.eta_m_lp * (1.0 + fd) * cpt);
            let p5d = p45d * down(t5d / t45d, c.eta_lpt);
            let hot = MDOT * (1.0 + fd);
            let vane = hot * c.tt4.sqrt() / p4d;
            let a45 = hot * t45d.sqrt() / p45d;                     // times the choked flow function
            let a6 = hot * t5d.sqrt() / (p5d * mfp(mx.m_core, GT, RT));
            let p16d = p2d * c.pi_f * mx.pi_bd;
            let a16 = alpha_d * MDOT * t13d.sqrt() / (p16d * mfp(mach(p16d / (p5d / pr(mx.m_core, GT)), GC), GC, RC));
            let (pref_h, pref_l) = (MDOT * cpc * (t3d - t25d), MDOT * cpc * (t25d - t2d + alpha_d * (t13d - t2d)));
            let dt_fan_d = (t25d - t2d + alpha_d * (t13d - t2d)) / (1.0 + alpha_d);
            // The pipe: (all the gas, its total temperature and pressure behind the pipe and the nozzle's loss, γ, R).
            let pipe = |m5: f64, t5: f64, m16: f64, t16: f64, p16: f64, p6: f64, p5: f64| {
                let (m6, mb) = (mach(p5 / p6, GT), mach(p16 / p6, GC));
                let mt = m5 + m16;
                let (cp, r) = ((m5 * cpt + m16 * cpc) / mt, (m5 * RT + m16 * RC) / mt);
                let g = cp / (cp - r);
                let tt = (m5 * cpt * t5 + m16 * cpc * t16) / (mt * cp);
                let a = a6 + a16;
                let i = p6 * a + m5 * speed(m6, t5, GT, RT) + m16 * speed(mb, t16, GC, RC);
                let ma = halve(1e-4, 1.0, &|x| i * (g / (r * tt)).sqrt() / mt - (1.0 + g * x * x) / (x * (1.0 + (g - 1.0) / 2.0 * x * x).sqrt()));
                (mt, tt, i / a / (1.0 + g * ma * ma) * pr(ma, g) * mx.pi_mf * eng.pipe.pi_n, g, r)
            };
            // The nozzle: (flow per area, exit Mach number).
            let out = |tt: f64, pt: f64, g: f64, r: f64, p0: f64| {
                let me = mach(pt / p0, g).min(1.0);
                (pt / tt.sqrt() * mfp(me, g, r), me)
            };
            let (mt, tt, pt, g, r) = pipe(hot, t5d, alpha_d * MDOT, t13d, p16d, p5d / pr(mx.m_core, GT), p5d);
            let a8 = mt / out(tt, pt, g, r, 50_000.0).0;
            let psi = |f: f64| { let u = f - 1.0; 1.0 - m.sigma * u * u - m.l * u };
            let drop = |f: f64, n: f64| { let (u, v) = (f - 1.0, n - 1.0); m.a * u * u + m.b * v * v + m.c * u * v };
            for (fl, nl, nh, tt4) in [(cruise(), 1.0, 1.0, 1400.0), (cruise(), 0.93, 1.02, 1550.0), (cruise(), 0.97, 0.9, 1250.0),
                                      (cruise(), 0.8, 0.93, 1150.0), (sls(), 0.7, 0.93, 1500.0), (sls(), 1.0, 0.95, 1450.0), (sls(), 0.6, 0.85, 1150.0)] {
                let at = format!("{alpha_d} {name} M{} ({nl},{nh}) {tt4}", fl.m0);
                let i = p.inner.try_instant(&fl, nl, nh, tt4).unwrap_or_else(|e| panic!("{at}: {}", e.0));
                let (tt2, pt2) = (fl.t0 * (1.0 + 0.2 * fl.m0 * fl.m0), fl.p0 * pr(fl.m0, GC) * c.pi_d);
                let n_f = nl * (t2d / tt2).sqrt();
                let fan = |mc: f64, a: f64| {
                    let phi = (1.0 + a) * mc * tt2.sqrt() / pt2 / ((1.0 + alpha_d) * MDOT * t2d.sqrt() / p2d) / n_f;
                    let dt = tt2 * dt_fan_d / t2d * psi(phi) * n_f * n_f;
                    let (er, et) = (c.eta_root - drop(phi, n_f), c.eta_f - drop(phi, n_f));
                    let ds = dt * (1.0 + a) / (1.0 / er + a / et);
                    (tt2 + ds / er, tt2 + ds / et, (1.0 + ds / tt2).max(0.0).powf(1.0 / e), phi)
                };
                let split = |mc: f64, p6: f64| halve(0.0, 60.0 * MDOT / mc, &|a: f64| {
                    let (_, t13, pf, _) = fan(mc, a);
                    let p16 = pf * mx.pi_bd * pt2;
                    if !(p16 > p6) || !(t13 > tt2) { return a * mc }
                    a * mc - a16 * p16 / t13.sqrt() * mfp(mach(p16 / p6, GC).min(1.0), GC, RC)
                });
                let core = |mc: f64, p6: f64| {
                    let a = split(mc, p6);
                    let (t25, _, pf, _) = fan(mc, a);
                    let nhc = nh * (t25d / t25).sqrt();
                    let ph = mc * t25.sqrt() / (pf * pt2) / (MDOT * t25d.sqrt() / (p2d * c.pi_f)) / nhc;
                    let t3 = t25 + t25 * (t3d / t25d - 1.0) * psi(ph) * nhc * nhc;
                    let pi = (1.0 + (c.eta_hpc - drop(ph, nhc)) * (t3 / t25 - 1.0)).powf(1.0 / e);
                    (a, t3, c.pi_b * pi * pf * pt2, (cpt * tt4 - cpc * t3) / (heat - cpt * tt4), ph)
                };
                let m0 = i.close.mdot_air;
                let all = |p6: f64| {
                    let mc = halve(0.6 * m0, 1.4 * m0, &|mc| { let (_, _, p4, f, _) = core(mc, p6); mc - vane * p4 / tt4.sqrt() / (1.0 + f) });
                    let (a, t3, p4, f, ph) = core(mc, p6);
                    let (t45, p45) = (tt4 * t45d / c.tt4, p4 * p45d / p4d);
                    // The LP turbine between its choked throat (what `a45` passes) and the pipe's entry at `p6`.
                    let gas_in = a45 * p45 / t45.sqrt();
                    let t = halve(1.0 - c.eta_lpt * (1.0 - (p6 / p45).powf((GT - 1.0) / GT)), 1.0, &|t| {
                        let p5 = p45 * down(t, c.eta_lpt);
                        a6 * p5 / (t * t45).sqrt() * mfp(mach(p5 / p6, GT).min(1.0), GT, RT) - gas_in
                    });
                    let (t5, p5) = (t * t45, p45 * down(t, c.eta_lpt));
                    let (_, t13, pf, _) = fan(mc, a);
                    let (mt, tt, pt, g, r) = pipe(mc * (1.0 + f), t5, a * mc, t13, pf * mx.pi_bd * pt2, p6, p5);
                    let (flux, me) = out(tt, pt, g, r, fl.p0);
                    (a8 * flux / mt - 1.0, (mc, a, t3, p4, f, ph, t45, t5, me, tt, pt, g, r))
                };
                let x = i.close.fan.unwrap().pipe.unwrap();
                // Its own root: `p6` is the model's only as the middle of where to look.
                let p6 = halve(0.98 * x.p_meet, 1.02 * x.p_meet, &|q| all(q).0);
                let (r0, (mc, a, t3, _, f, ph, t45, t5, me, tt, pt, g, r)) = all(p6);
                assert!(r0.abs() < 1e-8, "{at}: the hand calculation does not close: {r0:e}");
                let (t25, t13, pf, phi_f) = fan(mc, a);
                let rate_h = mc * (c.eta_m_hp * (1.0 + f) * cpt * (tt4 - t45) - cpc * (t3 - t25)) / (pref_h * nh);
                let rate_l = mc * (c.eta_m_lp * (1.0 + f) * cpt * (t45 - t5) - cpc * (t25 - tt2) - a * cpc * (t13 - tt2)) / (pref_l * nl);
                let (v9, p9) = (speed(me, tt, g, r), pt / pr(me, g));
                let push = (1.0 + a + f) * v9 + (p9 - fl.p0) * a8 / mc - (1.0 + a) * fl.m0 * (GC * RC * fl.t0).sqrt();
                let k = i.close.fan.unwrap();
                let w = [rel(k.alpha, a), rel(k.pi_f, pf), rel(k.phi, phi_f), rel(i.close.phi_hp, ph), rel(m0, mc), rel(x.p_meet, p6),
                         rel(i.sp_thrust, push), (i.phi_hp_dot - rate_h).abs(), (i.phi_lp_dot - rate_l).abs()];
                let big = w.into_iter().fold(0.0, f64::max);
                assert!(big <= 1e-6, "{at}: {w:?}");
                if i.phi_lp_dot.abs() > 1e-3 && i.phi_hp_dot.abs() > 1e-3 { away += 1 }
                if me < 1.0 { open += 1 }
                (n, worst) = (n + 1, worst.max(big));
            }
        }
    }
    println!("gate 3: {n} unbalanced instants by hand, worst {worst:.1e}; nozzle subsonic at {open}; both shafts out of balance at {away}");
    assert!(n == 63 && away >= 55 && open > 0 && open < n);
}

/// Gate 8's energy: at speeds no balance holds, the fuel's heat is in the gas, the shafts' friction and the shafts themselves.
#[test]
fn gate8_the_energy_closes_unbalanced() {
    let mut worst = 0.0f64;
    for (name, gas) in [("tp", Gas::thermally_perfect()), ("reacting", Gas::reacting())] {
        for alpha in [1.0, 8.0] {
            let e = mixed(&gas, alpha, best_fan(alpha), MapShape::Flow.map());
            let (p, c) = (e.plant(1.0), e.ft.components);
            for (fl, nl, nh, tt4) in [(cruise(), 0.8, 0.93, 1500.0), (cruise(), 1.0, 1.0, 1200.0), (sls(), 0.7, 0.9, 1500.0)] {
                let i = p.inner.try_instant(&fl, nl, nh, tt4).unwrap_or_else(|e| panic!("{name} {alpha}: {}", e.0));
                let (k, f) = (&i.close, i.close.f);
                let g = k.gas(&p.inner.inner);
                let x = k.fan.unwrap();
                let s6a = x.pipe.unwrap().s6a;
                // The mixed gas's enthalpy is its two parts', at its own temperature.
                let out = (1.0 + f) * g.h_t(s6a.tt, f) + x.alpha * g.h_c(s6a.tt);
                let heat = f * c.eta_b * g.hpr();
                let rub = (1.0 - c.eta_m_hp) * (1.0 + f) * (g.h_t(tt4, f) - g.h_t(i.tt5, f));
                let shafts = i.pt_lp - i.pc_lp + i.pt_hp - i.pc_hp;
                let off = (out + rub + shafts - heat - (1.0 + x.alpha) * g.h_c(k.tt2)) / heat;
                println!("{name} {alpha} M{} ({nl},{nh}) {tt4}: {off:.1e} of the fuel; the shafts take {:.1}%", fl.m0, 100.0 * shafts / heat);
                worst = worst.max(off.abs());
            }
        }
    }
    assert!(worst < 1e-7, "{worst:e}");
}

/// Gate 6: half the step moves no extreme; a run is the same run twice; and each instant found from nothing is the one found from the
/// last. At equal shafts and at the heaviest LP shaft the page runs.
fn half_the_step(rho: f64, fuel: bool) {
    let e = mixed(&Gas::thermally_perfect(), 4.0, best_fan(4.0), MapShape::Flow.map());
    let p = e.plant(rho);
    let near = || p.inner.inner.base.exhaust.as_ref().unwrap();
    let run = |ds: f64| { near().forget(); march(&p, &cruise(), (1100.0, 1500.0), fuel, ds).unwrap() };
    let (a, b, c) = (run(DS), run(0.5 * DS), run(DS));
    let ext = |v: &[At]| [v.iter().map(|q| q.phi[0]).fold(f64::INFINITY, f64::min), v.iter().map(|q| q.phi[1]).fold(f64::INFINITY, f64::min),
                          v.iter().map(|q| q.tt4).fold(0.0, f64::max), v.last().unwrap().thrust];
    let worst = ext(&a).into_iter().zip(ext(&b)).map(|(p, q)| rel(p, q)).fold(0.0, f64::max);
    assert!(a.iter().zip(&c).all(|(p, q)| p.thrust.to_bits() == q.thrust.to_bits() && p.alpha.to_bits() == q.alpha.to_bits()));
    let w0 = p.inner.equilibrium(&cruise(), 1100.0);
    let mut cold = 0.0f64;
    for k in 0..12 {
        let (l, h, t) = (w0.nu_lp + 0.02 * k as f64, w0.nu_hp + 0.01 * k as f64, 1100.0 + 35.0 * k as f64);
        let warm = p.inner.try_instant(&cruise(), l, h, t).unwrap();
        near().forget();
        let from_nothing = p.inner.try_instant(&cruise(), l, h, t).unwrap();
        for (x, y) in [(warm.sp_thrust, from_nothing.sp_thrust), (warm.close.phi_lp, from_nothing.close.phi_lp), (warm.tt5, from_nothing.tt5)] { cold = cold.max(rel(x, y)) }
        cold = cold.max((warm.phi_lp_dot - from_nothing.phi_lp_dot).abs());
    }
    println!("gate 6: rho {rho} fuel {fuel}: halving the step moves an extreme by {worst:.1e}; cold against warm {cold:.1e}");
    assert!(worst < 1e-4 && cold < 1e-9);
}
#[test] fn gate6_equal_shafts() { half_the_step(1.0, false) }
#[test] fn gate6_equal_shafts_fuel() { half_the_step(1.0, true) }
#[test] fn gate6_heaviest_shaft_fuel() { half_the_step(turbojet::sandbox_seconds::SLAM_RHO_MAX, true) }

// --- part 2: the turbine's cooling air charged ---------------------------------------------------------------------

fn cooled(gas: &Gas, alpha: f64, ch: Charge, shares: Shares, m: ComponentMap, losses: Losses) -> FlownTwoCooling {
    let s = Settings { alpha, pi_f: best_fan(alpha), ..Settings::defaults() };
    let m = m.with_phi_surge(0.65);
    let hw = Hardware { pi_c: 10.0, tt4: 1500.0, flight: cruise(), mdot: MDOT, losses };
    FlownTwoCooling::try_new_mixed(gas, gas, hw, s.fan(), m, m, ch, shares, &Mixer::default()).unwrap_or_else(|e| panic!("{}", e.0))
}
fn page_losses() -> Losses { Losses { nozzle_convergent: true, ..Settings::defaults().losses() } }
fn nu(p: &TwoCooledPoint) -> [f64; 2] { [p.point.n_hp_map, p.point.n_fan_map] }

/// Gate 7: a steady point of rung 116's cooled engine is where both rates vanish; metered on the fuel it burns it is the same instant;
/// off it, a cold search and a warm one agree; and a slam from it settles on the other end's.
fn cooled_gate(gas: &Gas, name: &str, alpha: f64, shares: Shares) {
    let e = cooled(gas, alpha, Charge::default(), shares, MapShape::Flow.map(), page_losses());
    assert!(e.design.total_share > 0.0);
    let ex = || e.plant.inner.inner.base.exhaust.as_ref().unwrap();
    for fl in [cruise(), sls()] {
        let ends = [1200.0, 1500.0].map(|t| e.try_mixed_point(&fl, t).unwrap_or_else(|x| panic!("{}", x.0)));
        for (p, t) in ends.iter().zip([1200.0, 1500.0]) {
            let read = |thr: Throttle| e.try_instant(&fl, nu(p), thr, &p.open, &p.shares()).unwrap_or_else(|x| panic!("{name} {alpha}: {}", x.0));
            let i = read(Throttle::Tt4(t));
            let (x, m) = (i.pipe.unwrap(), p.mixed.as_ref().unwrap());
            let w = [i.rate[0].abs(), i.rate[1].abs(), rel(i.alpha, p.point.alpha), rel(i.sp_thrust * i.mdot, p.point.thrust), rel(x.m6, m.detail.m_core),
                     rel(x.p_meet, m.detail.p_meet), (i.total_share() - p.total_share()).abs()].into_iter().fold(0.0, f64::max);
            let j = read(Throttle::Fuel(i.fuel));
            let v = [rel(j.tt4, t), rel(j.sp_thrust, i.sp_thrust), (j.rate[1] - i.rate[1]).abs()].into_iter().fold(0.0, f64::max);
            let off = |forget: bool| { if forget { ex().forget() } e.try_instant(&fl, [0.95, 0.85], Throttle::Tt4(t), &p.open, &p.shares()).unwrap() };
            let (a, b) = (off(true), off(false));
            let c = [rel(a.sp_thrust, b.sp_thrust), (a.rate[1] - b.rate[1]).abs(), rel(a.phi[0], b.phi[0])].into_iter().fold(0.0, f64::max);
            println!("cooled {name} {alpha} {shares:?} M{} {t}: air {:.4}, off {w:.1e}, metered {v:.1e}, cold against warm {c:.1e}", fl.m0, p.total_share());
            assert!(w < 1e-6 && v < 1e-7 && c < 1e-8);
        }
        let (t, k0) = (std::time::Instant::now(), ex().trials());
        let run = e.slam(&fl, |s| Throttle::Tt4(1200.0 + 300.0 * f64::min(s / 0.5, 1.0)), &ends[0], 6.0, 0.04);
        assert!(run.stop.is_none(), "{}", run.stop.unwrap().why.0);
        let last = &run.points.last().unwrap().1;
        println!("  a slam of 150 steps in {:.1?}: {} trials of the pipe, {} passes in the closing ones", t.elapsed(), ex().trials() - k0, run.points.iter().map(|p| p.1.passes).sum::<usize>());
        assert!(rel(last.sp_thrust * last.mdot, ends[1].point.thrust) < 0.02);
    }
}
#[test] fn gate7_cooled_1() { cooled_gate(&Gas::thermally_perfect(), "tp", 1.0, Shares::ReSet) }
#[test] fn gate7_cooled_2_fixed() { cooled_gate(&Gas::reacting(), "reacting", 2.0, Shares::Fixed) }
#[test] fn gate7_cooled_8() { cooled_gate(&Gas::thermally_perfect(), "tp", 8.0, Shares::ReSet) }

/// Gate 7's other half: where no row needs air it is the uncooled instant.
#[test]
fn gate7_no_air_is_the_uncooled_instant() {
    let g = Gas::thermally_perfect();
    for alpha in [2.0, 8.0] {
        let free = cooled(&g, alpha, Charge { limit: MetalLimit::new(1.0, 5000.0, 5000.0), ..Charge::default() }, Shares::ReSet, MapShape::Flow.map(), page_losses());
        let p = mixed(&g, alpha, best_fan(alpha), MapShape::Flow.map()).plant(1.0);
        for fl in [cruise(), sls()] {
            let a = free.try_mixed_point(&fl, 1200.0).unwrap();
            let i = free.try_instant(&fl, [0.95, 0.85], Throttle::Tt4(1400.0), &a.open, &a.shares()).unwrap();
            let j = p.inner.try_instant(&fl, 0.85, 0.95, 1400.0).unwrap();
            let w = [rel(i.sp_thrust, j.sp_thrust), (i.rate[1] - j.phi_lp_dot).abs(), (i.rate[0] - j.phi_hp_dot).abs(), rel(i.alpha, j.close.fan.unwrap().alpha)]
                .into_iter().fold(0.0, f64::max);
            println!("no air, bypass {alpha} M{}: {w:.1e}", fl.m0);
            assert!(a.total_share() == 0.0 && w < 1e-8);
        }
    }
}

/// The cooled engine's energy at speeds no balance holds. Bearings without friction, so that what is left over is the shafts' alone.
#[test]
fn gate8_the_cooled_energy_closes_unbalanced() {
    let l = Losses { eta_m: 1.0, ..page_losses() };
    let g = Gas::thermally_perfect();
    for alpha in [1.0, 8.0] {
        let e = cooled(&g, alpha, Charge::default(), Shares::ReSet, MapShape::Flow.map(), l);
        let t = &e.plant.inner;
        for (fl, n, tt4) in [(cruise(), [0.93, 0.8], 1500.0), (cruise(), [1.0, 1.0], 1350.0), (sls(), [0.9, 0.7], 1500.0)] {
            let i = e.try_instant(&fl, n, Throttle::Tt4(tt4), &vec![false; e.design.rows.len()], &e.design.rows.iter().map(|r| r.share).collect::<Vec<_>>()).unwrap_or_else(|x| panic!("{alpha}: {}", x.0));
            let (s6a, f) = (i.pipe.unwrap().s6a, i.fuel / i.mdot);
            let heat = f * l.eta_b * g.hpr();
            let shafts = (i.rate[0] * t.p_ref_hp * n[0] + i.rate[1] * t.p_ref_lp * n[1]) / i.mdot;
            let out = (1.0 + f) * g.h_t(s6a.tt, f) + i.alpha * g.h_c(s6a.tt);
            let off = (out + shafts - heat - (1.0 + i.alpha) * g.h_c(t.inlet(&fl).0)) / heat;
            println!("cooled {alpha} M{} {n:?} {tt4}: {off:.1e} of the fuel, the shafts take {:.1} %, air {:.3}", fl.m0, 100.0 * shafts / heat, i.total_share());
            assert!(off.abs() < 1e-7 && i.total_share() > 0.0 && shafts.abs() > 0.01 * heat);
        }
    }
}

/// A slam's search starts from the last instant's pressure. Started far too high, it passes trials whose bypass air is almost at rest, where the
/// area check read the solver's rounding as a fan past its chart and turned the search round (met on the frozen grid, 2026-12-30).
#[test]
fn a_search_started_from_the_other_end_of_the_move_lands_on_the_same_instant() {
    for (alpha, fl) in [(1.0, sls()), (2.0, cruise()), (8.0, sls())] {
        for (name, m) in shapes() {
            let p = mixed(&Gas::thermally_perfect(), alpha, best_fan(alpha), m).plant(1.0);
            let ends = [1100.0, 1500.0].map(|t| (t, p.inner.try_equilibrium(&fl, t, None).unwrap().0));
            for (a, b) in [(0, 1), (1, 0)] {
                let at = |k: usize| p.inner.try_instant(&fl, ends[k].1.nu_lp, ends[k].1.nu_hp, ends[k].0).unwrap_or_else(|x| panic!("{alpha} {name}: {}", x.0));
                p.inner.inner.base.exhaust.as_ref().unwrap().forget();
                let cold = at(a).sp_thrust;
                at(b);
                assert!(rel(at(a).sp_thrust, cold) < 1e-9, "{alpha} {name}");
            }
        }
    }
}
