//! RUNG 114 — the throttle slam on a turbofan. Anchor `docs/plans/rung114-anchor-turbofan-slam.md` § 2 (gates), § 3 (scores).

use turbojet::engine::FlightCondition;
use turbojet::fan_transient::{flux, plant, split_residual, try_fan_face};
use turbojet::flown_turbofan::{split_rung109, FlownTurbofan};
use turbojet::fuel_transient::{FuelLimiters, FuelTransientCore};
use turbojet::gas::Gas;
use turbojet::map::ComponentMap;
use turbojet::sandbox::{GasModel, MapShape, Settings};
use turbojet::turbofan::{build_turbofan, Turbofan};
use turbojet::two_spool::IdleRule;

const MDOT: f64 = 20.0;
const PHI_STALL: f64 = 0.65;
const DESIGNS: [(f64, f64); 4] = [(0.0, 1.6), (2.0, 3.46), (6.0, 1.81), (10.0, 1.48)];

fn cruise() -> FlightCondition { FlightCondition { t0: 250.0, p0: 50_000.0, m0: 0.85 } }
fn sls() -> FlightCondition { FlightCondition { t0: 288.15, p0: 101_325.0, m0: 0.0 } }
fn shapes() -> [(&'static str, ComponentMap); 3] {
    [("flow", MapShape::Flow.map()), ("pressure", MapShape::Pressure.map()), ("tilted", MapShape::Tilted.map())]
}
fn rel(a: f64, b: f64) -> f64 { ((a - b) / b).abs() }

fn design(gas: &Gas, alpha: f64, pi_f: f64) -> Turbofan {
    let s = Settings { alpha, pi_f, ..Settings::defaults() };
    build_turbofan(gas.clone(), 10.0, 1500.0, cruise().p0, turbojet::engine::Losses { nozzle_convergent: true, ..s.losses() }, s.fan())
}

/// The steady engine (rung 111's) and the plant, on one design.
fn pair(gas: &Gas, alpha: f64, pi_f: f64, m: ComponentMap) -> (FlownTurbofan, FuelTransientCore) { pair_rho(gas, alpha, pi_f, m, 1.0) }

fn pair_rho(gas: &Gas, alpha: f64, pi_f: f64, m: ComponentMap, rho: f64) -> (FlownTurbofan, FuelTransientCore) {
    let tf = design(gas, alpha, pi_f);
    let c = split_rung109(&tf, &cruise(), MDOT).expect("split");
    let m = m.with_phi_surge(PHI_STALL);
    let ft = FlownTurbofan::with_charts(gas, c, &cruise(), MDOT, m, m);
    let p = plant(c.engine(gas, cruise().p0), cruise(), MDOT, m, m, rho);
    let b = &p.inner.inner.base;
    b.below_choke.set(true);
    b.standing.set(true);
    b.idle_rule.set(IdleRule::Refuse);
    (ft, p)
}

/// Gates 3 and 4: the plant's own equilibrium, which never calls the matcher, IS rung 111's point; and the fuel it burns,
/// metered, gives the same instant.
#[test]
fn gate3_the_steady_end_is_rung_111s_point() {
    let (mut n, mut worst, mut worst4) = (0, 0.0f64, 0.0f64);
    let (mut choked, mut open) = (0, 0);
    for g in [GasModel::Perfect.gas(), Gas::thermally_perfect()] {
        for (alpha, pi_f) in &DESIGNS[1..] {
            for (name, m) in shapes() {
                let (ft, p) = pair(&g, *alpha, *pi_f, m);
                for fl in [cruise(), sls()] {
                    for tt4 in [1500.0, 1300.0, 1100.0] {
                        let at = format!("({alpha},{pi_f}) {name} M{} {tt4}", fl.m0);
                        let a = ft.try_match(&fl, tt4).unwrap_or_else(|e| panic!("{at}: steady: {}", e.0));
                        let (i, _, _) = p.inner.try_equilibrium(&fl, tt4, None).unwrap_or_else(|e| panic!("{at}: {}", e.0));
                        let (c, f) = (&i.close, i.close.fan.expect("a fan"));
                        let w = [rel(f.alpha, a.alpha), rel(f.pi_f, a.pi_f), rel(c.pi_hpc, a.pi_hpc), rel(i.nu_lp, a.n_fan_map),
                                 rel(i.nu_hp, a.n_hp_map), rel(f.phi, a.phi_fan), rel(c.phi_hp, a.phi_hp),
                                 rel(c.f, a.station("4").far), rel(c.mdot_air, a.mdot_core),
                                 rel(i.sp_thrust * c.mdot_air, a.thrust)].into_iter().fold(0.0, f64::max);
                        assert!(w <= 1e-8, "{at}: {w:e}");
                        worst = worst.max(w);
                        if a.fan_choked(fl.p0) == Some(true) { choked += 1 } else { open += 1 }
                        let j = p.try_instant_fuel(&fl, i.nu_lp, i.nu_hp, c.f * c.mdot_air).unwrap_or_else(|e| panic!("{at}: {}", e.0));
                        let q = &j.base;
                        let w = [rel(q.tt4, tt4), rel(q.sp_thrust, i.sp_thrust), rel(q.close.phi_lp, c.phi_lp),
                                 (q.phi_lp_dot - i.phi_lp_dot).abs(), (q.phi_hp_dot - i.phi_hp_dot).abs()].into_iter().fold(0.0, f64::max);
                        assert!(w <= 1e-9, "{at}: fuel metered: {w:e}");
                        worst4 = worst4.max(w);
                        n += 1;
                    }
                }
            }
        }
    }
    println!("gate 3: {n} points, worst {worst:.1e}; fuel metered {worst4:.1e}; fan nozzle choked {choked}, not {open}");
    assert!(n == 108 && choked > 0 && open > 0);
}

/// Gate 6: the split's residual changes sign once.
#[test]
fn gate6_one_split() {
    let g = Gas::thermally_perfect();
    let (mut n, mut dry) = (0, 0);
    for (alpha, pi_f) in &DESIGNS[1..] {
        for (name, m) in shapes() {
            let (_, p) = pair(&g, *alpha, *pi_f, m);
            let c = &p.inner.inner;
            let fh = c.base.fan.expect("a fan");
            for fl in [cruise(), sls()] {
                let (tt2, pt2, _) = p.inner.inlet(&fl);
                for nu in [0.4, 0.55, 0.7, 0.85, 1.0, 1.15] {
                    let nl = nu * (c.tt2_d / tt2).sqrt();
                    for core in [0.1, 0.3, 0.6, 1.0, 1.4] {
                        let mut turns = Vec::new();
                        let mut last = split_residual(c, &g, &fh, tt2, pt2, fl.p0, nl, core, 0.0).unwrap();
                        let first = last;
                        for k in 1..=300 {
                            let a = 8.0 * alpha * k as f64 / 300.0 / core.min(1.0);
                            let v = split_residual(c, &g, &fh, tt2, pt2, fl.p0, nl, core, a).unwrap();
                            if (v > 0.0) != (last > 0.0) { turns.push(a) }
                            last = v;
                        }
                        let at = format!("({alpha},{pi_f}) {name} M{} nu {nu} core {core}", fl.m0);
                        match try_fan_face(c, &g, &fh, tt2, pt2, fl.p0, nl, core) {
                            Ok(f) => {
                                assert_eq!(turns.len(), 1, "{at}: first {first:.2e}, turns {turns:?}");
                                let (fast, slow) = (flux(&fh, &f.s13(), fl.p0, &g), fh.bypass.flux(&f.s13(), fl.p0, &g));
                                assert!(rel(fast, slow) < 1e-13, "{at}: flux {fast} {slow}");
                            }
                            Err(e) => { assert!(turns.is_empty(), "{at}: {} but turns {turns:?}", e.0); dry += 1 }
                        }
                        n += 1;
                    }
                }
            }
        }
    }
    println!("gate 6: {n} splits, {dry} where the fan cannot blow");
}

/// Gate 2: a whisper of bypass is the engine without any, at speeds no shaft balance holds.
#[test]
fn gate2_a_whisper_of_bypass_is_none() {
    let (mut n, mut worst) = (0, 0.0f64);
    for g in [GasModel::Perfect.gas(), Gas::thermally_perfect()] {
        for (name, m) in shapes() {
            let (a, b) = (pair(&g, 0.0, 1.6, m).1, pair(&g, 1e-9, 1.6, m).1);
            for fl in [cruise(), sls()] {
                for (nl, nh, tt4) in [(1.0, 1.0, 1500.0), (0.8, 0.95, 1400.0), (0.95, 0.9, 1100.0), (0.75, 0.88, 1250.0)] {
                    let x = a.inner.try_instant(&fl, nl, nh, tt4).unwrap_or_else(|e| panic!("{name}: {}", e.0));
                    let y = b.inner.try_instant(&fl, nl, nh, tt4).unwrap_or_else(|e| panic!("{name}: {}", e.0));
                    assert!(x.close.fan.is_none() && y.close.fan.is_some());
                    let w = [rel(y.close.phi_lp, x.close.phi_lp), rel(y.close.pi_lpc, x.close.pi_lpc), rel(y.close.pi_hpc, x.close.pi_hpc),
                             rel(y.close.mdot_air, x.close.mdot_air), rel(y.sp_thrust, x.sp_thrust),
                             (y.phi_lp_dot - x.phi_lp_dot).abs(), (y.phi_hp_dot - x.phi_hp_dot).abs()].into_iter().fold(0.0, f64::max);
                    assert!(w <= 1e-6, "{name} M{} ({nl},{nh}) {tt4}: {w:e}", fl.m0);
                    (n, worst) = (n + 1, worst.max(w));
                }
            }
        }
    }
    println!("gate 2: {n} instants, worst {worst:.1e}");
}

/// Gate 5: the instant re-derived from the anchor's § 1 on a perfect gas, in bare arithmetic with its own bisections. The
/// turbines are on the old pin law: the ellipse is rung 104's, and gate 3 carries it.
#[test]
fn gate5_an_unbalanced_instant_by_hand() {
    use turbojet::turbine_law::TurbineLaw;
    let g = GasModel::Perfect.gas();
    let sp = &g.spec;
    let (gc, cc, rc, gt, ct, rt) = (sp.gamma_c, sp.cp_c, sp.r_c, sp.gamma_t, sp.cp_t, sp.r_t);
    // A convergent nozzle: (exit speed, T9, p9). Choked, the throat is where V² = 2cp(Tt − T) meets kRT (rung 30); else
    // the Mach number of the full expansion (rung 1). This gas rounds `cp` and `R` apart, so the two differ by 1e-4.
    let jet = |tt: f64, pt: f64, p0: f64, k: f64, cp: f64, r: f64| -> (f64, f64, f64) {
        let t = tt / (1.0 + k * r / (2.0 * cp));
        let p = pt * (t / tt).powf(k / (k - 1.0));
        if p > p0 { return ((k * r * t).sqrt(), t, p) }
        let m2 = ((pt / p0).powf((k - 1.0) / k) - 1.0).max(0.0) * 2.0 / (k - 1.0);
        let t = tt / (1.0 + (k - 1.0) / 2.0 * m2);
        ((m2 * k * r * t).sqrt(), t, p0)
    };
    let bisect = |f: &dyn Fn(f64) -> f64, mut lo: f64, mut hi: f64| {
        assert!(f(lo) < 0.0 && f(hi) > 0.0, "the hand calculation does not bracket: {} {}", f(lo), f(hi));
        for _ in 0..200 { let m = 0.5 * (lo + hi); if f(m) < 0.0 { lo = m } else { hi = m } }
        0.5 * (lo + hi)
    };
    let (mut n, mut worst, mut subsonic, mut free, mut away) = (0, 0.0f64, 0, 0, 0);
    for (alpha_d, pi_f) in &DESIGNS[1..] {
        for (name, m) in shapes() {
            let m = ComponentMap { a_t: 0.0, ..m };
            let (ft, p) = pair(&g, *alpha_d, *pi_f, m);
            p.inner.inner.base.turbine_law.set(TurbineLaw::Pin);
            let (d, c) = (ft.design().unwrap(), ft.components);
            let st = |l: &str| *d.station(l);
            let (s2, s25, s3, s4, s45, s5) = (st("2"), st("25"), st("3"), st("4"), st("45"), st("5"));
            let e = (gc - 1.0) / gc;
            // Design, by hand from the inlet state.
            let rise = pi_f.powf(e) - 1.0;
            let t13d = s2.tt * (1.0 + rise / c.eta_f);
            let (dh_root, dh_tip) = (s25.tt - s2.tt, t13d - s2.tt);
            let dt_fan_d = (dh_root + alpha_d * dh_tip) / (1.0 + alpha_d);
            let (v, t, q) = jet(t13d, pi_f * c.pi_fn * s2.pt, cruise().p0, gc, cc, rc);
            let a18 = alpha_d * MDOT / (q / (rc * t) * v);
            let vane = MDOT * (1.0 + s4.far) * s4.tt.sqrt() / s4.pt;
            let (tau_h, tau_l) = (s45.tt / s4.tt, s5.tt / s45.tt);
            let pi_t = s5.pt / s4.pt;
            let (v, t, q) = jet(s5.tt, c.pi_n * s5.pt, cruise().p0, gt, ct, rt);
            let a8 = MDOT * (1.0 + s4.far) / (q / (rt * t) * v);
            let (pref_l, pref_h) = (MDOT * cc * (dh_root + alpha_d * dh_tip), MDOT * cc * (s3.tt - s25.tt));
            let psi = |f: f64| { let u = f - 1.0; 1.0 - m.sigma * u * u - m.l * u };
            let drop = |f: f64, n: f64| { let (u, v) = (f - 1.0, n - 1.0); m.a * u * u + m.b * v * v + m.c * u * v };
            for (fl, nl, nh, tt4) in [(cruise(), 1.0, 1.0, 1400.0), (cruise(), 0.93, 1.02, 1550.0), (cruise(), 0.97, 0.9, 1250.0),
                                      (sls(), 0.7, 0.93, 1500.0), (sls(), 1.0, 0.95, 1450.0)] {
                let at = format!("({alpha_d},{pi_f}) {name} M{} ({nl},{nh}) {tt4}", fl.m0);
                let i = p.inner.try_instant(&fl, nl, nh, tt4).unwrap_or_else(|e| panic!("{at}: {}", e.0));
                let x = *p.inner.inner.base.try_freestream_for(&fl).map(|(s, _)| s).as_ref().unwrap();
                let v0 = p.inner.inlet(&fl).2;
                let (tt2, pt2) = (x.tt, c.pi_d * x.pt);
                let n_f = nl * (s2.tt / tt2).sqrt();
                // The fan at a core flow and a split: (Tt25, Tt13, π_f).
                let fan = |mc: f64, a: f64| -> (f64, f64, f64, f64) {
                    let mf = (1.0 + a) * mc * tt2.sqrt() / pt2 / ((1.0 + alpha_d) * MDOT * s2.tt.sqrt() / s2.pt);
                    let phi = mf / n_f;
                    let dt = tt2 * dt_fan_d / s2.tt * psi(phi) * n_f * n_f;
                    let (er, et) = (c.eta_root - drop(phi, n_f), c.eta_f - drop(phi, n_f));
                    let ds = dt * (1.0 + a) / (1.0 / er + a / et);
                    (tt2 + ds / er, tt2 + ds / et, (1.0 + ds / tt2).max(0.0).powf(1.0 / e), phi)
                };
                let split = |mc: f64| bisect(&|a: f64| {
                    let (_, t13, pf, _) = fan(mc, a);
                    let pt = pf * c.pi_fn * pt2;
                    if !(pt > fl.p0) || !(t13 > tt2) { return a * mc }
                    let (v, t, q) = jet(t13, pt, fl.p0, gc, cc, rc);
                    a * mc - a18 * q / (rc * t) * v
                }, 0.0, 60.0 * MDOT / mc);
                let hp = |mc: f64| -> (f64, f64, f64, f64, f64) {
                    let a = split(mc);
                    let (t25, _, pf, _) = fan(mc, a);
                    let mh = mc * t25.sqrt() / (pf * pt2) / (MDOT * s25.tt.sqrt() / s25.pt);
                    let nhc = nh * (s25.tt / t25).sqrt();
                    let ph = mh / nhc;
                    let t3 = t25 + t25 * (s3.tt / s25.tt - 1.0) * psi(ph) * nhc * nhc;
                    let pi = (1.0 + (c.eta_hpc - drop(ph, nhc)) * (t3 / t25 - 1.0)).powf(1.0 / e);
                    let f = (ct * tt4 - cc * t3) / (c.eta_b * sp.hpr - ct * tt4);
                    (a, t3, c.pi_b * pi * pf * pt2, f, ph)
                };
                let mc = bisect(&|mc: f64| { let (_, _, pt4, f, _) = hp(mc); mc - vane * pt4 / tt4.sqrt() / (1.0 + f) }, 0.6 * i.close.mdot_air, 1.4 * i.close.mdot_air);
                let (a, t3, pt4, f, ph) = hp(mc);
                let (t25, t13, pf, phi_f) = fan(mc, a);
                let t45 = tau_h * tt4;
                // Both turbines at their design ratios while the core nozzle is choked; past that the LP turbine expands only
                // as far as leaves the gas enough pressure to get out (rung 97).
                let (mut t5, mut pt5) = (tau_l * t45, pi_t * pt4);
                if jet(t5, c.pi_n * pt5, fl.p0, gt, ct, rt).2 == fl.p0 {
                    free += 1;
                    let pt45 = s45.pt / s4.pt * pt4;
                    let t_at = |pt: f64| t45 * (1.0 - c.eta_lpt * (1.0 - (pt / pt45).powf((gt - 1.0) / gt)));
                    pt5 = bisect(&|pt: f64| {
                        let (v, t, q) = jet(t_at(pt), c.pi_n * pt, fl.p0, gt, ct, rt);
                        a8 * q / (rt * t) * v - mc * (1.0 + f)
                    }, fl.p0 / c.pi_n, pt45);
                    t5 = t_at(pt5);
                }
                let rate_h = mc * (c.eta_m_hp * (1.0 + f) * ct * (tt4 - t45) - cc * (t3 - t25)) / (pref_h * nh);
                let rate_l = mc * (c.eta_m_lp * (1.0 + f) * ct * (t45 - t5) - cc * (t25 - tt2) - a * cc * (t13 - tt2)) / (pref_l * nl);
                let (v9, t9, p9) = jet(t5, c.pi_n * pt5, fl.p0, gt, ct, rt);
                let (v19, t19, p19) = jet(t13, c.pi_fn * pf * pt2, fl.p0, gc, cc, rc);
                if p19 == fl.p0 { subsonic += 1 }
                let push = (1.0 + f) * (v9 + rt * t9 * (1.0 - fl.p0 / p9) / v9) - v0
                    + a * (v19 - v0 + rc * t19 * (1.0 - fl.p0 / p19) / v19);
                let k = i.close.fan.unwrap();
                let w = [rel(k.alpha, a), rel(k.pi_f, pf), rel(k.phi, phi_f), rel(i.close.phi_hp, ph), rel(i.close.mdot_air, mc),
                         rel(i.sp_thrust, push), (i.phi_hp_dot - rate_h).abs(), (i.phi_lp_dot - rate_l).abs()];
                let big = w.into_iter().fold(0.0, f64::max);
                assert!(big <= 1e-8, "{at}: {w:?}");
                if i.phi_lp_dot.abs() > 1e-3 && i.phi_hp_dot.abs() > 1e-3 { away += 1 }
                (n, worst) = (n + 1, worst.max(big));
            }
        }
    }
    println!("gate 5: {n} unbalanced instants by hand, worst {worst:.1e}; fan nozzle subsonic at {subsonic}; core nozzle subsonic at {free}; both shafts out of balance at {away}");
    assert!(away >= 40, "a balanced instant hides a wrong reference power");
    assert!(n == 45 && subsonic > 0 && free > 0 && free < n);
}

/// Gate 8: only the slam's own plant flies a fan.
#[test]
fn gate8_every_other_plant_refuses_a_fan() {
    let g = Gas::thermally_perfect();
    let c = split_rung109(&design(&g, 6.0, 1.81), &cruise(), MDOT).unwrap();
    let m = MapShape::Flow.map();
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        FuelTransientCore::new(c.engine(&g, cruise().p0), cruise(), MDOT, m, m, 1.0)
    }));
    let e = r.err().expect("rung 43's own constructor must refuse a fan");
    assert!(e.downcast_ref::<String>().unwrap().contains("cannot fly a turbofan"));
}

#[derive(Clone, Copy)]
struct At { s: f64, tt4: f64, phi: [f64; 2], alpha: f64, thrust: f64 }

const DS: f64 = 0.02;

/// One run of the grid: every recorded point, its split re-read.
fn march(p: &FuelTransientCore, fl: &FlightCondition, (from, to): (f64, f64), fuel: bool, ds: f64) -> (Vec<At>, bool) {
    let ends = [from, to].map(|t| p.inner.try_equilibrium(fl, t, None).unwrap_or_else(|e| panic!("steady {t}: {}", e.0)).0);
    let (a, b) = if fuel { let f = |i: &turbojet::two_spool_transient::Instant2| i.close.f * i.close.mdot_air; (f(&ends[0]), f(&ends[1])) } else { (from, to) };
    let at = |s: f64| a + (b - a) * f64::min(s / 0.5, 1.0);
    let nu = (ends[0].nu_lp, ends[0].nu_hp);
    let pts: Vec<(f64, f64, f64)> = if fuel {
        p.integrate_fuel(fl, at, nu, 6.0, ds, &FuelLimiters { below_ceiling: true, ..FuelLimiters::default() })
            .iter().map(|x| (x.s, x.nu_lp, x.nu_hp)).collect()
    } else {
        p.inner.integrate(fl, at, nu, 6.0, ds).iter().map(|x| (x.s, x.nu_lp, x.nu_hp)).collect()
    };
    let done = pts.len() == (6.0 / ds).round() as usize + 1;
    (pts.into_iter().map(|(s, l, h)| {
        let i = if fuel { p.try_instant_fuel(fl, l, h, at(s)).map(|i| i.base) } else { p.inner.try_instant(fl, l, h, at(s)) }
            .unwrap_or_else(|e| panic!("a recorded point re-reads: {}", e.0));
        At { s, tt4: i.tt4, phi: [i.close.phi_lp, i.close.phi_hp], alpha: i.close.fan.map_or(0.0, |f| f.alpha), thrust: i.sp_thrust * i.close.mdot_air }
    }).collect(), done)
}

/// Gate 7: half the step moves no extreme, and a run is the same run twice; at equal shafts and at the heaviest LP shaft the page
/// runs (`sandbox_seconds::SLAM_RHO_MAX`).
fn half_the_step(rho: f64, fuel: bool) {
    let (_, p) = pair_rho(&Gas::thermally_perfect(), 6.0, 1.81, MapShape::Flow.map(), rho);
    let (a, x) = march(&p, &cruise(), (1100.0, 1500.0), fuel, DS);
    let (b, y) = march(&p, &cruise(), (1100.0, 1500.0), fuel, 0.5 * DS);
    assert!(x && y);
    let ext = |v: &[At]| [v.iter().map(|q| q.phi[0]).fold(f64::INFINITY, f64::min), v.iter().map(|q| q.phi[1]).fold(f64::INFINITY, f64::min),
                          v.iter().map(|q| q.tt4).fold(0.0, f64::max), v.last().unwrap().thrust];
    let worst = ext(&a).into_iter().zip(ext(&b)).map(|(p, q)| rel(p, q)).fold(0.0, f64::max);
    let (c, _) = march(&p, &cruise(), (1100.0, 1500.0), fuel, DS);
    assert!(a.iter().zip(&c).all(|(p, q)| p.thrust.to_bits() == q.thrust.to_bits() && p.alpha.to_bits() == q.alpha.to_bits()));
    println!("gate 7: rho {rho} fuel {fuel}: halving the step moves an extreme by {worst:.1e}");
    assert!(worst < 1e-4);
}
#[test] fn gate7_half_the_step_equal_shafts() { half_the_step(1.0, false); half_the_step(1.0, true) }
#[test] fn gate7_half_the_step_heaviest_shaft() { half_the_step(turbojet::sandbox_seconds::SLAM_RHO_MAX, true) }

/// § 3's frozen grid, one design at a time (four tests, so they run side by side). Each prediction's hits are printed and held.
struct Case { shape: usize, still: bool, up: bool, fuel: bool, run: Vec<At>, done: bool, steady: Vec<(f64, [f64; 2], f64)> }

fn grid(alpha: f64, pi_f: f64) -> Vec<Case> {
    let g = Gas::thermally_perfect();
    let mut out = Vec::new();
    for (k, (_, m)) in shapes().into_iter().enumerate() {
        let (_, p) = pair(&g, alpha, pi_f, m);
        for fl in [cruise(), sls()] {
            // The running line every 10 K, read between.
            let steady: Vec<_> = (0..=40).map(|j| {
                let t = 1100.0 + 10.0 * j as f64;
                let i = p.inner.try_equilibrium(&fl, t, None).unwrap_or_else(|e| panic!("steady {t}: {}", e.0)).0;
                (t, [i.close.phi_lp, i.close.phi_hp], i.close.fan.map_or(0.0, |f| f.alpha))
            }).collect();
            for up in [true, false] {
                for fuel in [false, true] {
                    let ends = if up { (1100.0, 1500.0) } else { (1500.0, 1100.0) };
                    let (run, done) = march(&p, &fl, ends, fuel, DS);
                    out.push(Case { shape: k, still: fl.m0 == 0.0, up, fuel, run, done, steady: steady.clone() });
                }
            }
        }
    }
    out
}

impl Case {
    /// The signed extreme of `x(s) − x_steady(Tt4(s))`; the run must stay on the line's 1100 to 1500 K.
    fn excursion(&self, x: impl Fn(&At) -> f64, y: impl Fn(&(f64, [f64; 2], f64)) -> f64) -> f64 {
        self.run.iter().map(|q| {
            let u = ((q.tt4 - 1100.0) / 10.0).clamp(0.0, 39.999);
            let j = u as usize;
            let w = u - j as f64;
            x(q) - ((1.0 - w) * y(&self.steady[j]) + w * y(&self.steady[j + 1]))
        }).fold(0.0, |a: f64, b| if b.abs() > a.abs() { b } else { a })
    }
}

/// Hits on § 3's claims, printed and held at what was measured. Q6's second half (the fan engine overshoots by LESS) is the
/// frozen grid's one miss, 0 of 6: `q6_the_same_throttle_move_is_a_bigger_one_on_a_fan` holds the reason and the sign.
fn score(alpha: f64, pi_f: f64) {
    let mut hit = [[0usize; 2]; 7];
    let mut mark = |q: usize, ok: bool| { hit[q][0] += usize::from(ok); hit[q][1] += 1 };
    for c in grid(alpha, pi_f) {
        let at = format!("({alpha},{pi_f}) {} {} {} {}", shapes()[c.shape].0, if c.still { "still " } else { "cruise" }, if c.up { "up  " } else { "down" },
                         if c.fuel { "fuel" } else { "Tt4 " });
        assert!(c.done, "{at}: stopped");
        let low = [0, 1].map(|j| c.run.iter().map(|q| q.phi[j]).fold(f64::INFINITY, f64::min));
        if c.fuel {
            let peak = c.run.iter().map(|q| q.tt4).fold(0.0, f64::max);
            println!("{at}: peak Tt4 {peak:.1} low phi {:.4} {:.4}", low[0], low[1]);
            if c.up { mark(6, peak > 1500.0) }
            continue;
        }
        let e = [0, 1].map(|j| c.excursion(|q| q.phi[j], |r| r.1[j]));
        let a = c.excursion(|q| q.alpha, |r| r.2);
        println!("{at}: e_LP {:+.4} e_HP {:+.4} e_alpha {a:+.3} low phi {:.4} {:.4}", e[0], e[1], low[0], low[1]);
        let r = (e[0] / e[1]).abs();
        if c.up && alpha != 2.0 { mark(1, if alpha > 0.0 { r < 1.0 } else { r > 1.0 }) }
        if alpha >= 6.0 { mark(if c.still { 3 } else { 2 }, (e[0] > 0.0) == (c.up != c.still)) }
        if alpha > 0.0 {
            mark(4, (e[1] < 0.0) == c.up);
            mark(5, (a > 0.0) == c.up);
        }
    }
    println!("({alpha},{pi_f}): hits/cells Q1..Q6 {:?}", &hit[1..]);
    assert!(hit.iter().all(|h| h[0] == h[1]), "{hit:?}");
}
#[test] fn grid_a0() { score(0.0, 1.6) }
#[test] fn grid_a2() { score(2.0, 3.46) }
#[test] fn grid_a6() { score(6.0, 1.81) }
#[test] fn grid_a10() { score(10.0, 1.48) }

/// Seconds-free time to 90 % of the steady thrust change, the lowest fan `φ` and the peak `Tt4`: UP, fuel metered.
fn heavy(alpha: f64, pi_f: f64, m: ComponentMap, fl: &FlightCondition, rho: f64) -> (f64, f64, f64) {
    let (_, p) = pair_rho(&Gas::thermally_perfect(), alpha, pi_f, m, rho);
    let end = |t: f64| { let i = p.inner.try_equilibrium(fl, t, None).unwrap().0; i.sp_thrust * i.close.mdot_air };
    let (a, b) = (end(1100.0), end(1500.0));
    let (run, done) = march(&p, fl, (1100.0, 1500.0), true, DS);
    assert!(done);
    let goal = a + 0.9 * (b - a);
    // Reached for good, not touched in passing.
    let k = run.iter().rposition(|q| q.thrust < goal).expect("starts below") + 1;
    let t90 = if k < run.len() {
        let (u, v) = (&run[k - 1], &run[k]);
        u.s + (v.s - u.s) * (goal - u.thrust) / (v.thrust - u.thrust)
    } else { f64::INFINITY };
    (t90, run.iter().map(|q| q.phi[0]).fold(f64::INFINITY, f64::min), run.iter().map(|q| q.tt4).fold(0.0, f64::max))
}

fn heavy_cells(k: usize) {
    let (name, m) = shapes()[k];
    for fl in [cruise(), sls()] {
        let (a1, a2) = (heavy(0.0, 1.6, m, &fl, 1.0), heavy(0.0, 1.6, m, &fl, 2.0));
        let (f0, f1, f2) = (heavy(6.0, 1.81, m, &fl, 0.5), heavy(6.0, 1.81, m, &fl, 1.0), heavy(6.0, 1.81, m, &fl, 2.0));
        // Q7, Q8.
        assert!(rel(f0.1, f2.1) < 0.02 && f2.0 / f1.0 > a2.0 / a1.0);
        println!("{name} M{}: low fan phi {:.5} {:.5} moved {:.2}%; t90 a0 {:.3}->{:.3} x{:.3}, a6 {:.3}->{:.3} x{:.3}", fl.m0, f0.1, f2.1,
                 100.0 * rel(f0.1, f2.1), a1.0, a2.0, a2.0 / a1.0, f1.0, f2.0, f2.0 / f1.0);
    }
}
#[test] fn heavy_flow() { heavy_cells(0) }
#[test] fn heavy_pressure() { heavy_cells(1) }
#[test] fn heavy_tilted() { heavy_cells(2) }

/// Q6's miss: the fan engine overshoots by MORE. The same 1100 → 1500 K is a bigger move on it: more of its core air has to
/// be spun up, so more fuel meets the old air.
#[test]
fn q6_the_same_throttle_move_is_a_bigger_one_on_a_fan() {
    let g = Gas::thermally_perfect();
    for fl in [cruise(), sls()] {
        let [turbojet, fan] = [(0.0, 1.6), (6.0, 1.81)].map(|(alpha, pi_f)| {
            let (_, p) = pair(&g, alpha, pi_f, shapes()[0].1);
            let e = [1100.0, 1500.0].map(|t| p.inner.try_equilibrium(&fl, t, None).unwrap().0);
            let q = |i: &turbojet::two_spool_transient::Instant2| i.close.f * i.close.mdot_air;
            let r = [e[1].close.mdot_air / e[0].close.mdot_air, q(&e[1]) / q(&e[0])];
            let peak = heavy(alpha, pi_f, shapes()[0].1, &fl, 1.0).2;
            println!("({alpha},{pi_f}) M{}: core air x{:.3} fuel x{:.3}, peak {peak:.0} K", fl.m0, r[0], r[1]);
            (r, peak)
        });
        assert!(fan.0[0] > turbojet.0[0] && fan.0[1] > turbojet.0[1] && fan.1 > turbojet.1);
    }
}

/// Part 2: with the turbine's cooling air charged, a steady point is where both shafts' rates vanish, the slam starts and
/// settles on the steady engine's points, and with no air needed it is the uncooled slam, bit for bit.
#[test]
fn part2_the_cooled_turbofan() {
    use turbojet::charged_cooling::Charge;
    use turbojet::flown_cooling::{Shares, Throttle};
    use turbojet::flown_cooling::Hardware;
    use turbojet::flown_two_cooling::FlownTwoCooling;
    use turbojet::hp_vane::HpVane;
    use turbojet::metal_temperature::MetalLimit;
    let g = Gas::thermally_perfect();
    let m = MapShape::Flow.map().with_phi_surge(PHI_STALL);
    for (alpha, pi_f) in [(2.0, 3.46), (6.0, 1.81)] {
        let s = Settings { alpha, pi_f, ..Settings::defaults() };
        let build = |ch: Charge| {
            let hw = Hardware { pi_c: 10.0, tt4: 1500.0, flight: cruise(), mdot: MDOT,
                                losses: turbojet::engine::Losses { nozzle_convergent: true, ..s.losses() } };
            FlownTwoCooling::try_new(&g, &g, hw, s.fan(), m, m, HpVane::Pin, ch, Shares::ReSet).unwrap_or_else(|e| panic!("{}", e.0))
        };
        let e = build(Charge::default());
        assert!(e.design.total_share > 0.0);
        for fl in [cruise(), sls()] {
            let ends = [1200.0, 1500.0].map(|t| e.try_point(&fl, t).unwrap_or_else(|x| panic!("{}", x.0)));
            for (p, t) in ends.iter().zip([1200.0, 1500.0]) {
                let i = e.try_instant(&fl, [p.point.n_hp_map, p.point.n_fan_map], Throttle::Tt4(t), &p.open, &p.shares()).unwrap_or_else(|x| panic!("{}", x.0));
                let w = [i.rate[0].abs(), i.rate[1].abs(), rel(i.alpha, p.point.alpha), rel(i.sp_thrust * i.mdot, p.point.thrust)];
                println!("cooled ({alpha},{pi_f}) M{} {t}: air {:.4} rates and misses {w:.2?}", fl.m0, p.total_share());
                assert!(w.iter().all(|x| *x < 1e-6), "{w:?}");
            }
            let run = e.slam(&fl, |s| Throttle::Tt4(1200.0 + 300.0 * f64::min(s / 0.5, 1.0)), &ends[0], 6.0, 0.04);
            assert!(run.stop.is_none());
            let last = &run.points.last().unwrap().1;
            assert!(rel(last.sp_thrust * last.mdot, ends[1].point.thrust) < 0.02);
        }
        // No air needed: rung 114's own uncooled instants.
        let free = build(Charge { limit: MetalLimit::new(1.0, 5000.0, 5000.0), ..Charge::default() });
        let (_, p) = pair(&g, alpha, pi_f, MapShape::Flow.map());
        let a = free.try_point(&cruise(), 1200.0).unwrap();
        let i = free.try_instant(&cruise(), [0.95, 0.85], Throttle::Tt4(1400.0), &a.open, &a.shares()).unwrap();
        let j = p.inner.try_instant(&cruise(), 0.85, 0.95, 1400.0).unwrap();
        println!("uncooled twin: thrust {} {} rates {:?} {} {}", i.sp_thrust, j.sp_thrust, i.rate, j.phi_hp_dot, j.phi_lp_dot);
        assert!(rel(i.sp_thrust, j.sp_thrust) < 1e-9 && (i.rate[1] - j.phi_lp_dot).abs() < 1e-9 && (i.rate[0] - j.phi_hp_dot).abs() < 1e-9);
    }
}

/// Part 3: the fan weighed. Q9, and what it is made of.
#[test]
fn part3_the_fans_weight() {
    use turbojet::sandbox::FlySettings;
    use turbojet::sandbox_seconds::{fly_rotors, Weighed};
    let d = FlySettings::defaults();
    let mut rho = Vec::new();
    for (alpha, pi_f) in DESIGNS {
        for stages in [2.0, 3.0, 5.0] {
            let s = FlySettings { design: Settings { alpha, pi_f, cool_stages: stages, ..d.design }, ..d };
            match fly_rotors(&s) {
                Ok(w) => {
                    let Weighed::Two { lp, hp } = &w else { panic!("two shafts") };
                    println!("({alpha},{pi_f}) {stages} stages: rho {:.3} tau_L {:.3} s tau_H {:.3} s; LP {:.0} rpm fan rows {} tip {:.3} m I {:.3} (turbine {:.0}%, floor {}) P {:.2} MW; HP {:.0} rpm I {:.4}",
                             w.rho().unwrap(), lp.tau(), hp.tau(), lp.rpm(), lp.compressor.len(), lp.compressor[0].r_tip, lp.inertia(), 100.0 * lp.turbine_share(), lp.floor_binds, lp.p_ref / 1e6, hp.rpm(), hp.inertia());
                    if stages == 3.0 { rho.push(w.rho().unwrap()) }
                }
                Err(e) => println!("({alpha},{pi_f}) {stages} stages: {}", e.0),
            }
        }
    }
    // Q9; and every fan's shaft is slower than its core's, inside the slam's range.
    assert!(rho.len() == 4 && rho[2] > 1.75, "{rho:?}");
    assert!(rho[1..].iter().all(|r| *r > rho[0] && *r < turbojet::sandbox_seconds::SLAM_RHO_MAX));
}

/// At its own rotors' ratio a fan engine takes about as long again to push as its HP shaft does to spin up.
#[test]
fn part3_the_page_runs_it_in_seconds() {
    use turbojet::sandbox::FlySettings;
    use turbojet::sandbox_seconds::fly_rotors;
    use turbojet::sandbox_transient::{SlamSettings, ThrottleMode};
    let d = FlySettings::defaults();
    for (alpha, pi_f) in [(0.0, 1.6), (6.0, 1.81)] {
        let fly = FlySettings { design: Settings { alpha, pi_f, ..d.design }, ..d };
        let clock = fly_rotors(&fly).unwrap_or_else(|e| panic!("{}", e.0)).clock();
        for weights in [false, true] {
            let s = SlamSettings { fly, mode: ThrottleMode::Fuel, weights, settle: 8.0, ..SlamSettings::defaults() };
            let o = turbojet::sandbox_two_slam::slam(&s).unwrap_or_else(|e| panic!("{}", e.0));
            assert!(o.stop.is_none());
            let t = |part: f64| {
                let goal = o.start.thrust + part * (o.end.thrust - o.start.thrust);
                o.points.iter().rposition(|(_, p)| p.thrust < goal).map_or(0.0, |k| o.points[(k + 1).min(o.points.len() - 1)].0)
            };
            println!("({alpha},{pi_f}) rho {:.2}: 90% of the thrust at {:.2} tau = {:.2} s; 95% {:.2} tau; peak Tt4 {:.0}", o.rho, t(0.9), t(0.9) * clock, t(0.95),
                     o.points.iter().map(|p| p.1.tt4).fold(0.0, f64::max));
            assert!(t(0.95) < 8.0);
        }
    }
}
