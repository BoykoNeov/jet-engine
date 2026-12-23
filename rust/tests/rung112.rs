//! RUNG 112 — THE COOLING AIR CHARGED, part 1: the one-shaft design point (`src/charged_cooling.rs`).
//! Anchor: `docs/plans/rung112-anchor-cooling-charged.md`.
//!
//! The gates of § 4.1 that a design point can reach (no credit), then § 4.2's P1, P2, P3, P6 and P10 — their bars frozen
//! before this code existed — scored with every number printed (`cargo test --release --test rung112 -- --nocapture`).

use turbojet::afterburner::{build_afterburning_turbojet, AbMode};
use turbojet::charged_cooling::{counts, reset_counts, shares_of, try_charged_design, try_design_at_shares, try_row_need,
                                Charge, ChargedDesign, Path, SHARE_TOL, TAP_MARGIN};
use turbojet::components::Turbine;
use turbojet::engine::{build_turbojet, EngineResult};
use turbojet::gas::{Abort, FlowState, Gas};
use turbojet::metal_temperature::{shares_for, try_need, MetalLimit, Row, TECHNOLOGIES};
use turbojet::sandbox::{GasModel, Settings};
use turbojet::sandbox_cutaway;
use turbojet::turbine_cooling::mix;

/// The page's opening design on ONE shaft (fan ratio 1).
fn design(gas: GasModel, pi_c: f64, tt4: f64, standing: bool) -> Settings {
    let d = Settings::defaults();
    let (t0, p0, m0) = if standing { (288.15, 101_325.0, 0.0) } else { (d.t0, d.p0, d.m0) };
    Settings { gas, pi_c, tt4, t0, p0, m0, p_exit: p0, pi_f: 1.0, ..d }
}
fn charged(s: &Settings, ch: &Charge) -> Result<ChargedDesign, Abort> {
    try_charged_design(&s.gas.gas(), s.pi_c, s.tt4, s.losses(), ch, &s.flight(), s.mdot)
}
fn at_shares(s: &Settings, ch: &Charge, eps: &[f64]) -> ChargedDesign {
    try_design_at_shares(&s.gas.gas(), s.pi_c, s.tt4, s.losses(), ch, &s.flight(), s.mdot, eps).unwrap()
}
fn uncooled(s: &Settings) -> EngineResult {
    build_turbojet(s.gas.gas(), s.pi_c, s.tt4, s.p0, s.losses()).run(&s.flight(), s.mdot)
}
fn film() -> Charge { Charge::default() }
fn rel(a: f64, b: f64) -> f64 { a / b - 1.0 }
fn same(a: &FlowState, b: &FlowState) -> bool { a.tt == b.tt && a.pt == b.pt && a.mdot == b.mdot && a.far == b.far }

// =====================================================================================================================
// THE GATES (§ 4.1)
// =====================================================================================================================

/// Gate 1 (C1): the reacting gas burning nothing IS the cold air, so one enthalpy zero serves both sides of a mixer.
#[test]
fn unburnt_products_are_air() {
    for g in [Gas::reacting(), Gas::reacting_forkb()] {
        for i in 0..=220 {
            let t = 200.0 + 10.0 * i as f64;
            assert!((g.h_t(t, 0.0) - g.h_c(t)).abs() <= 1e-12 * g.h_c(t), "{t} K");
        }
    }
}

/// Gate 2: at one stage the general share form is rung 93's, and rows 1 are rung 93's need.
#[test]
fn one_stage_is_rung_93() {
    for f in [0.0, 0.01, 0.03, 0.06] {
        for wv in [0.0, 1e-6, 0.03, 0.2] {
            for wb in [0.0, 1e-5, 0.05, 0.3] {
                let ((a, b), (e, g)) = (shares_for(wv, wb, f), shares_of(&[wv, wb], f));
                assert!((a - e[0]).abs() <= 4e-16 && (b - e[1]).abs() <= 4e-16);
                assert!((g - (1.0 - a - b) * (1.0 + f)).abs() <= 1e-15);
            }
        }
    }
    for (_, factor) in TECHNOLOGIES {
        let lim = MetalLimit::gauntner_1985(factor);
        for t in [900.0, 1200.0, 1500.0, 2000.0] {
            assert_eq!(try_row_need(0, t, 600.0, &lim).unwrap(), try_need(Row::Vane, t, 600.0, lim.vane, factor).unwrap());
            assert_eq!(try_row_need(1, t, 600.0, &lim).unwrap(), try_need(Row::Blade, t, 600.0, lim.blade, factor).unwrap());
        }
    }
}

/// Gate 4 and more: every gas, cruise and standing, lean and hot — the whole engine's energy closes, and it closes
/// only because BOTH halves of the spin-up are charged.
#[test]
fn the_engines_energy_closes_on_every_gas() {
    for gas in GasModel::ALL {
        for standing in [false, true] {
            for tt4 in [950.0, 1200.0, 1500.0, 1900.0] {
                for (n, k) in [(1, 0.0), (3, 0.5), (4, 0.0)] {
                    let d = charged(&design(gas, 10.0, tt4, standing), &Charge { stages: n, pre_swirl: k, ..film() }).unwrap();
                    // The burner's own balance is a 1e-6 check; the frozen mixtures' fits agree to about the same.
                    assert!(d.energy_closure().abs() < 1e-6, "{gas:?} {tt4} n {n}: {:.2e}", d.energy_closure());
                    // The bar can see the spin-up: hot, one half of it alone would open the balance by hundreds of bars.
                    if tt4 >= 1500.0 { assert!(d.spin_up / (d.fuel() * 43.0e6) > 1e-4) }
                }
            }
        }
    }
}

/// An INDEPENDENT route: the anchor's hand route (`scratch-archive/rung112/hand_estimates.py`, written before this code)
/// run on this model's own perfect-gas constants (`hand_on_model_constants.py` beside it). `(Tt4, n, k, thrust, TSFC
/// mg/(N.s), air %, blade speed)`. It takes `e_t` from the uncooled turbine and its own rounded gas constant, hence 3e-4
/// on the performance; the air and the blade speed owe nothing to either.
#[test]
fn the_hand_route_agrees_on_the_perfect_gas() {
    for (tt4, n, k, f, tsfc, air, u) in [
        (1500.0, 3, 0.5, 694.651, 29.7116, 7.8118, 226.81), (1500.0, 1, 1.0, 712.695, 29.9526, 4.6498, 390.88),
        (1500.0, 3, 0.0, 694.108, 29.7339, 7.8145, 227.11), (1800.0, 3, 0.5, 801.502, 31.5469, 15.6593, 230.40),
        (1800.0, 5, 0.5, 765.934, 31.0014, 20.7956, 179.91), (2100.0, 2, 0.5, 919.299, 33.5473, 18.1626, 283.57),
    ] {
        let d = charged(&design(GasModel::Perfect, 10.0, tt4, false), &Charge { stages: n, pre_swirl: k, ..film() }).unwrap();
        assert!(rel(d.performance.specific_thrust, f).abs() < 3e-4 && rel(d.performance.tsfc * 1e6, tsfc).abs() < 3e-4);
        assert!((100.0 * d.total_share - air).abs() < 3e-4 && (d.blade_speed - u).abs() < 0.01, "{tt4} n {n}");
    }
}

/// A tap sits on a whole compressor stage, so a design knob can leave the fixed point alternating between two stages.
/// Every design on a fine sweep still settles (the converged tap's 2 % margin is gate 12's).
#[test]
fn a_tap_at_its_step_still_settles() {
    let mut most = 0;
    for i in 0..=370 {
        let pi = 3.0 + 0.1 * i as f64;
        for tt4 in [1240.0, 1500.0, 2000.0] {
            let s = design(GasModel::ThermallyPerfect, pi, tt4, false);
            if turbojet::sandbox::precheck(&s).is_ok() { most = most.max(charged(&s, &film()).unwrap().passes) }
        }
    }
    println!("most passes on the sweep: {most}");
    assert!(most <= 30);
}

/// Gates 5 and 8: a design that needs no air IS `build_turbojet(…).run(…)`, bit for bit, on every gas; the other paths
/// are each really taken.
#[test]
fn no_air_is_todays_engine_and_every_path_is_reached() {
    reset_counts();
    for gas in GasModel::ALL {
        for standing in [false, true] {
            let s = design(gas, 10.0, 900.0, standing);
            let (d, u) = (charged(&s, &film()).unwrap(), uncooled(&s));
            assert_eq!(d.path, Path::Uncooled);
            assert!(d.v9 == u.v9 && d.t9 == u.t9 && d.p9 == u.p9 && d.m9 == u.m9 && d.v0 == u.v0);
            assert!(d.performance.specific_thrust == u.performance.specific_thrust && d.performance.tsfc == u.performance.tsfc);
            assert_eq!(d.stations.len(), u.stations.len());
            for ((la, a), (lb, b)) in d.stations.iter().zip(&u.stations) { assert!(la == lb && same(a, b), "{la}") }
        }
    }
    assert_eq!(counts(), [10, 0, 0, 0]);
    // Walking up in temperature the rows join one by one: vane 1 first, alone.
    let on = |tt4: f64, n: usize| charged(&design(GasModel::ThermallyPerfect, 10.0, tt4, false), &Charge { stages: n, ..film() }).unwrap();
    assert_eq!(on(1050.0, 3).path, Path::VaneOnly);
    assert_eq!(on(1500.0, 1).path, Path::OneBlock);
    assert_eq!(on(1500.0, 3).path, Path::Split);
    assert_eq!(counts(), [10, 1, 1, 1]);
}

/// Gate 6: `n` = 1 and `k` = 1 is rung 91's one-block rule, assembled here from rung 91's own mixer and rung 2's
/// turbine; so is the vane-only turbine at any stage count.
#[test]
fn one_stage_without_spin_up_is_rung_91s_turbine() {
    for gas in [GasModel::Perfect, GasModel::ThermallyPerfect, GasModel::Reacting] {
        let s = design(gas, 10.0, 1500.0, false);
        let g = s.gas.gas();
        for (n, eps) in [(1, vec![0.03, 0.02]), (3, vec![0.03, 0.0, 0.0, 0.0, 0.0, 0.0])] {
            let d = at_shares(&s, &Charge { stages: n, pre_swirl: 1.0, ..film() }, &eps);
            assert_eq!(d.spin_up, 0.0);
            let (s3, s4) = (*d.station("3"), *d.station("4"));
            let s41 = mix(&s4, eps[0] * s.mdot, s3.tt, s3.pt, &g);
            let dh = (g.h_c(s3.tt) - g.h_c(d.station("2").tt)) * s.mdot / (s.eta_m * s41.mdot);
            let s5 = mix(&Turbine::new(s.eta_t, None).apply(&s41, &g, dh), eps[1] * s.mdot, s3.tt, s3.pt, &g);
            assert!(same(&s41, d.station("41")));
            let t = d.station("5");
            assert!(rel(t.tt, s5.tt).abs() < 1e-13 && rel(t.pt, s5.pt).abs() < 1e-12, "{gas:?} n {n}: {t:?} {s5:?}");
        }
    }
}

/// Gate 9: no step where a row's air begins — each row alone, from a billionth of the air. On the equilibrium gas the
/// mixer re-balances the chemistry, so there the bar is the anchor's measured warming (0.13 K at 1500 K).
#[test]
fn air_begins_without_a_step() {
    for gas in GasModel::ALL {
        let s = design(gas, 10.0, 1500.0, false);
        let none = at_shares(&s, &film(), &[0.0; 6]);
        for r in 0..6 {
            let mut eps = [0.0; 6];
            eps[r] = 1e-9;
            let d = at_shares(&s, &film(), &eps);
            let (dt, dp) = (d.station("5").tt - none.station("5").tt, rel(d.station("5").pt, none.station("5").pt));
            let (bt, bp) = if gas == GasModel::Equilibrium { (0.15, 1e-3) } else { (1e-4, 1e-7) };
            assert!(dt.abs() < bt && dp.abs() < bp, "{gas:?} row {r}: {dt:.2e} K, {dp:.2e}");
        }
    }
}

/// Gate 12, on a fine tolerance (at the page's, a row just past its onset reads within 0.05 K): every row that takes air sits AT its limit and every row that takes none sits within it; the taps obey D31.
#[test]
fn every_row_is_held_and_every_tap_can_flow() {
    let (mut held, mut tapped, mut dry) = (0, 0, 0);
    for gas in [GasModel::Perfect, GasModel::Equilibrium] {
        for pi in [5.0, 10.0, 10.25, 12.25, 20.0] {
            for tt4 in [1100.0, 1300.0, 1500.0, 2000.0] {
                let d = charged(&design(gas, pi, tt4, false), &Charge { tol: 1e-11, ..film() }).unwrap();
                let c = d.compressor.as_ref().unwrap();
                for (i, r) in d.rows.iter().enumerate() {
                    if r.share > 0.0 {
                        assert!((r.metal - r.limit).abs() < 1e-4, "{gas:?} {pi} {tt4} row {i}: {} of {}", r.metal, r.limit);
                        held += 1;
                    } else { assert!(r.metal <= r.limit + 1e-4); dry += 1; }
                    if r.row == Row::Vane && r.stage > 1 {
                        let p_row = d.stages[r.stage - 1].inlet.pt;
                        assert!(r.coolant_pt >= (1.0 + TAP_MARGIN) * p_row);
                        if let Some(t) = r.tap {
                            assert!(t < c.len() && r.coolant_tt < d.station("3").tt);
                            tapped += 1;
                        }
                    } else { assert!(r.tap.is_none() && r.coolant_tt == d.station("3").tt); }
                }
            }
        }
    }
    println!("rows held at their limit {held}, needing no air {dry}, tapped vanes {tapped}");
    assert!(held > 100 && dry > 10 && tapped > 20);
}

/// D34: the taps are placed on the stages the Engine view draws.
#[test]
fn the_taps_use_the_engine_views_compressor() {
    for pi in [5.0, 10.0, 12.25, 25.0] {
        let s = design(GasModel::Equilibrium, pi, 1500.0, false);
        let drawn = sandbox_cutaway::cutaway(&s).unwrap().compressor.sizing.k;
        assert_eq!(charged(&s, &film()).unwrap().compressor.unwrap().len(), drawn, "pi {pi}");
    }
}

/// D43 in numbers: the page's tolerance against one a million times finer.
#[test]
fn the_pages_tolerance_is_fine_enough() {
    for gas in [GasModel::ThermallyPerfect, GasModel::Equilibrium] {
        let s = design(gas, 10.0, 1800.0, false);
        let (a, b) = (charged(&s, &film()).unwrap(), charged(&s, &Charge { tol: 1e-12, ..film() }).unwrap());
        let (dt, ds) = (rel(a.performance.specific_thrust, b.performance.specific_thrust), a.total_share - b.total_share);
        println!("{gas:?}: passes {} against {}; thrust {dt:.1e}, air {ds:.1e}", a.passes, b.passes);
        assert!(dt.abs() < 5e-6 && ds.abs() < 6.0 * SHARE_TOL);
    }
}

/// Gate 13: the refusals a design point can reach, in words.
#[test]
fn what_cannot_be_cooled_is_refused_in_words() {
    let says = |s: &Settings, ch: &Charge, words: &str| match charged(s, ch) {
        Ok(_) => panic!("ran, but should say {words:?}"),
        Err(e) => assert!(e.0.contains(words), "{:?} does not say {words:?}", e.0),
    };
    let hot = design(GasModel::ThermallyPerfect, 10.0, 2300.0, false);
    let worst = |factor| Charge { limit: MetalLimit::gauntner_1985(factor), ..film() };
    says(&hot, &worst(8.0), "past the 25 % one row may take");
    says(&hot, &worst(5.0), "more than half");
    says(&design(GasModel::ThermallyPerfect, 10.0, 1500.0, false), &Charge { limit: MetalLimit::new(1.0, 550.0, 540.0), ..film() },
         "no amount of that air");
    for bad in [Charge { stages: 0, ..film() }, Charge { stages: 7, ..film() }] { says(&hot, &bad, "stages") }
    says(&hot, &Charge { loading: 0.5, ..film() }, "stage loading");
    says(&hot, &Charge { pre_swirl: 1.1, ..film() }, "pre-swirl");
}

// =====================================================================================================================
// THE PREDICTIONS (§ 4.2) — the bars are the anchor's
// =====================================================================================================================

struct Score { name: &'static str, hit: usize, of: usize }
impl Score {
    fn new(name: &'static str) -> Self { Score { name, hit: 0, of: 0 } }
    fn cell(&mut self, ok: bool, what: String) {
        self.of += 1;
        if ok { self.hit += 1 }
        println!("{} {} {what}", self.name, if ok { "HIT " } else { "MISS" });
    }
    fn end(&self, hit: usize, of: usize) {
        println!("{}: {} of {}", self.name, self.hit, self.of);
        assert_eq!((self.hit, self.of), (hit, of), "{}: the first run's score moved", self.name);
    }
}
fn change(d: &ChargedDesign, u: &EngineResult) -> (f64, f64) {
    (100.0 * rel(d.performance.specific_thrust, u.performance.specific_thrust), 100.0 * rel(d.performance.tsfc, u.performance.tsfc))
}

#[test]
fn p1_the_charge_costs_thrust_but_saves_fuel_per_thrust() {
    let mut s = Score::new("P1");
    for gas in GasModel::ALL {
        for pi in [5.0, 10.0, 20.0] {
            for tt4 in [1300.0, 1500.0, 1800.0, 2100.0] {
                if gas == GasModel::ForkB && tt4 == 2100.0 { continue }
                for standing in [false, true] {
                    let c = design(gas, pi, tt4, standing);
                    let name = format!("{} pi {pi} {tt4} K {}", gas.key(), if standing { "standing" } else { "cruise" });
                    match charged(&c, &film()) {
                        Ok(d) => { let (f, t) = change(&d, &uncooled(&c));
                                   s.cell(t <= -0.1, format!("{name}: thrust {f:+.2} %, TSFC {t:+.2} %, air {:.2} %", 100.0 * d.total_share)) }
                        Err(e) => s.cell(false, format!("{name}: REFUSED {}", e.0)),
                    }
                }
            }
        }
    }
    let c = design(GasModel::Equilibrium, 10.0, 1500.0, false);
    let (f, t) = change(&charged(&c, &film()).unwrap(), &uncooled(&c));
    s.cell((-13.0..=-3.3).contains(&f), format!("default: thrust {f:+.3} %"));
    s.cell((-5.0..=-0.6).contains(&t), format!("default: TSFC {t:+.3} %"));
    s.end(116, 116);
}

#[test]
fn p2_more_turbine_stages_cost_more() {
    let mut s = Score::new("P2");
    for gas in [GasModel::Equilibrium, GasModel::ThermallyPerfect] {
        for tt4 in [1500.0, 1800.0] {
            let c = design(gas, 10.0, tt4, false);
            let u = uncooled(&c).performance.specific_thrust;
            let r: Vec<f64> = (1..=5).map(|n| charged(&c, &Charge { stages: n, ..film() }).unwrap().performance.specific_thrust / u).collect();
            for n in 1..5 { s.cell(r[n - 1] - r[n] >= 1e-4, format!("{} {tt4} K, {n} -> {} stages: {:.4} -> {:.4}", gas.key(), n + 1, r[n - 1], r[n])) }
        }
    }
    s.end(16, 16);
}

#[test]
fn p3_the_spin_up_is_a_small_bill() {
    let mut s = Score::new("P3");
    for gas in [GasModel::Equilibrium, GasModel::ThermallyPerfect] {
        for loading in [1.0, 2.0] {
            let c = design(gas, 10.0, 1500.0, false);
            let f = [0.0, 0.5, 1.0].map(|k| charged(&c, &Charge { loading, pre_swirl: k, ..film() }).unwrap().performance.specific_thrust);
            for i in 0..2 { s.cell(f[i + 1] > f[i], format!("{} loading {loading}, step {i}: {:+.4} %", gas.key(), 100.0 * rel(f[i + 1], f[i]))) }
            if gas == GasModel::Equilibrium && loading == 2.0 {
                let g = 100.0 * rel(f[2], f[1]);
                s.cell((0.03..=0.25).contains(&g), format!("default, k 0.5 -> 1: {g:+.4} %"));
            }
        }
    }
    s.end(9, 9);
}

#[test]
fn p6_lit_the_charge_raises_the_fuel_bill() {
    let (mut a, mut b) = (Score::new("P6 fuel"), Score::new("P6 half"));
    for gas in [GasModel::Equilibrium, GasModel::ThermallyPerfect] {
        for tt4 in [1300.0, 1500.0, 1800.0] {
            let base = design(gas, 10.0, tt4, false);
            let d = charged(&base, &film()).unwrap();
            let dry = change(&d, &uncooled(&base)).0;
            for tt7 in [1900.0, 2000.0, 2200.0] {
                let c = Settings { afterburner: true, tt7, ..base };
                let u = build_afterburning_turbojet(c.gas.gas(), c.pi_c, c.tt4, c.p0, c.losses(), c.ab())
                    .run(&c.flight(), c.mdot, AbMode::Lit).performance;
                let l = d.try_afterburn(&c.ab(), AbMode::Lit).unwrap().performance;
                let (f, t) = (100.0 * rel(l.specific_thrust, u.specific_thrust), 100.0 * rel(l.tsfc, u.tsfc));
                let name = format!("{} {tt4} K, lit {tt7} K", gas.key());
                a.cell(t > 0.0, format!("{name}: TSFC {t:+.2} %"));
                b.cell(f / dry < 0.5 && f < 0.0, format!("{name}: thrust {f:+.2} % lit, {dry:+.2} % dry"));
            }
        }
    }
    a.end(18, 18);
    b.end(18, 18);
}

#[test]
fn p10_hotter_still_pays() {
    let mut s = Score::new("P10");
    for (name, factor) in TECHNOLOGIES {
        let ch = Charge { limit: MetalLimit::gauntner_1985(factor), ..film() };
        let f: Vec<Result<ChargedDesign, Abort>> = (0..14).map(|i| charged(&design(GasModel::Equilibrium, 10.0, 1100.0 + 100.0 * i as f64, false), &ch)).collect();
        for i in 0..13 {
            let what = format!("{name} {} -> {} K", 1100 + 100 * i, 1200 + 100 * i);
            match (&f[i], &f[i + 1]) {
                (Ok(a), Ok(b)) => { let (x, y) = (a.performance.specific_thrust, b.performance.specific_thrust);
                                    s.cell(y > x, format!("{what}: {x:.1} -> {y:.1} N.s/kg, air {:.1} %", 100.0 * b.total_share)) }
                (_, Err(e)) | (Err(e), _) => s.cell(false, format!("{what}: REFUSED {}", e.0)),
            }
        }
    }
    s.end(52, 52);
}
