//! RUNG 116 — THE MIXED ENGINE FLOWN. Anchor: `docs/plans/rung116-anchor-mixed-flown.md`; spec: `docs/rung116-spec.md`.

use turbojet::components::choked_mfp;
use turbojet::engine::{FlightCondition, Losses};
use turbojet::flown_mixed::{FlownMixed, MixedPoint};
use turbojet::flown_turbofan::FlownTurbofan;
use turbojet::gas::{Gas, GasSpec};
use turbojet::map::ComponentMap;
use turbojet::mixer::{best_mixed, Mixer};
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

/// Rung 115's own engine at the design cruise: its best fan.
fn best_fan(g: Make, pi_c: f64, tt4: f64, alpha: f64) -> f64 {
    let fl = cruise();
    let fan = Fan { alpha, pi_f: 1.6, ..Fan::default() };
    let tf = build_turbofan(g(), pi_c, tt4, fl.p0, losses(), fan);
    best_mixed(&tf, &tf.core_to_4(&fl, 1.0), fan, &Mixer::default()).1.expect("a mixed engine that runs").pi_f
}
fn at_fan(g: Make, pi_c: f64, tt4: f64, alpha: f64, pi_f: f64, charts: [ComponentMap; 2]) -> Result<FlownMixed, turbojet::gas::Abort> {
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

/// Gate 5: along `M6` "passes less arrives" changes sign once, on the charts and the flow law of the page.
#[test]
fn one_running_point() {
    let grid: Vec<f64> = (1..=49).map(|i| 0.02 * i as f64).collect();
    let (mut n, mut none) = (0, 0);
    for (pi_c, tt4, alpha) in [(12.0, 1300.0, 0.7), (22.0, 1500.0, 3.0), (30.0, 1600.0, 6.0), (18.0, 1450.0, 10.0)] {
        let e = build(Gas::thermally_perfect, pi_c, tt4, alpha, [chart(); 2]);
        for fl in [cruise(), standing()] {
            for share in [1.05, 0.9, 0.75, 0.62] {
                let r = e.scan(&fl, share * tt4, &grid);
                let v: Vec<f64> = r.iter().map(|x| match x { Ok(v) | Err(v) => *v }).filter(|v| !v.is_nan()).collect();
                let turns = v.windows(2).filter(|w| (w[0] > 0.0) != (w[1] > 0.0)).count();
                let lost = r.len() - v.len();
                let falls = v.windows(2).filter(|w| w[1] > w[0] + 1e-9 && w[0] < 1.0).count();
                let p = e.try_point(&fl, share * tt4);
                println!("bypass {alpha} M{} {share}: turns {turns}, rises {falls}, unread {lost}, {}", fl.m0,
                         p.as_ref().map_or_else(|x| x.0.clone(), |p| format!("M6 {:.3} bypass {:.3}", p.detail.m_core, p.point.alpha)));
                assert!(turns <= 1 && (v[0] > 0.0 || turns == 0));
                n += 1;
                none += p.is_err() as usize;
            }
        }
    }
    println!("{n} points, {none} without an answer");
}

/// Gate 6: with the bypass ratio near 0 it is the two-shaft turbojet with the pipe's friction on its nozzle.
#[test]
fn with_almost_no_bypass_it_is_the_turbojet() {
    for (name, g) in GASES {
        let mut last = f64::INFINITY;
        let pi_f = (20..100).map(|i| 0.1 * i as f64).find(|x| [1e-2, 1e-3, 1e-4].iter().all(|a|
            at_fan(g, 15.0, 1400.0, *a, *x, [ComponentMap::flat(); 2]).is_ok_and(|e| e.try_point(&cruise(), 1300.0).is_ok()))).unwrap();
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
