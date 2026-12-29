//! RUNG 115 — THE MIXED EXHAUST. Anchor: `docs/plans/rung115-anchor-mixed-exhaust.md`; spec: `docs/rung115-spec.md`.
//!
//! The construction gates of anchor § 2 (no credit), then § 3's pre-registered cells, scored with every number printed
//! (`cargo test --profile gate --test rung115 -- --nocapture`).

use turbojet::afterburner::{AbMode, Afterburner};
use turbojet::charged_cooling::Charge;
use turbojet::charged_two_shaft::{try_two_shaft_design, try_two_shaft_mixed};
use turbojet::components::{Nozzle, NozzleExit};
use turbojet::engine::{build_turbojet, FlightCondition, Losses};
use turbojet::gas::{FlowState, Gas, GasSpec};
use turbojet::mixer::{best_mixed, best_mixed_pi_f, blended, is_refusal, matched_pi_f, pressure_match, try_mix, try_mixed, BestMixed,
                      Mixer, MixedRun, MIXER_CHOKES, PUSHED_BACK, TOO_FAST};
use turbojet::turbofan::{best_pi_f, build_turbofan, search_best_pi_f, try_cold_nozzle, CoreTo4, Fan, Turbofan};

fn losses() -> Losses {
    Losses { pi_d: 0.97, eta_c: 0.88, eta_b: 0.99, pi_b: 0.96, eta_t: 0.90, eta_m: 0.99, pi_n: 0.98, ..Losses::default() }
}
fn cruise() -> FlightCondition { FlightCondition::new(250.0, 50_000.0, 0.85) }
const FLIGHTS: [(&str, f64, f64, f64); 3] = [("standing", 288.15, 101_325.0, 0.0), ("3 km M0.5", 268.65, 70_120.0, 0.5),
                                             ("11 km M0.8", 216.65, 22_632.0, 0.8)];
type Make = fn() -> Gas;
const SCORED: [(&str, Make); 3] = [("tp", Gas::thermally_perfect), ("reacting", Gas::reacting), ("equilibrium", Gas::reacting_equilibrium)];
const GASES: [(&str, Make); 5] = [("perfect", Gas::default), ("tp", Gas::thermally_perfect), ("reacting", Gas::reacting),
                                  ("fork_b", Gas::reacting_forkb), ("equilibrium", Gas::reacting_equilibrium)];
fn fan(alpha: f64, pi_f: f64) -> Fan { Fan { alpha, pi_f, ..Fan::default() } }
fn engine(g: Make, pi_c: f64, tt4: f64, fl: &FlightCondition) -> (Turbofan, CoreTo4) {
    let tf = build_turbofan(g(), pi_c, tt4, fl.p0, losses(), fan(1.0, 1.6));
    let c = tf.core_to_4(fl, 1.0);
    (tf, c)
}
/// Two consistent perfect gases (`cp = γR/(γ−1)`), cold and hot.
fn two_gases() -> Gas {
    let cp = |g: f64, r: f64| g * r / (g - 1.0);
    Gas::new(GasSpec { gamma_c: 1.4, r_c: 287.0, cp_c: cp(1.4, 287.0), gamma_t: 1.33, r_t: 288.5, cp_t: cp(1.33, 288.5), ..GasSpec::default() })
}
fn rel(a: f64, b: f64) -> f64 { (a - b).abs() / b.abs() }

// --- § 2 ---------------------------------------------------------------------------------------------------------

/// Gate 2. The bypass air is the core's own gas in the core's own state.
#[test]
fn two_identical_streams_mix_to_themselves() {
    let mx = Mixer { pi_bd: 1.0, pi_mf: 1.0, ..Mixer::default() };
    let mut worst = 0f64;
    for g in [Gas::default(), Gas::thermally_perfect().unified(), Gas::reacting()] {
        for m_core in [0.1, 0.4, 0.8] {
            let s = FlowState::new(700.0, 2.0e5, 1.0);
            let m = try_mix(&g, &s, &s, &FlowState { mdot: 3.0, ..s }, &Mixer { m_core, ..mx }).unwrap().detail;
            for (a, b) in [(m.s6a.pt, s.pt), (m.s6a.tt, s.tt), (m.m_mixed, m_core), (m.m_bypass, m_core), (m.area_ratio, 3.0)] {
                worst = worst.max(rel(a, b));
            }
        }
    }
    println!("two identical streams: worst {worst:.2e}");
    assert!(worst < 2e-12, "{worst:e}");
}

/// Gate 3: THE GATE. The textbook's closed form, sharing no solver: every stream by `p, A, M`, the exit's `M²` from the quadratic
/// `Φ = M²(1 + (γ−1)M²/2)/(1 + γM²)² = ṁ²·R·Tt/(γ·I²)`.
#[test]
fn the_control_volume_by_hand() {
    let g = two_gases();
    let s = &g.spec;
    let (mut worst, mut n) = (0f64, 0);
    for m6 in [0.15, 0.4, 0.6] { for alpha in [0.3, 1.0, 6.0] { for q in [0.97, 1.0, 1.15] { for tt5 in [700.0, 1100.0] {
        let f = 0.022;
        let s5 = FlowState { tt: tt5, pt: 1.7e5, mdot: 1.0 + f, far: f };
        let s13 = FlowState::new(330.0, q * 1.7e5, alpha);
        let mx = Mixer { m_core: m6, pi_bd: 1.0, pi_mf: 1.0 };
        let Ok(m) = try_mix(&g, &s5, &s5, &s13, &mx) else { continue };
        let d = m.detail;
        let half = |gm: f64| 0.5 * (gm - 1.0);
        let (gt, gc) = (s.gamma_t, s.gamma_c);
        let p = s5.pt / (1.0 + half(gt) * m6 * m6).powf(gt / (gt - 1.0));
        let m16 = (((s13.pt / p).powf((gc - 1.0) / gc) - 1.0) / half(gc)).sqrt();
        // A = ṁ·√(R·Tt/γ)/(p·M·√(1 + (γ−1)M²/2)), and the stream's push is p·A·(1 + γM²).
        let area = |w: f64, r: f64, tt: f64, gm: f64, mach: f64| w * (r * tt / gm).sqrt() / (p * mach * (1.0 + half(gm) * mach * mach).sqrt());
        let (a6, a16) = (area(s5.mdot, s.r_t, s5.tt, gt, m6), area(s13.mdot, s.r_c, s13.tt, gc, m16));
        let push = p * (a6 * (1.0 + gt * m6 * m6) + a16 * (1.0 + gc * m16 * m16));
        let w = s5.mdot + s13.mdot;
        let cp = (s5.mdot * s.cp_t + s13.mdot * s.cp_c) / w;
        let r = (s5.mdot * s.r_t + s13.mdot * s.r_c) / w;
        let gm = cp / (cp - r);
        let tt = (s5.mdot * s.cp_t * s5.tt + s13.mdot * s.cp_c * s13.tt) / (w * cp);
        let phi = w * w * r * tt / (gm * push * push);
        let m2 = 2.0 * phi / (1.0 - 2.0 * gm * phi + (1.0 - 2.0 * (gm + 1.0) * phi).sqrt());
        let pt = push / ((a6 + a16) * (1.0 + gm * m2)) * (1.0 + half(gm) * m2).powf(gm / (gm - 1.0));
        for (a, b) in [(d.s6a.tt, tt), (d.s6a.pt, pt), (d.m_mixed, m2.sqrt()), (d.m_bypass, m16), (d.area_ratio, a16 / a6), (d.p_meet, p)] {
            worst = worst.max(rel(a, b));
        }
        n += 1;
    } } } }
    println!("by hand: {n} mixers, worst {worst:.2e}");
    assert!(n >= 40 && worst < 1e-10, "{n} mixers, {worst:e}");
}

/// Gate 4. The matched fan, so that the vanishing stream can meet the core at all.
///
/// MISSED AS WRITTEN on the equilibrium gas, by 7e-5: the anchor also says the mixed gas re-balances its chemistry, so there the
/// limit is the turbojet whose exhaust pipe re-balances. That one is built here from the gas alone, and met with the pipe
/// slow: at the default Mach 0.4 the 0.1 K that re-balancing adds costs a heated pipe's pressure (3e-6 of thrust).
#[test]
fn a_vanishing_bypass_is_the_turbojet() {
    let mx = Mixer { pi_mf: 1.0, ..Mixer::default() };
    for (name, g) in GASES { for fl in [cruise(), FlightCondition::new(288.15, 101_325.0, 0.0)] {
        let (tf, c) = engine(g, 10.0, 1500.0, &fl);
        let r = try_mixed(&tf, &c, fan(1e-7, 3.8), &mx).unwrap_or_else(|e| panic!("{name}: {}", e.0));
        let j = build_turbojet(g(), 10.0, 1500.0, fl.p0, losses()).run(&fl, 1.0);
        let (a, b) = (r.performance(), &j.performance);
        if name == "equilibrium" {
            let (gas, s4, s5) = (g(), j.station("4"), j.station("5"));
            let h5 = gas.h_products_abs_b(&gas.try_freeze_equilibrium(s4.far, s4.tt, s4.pt).unwrap(), s5.tt);
            let gas = g();                         // the frozen section belongs to one burn condition
            let left = |t: f64| h5 - gas.h_products_abs_b(&gas.try_equilibrium_composition(s5.far, t, s5.pt).unwrap(), t);
            let (mut lo, mut hi) = (s5.tt - 1.0, s5.tt + 20.0);
            for _ in 0..60 { let m = 0.5 * (lo + hi); if left(m) > 0.0 { lo = m } else { hi = m } }
            gas.try_freeze_equilibrium(s5.far, lo, s5.pt).unwrap();
            let e = Nozzle::new(fl.p0, 0.98, None).try_apply(&FlowState { tt: lo, ..*s5 }, &gas).unwrap();
            let want = (1.0 + s5.far) * e.v9 - j.v0;
            let slow = Mixer { m_core: 0.1, ..mx };
            let m = s5.pt / (0.99 * j.station("2").pt);
            let slow = try_mixed(&tf, &c, fan(1e-7, m), &slow).unwrap().performance().specific_thrust;
            println!("equilibrium: {:.1e} above the frozen turbojet; from the re-balanced one {:.1e}, pipe at Mach 0.1 {:.1e} (warmed {:.2} K)",
                     a.specific_thrust / b.specific_thrust - 1.0, a.specific_thrust / want - 1.0, slow / want - 1.0, lo - s5.tt);
            assert!(rel(slow, want) < 1e-6 && rel(a.specific_thrust, want) < 1e-5 && rel(a.specific_thrust, b.specific_thrust) < 2e-4);
            continue;
        }
        for (x, y) in [(a.specific_thrust, b.specific_thrust), (a.tsfc, b.tsfc), (a.eta_thermal, b.eta_thermal)] {
            assert!(rel(x, y) < 1e-6, "{name}: {x} against {y}");
        }
    } }
}

/// The blend conserves `cp` and `R` and leaves a reacting gas alone.
#[test]
fn the_blended_gas_is_the_mass_average() {
    for g in [two_gases(), Gas::thermally_perfect()] {
        let b = blended(&g, 1.0, 3.0);
        for t in [300.0, 900.0, 1400.0] {
            assert!(rel(b.cp_t_at(t, 0.01), 0.25 * g.cp_t_at(t, 0.02) + 0.75 * g.cp_c_at(t)) < 1e-12);
            assert!(rel(b.h_t(t, 0.01), 0.25 * g.h_t(t, 0.02) + 0.75 * g.h_c(t)) < 1e-12);
        }
    }
}

/// Gates 5 and 9's energy: the whole engine, from the air taken in to the mixed jet, never looking at the mixer.
#[test]
fn the_whole_engines_energy_closes() {
    for (name, g) in SCORED { if name == "equilibrium" { continue }
        let (tf, c) = engine(g, 10.0, 1500.0, &cruise());
        let gas = &tf.engine.gas;
        let r = try_mixed(&tf, &c, fan(3.0, 2.0), &Mixer::default()).unwrap();
        let (s2, s4, d) = (r.result.core.station("2"), r.result.core.station("4"), &r.detail);
        let shaft = gas.h_c(r.result.core.station("3").tt) - gas.h_c(s2.tt) + 3.0 * (gas.h_c(r.s13.tt) - gas.h_c(s2.tt));
        let heat = |f: f64, eta: f64| f * eta * gas.hpr();
        let input = 4.0 * gas.h_c(s2.tt) + heat(s4.far, 0.99) - shaft * (1.0 / 0.99 - 1.0);
        let out = d.s6a.mdot * r.gas.h_t(d.s6a.tt, d.s6a.far);
        let off = (input - out) / heat(s4.far, 0.99);
        let ab = Afterburner { eta_ab: 1.0, ..Afterburner::default() };
        let lit = r.try_afterburn(&ab, AbMode::Lit).unwrap();
        let more = 4.0 * lit.s7.far - s4.far;
        let off7 = (input + heat(more, 1.0) - lit.s7.mdot * r.gas.h_t(lit.s7.tt, lit.s7.far)) / heat(more, 1.0);
        println!("{name}: energy off by {off:.2e} of the fuel dry, {off7:.2e} lit");
        assert!(off.abs() < 1e-6 && off7.abs() < 1e-6, "{name}: {off:e} {off7:e}");
    }
}

/// Gate 9's reduce, on every gas.
#[test]
fn an_unlit_afterburner_with_no_loss_is_the_mixed_engine() {
    let ab = Afterburner { pi_fh: 1.0, ..Afterburner::default() };
    for (name, g) in GASES {
        let (tf, c) = engine(g, 10.0, 1500.0, &cruise());
        let r = try_mixed(&tf, &c, fan(3.0, 2.0), &Mixer::default()).unwrap();
        let u = r.try_afterburn(&ab, AbMode::Unlit).unwrap();
        assert_eq!(u.performance.tsfc.to_bits(), r.performance().tsfc.to_bits(), "{name}");
        assert_eq!(u.exit.v9.to_bits(), r.result.core.v9.to_bits(), "{name}");
    }
}

#[test]
fn the_refusals_name_their_walls() {
    let (tf, c) = engine(Gas::reacting, 10.0, 1500.0, &cruise());
    let why = |a: f64, p: f64, m: f64| {
        let e = try_mixed(&tf, &c, fan(a, p), &Mixer { m_core: m, ..Mixer::default() }).err().expect("refused");
        assert!(is_refusal(&e), "{}", e.0);
        e.0
    };
    assert_eq!(why(2.0, 1.6, 0.4), PUSHED_BACK);
    assert_eq!(why(2.0, 3.6, 0.4), TOO_FAST);
    assert_eq!(why(2.0, 2.3, 0.9), MIXER_CHOKES);
    assert_eq!(why(8.0, 3.0, 0.4), TOO_FAST);
    assert_eq!(why(8.0, 3.9, 0.4), turbojet::turbofan::NO_CORE_PRESSURE);
}

/// Gate 10: NASA TM X-3568, two streams side by side in one nozzle against the same two mixed with 1 % lost.
#[test]
fn the_tf30s_two_streams() {
    let measured = [(2.0, 2.5), (2.5, 4.0)];
    for (ratio, want) in measured { for (name, g) in [("tp", Gas::thermally_perfect as Make), ("reacting", Gas::reacting)] { for tt2 in [247.0, 289.0] {
        let (gas, f, p0) = (g(), 0.018, 23_840.0);
        let v0 = 0.8 * (1.4f64 * 287.0 * tt2 / 1.128).sqrt();
        let tt16 = tt2 * (1.0 + (2.1f64.powf(2.0 / 7.0) - 1.0) / 0.85);
        let core = FlowState { tt: ratio * tt16, pt: 2.3 * p0, mdot: 1.0 + f, far: f };
        let by = FlowState::new(tt16, 2.3 * p0, 1.0);
        let nz = Nozzle::convergent(p0, 1.0);
        let push = |w: f64, r: f64, e: &NozzleExit| w * (e.v9 + r * e.t9 * (1.0 - p0 / e.p9) / e.v9);
        let apart = push(1.0 + f, gas.r_t_at(f), &nz.try_apply(&core, &gas).unwrap())
            + push(1.0, gas.r_c(), &try_cold_nozzle(&nz, &by, &gas).unwrap()) - 2.0 * v0;
        let m = try_mix(&gas, &core, &core, &by, &Mixer { pi_bd: 1.0, pi_mf: 0.99, m_core: 0.4 }).unwrap();
        let s = m.detail.s6a;
        let mixed = push(s.mdot, m.gas.r_t_at(s.far), &nz.try_apply(&s, &m.gas).unwrap()) - 2.0 * v0;
        let gain = 100.0 * (1.0 - apart / mixed);
        println!("TF30 {name}, inlet {tt2} K, temperature ratio {ratio}: {gain:.2} % (measured {want} %)");
        assert!((0.7..1.3).contains(&(gain / want)), "{gain}");
    } } }
}

/// Gate 8, and the cooled engine's own closure.
#[test]
fn cooled_with_no_need_is_the_uncooled_mixed_engine() {
    let fl = cruise();
    for (name, g) in SCORED {
        let mx = Mixer::default();
        let f = |tt4: f64, a: f64, p: f64| try_two_shaft_mixed(&g(), 10.0, tt4, losses(), fan(a, p), &Charge::default(), &fl, 1.0, &mx);
        let (tf, c) = engine(g, 10.0, 950.0, &fl);
        let plain = try_mixed(&tf, &c, fan(0.5, 2.0), &mx).unwrap();
        let cold = f(950.0, 0.5, 2.0).unwrap_or_else(|e| panic!("{name}: {}", e.0));
        assert_eq!(cold.total_share, 0.0);
        assert_eq!(cold.performance().tsfc.to_bits(), plain.performance().tsfc.to_bits(), "{name}");
        assert_eq!(cold.mixed.as_ref().unwrap().detail.s6a, plain.detail.s6a, "{name}");
        let d = f(1500.0, 2.0, 2.3).unwrap_or_else(|e| panic!("{name}: {}", e.0));
        let (m, s5) = (d.mixed.as_ref().unwrap(), d.station("5"));
        println!("{name}: cooled with {:.1} % air, core energy off by {:.1e}, pt16/pt5 {:.3}", 100.0 * d.total_share, d.energy_closure(), m.pressure_ratio());
        assert!(d.total_share > 0.01 && d.energy_closure().abs() < 1e-6);
        assert!(rel(m.detail.s6a.far * 3.0, s5.far) < 1e-12, "the fuel is over all the air");
        // The turbine does not know what its exhaust meets: the same core as with two nozzles.
        let sep = try_two_shaft_design(&g(), 10.0, 1500.0, losses(), fan(2.0, 2.3), &Charge::default(), &fl, 1.0).unwrap();
        assert_eq!(rel(sep.station("5").pt, s5.pt).max(rel(sep.station("5").tt, s5.tt)) < 1e-9, true, "{name}");
    }
}

// --- § 3 ---------------------------------------------------------------------------------------------------------

struct Pair { sep: (f64, f64), matched: Option<f64>, mix: Option<(BestMixed, MixedRun)> }
fn pair(tf: &Turbofan, c: &CoreTo4, alpha: f64, mx: &Mixer) -> Pair {
    let s = best_pi_f(tf, c, fan(alpha, 1.6)).expect("rung 109 found one");
    let (matched, best) = best_mixed(tf, c, fan(alpha, 1.6), mx);
    if let Some(m) = matched {
        assert!((pressure_match(tf, c, fan(alpha, m), mx).unwrap() - 1.0).abs() < 1e-9, "gate 6");
    }
    Pair { sep: (s.pi_f, s.tsfc), matched, mix: best.map(|b| { let r = try_mixed(tf, c, fan(alpha, b.pi_f), mx).unwrap(); (b, r) }) }
}

#[derive(Default)]
struct Score { hit: usize, miss: usize, vacuous: usize }
impl Score {
    fn add(&mut self, v: Option<bool>) { match v { Some(true) => self.hit += 1, Some(false) => self.miss += 1, None => self.vacuous += 1 } }
    fn show(&self, name: &str) { println!("{name}: {} HIT, {} MISS, {} VACUOUS", self.hit, self.miss, self.vacuous); }
}

/// One gas's twelve engines: a test each, so they run side by side.
fn score(name: &str, g: Make) {
    let mx = Mixer::default();
    let mut p: [Score; 7] = Default::default();
    let mut steps = vec![];
    for (fl_name, t0, p0, m0) in FLIGHTS { let fl = FlightCondition::new(t0, p0, m0); for pi_c in [15.0, 40.0] {
        let mut saved = [[None; 2]; 2];
        for (k, tt4) in [1400.0, 1700.0].into_iter().enumerate() {
            let (tf, c) = engine(g, pi_c, tt4, &fl);
            for alpha in [1.0, 2.0, 4.0, 8.0] {
                let q = pair(&tf, &c, alpha, &mx);
                let gain = q.mix.as_ref().map(|(b, _)| 100.0 * (1.0 - b.tsfc / q.sep.1));
                match &q.mix {
                    None => println!("{name} {fl_name} pi_c {pi_c} Tt4 {tt4} bypass {alpha}: no mixed fan runs (matched {:?})", q.matched),
                    Some((b, r)) => println!("{name} {fl_name} pi_c {pi_c} Tt4 {tt4} bypass {alpha}: separate {:.3} at {:.3e}, mixed {:.3} at {:.3e} \
                        ({:.2}-{:.2}, matched {:.3}): saves {:.2} %, pt16/pt5 {:.3}, A16/A6 {:.2}, M16 {:.2}", q.sep.0, q.sep.1, b.pi_f, b.tsfc, b.window.0,
                        b.window.1, q.matched.unwrap_or(f64::NAN), gain.unwrap(), r.pressure_ratio(), r.detail.area_ratio, r.detail.m_bypass),
                }
                p[0].add(q.mix.as_ref().map(|(b, _)| b.pi_f < q.sep.0));
                p[1].add(q.mix.as_ref().map(|(_, r)| (0.95..=1.08).contains(&r.pressure_ratio())));
                if m0 == 0.8 && alpha <= 4.0 { p[2].add(gain.map(|g| (2.0..=6.0).contains(&g))) }
                if m0 == 0.0 && alpha == 8.0 { p[3].add(gain.map(|g| g < 0.0)) }
                if alpha == 2.0 || alpha == 4.0 { saved[(alpha == 4.0) as usize][k] = gain }
                if alpha == 2.0 {
                    let at = |m: f64| best_mixed(&tf, &c, fan(2.0, 1.6), &Mixer { m_core: m, ..mx }).1.map(|b| b.tsfc);
                    let v = at(0.3).zip(at(0.5)).map(|(a, b)| 100.0 * (b / a - 1.0));
                    if let Some(v) = v { println!("    core Mach 0.3 to 0.5: {v:+.2} % fuel per thrust") }
                    p[6].add(v.map(|v| v.abs() < 1.0));
                }
            }
            if m0 > 0.0 {
                let ab = Afterburner::default();
                let dry = build_turbojet(g(), pi_c, tt4, p0, losses());
                let none = turbojet::afterburner::build_afterburning_turbojet(g(), pi_c, tt4, p0, losses(), ab).try_run(&fl, 1.0, AbMode::Lit);
                let mut boost = vec![none.ok().map(|r| r.performance.specific_thrust / dry.run(&fl, 1.0).performance.specific_thrust)];
                for alpha in [0.5, 1.0, 2.0] {
                    let m = matched_pi_f(|x| pressure_match(&tf, &c, fan(alpha, x), &mx));
                    let r = m.and_then(|x| try_mixed(&tf, &c, fan(alpha, x), &mx).ok());
                    boost.push(r.and_then(|r| r.try_afterburn(&ab, AbMode::Lit).ok().map(|l| l.performance.specific_thrust / r.performance().specific_thrust)));
                }
                println!("    afterburner: thrust x {boost:.3?} at bypass 0, 0.5, 1, 2");
                let b: Vec<f64> = boost.iter().flatten().copied().collect();
                steps.push(b.len());
                p[5].add(if b.len() < 2 { None } else { Some(b.windows(2).all(|w| w[1] > w[0])) });
            }
        }
        if m0 == 0.8 { for s in saved { p[4].add(s[0].zip(s[1]).map(|(a, b): (f64, f64)| b > a)) } }
    } }
    println!("{name} P6: afterburner cells by how many of the four bypass ratios run {steps:?}");
    for (i, s) in p.iter().enumerate() { s.show(&format!("{name} P{}", i + 1)) }
    // As scored on the day, hits, misses and vacuous cells: a change here is a change of the physics.
    let was = [[43, 2, 3], [44, 1, 3], [9, 1, 2], [if name == "tp" { 4 } else { 3 }, if name == "tp" { 0 } else { 1 }, 0], [4, 0, 0], [7, 0, 1], [12, 0, 0]];
    assert_eq!(p.map(|s| [s.hit, s.miss, s.vacuous]), was, "{name}");
}
#[test] fn predictions_thermally_perfect() { score(SCORED[0].0, SCORED[0].1) }
#[test] fn predictions_reacting() { score(SCORED[1].0, SCORED[1].1) }
#[test] fn predictions_equilibrium() { score(SCORED[2].0, SCORED[2].1) }

/// P8: the page's cruise design, charged for its cooling air or not, each exhaust at its own best fan.
fn cooled_savings(name: &str, g: Make) {
    let (fl, mx, ch) = (cruise(), Mixer::default(), Charge::default());
    let (tf, c) = engine(g, 10.0, 1500.0, &fl);
    let mut s = Score::default();
    for alpha in [1.0, 2.0, 4.0, 8.0] {
        let q = pair(&tf, &c, alpha, &mx);
        let free = 100.0 * (1.0 - q.mix.unwrap().0.tsfc / q.sep.1);
        let sep = search_best_pi_f(|x| try_two_shaft_design(&g(), 10.0, 1500.0, losses(), fan(alpha, x), &ch, &fl, 1.0).map(|d| d.performance().tsfc)).unwrap();
        let mixed = |x: f64| try_two_shaft_mixed(&g(), 10.0, 1500.0, losses(), fan(alpha, x), &ch, &fl, 1.0, &mx);
        let matched = matched_pi_f(|x| match mixed(x) { Ok(d) => Some(d.mixed.unwrap().pressure_ratio()), Err(e) if e.0 == PUSHED_BACK => Some(0.5), Err(_) => None });
        let b = best_mixed_pi_f(|x| mixed(x).map(|d| d.performance().tsfc), matched).unwrap();
        let paid = 100.0 * (1.0 - b.tsfc / sep.tsfc);
        println!("{name} bypass {alpha}: mixing saves {free:.2} % with free cooling, {paid:.2} % charged (fan {:.3}, matched {:.3})", b.pi_f, matched.unwrap());
        s.add(Some(paid < free));
    }
    s.show(&format!("{name} P8"));
    assert_eq!([s.hit, s.miss, s.vacuous], [4, 0, 0], "{name}");
}
#[test] fn cooled_thermally_perfect() { cooled_savings(SCORED[0].0, SCORED[0].1) }
#[test] fn cooled_reacting() { cooled_savings(SCORED[1].0, SCORED[1].1) }
#[test] fn cooled_equilibrium() { cooled_savings(SCORED[2].0, SCORED[2].1) }

/// Gate 7: a 0.002 scan finds no fan better than the search's.
#[test]
fn the_search_finds_what_a_fine_scan_finds() {
    for (_, t0, p0, m0) in FLIGHTS { for pi_c in [15.0, 40.0] { for alpha in [1.0, 8.0] {
        let (tf, c) = engine(Gas::thermally_perfect, pi_c, 1400.0, &FlightCondition::new(t0, p0, m0));
        let mx = Mixer::default();
        let found = best_mixed(&tf, &c, fan(alpha, 1.6), &mx).1.map(|b| b.tsfc);
        let scan = (1..=1500).filter_map(|i| try_mixed(&tf, &c, fan(alpha, 1.0 + 0.002 * i as f64), &mx).ok()).map(|r| r.performance().tsfc)
            .filter(|t| *t > 0.0).min_by(f64::total_cmp);
        println!("standing? {} pi_c {pi_c} bypass {alpha}: search {found:?}, scan {scan:?}", m0 == 0.0);
        match (found, scan) { (Some(a), Some(b)) => assert!(a <= b * (1.0 + 1e-7)), (None, None) => {}, x => panic!("{x:?}") }
    } } }
}
