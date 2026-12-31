//! RUNG 111 — THE TURBOFAN'S CHARTS. Anchor: `docs/plans/rung111-anchor-fan-charts.md`.
//!
//! The CONSTRUCTION gates of anchor § 2 (no credit), then what explains § 3's pre-registered predictions. The predictions
//! themselves are scored, one engine design per program, in `rung111_predictions_{0,2,6,10,6_default}.rs`, every number
//! printed (`cargo test --release --test rung111_predictions_2 -- --nocapture`). The page's gates (§ 2 gates 3, 10, 11) live with
//! the sandbox's tests.

#[path = "common/fan_charts.rs"]
mod charts;

use charts::*;
use turbojet::engine::{FlightCondition, Losses};
use turbojet::flown_turbofan::{fly_rung109, split_rung109, FlownPoint, FlownTurbofan, StallMargin, EDGE_TAG, NOT_SETTLED};
use turbojet::gas::{FlowState, Gas};
use turbojet::map::ComponentMap;
use turbojet::turbofan::{build_turbofan, Fan};

fn rel(a: f64, b: f64) -> f64 { (a - b).abs() / b.abs().max(1e-300) }

fn station<'a>(st: &'a [(&'static str, FlowState)], label: &str) -> &'a FlowState {
    st.iter().find(|&&(l, _)| l == label).map(|(_, s)| s).unwrap_or_else(|| panic!("station {label}"))
}

fn same_point(a: &FlownPoint, b: &FlownPoint) -> bool {
    a.stations.len() == b.stations.len()
        && a.stations.iter().zip(&b.stations).all(|((la, sa), (lb, sb))| {
            la == lb && sa.tt.to_bits() == sb.tt.to_bits() && sa.pt.to_bits() == sb.pt.to_bits()
                && sa.mdot.to_bits() == sb.mdot.to_bits() && sa.far.to_bits() == sb.far.to_bits()
        })
        && a.thrust.to_bits() == b.thrust.to_bits() && a.alpha.to_bits() == b.alpha.to_bits()
        && a.pi_f.to_bits() == b.pi_f.to_bits() && a.pi_hpc.to_bits() == b.pi_hpc.to_bits()
        && a.performance.tsfc.to_bits() == b.performance.tsfc.to_bits()
}

// --- § 2 gate 1: flat charts ARE rung 110 ---------------------------------------------------------------------------

/// Gate 1. Rung 110's own entry (`fly_rung109`, flat charts by construction) against the same design flown on explicit
/// flat charts carrying stall lines: bit for bit, refusals included. (Rung 110's suite and its CLI golden, unchanged and
/// green, hold the flat engine to what it was before this rung; § 0 of the spec records the pre-change comparison.)
#[test]
fn gate1_flat_charts_are_rung_110() {
    let mut n = 0;
    for (name, g) in gases() {
        for (alpha, pi_f) in DESIGNS {
            let tf = turbofan(g, alpha, pi_f);
            let a = fly_rung109(&tf, &cruise(), MDOT).expect("fly");
            let b = fly(g, alpha, pi_f, ComponentMap::flat(), ComponentMap::flat());
            for fl in [cruise(), sls(), climb()] {
                for tt4 in [1500.0, 1300.0, 1100.0, 900.0] {
                    match (a.try_match(&fl, tt4), b.try_match(&fl, tt4)) {
                        (Ok(x), Ok(y)) => {
                            assert!(same_point(&x, &y), "{name} ({alpha},{pi_f}) M{} {tt4}", fl.m0);
                            n += 1;
                        }
                        (Err(x), Err(y)) => assert_eq!(x.0, y.0),
                        (x, y) => panic!("{name} ({alpha},{pi_f}) M{} {tt4}: one side refused: {:?} / {:?}",
                                         fl.m0, x.err().map(|e| e.0), y.err().map(|e| e.0)),
                    }
                }
            }
        }
    }
    println!("gate 1: {n} points bit for bit");
    assert!(n >= 150, "too few points: {n}");
}

// --- § 2 gate 2: bypass 0 with charts IS rung 39's map matcher --------------------------------------------------------

/// Gate 2. At bypass 0 no fan loop is entered: the flown engine on shaped charts against rung 39's map matcher built
/// directly on the split design engine, with the same switches — bit for bit.
#[test]
fn gate2_bypass_zero_on_charts_is_rung_39() {
    use turbojet::two_spool::{IdleRule, TwoSpoolMapMatcher};
    let mut n = 0;
    for (name, g) in gases() {
        for (fname, fm) in shapes() {
            for (hname, hm) in shapes() {
                let tf = turbofan(g, 0.0, 1.6);
                let c = split_rung109(&tf, &cruise(), MDOT).expect("split");
                let ft = fly(g, 0.0, 1.6, fm, hm);
                let m39 = TwoSpoolMapMatcher::new(c.engine(&tf.engine.gas, cruise().p0), cruise(), MDOT,
                                                  fm.with_phi_surge(PHI_STALL), hm.with_phi_surge(PHI_STALL));
                let b = &m39.core().base;
                b.below_choke.set(true);
                b.standing.set(true);
                b.idle_rule.set(IdleRule::Refuse);
                for fl in [cruise(), sls()] {
                    for tt4 in [1500.0, 1200.0, 900.0] {
                        match (ft.try_match(&fl, tt4), m39.core().try_match_point(&fl, tt4)) {
                            (Ok(x), Ok(y)) => {
                                let y = &y.base;
                                assert!(x.stations.iter().zip(&y.stations).all(|((_, a), (_, b))|
                                            a.tt.to_bits() == b.tt.to_bits() && a.pt.to_bits() == b.pt.to_bits()),
                                        "{name} {fname}/{hname} M{} {tt4}", fl.m0);
                                assert_eq!(x.thrust.to_bits(), y.thrust.to_bits());
                                n += 1;
                            }
                            (Err(x), Err(y)) => assert_eq!(x.0, y.0),
                            (x, y) => panic!("{name} {fname}/{hname} M{} {tt4}: one side refused: {:?} / {:?}", fl.m0,
                                             x.err().map(|e| e.0), y.err().map(|e| e.0)),
                        }
                    }
                }
            }
        }
    }
    println!("gate 2: {n} points bit for bit");
    assert!(n >= 100, "too few points: {n}");
}

// --- § 2 gate 4: the design reduce on shaped charts ----------------------------------------------------------------

#[test]
fn gate4_the_charted_engine_returns_to_its_design() {
    let mut n = 0;
    let mut worst: f64 = 0.0;
    for (name, g) in gases() {
        for (alpha, pi_f) in DESIGNS {
            let tf = turbofan(g, alpha, pi_f);
            let r = tf.try_run(&cruise(), MDOT).expect("rung 109 runs its own design");
            for (fname, fm) in shapes() {
                for (hname, hm) in shapes() {
                    let ft = fly(g, alpha, pi_f, fm, hm);
                    let p = ft.try_match(&cruise(), TT4_D)
                        .unwrap_or_else(|e| panic!("{name} ({alpha},{pi_f}) {fname}/{hname}: {}", e.0));
                    let mut w: f64 = 0.0;
                    for &(l, s) in &r.core.stations {
                        let m = station(&p.stations, l);
                        w = w.max(rel(m.tt, s.tt)).max(rel(m.pt, s.pt));
                    }
                    w = w.max(rel(p.performance.tsfc, r.core.performance.tsfc))
                        .max(rel(p.performance.specific_thrust, r.core.performance.specific_thrust));
                    if alpha > 0.0 { w = w.max(rel(p.alpha, alpha)) }
                    for x in [p.n_fan_corr, p.phi_fan, p.n_hp_corr, p.phi_hp] {
                        assert!((x - 1.0).abs() <= 1e-9, "{name} ({alpha},{pi_f}) {fname}/{hname}: chart point {x}");
                    }
                    assert!(w <= 1e-9, "{name} ({alpha},{pi_f}) {fname}/{hname}: off its design by {w:e}");
                    worst = worst.max(w);
                    n += 1;
                }
            }
        }
    }
    println!("gate 4: {n} designs × chart pairs; worst {worst:.2e}");
    assert_eq!(n, 3 * 5 * 9);
}

// --- § 2 gate 5: two code paths, one engine (Mattingly's equations + the charts, bare math) -------------------------
//
// Rung 110's gate 5 re-derived Mattingly's Eqs. 8-36 … 8-52 (Example 8-8's engine: perfect dual gas, pin law, exact
// (1+f)) and held the model to it at 1.1e-11. Here the SAME equations carry the two charts: each pass reads the fan's
// face (all the air, the book's τf — the book puts the fan's efficiency on the core air too, so root and tip rise alike)
// and the HP compressor's face, inverts each speed line by its own bisection, and moves ηf and ηcH to the islands'
// drops by DAMPED SUBSTITUTION — no model code, no secant. Charts with `a_t` 0: the book holds both turbines' efficiencies.

mod ex88 {
    pub const BTU_LBM_R: f64 = 4186.8;
    pub const BTU_LBM: f64 = 2326.0;
    pub const LBM: f64 = 0.453_592_37;
    pub const PSIA: f64 = 6894.757_293;
    pub const GC: f64 = 1.4;
    pub const GT: f64 = 1.33;
    pub fn cpc() -> f64 { 0.240 * BTU_LBM_R }
    pub fn cpt() -> f64 { 0.276 * BTU_LBM_R }
    pub fn rc() -> f64 { (GC - 1.0) / GC * cpc() }
    pub fn rt() -> f64 { (GT - 1.0) / GT * cpt() }
    pub fn hpr() -> f64 { 18_400.0 * BTU_LBM }
    pub fn mfp(m: f64, g: f64, r: f64) -> f64 {
        m * (g / r).sqrt() * (1.0 + (g - 1.0) / 2.0 * m * m).powf(-(g + 1.0) / (2.0 * (g - 1.0)))
    }
    pub fn crit(g: f64) -> f64 { ((g + 1.0) / 2.0).powf(g / (g - 1.0)) }
    pub fn mach(ptp: f64, g: f64) -> f64 {
        if ptp >= crit(g) { 1.0 } else { (2.0 / (g - 1.0) * (ptp.powf((g - 1.0) / g) - 1.0)).sqrt() }
    }

    /// The reference the equations read — the model's own reference run.
    #[derive(Clone, Copy, Debug)]
    pub struct Ref {
        pub t0: f64, pub m0: f64, pub tt4: f64, pub alpha: f64, pub eta_f: f64, pub eta_ch: f64, pub pi_f: f64,
        pub pi_ch: f64, pub tau_f: f64, pub tau_ch: f64, pub pi_th: f64, pub tau_tl: f64, pub pi_tl: f64,
        pub eta_tl: f64, pub m9: f64, pub m19: f64, pub f: f64, pub pidmax: f64, pub pib: f64, pub pin: f64,
        pub pifn: f64, pub etab: f64,
    }
    impl Ref {
        pub fn tau_r(&self) -> f64 { 1.0 + (GC - 1.0) / 2.0 * self.m0 * self.m0 }
        pub fn tau_l(&self) -> f64 { cpt() * self.tt4 / (cpc() * self.t0) }
    }

    /// One chart, bare: `ψ(φ) = 1 − σ(φ−1)² − l(φ−1)`, the island drop `a(φ−1)² + b(n−1)² + c(φ−1)(n−1)`.
    #[derive(Clone, Copy, Debug)]
    pub struct Chart { pub a: f64, pub b: f64, pub c: f64, pub sigma: f64, pub l: f64 }
    impl Chart {
        fn psi(&self, phi: f64) -> f64 { let u = phi - 1.0; 1.0 - self.sigma * u * u - self.l * u }
        fn drop(&self, phi: f64, n: f64) -> f64 {
            let (u, v) = (phi - 1.0, n - 1.0);
            self.a * u * u + self.b * v * v + self.c * u * v
        }
        /// The speed `n` whose line holds `(m, work ratio)` — bisection, its own.
        pub fn speed(&self, m: f64, work: f64) -> f64 {
            let g = |n: f64| self.psi(m / n) * n * n - work;
            let (mut lo, mut hi) = (0.05, 3.0);
            assert!(g(lo) < 0.0 && g(hi) > 0.0, "bare speed line does not bracket m={m} work={work}");
            for _ in 0..300 {
                let mid = 0.5 * (lo + hi);
                if g(mid) < 0.0 { lo = mid } else { hi = mid }
            }
            0.5 * (lo + hi)
        }
        pub fn read(&self, m: f64, work: f64) -> (f64, f64, f64) {
            let n = self.speed(m, work);
            (n, m / n, self.drop(m / n, n))
        }
    }

    #[derive(Clone, Copy, Debug, Default)]
    pub struct Out { pub alpha: f64, pub pi_f: f64, pub pi_ch: f64, pub f: f64, pub n_f: f64, pub phi_f: f64,
                     pub n_h: f64, pub phi_h: f64, pub passes: usize }

    /// Eqs. 8-36 … 8-52 with exact (1+f), the efficiencies moved by the charts (damped substitution).
    pub fn offdesign_charts(r: &Ref, t0: f64, m0: f64, tt4: f64, fan: Chart, hp: Chart) -> Option<Out> {
        let g = (GC - 1.0) / GC;
        let tau_r = 1.0 + (GC - 1.0) / 2.0 * m0 * m0;
        let pi_r = tau_r.powf(GC / (GC - 1.0));
        let pi_d = r.pidmax;
        let tau_l = cpt() * tt4 / (cpc() * t0);
        let fx = |tau_f: f64, tau_ch: f64| (tau_l - tau_r * tau_f * tau_ch) / (hpr() * r.etab / (cpc() * t0) - tau_l);
        let (mut tau_tl, mut tau_f, mut pi_tl, mut f) = (r.tau_tl, r.tau_f, r.pi_tl, r.f);
        let (mut eta_f, mut eta_ch) = (r.eta_f, r.eta_ch);
        // The faces' corrected CORE flows over the reference's: through the choked vane ṁc ∝ pt4/(√Tt4·(1+f)), with
        // pt4 = πb·πcH·πf·pt2. At the fan face (2): ∝ πf·πcH·√(Tt2/Tt4)/(1+f); at the HP face (25): ∝ πcH·√(Tt25/Tt4)/(1+f).
        let fan_face = |pi_f: f64, pi_ch: f64, f: f64| -> f64 {
            (pi_f * pi_ch) / (r.pi_f * r.pi_ch) * ((t0 * tau_r / tt4) / (r.t0 * r.tau_r() / r.tt4)).sqrt()
                * (1.0 + r.f) / (1.0 + f)
        };
        let hp_face = |pi_ch: f64, tau_f: f64, f: f64| -> f64 {
            pi_ch / r.pi_ch * ((t0 * tau_r * tau_f / tt4) / (r.t0 * r.tau_r() * r.tau_f / r.tt4)).sqrt()
                * (1.0 + r.f) / (1.0 + f)
        };
        for i in 1..=200_000 {
            let k = (1.0 + f) / (1.0 + r.f);
            let tau_ch = 1.0 + (tau_l / tau_r) / (r.tau_l() / r.tau_r()) * (r.tau_f / tau_f) * k * (r.tau_ch - 1.0);
            let pi_ch = (1.0 + eta_ch * (tau_ch - 1.0)).powf(1.0 / g);
            let pi_f = (1.0 + (tau_f - 1.0) * eta_f).powf(1.0 / g);
            let m19 = mach(pi_r * pi_d * pi_f * r.pifn, GC);
            let m9 = mach(pi_r * pi_d * pi_f * pi_ch * r.pib * r.pi_th * pi_tl * r.pin, GT);
            f = fx(tau_f, tau_ch);
            let k = (1.0 + f) / (1.0 + r.f);
            let alpha = r.alpha * (r.pi_ch / pi_ch)
                * ((tau_l / (tau_r * tau_f)) / (r.tau_l() / (r.tau_r() * r.tau_f))).sqrt()
                * mfp(m19, GC, rc()) / mfp(r.m19, GC, rc()) * k;
            // the two charts at this pass's state
            let m_h = hp_face(pi_ch, tau_f, f);
            let (n_h, phi_h, d_h) = hp.read(m_h, (tau_ch - 1.0) / (r.tau_ch - 1.0));
            let m_f = (1.0 + alpha) / (1.0 + r.alpha) * fan_face(pi_f, pi_ch, f);
            let (n_f, phi_f, d_f) = fan.read(m_f, (tau_f - 1.0) / (r.tau_f - 1.0));
            let (ef_new, eh_new) = (r.eta_f - d_f, r.eta_ch - d_h);
            let new_tau_f = 1.0 + (1.0 - tau_tl) / (1.0 - r.tau_tl) * (tau_l / tau_r) / (r.tau_l() / r.tau_r())
                * (1.0 + r.alpha) / (1.0 + alpha) * k * (r.tau_f - 1.0);
            let old = (tau_tl, tau_f, eta_f, eta_ch);
            tau_f = new_tau_f;
            tau_tl = 1.0 - r.eta_tl * (1.0 - pi_tl.powf((GT - 1.0) / GT));
            pi_tl = r.pi_tl * (tau_tl / r.tau_tl).sqrt() * mfp(r.m9, GT, rt()) / mfp(m9, GT, rt());
            eta_f += 0.5 * (ef_new - eta_f);
            eta_ch += 0.5 * (eh_new - eta_ch);
            let o = Out { alpha, pi_f, pi_ch, f, n_f, phi_f, n_h, phi_h, passes: i };
            let moved = [(tau_tl - old.0).abs(), (tau_f - old.1).abs(), (eta_f - old.2).abs(), (eta_ch - old.3).abs()];
            if i > 2 && moved.iter().all(|&x| x < 1e-14) { return Some(o) }
            if !moved.iter().all(|x| x.is_finite()) { return None }
        }
        None
    }
}

fn ex88_gas() -> Gas {
    use ex88::*;
    Gas::new(turbojet::gas::GasSpec { gamma_c: GC, cp_c: cpc(), r_c: rc(), gamma_t: GT, cp_t: cpt(), r_t: rt(),
                                      hpr: hpr(), ..turbojet::gas::GasSpec::default() })
}
fn ex88_ref_flight() -> FlightCondition { FlightCondition::new(390.0 / 1.8, 2.730 * ex88::PSIA, 0.8) }
fn ex88_sls() -> FlightCondition { FlightCondition::new(518.7 / 1.8, 14.696 * ex88::PSIA, 0.0) }

#[test]
fn gate5_mattinglys_equations_carry_the_charts() {
    use ex88::*;
    use turbojet::flown_turbofan::FanComponents;
    use turbojet::turbine_law::TurbineLaw;
    let g = (GT - 1.0) / GT;
    let (pi_f, eta_f, pi_ch, eta_ch) = (1.7, 0.8815, 36.0 / 1.7, 0.8512);
    let (tau_th, pi_th) = (0.7580, 0.2851);
    let c = FanComponents {
        pi_d: 0.99, pi_f, eta_root: eta_f, eta_f, pi_hpc: pi_ch, eta_hpc: eta_ch, eta_b: 0.99, pi_b: 0.96,
        eta_hpt: (1.0 - tau_th) / (1.0 - f64::powf(pi_th, g)), eta_lpt: 0.9068, eta_m_hp: 0.9915, eta_m_lp: 0.997,
        pi_n: 0.99, pi_fn: 0.99, alpha: 8.0, tt4: 3000.0 / 1.8,
    };
    let bare = |m: ComponentMap| Chart { a: m.a, b: m.b, c: m.c, sigma: m.sigma, l: m.l };
    let no_turbine = |m: ComponentMap| ComponentMap { a_t: 0.0, ..m };
    let pairs = [("flow", "pressure", ComponentMap::surge_flow(), ComponentMap::surge_pressure()),
                 ("tilted", "flow", ComponentMap::surge_tilted(), ComponentMap::surge_flow())];
    let rf = ex88_ref_flight();
    let mut n = 0;
    let mut worst: f64 = 0.0;
    let mut kinds = [0usize; 2];
    for (fname, hname, fm, hm) in pairs {
        let (fm, hm) = (no_turbine(fm), no_turbine(hm));
        let ft = FlownTurbofan::with_charts(&ex88_gas(), c, &rf, 600.0 * LBM / 9.0, fm, hm);
        ft.set_turbine_law(TurbineLaw::Pin);
        let d = ft.match_point(&rf, c.tt4);
        let st = |l: &str| *station(&d.stations, l);
        let (s2, s25, s3, s4, s45, s5) = (st("2"), st("25"), st("3"), st("4"), st("45"), st("5"));
        let r = Ref { t0: rf.t0, m0: rf.m0, tt4: c.tt4, alpha: d.alpha, eta_f, eta_ch, pi_f: d.pi_f, pi_ch: d.pi_hpc,
                      tau_f: s25.tt / s2.tt, tau_ch: s3.tt / s25.tt, pi_th: s45.pt / s4.pt, tau_tl: s5.tt / s45.tt,
                      pi_tl: s5.pt / s45.pt, eta_tl: 0.9068, m9: d.core_exit.m9, m19: d.fan.expect("fan").exit.m9,
                      f: s4.far, pidmax: 0.99, pib: 0.96, pin: 0.99, pifn: 0.99, etab: 0.99 };
        for (fl, tt4r) in [(rf, 2800.0), (rf, 2600.0), (rf, 2400.0), (ex88_sls(), 3000.0), (ex88_sls(), 2700.0)] {
            let tt4 = tt4r / 1.8;
            let Some(x) = offdesign_charts(&r, fl.t0, fl.m0, tt4, bare(fm), bare(hm)) else {
                panic!("{fname}/{hname} M{} {tt4r} °R: the bare equations did not converge", fl.m0);
            };
            let m = ft.match_point(&fl, tt4);
            let choked = m.core_choked(fl.p0);
            kinds[usize::from(!choked)] += 1;
            let pairs = [("alpha", m.alpha, x.alpha), ("pi_f", m.pi_f, x.pi_f), ("pi_cH", m.pi_hpc, x.pi_ch),
                         ("f", m.station("4").far, x.f), ("n_fan", m.n_fan_corr, x.n_f), ("phi_fan", m.phi_fan, x.phi_f),
                         ("n_HP", m.n_hp_corr, x.n_h), ("phi_HP", m.phi_hp, x.phi_h)];
            let mut w: f64 = 0.0;
            for (k, a, b) in pairs {
                let e = rel(a, b);
                w = w.max(e);
                println!("gate 5 {fname}/{hname} M{:.1} {tt4r} °R {k:7}: model {a:.12} bare {b:.12} ({e:.1e})", fl.m0);
            }
            println!("gate 5 {fname}/{hname} M{:.1} {tt4r} °R: core choked {choked}; bare passes {}; worst {w:.2e}",
                     fl.m0, x.passes);
            assert!(w <= 1e-8, "{fname}/{hname} M{} {tt4r} °R: model and bare equations differ by {w:e}", fl.m0);
            worst = worst.max(w);
            n += 1;
        }
    }
    println!("gate 5: {n} points (core choked {}, unchoked {}); worst {worst:.2e}", kinds[0], kinds[1]);
    assert!(n >= 6 && kinds[0] >= 1 && kinds[1] >= 1);
}

// --- § 2 gate 6: one π per chart ---------------------------------------------------------------------------------

#[test]
fn gate6_each_stall_reading_reproduces_its_own_pressure_ratio() {
    let mut n = 0;
    let mut worst = [0.0f64; 2];
    for (name, g) in gases() {
        for (alpha, pi_f) in DESIGNS {
            for (fname, fm) in shapes() {
                for (hname, hm) in shapes() {
                    let ft = fly(g, alpha, pi_f, fm, hm);
                    let m = ft.map_core().expect("two shafts");
                    for fl in [cruise(), sls()] {
                        for tt4 in [1400.0, 1100.0] {
                            let Ok(p) = ft.try_match(&fl, tt4) else { continue };
                            let (tt2, tt25) = (p.station("2").tt, p.station("25").tt);
                            let pf = if alpha > 0.0 {
                                m.pi_fan_at(p.n_fan_corr, p.phi_fan, p.alpha, tt2)
                            } else {
                                m.pi_c_spool(&m.map_lp(), m.tau_lpc_d, m.base.eta_lpc, p.n_fan_corr, p.phi_fan, tt2)
                            };
                            let ph = m.pi_c_spool(&m.map_hp(), m.tau_hpc_d, m.base.eta_hpc, p.n_hp_corr, p.phi_hp, tt25);
                            let (ef, eh) = (rel(pf, p.pi_f), rel(ph, p.pi_hpc));
                            if ef > worst[0] || eh > worst[1] {
                                println!("gate 6 new worst: {name} ({alpha},{pi_f}) {fname}/{hname} M{} {tt4}: fan {ef:.2e} HP {eh:.2e}",
                                         fl.m0);
                            }
                            worst = [worst[0].max(ef), worst[1].max(eh)];
                            n += 1;
                        }
                    }
                }
            }
        }
    }
    println!("gate 6: {n} points; worst fan {:.2e} HP {:.2e}", worst[0], worst[1]);
    // The anchor wrote 1e-12 — below the solve it repeats: both efficiency loops stop at |Δη| ≤ 1e-11 (rung 32's
    // `ETA_TOL`), and a reading off the chart at the operating point carries that residue into π (measured worst: fan
    // 3.3e-11, HP 1.1e-11). Corrected in the spec, not silently: the bar is the loops' own, 1e-10.
    assert!(worst[0] <= 1e-10 && worst[1] <= 1e-10, "fan {:e} HP {:e}", worst[0], worst[1]);
    assert!(n >= 400, "too few points: {n}");
}

// --- § 2 gate 7: a whisper of bypass on charts ---------------------------------------------------------------------

#[test]
fn gate7_a_whisper_of_bypass_on_charts_is_continuous_with_none() {
    let mut n = 0;
    for (name, g) in gases() {
        for (fname, fm) in shapes() {
            let hm = ComponentMap::surge_pressure();
            let a = fly(g, 0.0, 1.6, fm, hm);
            let b = fly(g, 1e-9, 1.6, fm, hm);
            for fl in [cruise(), sls(), climb()] {
                for tt4 in [1500.0, 1200.0, 1000.0] {
                    let (x, y) = match (a.try_match(&fl, tt4), b.try_match(&fl, tt4)) {
                        (Ok(x), Ok(y)) => (x, y),
                        (x, y) => { println!("gate 7 {name} {fname} M{} {tt4}: {:?} / {:?}", fl.m0, x.err().map(|e| e.0),
                                             y.err().map(|e| e.0)); continue }
                    };
                    let mut w: f64 = 0.0;
                    for (l, s) in &x.stations {
                        let t = station(&y.stations, l);
                        w = w.max(rel(t.tt, s.tt)).max(rel(t.pt, s.pt));
                    }
                    w = w.max(rel(y.thrust, x.thrust)).max(rel(y.pi_f, x.pi_f)).max(rel(y.n_fan_corr, x.n_fan_corr))
                        .max(rel(y.phi_fan, x.phi_fan));
                    assert!(w <= 1e-6, "{name} {fname} M{} {tt4}: {w:e}", fl.m0);
                    n += 1;
                }
            }
        }
    }
    println!("gate 7: {n} points");
    assert!(n >= 60, "too few points: {n}");
}

// --- § 2 gate 9: the edge names its reason --------------------------------------------------------------------------

/// One `probe_dry` throttle line: from 1700 K down in 100 K steps to the first refusal, then bisected to 0.1 K below
/// the last throttle that flies. `None`: the line flies to 400 K (or refuses at 1700 K, before anything flew).
fn edge_of(ft: &FlownTurbofan, fl: &FlightCondition) -> Option<(f64, String)> {
    let mut ok_t: Option<f64> = None;
    let mut t = 1700.0;
    while t >= 400.0 {
        if ft.try_match(fl, t).is_ok() { ok_t = Some(t); t -= 100.0; continue }
        let mut hi = ok_t?;
        let mut lo = t;
        while hi - lo > 0.1 {
            let mid = 0.5 * (hi + lo);
            if ft.try_match(fl, mid).is_ok() { hi = mid } else { lo = mid }
        }
        return ft.try_match(fl, lo).err().map(|e| (lo, e.0));
    }
    None
}

/// The census's designs, losses and flights (rung 110's `probe_dry`).
fn census_losses(lname: &str) -> Losses {
    if lname == "page" { page_losses() } else { Losses { nozzle_convergent: true, ..Losses::default() } }
}
fn census_flights() -> [FlightCondition; 5] {
    [cruise(), sls(), climb(), FlightCondition::new(288.15, 101_325.0, 0.3), FlightCondition::new(220.0, 25_000.0, 0.9)]
}

/// Which physical stop a named edge reports, by its own first words (the edge rule puts them first, D7).
fn edge_reason(words: &str) -> usize {
    if words.starts_with("rung-97:") { 0 } else if words.starts_with("rung-104:") { 1 }
    else if words.starts_with("speed-line bracket fails") { 2 } else { 3 }
}

/// Gate 9's census (anchor § 2 gate 9), rung 110's `probe_dry` throttle lines re-run on the rung-111 engine: each line
/// is walked down to its first refusal and bisected to 0.1 K below the last throttle that flies; the refusal there is
/// recorded. One println per line; long (~18 min threaded): `-- --ignored --nocapture`. Its fast twin, on four
/// recorded lines, is [`gate9_recorded_edges_name_their_reason`].
#[test]
#[ignore]
fn probe_edge_census() {
    let mut jobs = vec![];
    for (gname, g) in gases() { for lname in ["page", "lossless"] { for dname in ["cruise", "sls"] {
        for (alpha, pi_f) in [(2.0, 3.46), (6.0, 1.81), (10.0, 1.48), (6.0, 1.6), (2.0, 1.6), (10.0, 1.2), (6.0, 1.3)] {
            jobs.push((gname, g, lname, dname, alpha, pi_f));
        }
    } } }
    // [named, still "did not settle", other edge, flies to 400 K, design does not fly]; named by reason
    // [rung 97, rung 104, the chart's speed floor, else]; the largest step down the edge rule took.
    let counts = std::sync::Mutex::new(([0usize; 5], [0usize; 4], 0usize));
    std::thread::scope(|sc| {
        for chunk in jobs.chunks(jobs.len().div_ceil(14)) {
            let counts = &counts;
            sc.spawn(move || for &(gname, g, lname, dname, alpha, pi_f) in chunk {
                let fl_d = if dname == "cruise" { cruise() } else { sls() };
                let tag = format!("{gname} {lname} {dname}-built ({alpha},{pi_f})");
                let tf = build_turbofan(g(), 10.0, TT4_D, fl_d.p0, census_losses(lname),
                                        Fan { alpha, pi_f, ..Fan::default() });
                let Ok(ft) = fly_rung109(&tf, &fl_d, MDOT) else {
                    counts.lock().unwrap().0[4] += 5;
                    println!("REC | (design does not fly) | {tag}");
                    continue;
                };
                for fl in census_flights() {
                    let line = match edge_of(&ft, &fl) {
                        None => { counts.lock().unwrap().0[3] += 1; format!("REC | (flies to 400 K) | {tag} M{} {:.0} Pa", fl.m0, fl.p0) }
                        Some((lo, words)) => {
                            let k = if words.contains(EDGE_TAG) { 0 } else if words.contains(NOT_SETTLED) { 1 } else { 2 };
                            let mut c = counts.lock().unwrap();
                            c.0[k] += 1;
                            if k == 0 {
                                c.1[edge_reason(&words)] += 1;
                                let steps: usize = words.split("for this reason ").nth(1)
                                    .and_then(|r| r.split(" K below").next()).and_then(|n| n.parse().ok())
                                    .expect("the edge rule says how far down it looked");
                                c.2 = c.2.max(steps);
                            }
                            format!("REC | {} | {tag} M{} {:.0} Pa EDGE Tt4 {lo:.2} | {words}",
                                    ["NAMED", "UNSETTLED", "OTHER"][k], fl.m0, fl.p0)
                        }
                    };
                    println!("{line}");
                }
            });
        }
    });
    let (c, why, steps) = counts.into_inner().unwrap();
    println!("EDGE CENSUS: named {} / still unsettled {} / other {} / flies to 400 K {} / design does not fly {}; named \
              by reason: rung 97 {}, rung 104 {}, the chart's speed floor {}, else {}; the rule looked at most {steps} K down",
             c[0], c[1], c[2], c[3], c[4], why[0], why[1], why[2], why[3]);
    // FROZEN at the first run (2026-12-03): rung 110's 169 "did not settle" lines all named; 0 left (anchor: expected 0).
    assert_eq!(c, [169, 0, 201, 30, 20]);
    assert_eq!(why, [155, 13, 1, 0]);
}

/// Gate 9's fast twin: four lines the census recorded, walked again — each edge must name its reason (D7), in the
/// recorded words, at the recorded throttle. One per kind of reason, and one on the page's gas and losses.
#[test]
fn gate9_recorded_edges_name_their_reason() {
    let cases: [(&str, fn() -> Gas, &str, FlightCondition, (f64, f64), FlightCondition, f64, &str); 4] = [
        ("perfect", Gas::default, "lossless", cruise(), (2.0, 1.6), sls(), 611.72, "rung-97:"),
        ("perfect", Gas::default, "lossless", cruise(), (2.0, 3.46), climb(), 682.42, "rung-104:"),
        ("thermally_perfect", Gas::thermally_perfect, "lossless", sls(), (2.0, 1.6),
         FlightCondition::new(288.15, 101_325.0, 0.3), 558.69, "speed-line bracket fails"),
        ("equilibrium", Gas::reacting_equilibrium, "page", sls(), (6.0, 1.6), sls(), 854.10, "rung-97:"),
    ];
    for (gname, g, lname, fl_d, (alpha, pi_f), fl, at, words) in cases {
        let tf = build_turbofan(g(), 10.0, TT4_D, fl_d.p0, census_losses(lname), Fan { alpha, pi_f, ..Fan::default() });
        let ft = fly_rung109(&tf, &fl_d, MDOT).expect("the design flies");
        let (lo, e) = edge_of(&ft, &fl).expect("the line has an edge");
        println!("gate 9: {gname} {lname} ({alpha},{pi_f}) M{}: edge {lo:.2} K: {e}", fl.m0);
        assert!((lo - at).abs() < 0.006, "{gname} ({alpha},{pi_f}): the edge moved, {lo:.3} K (recorded {at})");
        assert!(e.starts_with(words) && e.contains(EDGE_TAG), "{gname} ({alpha},{pi_f}): {e}");
    }
}

// --- § 3: what explains the predictions (scored in `rung111_predictions_*.rs`) ----------------------------------------

/// P1's bypass-0 MISS, located (spec § 3): the HP compressor hears the booster only through the TURBINE charts — the
/// booster's efficiency moves the LP shaft's speed, which moves the LP turbine's efficiency off its chart (`a_t`). With
/// `a_t` 0 on both charts the arrow is exactly zero (rung 39's finding A, bit for bit); with the shapes' own `a_t` it
/// is a residue at least two decades under the fan's arrow (≤ 2.4e−7 against ≥ 6.3e−5, spec § 3).
#[test]
fn p1_at_bypass_zero_the_arrow_is_the_turbine_chart() {
    let mut n = 0;
    let mut worst: f64 = 0.0;
    for (name, g) in [("thermally_perfect", Gas::thermally_perfect as fn() -> Gas)] {
        for (fname, fm) in shapes() {
            for (hname, hm) in shapes() {
                let flat_t = |m: ComponentMap| ComponentMap { a_t: 0.0, ..m };
                for (with_t, fm, hm) in [(true, fm, hm), (false, flat_t(fm), flat_t(hm))] {
                    let ft = fly(g, 0.0, 1.6, fm, hm);
                    let mut weak = fly(g, 0.0, 1.6, fm, hm);
                    weak.core_mut().expect("two shafts").eta_lpc -= 0.01;
                    for fl in [cruise(), sls()] {
                        for tt4 in [1400.0, 1100.0] {
                            let p = ft.try_match(&fl, tt4).expect("flies");
                            let d = p1_isolation(&ft, &weak, &p, &fl, tt4).expect("isolation");
                            println!("P1@0 {name} {fname}/{hname} turbine charts {with_t} M{} {tt4}: {d:+.3e}", fl.m0);
                            if with_t { worst = worst.max(d.abs()) } else { assert_eq!(d, 0.0) }
                            n += 1;
                        }
                    }
                }
            }
        }
    }
    println!("P1@0: {n} points; with the turbine charts the worst residue {worst:.2e}");
    assert!(worst > 0.0 && worst < 1e-6);
}

/// § 3 P3, the cruise half read (the advisor's check, 2026-12-03): in cruise at α ≥ 6 the fan's `φ` moves AWAY from its
/// stall line while its margin falls. How much of that fall is the speed alone? The chart's whole rise scales with
/// `ψ(φ)·n²` (rung 32), so at a held `φ` the pressure headroom to the stall line shrinks about with `n²`: on every
/// line, the margin at the 900 K speed with `φ` held at design is within 0.03 of `n²` times the design margin, and
/// the fan's actual move in `φ` wins part of it BACK (its real margin is above the held-`φ` one). So the fall is the
/// representative chart's form plus the margin's definition, not something the fan does.
#[test]
fn p3_the_cruise_margin_fall_is_the_speed_lines_n_squared() {
    let (mut n, mut back) = (0, (f64::MAX, f64::MIN));
    for g in [Gas::thermally_perfect as fn() -> Gas, Gas::reacting_equilibrium] {
        for (alpha, pi_f) in [(6.0, 1.81), (10.0, 1.48), (6.0, 1.6)] {
            for (_, fm) in shapes() { for (_, hm) in shapes() {
                let ft = fly(g, alpha, pi_f, fm, hm);
                let m = ft.map_core().expect("two shafts");
                let (d, s) = (ft.try_stall(&cruise(), TT4_D).expect("design"), ft.try_stall(&cruise(), 900.0).expect("900 K"));
                let marg = |nn: f64, phi: f64, al: f64, t: f64| m.pi_fan_at(nn, PHI_STALL, al, t) / m.pi_fan_at(nn, phi, al, t) - 1.0;
                let p = &s.point;
                let m_design = marg(1.0, 1.0, d.point.alpha, d.point.station("2").tt);
                let m_held = marg(p.n_fan_corr, 1.0, p.alpha, p.station("2").tt);
                let m_real = marg(p.n_fan_corr, p.phi_fan, p.alpha, p.station("2").tt);
                let StallMargin::Margin(shipped) = s.fan else { panic!("past the stall line in cruise") };
                assert!(rel(m_real, shipped) < 1e-9, "the probe reads the shipped margin");
                assert!(p.phi_fan > 1.0 && m_real < m_design, "the trend itself (φ up, margin down)");
                assert!((m_held / m_design - p.n_fan_corr.powi(2)).abs() < 0.03,
                        "held-φ margin {:.3} of design vs n² {:.3}", m_held / m_design, p.n_fan_corr.powi(2));
                assert!(m_real > m_held, "the move in φ wins margin back");
                let won = (m_real - m_held) / (m_design - m_held);
                back = (back.0.min(won), back.1.max(won));
                n += 1;
            } }
        }
    }
    println!("P3 read: {n} lines; the move in φ wins back {:.0}–{:.0} % of what slowing alone costs", 100.0 * back.0,
             100.0 * back.1);
    assert_eq!(n, 54);
}
