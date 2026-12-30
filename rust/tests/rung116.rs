//! RUNG 116 — THE MIXED ENGINE FLOWN. Anchor: `docs/plans/rung116-anchor-mixed-flown.md`; spec: `docs/rung116-spec.md`.

use turbojet::afterburner::{Afterburner, Throat};
use turbojet::charged_cooling::Charge;
use turbojet::components::choked_mfp;
use turbojet::metal_temperature::MetalLimit;
use turbojet::engine::{FlightCondition, Losses};
use turbojet::flown_cooling::{Hardware, Shares};
use turbojet::flown_two_cooling::FlownTwoCooling;
use turbojet::flown_mixed::{is_refusal, FlownMixed, MixedPoint, AIR_AT_SOUND, NOTHING_LEFT, NO_WAY_OUT};
use turbojet::flown_turbofan::{split_rung109, FlownPoint, FlownTurbofan};
use turbojet::gas::{Abort, FlowState, Gas, GasSpec};
use turbojet::map::ComponentMap;
use turbojet::mixer::{best_mixed, try_mix, Mixer};
use turbojet::turbine_law::TurbineLaw;
use turbojet::turbofan::{build_turbofan, Fan};

fn losses() -> Losses {
    Losses { pi_d: 0.97, eta_c: 0.88, eta_b: 0.99, pi_b: 0.96, eta_t: 0.90, eta_m: 0.99, pi_n: 0.98, nozzle_convergent: true, ..Losses::default() }
}
fn cruise() -> FlightCondition { FlightCondition::new(216.65, 22_632.0, 0.8) }
type Make = fn() -> Gas;
const GASES: [(&str, Make); 4] = [("perfect", Gas::default), ("tp", Gas::thermally_perfect), ("reacting", Gas::reacting),
                                  ("equilibrium", Gas::reacting_equilibrium)];
fn standing() -> FlightCondition { FlightCondition::new(288.15, 101_325.0, 0.0) }
fn chart() -> ComponentMap { ComponentMap::surge_flow().with_phi_surge(0.65) }
/// Two consistent perfect gases (`cp = γR/(γ−1)`), cold and hot.
fn two_gases() -> Gas {
    let cp = |g: f64, r: f64| g * r / (g - 1.0);
    Gas::new(GasSpec { gamma_c: 1.4, r_c: 287.0, cp_c: cp(1.4, 287.0), gamma_t: 1.33, r_t: 288.5, cp_t: cp(1.33, 288.5), ..GasSpec::default() })
}
fn rel(a: f64, b: f64) -> f64 { (a - b).abs() / b.abs() }

/// Rung 115's own engine at the design cruise: its best fan, where it runs with one.
fn best_fan(g: Make, pi_c: f64, tt4: f64, alpha: f64) -> f64 { try_best_fan(g, pi_c, tt4, alpha).expect("a mixed engine that runs") }
fn try_best_fan(g: Make, pi_c: f64, tt4: f64, alpha: f64) -> Option<f64> {
    let fl = cruise();
    let fan = Fan { alpha, pi_f: 1.6, ..Fan::default() };
    let tf = build_turbofan(g(), pi_c, tt4, fl.p0, losses(), fan);
    best_mixed(&tf, &tf.core_to_4(&fl, 1.0), fan, &Mixer::default()).1.map(|b| b.pi_f)
}
fn at_fan(g: Make, pi_c: f64, tt4: f64, alpha: f64, pi_f: f64, charts: [ComponentMap; 2]) -> Result<FlownMixed, Abort> {
    let fl = cruise();
    let tf = build_turbofan(g(), pi_c, tt4, fl.p0, losses(), Fan { alpha, pi_f, ..Fan::default() });
    FlownMixed::try_new(&tf, &Mixer::default(), &fl, 1.0, charts[0], charts[1])
}
fn build(g: Make, pi_c: f64, tt4: f64, alpha: f64, charts: [ComponentMap; 2]) -> FlownMixed {
    at_fan(g, pi_c, tt4, alpha, best_fan(g, pi_c, tt4, alpha), charts).unwrap_or_else(|e| panic!("{}", e.0))
}

/// Gate 1. Flown at its own design flight and throttle, the engine is rung 115's run.
#[test]
fn at_its_design_the_flown_engine_is_rung_115() {
    for (name, g) in GASES {
        for alpha in [1.0, 2.0, 4.0, 8.0] {
            let e = build(g, 15.0, 1400.0, alpha, [ComponentMap::flat(); 2]);
            let p = e.try_point(&cruise(), 1400.0).unwrap_or_else(|x| panic!("{name} {alpha}: {}", x.0));
            let d = &e.design;
            let mut worst = 0f64;
            for (a, b) in [(p.point.alpha, alpha), (p.point.pi_f, e.ft.components.pi_f), (p.detail.m_core, d.detail.m_core),
                           (p.detail.m_bypass, d.detail.m_bypass), (p.detail.p_meet, d.detail.p_meet), (p.detail.s6a.pt, d.detail.s6a.pt),
                           (p.point.performance.tsfc, d.result.core.performance.tsfc),
                           (p.point.performance.specific_thrust, d.result.core.performance.specific_thrust)] {
                worst = worst.max(rel(a, b));
            }
            println!("{name:12} bypass {alpha}: pt16/pt5 {:.3}  M6A {:.3}  worst {worst:.1e}", p.pressure_ratio(), p.detail.m_mixed);
            assert!(worst < 1e-7);
        }
    }
}

/// Gate 3: the anchor's equations written out again on the perfect gas. No model code: closed-form flow functions and halvings.
mod hand {
    use super::{losses, FlownMixed, Fan, FlightCondition};
    pub const GC: f64 = 1.4;
    pub const GT: f64 = 1.33;
    const RC: f64 = 287.0;
    const RT: f64 = 288.5;
    fn mfp(m: f64, g: f64, r: f64) -> f64 { (g / r).sqrt() * m * (1.0 + (g - 1.0) / 2.0 * m * m).powf(-(g + 1.0) / (2.0 * (g - 1.0))) }
    fn pr(m: f64, g: f64) -> f64 { (1.0 + (g - 1.0) / 2.0 * m * m).powf(g / (g - 1.0)) }
    fn mach(x: f64, g: f64) -> f64 { (2.0 / (g - 1.0) * (x.powf((g - 1.0) / g) - 1.0)).sqrt() }
    /// The root of a rising function.
    fn halve(mut a: f64, mut b: f64, f: impl Fn(f64) -> f64) -> f64 {
        for _ in 0..200 { let c = 0.5 * (a + b); if f(c) < 0.0 { a = c } else { b = c } }
        0.5 * (a + b)
    }
    pub struct Hand { a4: f64, a45: f64, a6: f64, a16: f64, a8: f64, hpt: (f64, f64), k: [f64; 14] }
    /// bypass, fan ratio, HP ratio, M6, M16, pt16/pt5, thrust, fuel per thrust
    pub type Point = [f64; 8];
    struct Trial { r: f64, p: Point }

    impl Hand {
        /// The knobs are the split engine's own; every state and every area is worked out here.
        pub fn new(e: &FlownMixed, fan: Fan, fl: &FlightCondition) -> Hand {
            let (c, l) = (e.ft.components, losses());
            let (cpc, cpt, hpr) = (GC * RC / (GC - 1.0), GT * RT / (GT - 1.0), e.ft.gas.hpr());
            let k = [c.eta_root, c.eta_f, c.eta_hpc, c.eta_hpt, c.eta_lpt, l.eta_m, l.eta_b * hpr, l.pi_b, e.pipe.mixer.pi_bd,
                     e.pipe.mixer.pi_mf * l.pi_n, l.pi_d, cpc, cpt, 0.0];
            let mut h = Hand { a4: 0.0, a45: 0.0, a6: 0.0, a16: 0.0, a8: 0.0, hpt: (0.0, 0.0), k };
            let (t2, p2) = h.face(fl);
            let up = |t: f64, pi: f64, eta: f64| t * (1.0 + (pi.powf((GC - 1.0) / GC) - 1.0) / eta);
            let (t25, t13) = (up(t2, c.pi_f, c.eta_root), up(t2, c.pi_f, c.eta_f));
            let t3 = up(t25, c.pi_hpc, c.eta_hpc);
            let f = (cpt * c.tt4 - cpc * t3) / (k[6] - cpt * c.tt4);
            let p4 = p2 * c.pi_f * c.pi_hpc * l.pi_b;
            let down = |t: f64, p: f64, to: f64, eta: f64| p * (1.0 - (1.0 - to / t) / eta).powf(GT / (GT - 1.0));
            let t45 = c.tt4 - cpc * (t3 - t25) / (l.eta_m * (1.0 + f) * cpt);
            let p45 = down(c.tt4, p4, t45, c.eta_hpt);
            let t5 = t45 - cpc * (t25 - t2 + fan.alpha * (t13 - t2)) / (l.eta_m * (1.0 + f) * cpt);
            let p5 = down(t45, p45, t5, c.eta_lpt);
            let m6 = e.pipe.mixer.m_core;
            let p16 = p2 * c.pi_f * k[8];
            let m16 = mach(p16 / (p5 / pr(m6, GT)), GC);
            h.a4 = (1.0 + f) * c.tt4.sqrt() / (p4 * mfp(1.0, GT, RT));
            h.a45 = (1.0 + f) * t45.sqrt() / (p45 * mfp(1.0, GT, RT));
            h.a6 = (1.0 + f) * t5.sqrt() / (p5 * mfp(m6, GT, RT));
            h.a16 = fan.alpha * t13.sqrt() / (p16 * mfp(m16, GC, RC));
            h.hpt = (t45 / c.tt4, p45 / p4);
            let (m, _, _, _, passes) = h.pipe([1.0 + f, t5, p5, m6], [fan.alpha, t13, p16, m16], fl.p0);
            h.a8 = m / passes;
            h
        }
        fn face(&self, fl: &FlightCondition) -> (f64, f64) {
            (fl.t0 * (1.0 + 0.2 * fl.m0 * fl.m0), fl.p0 * pr(fl.m0, GC) * self.k[10])
        }
        /// The pipe and the nozzle: flow, exit speed, exit pressure, the mixed Mach number, and the flow per area of throat.
        fn pipe(&self, [m5, t5, p5, m6]: [f64; 4], [m16, t16, _, mb]: [f64; 4], p0: f64) -> (f64, f64, f64, f64, f64) {
            let (cpc, cpt) = (self.k[11], self.k[12]);
            let speed = |m: f64, t: f64, g: f64, r: f64| m * (g * r * t / (1.0 + (g - 1.0) / 2.0 * m * m)).sqrt();
            let m = m5 + m16;
            let (cp, r) = ((m5 * cpt + m16 * cpc) / m, (m5 * RT + m16 * RC) / m);
            let g = cp / (cp - r);
            let tt = (m5 * cpt * t5 + m16 * cpc * t16) / (m * cp);
            let a = self.a6 + self.a16;
            let i = p5 / pr(m6, GT) * a + m5 * speed(m6, t5, GT, RT) + m16 * speed(mb, t16, GC, RC);
            let ma = halve(1e-4, 1.0, |x| i * (g / (r * tt)).sqrt() / m - (1.0 + g * x * x) / (x * (1.0 + (g - 1.0) / 2.0 * x * x).sqrt()));
            let pt = i / a / (1.0 + g * ma * ma) * pr(ma, g) * self.k[9];
            let me = if pt / p0 >= pr(1.0, g) { 1.0 } else { mach(pt / p0, g) };
            (m, speed(me, tt, g, r), pt / pr(me, g), ma, pt / tt.sqrt() * mfp(me, g, r))
        }
        fn at(&self, fl: &FlightCondition, tt4: f64, m6: f64) -> Trial {
            let [e_root, e_f, e_hpc, _, e_lpt, eta_m, heat, pi_b, pi_bd, _, _, cpc, cpt, _] = self.k;
            let (t2, p2) = self.face(fl);
            let ex = (GC - 1.0) / GC;
            let t45 = tt4 * self.hpt.0;
            // The LP turbine between its own choked throat and the pipe's entry.
            let want = self.a45 * mfp(1.0, GT, RT) / (self.a6 * mfp(m6, GT, RT));
            let left = |t: f64| (1.0 - (1.0 - t) / e_lpt).max(0.0).powf(GT / (GT - 1.0));
            let t = halve(1.0 - e_lpt, 1.0, |t| left(t) / t.sqrt() - want);
            let t5 = t * t45;
            let fan = |pf: f64| {
                let dhs = t2 * (pf.powf(ex) - 1.0);
                let (t25, t13) = (t2 + dhs / e_root, t2 + dhs / e_f);
                // f and Tt3 give each other in closed form.
                let q = eta_m * cpt * (tt4 - t45);
                let f = (cpt * tt4 - cpc * t25 - q) / (heat - cpt * tt4 + q);
                let t3 = t25 + q * (1.0 + f) / cpc;
                let ph = (1.0 + e_hpc * (t3 / t25 - 1.0)).powf(1.0 / ex);
                let p4 = p2 * pf * ph * pi_b;
                let m4 = self.a4 * p4 * mfp(1.0, GT, RT) / tt4.sqrt();
                let p5 = p4 * self.hpt.1 * left(t);
                let p16 = pf * p2 * pi_bd;
                let x = p16 / (p5 / pr(m6, GT));
                let mb = if x > 1.0 { mach(x, GC).min(1.0) } else { 0.0 };
                let m16 = self.a16 * p16 / t13.sqrt() * mfp(mb, GC, RC);
                let core = m4 / (1.0 + f);
                let owed = cpc * (t25 - t2) + m16 / core * cpc * (t13 - t2);
                (owed - eta_m * (1.0 + f) * cpt * (t45 - t5), [m4, t5, p5, m6], [m16, t13, p16, mb], core, f, ph)
            };
            let pf = halve(1.0, 20.0, |x| fan(x).0);
            let (_, hot, cold, core, f, ph) = fan(pf);
            let (m, v, p, _, passes) = self.pipe(hot, cold, fl.p0);
            let air = core + cold[0];
            let thrust = m * v + (p - fl.p0) * self.a8 - air * fl.m0 * (GC * RC * fl.t0).sqrt();
            Trial { r: passes * self.a8 / m - 1.0,
                    p: [cold[0] / core, pf, ph, m6, cold[3], cold[2] / hot[2], thrust, core * f / thrust] }
        }
        pub fn point(&self, fl: &FlightCondition, tt4: f64, near: f64) -> Point {
            let m6 = halve(near - 0.02, near + 0.02, |x| -self.at(fl, tt4, x).r);
            self.at(fl, tt4, m6).p
        }
    }
}

#[test]
fn the_equations_by_hand_agree() {
    let mut worst = 0f64;
    let mut n = 0;
    for alpha in [1.0, 2.0, 4.0, 8.0] {
        let e = build(two_gases, 15.0, 1400.0, alpha, [ComponentMap::flat(); 2]);
        e.ft.set_turbine_law(TurbineLaw::Pin);
        let h = hand::Hand::new(&e, Fan { alpha, pi_f: e.ft.components.pi_f, ..Fan::default() }, &cruise());
        for fl in [cruise(), standing()] {
            for tt4 in [1500.0, 1400.0, 1250.0, 1100.0, 1000.0] {
                let p = match e.try_point(&fl, tt4) { Ok(p) => p, Err(x) => { println!("bypass {alpha} M{} {tt4}: {}", fl.m0, x.0); continue } };
                let q = h.point(&fl, tt4, p.detail.m_core);
                let ours = [p.point.alpha, p.point.pi_f, p.point.pi_hpc, p.detail.m_core, p.detail.m_bypass, p.pressure_ratio(),
                            p.point.thrust, p.point.performance.tsfc];
                let w = ours.iter().zip(&q).map(|(a, b)| rel(*a, *b)).fold(0.0, f64::max);
                println!("bypass {alpha} M{} {tt4}: bypass {:.4} fan {:.4} M6 {:.4} thrust {:.2}  off {w:.1e}", fl.m0, q[0], q[1], q[3], q[6]);
                worst = worst.max(w);
                n += 1;
            }
        }
    }
    println!("{n} points, worst {worst:.1e}");
    assert!(worst < 1e-6 && n >= 36);
}

/// Gate 4: the engine's five openings and the one pressure, from the answer's stations.
#[test]
fn the_five_openings_come_back() {
    let g = Gas::thermally_perfect();
    let throat = |s: &turbojet::gas::FlowState| s.mdot * s.tt.sqrt() / (s.pt * choked_mfp(&g, s.tt, s.far));
    // The opening a stream at (Tt, pt) needs at static pressure p, on either section.
    let hot = |s: &turbojet::gas::FlowState, p: f64| {
        let t = g.t_from_pr_t(g.pr_t(s.tt, s.far) * p / s.pt, s.far);
        s.mdot * g.r_t_at(s.far) * t / (p * (2.0 * (g.h_t(s.tt, s.far) - g.h_t(t, s.far))).sqrt())
    };
    let cold = |s: &turbojet::gas::FlowState, p: f64| {
        let t = g.t_from_pr_c(g.pr_c(s.tt) * p / s.pt);
        s.mdot * g.r_c() * t / (p * (2.0 * (g.h_c(s.tt) - g.h_c(t))).sqrt())
    };
    for alpha in [1.0, 4.0] {
        let e = build(Gas::thermally_perfect, 15.0, 1400.0, alpha, [chart(); 2]);
        e.ft.set_turbine_law(TurbineLaw::Pin);
        let areas = |p: &MixedPoint| {
            let (s4, s45, s5) = (p.point.station("4"), p.point.station("45"), p.point.station("5"));
            let x = &p.point.core_exit;
            [throat(s4), throat(s45), hot(s5, p.detail.p_meet), cold(&p.detail.s16, p.detail.p_meet),
             p.detail.s6a.mdot * p.gas.r_t_at(p.detail.s6a.far) * x.t9 / (x.p9 * x.v9)]
        };
        let home = areas(&e.try_point(&cruise(), 1400.0).unwrap());
        for (fl, tt4) in [(cruise(), 1150.0), (standing(), 1400.0), (standing(), 1000.0)] {
            let p = e.try_point(&fl, tt4).unwrap_or_else(|x| panic!("{}", x.0));
            let a = areas(&p);
            let w: Vec<f64> = a.iter().zip(&home).map(|(a, b)| rel(*a, *b)).collect();
            println!("bypass {alpha} M{} {tt4}: {:?}", fl.m0, w.iter().map(|x| format!("{x:.0e}")).collect::<Vec<_>>());
            assert!(w.iter().all(|x| *x < 1e-8));
        }
    }
}

/// Gate 5: along `M6` "passes less arrives" falls through zero ONCE, on the charts and the flow law of the page, and the solver stands
/// there. CORRECTS the anchor's "one root" (its G3 scan took a refusal met on the way for the answer's): near idle the residual has a top,
/// and a second balance at a slower entry, where it RISES through zero. The two meet at the end of running.
#[test]
fn one_running_point() {
    let grid: Vec<f64> = (4..=98).map(|i| 0.01 * i as f64).collect();
    let work = |(pi_c, tt4, alpha): (f64, f64, f64)| -> (usize, usize, usize, String) {
        let (mut n, mut none, mut second, mut out) = (0, 0, 0, String::new());
        let e = build(Gas::thermally_perfect, pi_c, tt4, alpha, [chart(); 2]);
        for fl in [cruise(), standing()] {
            for share in [1.05, 0.9, 0.75, 0.66, 0.62, 0.58] {
                let all: Vec<f64> = e.scan(&fl, share * tt4, &grid).iter().map(|x| match x { Ok(v) | Err(v) => *v }).collect();
                // Trials the fan's chart loop cannot follow (NaN) are left out of the scan, and must stand well below the running point.
                let (at, v): (Vec<f64>, Vec<f64>) = grid.iter().zip(&all).filter(|(_, x)| !x.is_nan()).map(|(m, x)| (*m, *x)).unzip();
                let blind = grid.iter().zip(&all).filter(|(_, x)| x.is_nan()).map(|(m, _)| *m).fold(0.0, f64::max);
                let falls: Vec<usize> = (1..v.len()).filter(|i| v[i - 1] > 0.0 && v[*i] <= 0.0).collect();
                let rises = (1..v.len()).filter(|i| v[i - 1] <= 0.0 && v[*i] > 0.0).count();
                let p = e.try_point(&fl, share * tt4);
                out += &format!("bypass {alpha} M{} {share}: falls through zero {}, rises {rises}, blind to {blind:.2}, {}\n", fl.m0, falls.len(),
                         p.as_ref().map_or_else(|x| x.0.clone(), |p| format!("M6 {:.3} bypass {:.3}", p.detail.m_core, p.point.alpha)));
                // (A refusal below the core's own edge reads "too slow": a fall there from a side to a number is no root.)
                let real: Vec<_> = falls.iter().filter(|i| v[**i - 1] != 1.0).collect();
                assert!(falls.len() <= 2 && real.len() <= 1);
                match &p {
                    Ok(p) => {
                        let top = at[*falls.last().unwrap()];
                        assert!((top - p.detail.m_core).abs() < 0.0101 && blind < p.detail.m_core - 0.02, "{top} {} {blind}", p.detail.m_core);
                    }
                    Err(x) => { assert!(is_refusal(x) && real.is_empty() && blind == 0.0, "bypass {alpha} M{} {share}: {} {real:?} {blind}", fl.m0, x.0); none += 1 }
                }
                second += (rises > 0 && p.is_ok()) as usize;
                n += 1;
            }
        }
        (n, none, second, out)
    };
    let all: Vec<_> = std::thread::scope(|s| {
        let h: Vec<_> = [(12.0, 1300.0, 0.7), (22.0, 1500.0, 3.0), (30.0, 1600.0, 6.0), (18.0, 1450.0, 10.0)].into_iter().map(|c| s.spawn(move || work(c))).collect();
        h.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for x in &all { print!("{}", x.3) }
    let sum = |f: fn(&(usize, usize, usize, String)) -> usize| all.iter().map(f).sum::<usize>();
    println!("{} points, {} below idle, {} with a second balance under the running one", sum(|x| x.0), sum(|x| x.1), sum(|x| x.2));
}

/// Gate 6: with the bypass ratio near 0 it is the two-shaft turbojet with the pipe's friction on its nozzle.
#[test]
fn with_almost_no_bypass_it_is_the_turbojet() {
    for (name, g) in GASES {
        let mut last = f64::INFINITY;
        let pi_f = (20..100).map(|i| 0.1 * i as f64).find(|x| [1e-2, 1e-3, 1e-4].iter().all(|a|
            at_fan(g, 15.0, 1400.0, *a, *x, [ComponentMap::flat(); 2]).is_ok_and(|e| e.try_point(&cruise(), 1300.0).is_ok()))).unwrap() + 0.5;
        for alpha in [1e-2, 1e-3, 1e-4] {
            let e = at_fan(g, 15.0, 1400.0, alpha, pi_f, [ComponentMap::flat(); 2]).unwrap();
            let mut c = e.ft.components;
            c.alpha = 0.0;
            c.pi_n = losses().pi_n * Mixer::default().pi_mf;
            let j = FlownTurbofan::with_charts(&g(), c, &cruise(), 1.0, ComponentMap::flat(), ComponentMap::flat());
            let (p, q) = (e.try_point(&cruise(), 1300.0).unwrap(), j.try_match(&cruise(), 1300.0).unwrap());
            let w = rel(p.point.thrust, q.thrust).max(rel(p.point.pi_f, q.pi_f)).max(rel(p.point.performance.tsfc, q.performance.tsfc));
            println!("{name} bypass {alpha:.0e}: off {w:.2e} (fan {:.4})", p.point.pi_f);
            last = w;
        }
        assert!(last < 1e-4, "{name}: {last:e}");
    }
}

/// Gate 9: the whole engine's energy off its design: the fuel burnt, less the shafts' friction, is all in the mixed gas.
#[test]
fn the_flown_engines_energy_closes() {
    for (name, g) in [GASES[0], GASES[1]] {
        let e = build(g, 15.0, 1400.0, 2.0, [chart(); 2]);
        for (fl, tt4) in [(cruise(), 1100.0), (standing(), 1200.0)] {
            let p = e.try_point(&fl, tt4).unwrap();
            let gas = g();
            let s = |l: &str| *p.point.station(l);
            let (f, l) = (s("4").far, losses());
            let heat = f * l.eta_b * gas.hpr();
            let rub = (1.0 - l.eta_m) * (1.0 + f) * (gas.h_t(s("4").tt, f) - gas.h_t(s("5").tt, f));
            let air = 1.0 + p.point.alpha;
            let out = (air + f) * p.gas.h_t(p.detail.s6a.tt, p.detail.s6a.far);
            let off = (out + rub - heat - air * gas.h_c(s("2").tt)) / heat;
            println!("{name} M{} {tt4}: {off:.1e} of the fuel", fl.m0);
            assert!(off.abs() < 1e-7);
        }
    }
}

// --- the engine charged for its cooling air (rung 112) -------------------------------------------------------------

fn cooled(g: Make, tt4: f64, alpha: f64, pi_f: f64, ch: Charge, shares: Shares, charts: [ComponentMap; 2]) -> Result<FlownTwoCooling, Abort> {
    let hw = Hardware { pi_c: 15.0, tt4, losses: losses(), flight: cruise(), mdot: 1.0 };
    FlownTwoCooling::try_new_mixed(&g(), &g(), hw, Fan { alpha, pi_f, ..Fan::default() }, charts[0], charts[1], ch, shares, &Mixer::default())
}

/// Gate 1, cooled; and off its design the books close (the model's own assertions) and the shares move or stand as asked.
#[test]
fn the_cooled_engine_comes_home() {
    let mut worst = 0f64;
    for (name, g) in GASES {
        for alpha in [1.0, 2.0, 4.0, 8.0] {
            let pi_f = best_fan(g, 15.0, 1500.0, alpha);
            for shares in [Shares::ReSet, Shares::Fixed] {
                let e = cooled(g, 1500.0, alpha, pi_f, Charge { tol: 1e-9, ..Charge::default() }, shares, [chart(); 2])
                    .unwrap_or_else(|x| panic!("{name} {alpha}: {}", x.0));
                let t = std::time::Instant::now();
                let p = e.try_mixed_point(&cruise(), 1500.0).unwrap_or_else(|x| panic!("{name} {alpha}: {}", x.0));
                let (d, m) = (e.design.mixed.as_ref().unwrap(), p.mixed.as_ref().unwrap());
                let w = [(p.point.alpha, alpha), (p.point.pi_f, pi_f), (m.detail.m_core, d.detail.m_core), (m.detail.p_meet, d.detail.p_meet),
                         (m.detail.s6a.pt, d.detail.s6a.pt), (p.point.performance.tsfc, d.result.core.performance.tsfc),
                         (p.point.performance.specific_thrust, d.result.core.performance.specific_thrust), (p.total_share(), e.design.total_share)]
                    .iter().map(|(a, b)| rel(*a, *b)).fold(0.0, f64::max);
                worst = worst.max(w);
                let ms = t.elapsed().as_millis();
                let t = std::time::Instant::now();
                let q = e.try_mixed_point(&standing(), 1250.0);
                println!("{name:12} bypass {alpha} {shares:?}: air {:.1} %, off {w:.1e} ({ms} ms); standing 1250 K: {} ({} ms)", 100.0 * p.total_share(),
                         q.map_or_else(|x| x.0, |q| format!("bypass {:.3}, air {:.1} %", q.point.alpha, 100.0 * q.total_share())), t.elapsed().as_millis());
            }
        }
    }
    println!("worst {worst:.1e}");
    assert!(worst < 1e-7);
}

/// Gate 2's other half: where no row needs air the cooled solve is the uncooled one.
#[test]
fn with_no_air_asked_it_is_the_uncooled_engine() {
    for (name, g) in GASES {
        let pi_f = best_fan(g, 15.0, 1400.0, 2.0);
        let ch = Charge { limit: MetalLimit::new(1.0, 5000.0, 5000.0), ..Charge::default() };
        let (a, b) = (cooled(g, 1400.0, 2.0, pi_f, ch, Shares::ReSet, [chart(); 2]).unwrap(), at_fan(g, 15.0, 1400.0, 2.0, pi_f, [chart(); 2]).unwrap());
        for (fl, tt4) in [(cruise(), 1100.0), (standing(), 1400.0), (standing(), 1000.0)] {
            let (p, q) = (a.try_mixed_point(&fl, tt4).unwrap(), b.try_point(&fl, tt4).unwrap());
            let w = [(p.point.alpha, q.point.alpha), (p.point.pi_f, q.point.pi_f), (p.point.thrust, q.point.thrust),
                     (p.point.performance.tsfc, q.point.performance.tsfc), (p.point.phi_fan, q.point.phi_fan), (p.point.phi_hp, q.point.phi_hp)]
                .iter().map(|(a, b)| rel(*a, *b)).fold(0.0, f64::max);
            println!("{name} M{} {tt4}: {w:.1e}", fl.m0);
            assert!(p.total_share() == 0.0 && w < 1e-7);
        }
    }
}

// --- the afterburner behind the mixer ------------------------------------------------------------------------------

/// D6: *match* moves nothing ahead of the duct; *held* at the matched throat is the same point; cooled and not.
#[test]
fn the_lit_engine_stands_on_its_dry_one() {
    let ab = Afterburner { tt7: 1700.0, ..Afterburner::default() };
    for alpha in [0.7, 2.0, 5.0] {
        let e = build(Gas::thermally_perfect, 15.0, 1500.0, alpha, [chart(); 2]).with_afterburner(ab);
        let c = cooled(Gas::thermally_perfect, 1500.0, alpha, e.ft.components.pi_f, Charge::default(), Shares::ReSet, [chart(); 2]).unwrap()
            .with_mixed_afterburner(ab);
        for (fl, tt4) in [(cruise(), 1500.0), (cruise(), 1250.0), (standing(), 1400.0)] {
            let go = |t: Throat| -> [(MixedPoint, MixedPoint); 2] {
                let (l, d) = c.try_mixed_lit(&fl, tt4, t).unwrap_or_else(|x| panic!("cooled {alpha} {tt4}: {}", x.0));
                [e.try_lit(&fl, tt4, t).unwrap_or_else(|x| panic!("{alpha} {tt4}: {}", x.0)), (l.mixed.unwrap(), d.mixed.unwrap())]
            };
            for (k, (lit, dry)) in go(Throat::Match).into_iter().enumerate() {
                let (held, _) = go(Throat::Held(lit.throat)).into_iter().nth(k).unwrap();
                let w = [(held.point.alpha, dry.point.alpha), (held.detail.m_core, dry.detail.m_core), (held.point.thrust, lit.point.thrust),
                         (held.point.performance.tsfc, lit.point.performance.tsfc)].iter().map(|(a, b)| rel(*a, *b)).fold(0.0, f64::max);
                println!("bypass {alpha} M{} {tt4} {}: throat x{:.3}, thrust x{:.3}, fuel per thrust x{:.2}, held there off {w:.1e}", fl.m0, ["", "cooled"][k],
                         lit.throat, lit.point.thrust / dry.point.thrust, lit.point.performance.tsfc / dry.point.performance.tsfc);
                assert!(w < 1e-6 && lit.point.alpha == dry.point.alpha && lit.point.thrust > dry.point.thrust);
            }
        }
    }
}

// --- the measured engines ------------------------------------------------------------------------------------------

/// G2: NASA's GENENG deck (TN D-6552, its printed sample case), the mixer's entry to its exit, at design and off it. The deck prints
/// the two openings and the two entry Mach numbers, so each is asked for the other; its mixed temperature is on NASA's own gas
/// (heat capacities that move with it), where two perfect gases can only come near.
#[test]
fn the_mixer_of_genengs_sample_case() {
    let (k, atm, foot, lb) = (1.0 / 1.8, 101_325.0, 0.3048 * 0.3048, 0.45359237);
    let r = 287.05;
    let cp = |g: f64| g * r / (g - 1.0);
    let gas = Gas::new(GasSpec { gamma_c: 1.392, r_c: r, cp_c: cp(1.392), gamma_t: 1.30, r_t: r, cp_t: cp(1.30), ..GasSpec::default() });
    let mut worst = 0f64;
    // P55 T55 W55 M55 | P25 T25 W25 M25 | PS6 P6 T6 M6
    for (name, a, b, want) in [
        ("design", [4.27559, 2243.56, 341.664, 0.238255], [4.13066, 835.076, 167.819, 0.0578617], [4.15724, 4.21426, 1816.19, 0.14336]),
        ("off design", [2.31426, 2446.45, 294.962 - 173.180, 0.161228], [2.30175, 991.445, 173.180, 0.117851], [2.27469, 2.30603, 1634.58, 0.143137]),
    ] {
        let s5 = FlowState { tt: a[1] * k, pt: a[0] * atm, mdot: a[2] * lb, far: 0.0 };
        let s16 = FlowState { tt: b[1] * k, pt: b[0] * atm, mdot: b[2] * lb, far: 0.0 };
        let opening = |s: &FlowState, m: f64, g: f64| {
            let x = 1.0 + (g - 1.0) / 2.0 * m * m;
            s.mdot * s.tt.sqrt() / (s.pt * (g / r).sqrt() * m * x.powf(-(g + 1.0) / (2.0 * (g - 1.0)))) / foot
        };
        let m = try_mix(&gas, &s5, &s5, &s16, &Mixer { m_core: a[3], pi_bd: 1.0, pi_mf: 1.0 }).unwrap().detail;
        let (a6, a16) = (opening(&s5, a[3], 1.30), opening(&s16, b[3], 1.392));
        println!("GENENG {name}: A6 {a6:.3} ({:.3}), A16 {a16:.3} ({:.3}) sq ft; pt {:.4} ({:.4}) atm; Tt {:.0} ({:.0}) R; M {:.4} ({:.4})",
                 8.76032, 10.4943, m.s6a.pt / atm, want[1], m.s6a.tt / k, want[2], m.m_mixed, want[3]);
        worst = worst.max(rel(a6, 8.76032)).max(rel(a16, 10.4943)).max(rel(m.s6a.pt / atm, want[1]));
        assert!(rel(m.s6a.tt / k, want[2]) < 0.02);
    }
    println!("worst of the openings and the pressure {worst:.1e}");
    assert!(worst < 1e-2, "{worst}");
}

// --- anchor § 3 ----------------------------------------------------------------------------------------------------

/// One predicted engine: mixed, and the same engine and fan with two nozzles.
struct Two { mix: FlownMixed, sep: FlownTurbofan, pi_f: f64 }
fn two(pi_c: f64, tt4: f64, alpha: f64) -> Option<Two> {
    let g = Gas::thermally_perfect;
    let pi_f = try_best_fan(g, pi_c, tt4, alpha)?;
    let fl = cruise();
    let tf = build_turbofan(g(), pi_c, tt4, fl.p0, losses(), Fan { alpha, pi_f, ..Fan::default() });
    let c = split_rung109(&tf, &fl, 1.0).expect("the two-nozzle engine runs");
    let sep = FlownTurbofan::with_charts(&g(), c, &fl, 1.0, chart(), chart());
    sep.core().unwrap().fast_joint.set(true);
    Some(Two { mix: at_fan(g, pi_c, tt4, alpha, pi_f, [chart(); 2]).unwrap(), sep, pi_f })
}
/// The two-nozzle engine throttled to a thrust: its fuel per thrust.
fn sep_at_thrust(sep: &FlownTurbofan, fl: &FlightCondition, thrust: f64, near: f64) -> Option<f64> {
    let f = |t: f64| sep.try_match(fl, t).ok().map(|p| (p.thrust / thrust - 1.0, p.performance.tsfc));
    let (mut a, mut b) = (near, near + 10.0);
    let (mut fa, mut fb) = (f(a)?, f(b)?);
    for _ in 0..30 {
        if fb.0.abs() < 1e-9 { return Some(fb.1) }
        let c = b - fb.0 * (b - a) / (fb.0 - fa.0);
        (a, fa) = (b, fb);
        (b, fb) = (c, f(c)?);
    }
    None
}
/// `π_LPT`, the code's: exit over inlet.
fn lpt(p: &FlownPoint) -> f64 { p.station("5").pt / p.station("45").pt }

#[test]
fn the_ten_predictions() {
    let cells: Vec<(f64, f64, f64)> = [15.0, 40.0].iter().flat_map(|p| [1400.0, 1700.0].into_iter().flat_map(move |t| [1.0, 2.0, 4.0, 8.0].map(|a| (*p, t, a)))).collect();
    let run = |&(pi_c, tt4, alpha): &(f64, f64, f64)| -> (String, [Option<bool>; 10]) {
        let Some(e) = two(pi_c, tt4, alpha) else { return (format!("pi_c {pi_c} Tt4 {tt4} bypass {alpha}: no fan runs it"), [None; 10]) };
        let mut out = format!("pi_c {pi_c} Tt4 {tt4} bypass {alpha} fan {:.3}\n", e.pi_f);
        let mut v = [None; 10];
        let say = |x: &Result<MixedPoint, Abort>| x.as_ref().map_or_else(|e| e.0.chars().take(60).collect(), |p| format!("{:.3}/{:.3}/{:.3}", p.point.alpha, p.pressure_ratio(), p.detail.m_core));
        let c: Vec<_> = (0..=6).map(|i| e.mix.try_point(&cruise(), tt4 * (1.0 - 0.05 * i as f64))).collect();
        out += &format!("  cruise bypass/pt16:pt5/M6: {}\n", c.iter().map(say).collect::<Vec<_>>().join(" "));
        let up = |x: &[f64]| x.windows(2).all(|w| w[1] > w[0]);
        if let Ok(p) = c.iter().map(|x| x.as_ref()).collect::<Result<Vec<_>, _>>() {
            v[0] = Some(up(&p.iter().map(|x| x.point.alpha).collect::<Vec<_>>()));
            let s70 = e.sep.try_match(&cruise(), 0.7 * tt4);
            if let Ok(s) = &s70 {
                out += &format!("  at 70 %: bypass +{:.3} mixed, {:+.3} two nozzles\n", p[6].point.alpha - alpha, s.alpha - alpha);
                v[1] = Some(p[6].point.alpha - alpha > 2.0 * (s.alpha - alpha));
            }
            let steps = up(&p.iter().map(|x| x.pressure_ratio()).collect::<Vec<_>>());
            let st: Vec<_> = (0..=8).map(|i| e.mix.try_point(&standing(), tt4 * (1.0 - 0.05 * i as f64))).collect();
            out += &format!("  standing: {}\n", st.iter().map(say).collect::<Vec<_>>().join(" "));
            v[3] = if alpha < 2.0 { Some(steps) } else {
                st.iter().map(|x| x.as_ref().map(|x| x.pressure_ratio())).collect::<Result<Vec<_>, _>>().ok().map(|r| {
                    let top = (0..9).max_by(|a, b| r[*a].total_cmp(&r[*b])).unwrap();
                    steps && top > 0 && top < 8
                })
            };
            if let Ok(s) = e.sep.try_stall(&cruise(), 0.8 * tt4) {
                let m = e.mix.stall(p[4]);
                out += &format!("  at 80 %: fan ratio {:.4} / {:.4}, fan margin {:.4} / {:.4}, LPT ratio {:.4} / {:.4}\n", m.point.pi_f, s.point.pi_f, m.fan.value(), s.fan.value(),
                                lpt(&p[4].point) / lpt(&p[0].point), lpt(&s.point) / lpt(&e.sep.try_match(&cruise(), tt4).unwrap()));
                v[2] = Some(m.point.pi_f < s.point.pi_f && m.fan.value() > s.fan.value());
                let s0 = e.sep.try_match(&cruise(), tt4).unwrap();
                let p0 = cruise().p0;
                if p[0].point.core_choked(p0) && p[4].point.core_choked(p0) {
                    v[4] = Some(rel(lpt(&s.point), lpt(&s0)) < 5e-3 && lpt(&p[4].point) / lpt(&p[0].point) >= 1.05);
                    out += &format!("  two-nozzle core choked: {} {}\n", s0.core_choked(p0), s.point.core_choked(p0));
                }
            }
            let save = |q: &MixedPoint, fl: &FlightCondition| sep_at_thrust(&e.sep, fl, q.point.thrust, q.point.tt4).map(|t| 1.0 - q.point.performance.tsfc / t);
            if let (Some(a), Some(b)) = (save(p[0], &cruise()), save(p[6], &cruise())) {
                out += &format!("  saving at the same thrust: {:.2} % at 100, {:.2} % at 70\n", 100.0 * a, 100.0 * b);
                v[5] = Some(b < a);
            }
            if let (8.0, Ok(q)) = (alpha, &st[4]) {
                v[6] = save(q, &standing()).map(|x| { out += &format!("  standing 80 %: saving {:.2} %\n", 100.0 * x); x < 0.0 });
            }
        }
        let lit = at_fan(Gas::thermally_perfect, pi_c, tt4, alpha, e.pi_f, [chart(); 2]).unwrap().with_afterburner(Afterburner::default());
        match lit.try_lit(&cruise(), tt4, Throat::Match) {
            Ok((m, dry)) => match lit.try_lit(&cruise(), tt4, Throat::Held(0.95 * m.throat)) {
                Ok((h, _)) => {
                    let (a, b) = (lit.stall(&h).fan.value(), lit.stall(&dry).fan.value());
                    out += &format!("  lit, throat 5 % short: bypass {:.4} (from {:.4}), fan margin {a:.4} (from {b:.4})\n", h.point.alpha, dry.point.alpha);
                    v[8] = Some(h.point.alpha < dry.point.alpha && a < b);
                }
                Err(x) => out += &format!("  lit short: {}\n", x.0),
            },
            Err(x) => out += &format!("  lit: {}\n", x.0),
        }
        let hw = Hardware { pi_c, tt4, losses: losses(), flight: cruise(), mdot: 1.0 };
        let g = Gas::thermally_perfect();
        match FlownTwoCooling::try_new_mixed(&g, &g, hw, Fan { alpha, pi_f: e.pi_f, ..Fan::default() }, chart(), chart(), Charge::default(), Shares::ReSet, &Mixer::default()) {
            Err(x) => out += &format!("  cooled design: {}\n", x.0),
            Ok(k) => {
                let c: Vec<_> = (0..=6).map(|i| k.try_mixed_point(&cruise(), tt4 * (1.0 - 0.05 * i as f64))).collect();
                out += &format!("  cooled bypass: {}\n", c.iter().map(|x| x.as_ref().map_or_else(|e| e.0.chars().take(90).collect(), |p| format!("{:.3}", p.point.alpha))).collect::<Vec<_>>().join(" "));
                v[9] = c.into_iter().collect::<Result<Vec<_>, _>>().ok().map(|c| up(&c.iter().map(|x| x.point.alpha).collect::<Vec<_>>()));
            }
        }
        (out, v)
    };
    let all: Vec<(String, [Option<bool>; 10])> = std::thread::scope(|s| {
        let h: Vec<_> = cells.chunks(4).map(|c| s.spawn(move || c.iter().map(run).collect::<Vec<_>>())).collect();
        h.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    for (o, v) in &all { println!("{o}  {v:?}") }
    for i in 0..10 {
        let n = |x: Option<bool>| all.iter().filter(|(_, v)| v[i] == x).count();
        let score = (n(Some(true)), n(Some(false)));
        println!("P{}: {} hold, {} fail, {} vacuous or outside", i + 1, score.0, score.1, n(None));
        // The scores as FOUND (P8 is the TF30's own test). P2 and P5 missed and are kept missed: the anchor's § 5 says why.
        assert_eq!(score, [(14, 0), (5, 9), (14, 0), (11, 0), (2, 10), (14, 0), (4, 0), (0, 0), (11, 0), (14, 0)][i], "P{}", i + 1);
    }
}

/// P8 and G1: the TF30's bypass ratio against fan speed (NASA TM X-3568, fig. 7).
#[test]
fn the_tf30s_bypass_ratio() {
    let fl = FlightCondition::new(247.0 / 1.128, 23_840.0, 0.8);
    let fan = Fan { alpha: 1.08, pi_f: 2.3, ..Fan::default() };
    let g = Gas::thermally_perfect();
    let tf = build_turbofan(g.clone(), 17.0, 1050.0, fl.p0, losses(), fan);
    let e = FlownMixed::try_new(&tf, &Mixer::default(), &fl, 1.0, chart(), chart()).unwrap_or_else(|x| panic!("{}", x.0));
    let s = FlownTurbofan::with_charts(&g, split_rung109(&tf, &fl, 1.0).unwrap(), &fl, 1.0, chart(), chart());
    // The throttle that turns the fan at a share of its design speed.
    let at = |n: f64, f: &dyn Fn(f64) -> Result<FlownPoint, Abort>| -> Result<FlownPoint, Abort> {
        let (mut a, mut b) = (600.0, 1050.0);
        for _ in 0..40 {
            let c = 0.5 * (a + b);
            match f(c) { Ok(p) if p.n_fan_map >= n => b = c, _ => a = c }
        }
        f(b)
    };
    let mut rows = vec![];
    for (n, want) in [(0.95 / 0.97, 1.10), (0.88 / 0.97, 1.18), (0.82 / 0.97, 1.27), (0.76 / 0.97, 1.36), (0.71 / 0.97, 1.53)] {
        let p = at(n, &|t| e.try_point(&fl, t).map(|p| p.point));
        let q = at(n, &|t| s.try_match(&fl, t));
        let show = |p: &Result<FlownPoint, Abort>| p.as_ref().map_or_else(|e| e.0.clone(), |p| format!("{:.3} (speed {:.3}, {:.0} K)", p.alpha, p.n_fan_map, p.tt4));
        println!("{:.0} %: measured {want}, mixed {}, two nozzles {}", 97.0 * n, show(&p), show(&q));
        rows.push((want, p.unwrap().alpha, q.unwrap().alpha));
    }
    // P8, MISSED twice over: 76 % is off by 0.087 (the bar was 0.08), and the two-nozzle engine rises by most of the measured rise, not a
    // third of it. The measured curve lies BETWEEN the two at 88 to 76 %: it does not tell them apart.
    let off: Vec<f64> = rows.iter().map(|r| (r.1 - r.0).abs()).collect();
    assert!(off[1] < 0.08 && off[2] < 0.08 && off[3] > 0.08 && off.iter().all(|x| *x < 0.1), "{off:?}");
    assert!((rows[4].2 - rows[0].2) / (rows[4].0 - rows[0].0) > 0.6);
    assert!(rows[1..4].iter().all(|r| r.2 < r.0 && r.0 < r.1));
}

/// Gate 8: every refusal is in words, met by a real engine, beside a throttle where that engine runs.
#[test]
fn every_refusal_is_in_words() {
    let g = Gas::thermally_perfect;
    let fan_of = |pi_c: f64, tt4: f64, alpha: f64, mx: &Mixer| {
        let first = Fan { alpha, pi_f: 1.6, ..Fan::default() };
        let tf = build_turbofan(g(), pi_c, tt4, cruise().p0, losses(), first);
        Fan { pi_f: best_mixed(&tf, &tf.core_to_4(&cruise(), 1.0), first, mx).1.expect("a fan").pi_f, ..first }
    };
    let entering = |pi_c: f64, tt4: f64, alpha: f64, m_core: f64| {
        let mx = Mixer { m_core, ..Mixer::default() };
        let tf = build_turbofan(g(), pi_c, tt4, cruise().p0, losses(), fan_of(pi_c, tt4, alpha, &mx));
        FlownMixed::try_new(&tf, &mx, &cruise(), 1.0, chart(), chart()).unwrap_or_else(|x| panic!("{}", x.0))
    };
    let e = entering(12.0, 1300.0, 0.7, 0.4);
    assert!(e.try_point(&standing(), 0.66 * 1300.0).is_ok());
    assert_eq!(e.try_point(&standing(), 0.62 * 1300.0).unwrap_err().0, NO_WAY_OUT);
    let e = entering(8.0, 1900.0, 1.0, 0.25);
    assert!(e.try_point(&cruise(), 1500.0).is_ok());
    assert_eq!(e.try_point(&cruise(), 1000.0).unwrap_err().0, NOTHING_LEFT);
    // Standing, the two streams' pressures stand furthest apart part-way down (P4): this one stops there and runs on both sides.
    let mx = Mixer { m_core: 0.5, ..Mixer::default() };
    let hw = Hardware { pi_c: 20.0, tt4: 1900.0, losses: losses(), flight: cruise(), mdot: 1.0 };
    let k = FlownTwoCooling::try_new_mixed(&g(), &g(), hw, fan_of(20.0, 1900.0, 3.0, &mx), chart(), chart(), Charge::default(), Shares::ReSet, &mx).unwrap_or_else(|x| panic!("{}", x.0));
    for t in [1200.0, 1900.0] { assert!(k.try_mixed_point(&standing(), t).is_ok()) }
    assert_eq!(k.try_mixed_point(&standing(), 1500.0).unwrap_err().0, AIR_AT_SOUND);
}

/// Found after the predictions: throttled in cruise the fan gains stall margin and the HP compressor loses it, against two nozzles.
/// The loss is rung 104's law: the weaker fan asks the LP turbine for a smaller expansion, its throat passes less, and that backs
/// up on the HP shaft. With the old pin (a throat always choked) the HP compressor would gain instead.
#[test]
fn the_stall_danger_moves_to_the_hp_compressor() {
    std::thread::scope(|sc| for alpha in [1.0, 2.0, 4.0, 8.0] { sc.spawn(move || {
        for (law, loses) in [(None, true), (Some(TurbineLaw::Pin), false)] {
            let e = two(15.0, 1400.0, alpha).unwrap();
            if let Some(l) = law { e.mix.ft.set_turbine_law(l); e.sep.set_turbine_law(l) }
            for tt4 in [1120.0, 980.0] {
                let m = e.mix.stall(&e.mix.try_point(&cruise(), tt4).unwrap_or_else(|e| panic!("{}", e.0)));
                let s = e.sep.try_stall(&cruise(), tt4).unwrap_or_else(|e| panic!("{}", e.0));
                println!("bypass {alpha} {tt4} K {law:?}: HP {:.4} / {:.4}, fan {:.4} / {:.4}", m.hp.value(), s.hp.value(), m.fan.value(), s.fan.value());
                assert!(m.fan.value() > s.fan.value() && (m.hp.value() < s.hp.value()) == loses);
            }
        }
    }); });
}
