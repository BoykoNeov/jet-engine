//! RUNG 112 — THE COOLING AIR CHARGED, part 3: the TWO-SHAFT design point (`src/charged_two_shaft.rs`).
//! Anchor: `docs/plans/rung112-anchor-cooling-charged.md` § 3.3 (the derivation), § 4.1 (the gates), § 4.2 (P7, its bars
//! frozen before any of this code existed).

use turbojet::charged_cooling::{counts, reset_counts, try_charged_design, try_design_at_shares, Charge, Path, SHARE_TOL, TAP_MARGIN};
use turbojet::charged_two_shaft::{try_two_shaft_at_shares, try_two_shaft_design, TwoShaftDesign};
use turbojet::gas::{Abort, FlowState};
use turbojet::metal_temperature::Row;
use turbojet::sandbox::{GasModel, Settings};
use turbojet::turbofan::{build_turbofan, TurbofanResult};

/// The page's opening design (fan ratio 1.6, no bypass) with a bypass ratio and a fan ratio of our own.
fn design(gas: GasModel, tt4: f64, alpha: f64, pi_f: f64, standing: bool) -> Settings {
    let d = Settings::defaults();
    let (t0, p0, m0) = if standing { (288.15, 101_325.0, 0.0) } else { (d.t0, d.p0, d.m0) };
    Settings { gas, tt4, t0, p0, m0, p_exit: p0, alpha, pi_f, ..d }
}
fn charged(s: &Settings, ch: &Charge) -> Result<TwoShaftDesign, Abort> {
    try_two_shaft_design(&s.gas.gas(), s.pi_c, s.tt4, s.losses(), s.fan(), ch, &s.flight(), s.mdot)
}
fn at_shares(s: &Settings, ch: &Charge, eps: &[f64]) -> TwoShaftDesign {
    try_two_shaft_at_shares(&s.gas.gas(), s.pi_c, s.tt4, s.losses(), s.fan(), ch, &s.flight(), s.mdot, eps).unwrap()
}
fn uncooled(s: &Settings) -> TurbofanResult {
    build_turbofan(s.gas.gas(), s.pi_c, s.tt4, s.p0, s.losses(), s.fan()).try_run(&s.flight(), s.mdot).unwrap()
}
fn film() -> Charge { Charge::default() }
fn rel(a: f64, b: f64) -> f64 { a / b - 1.0 }
fn same(a: &FlowState, b: &FlowState) -> bool { a.tt == b.tt && a.pt == b.pt && a.mdot == b.mdot && a.far == b.far }
/// (no bypass: the opening design; a turbofan small enough to run where no row needs air)
const FANS: [(f64, f64); 2] = [(0.0, 1.6), (2.0, 1.6)];

// =====================================================================================================================
// THE GATES
// =====================================================================================================================

/// Gate 4 and more: the whole core's energy closes on every gas, with and without a bypass stream. Each shaft's own
/// balance is asserted inside every march.
#[test]
fn the_engines_energy_closes_on_every_gas() {
    for gas in GasModel::ALL {
        for (alpha, pi_f) in FANS {
            for standing in [false, true] {
                for (tt4, n, k) in [(1000.0, 3, 0.5), (1500.0, 2, 0.0), (1500.0, 3, 0.5), (1900.0, 4, 0.0)] {
                    let s = design(gas, tt4, alpha, pi_f, standing);
                    let d = charged(&s, &Charge { stages: n, pre_swirl: k, ..film() }).unwrap();
                    assert!(d.energy_closure().abs() < 1e-6, "{gas:?} {tt4} bypass {alpha} n {n}: {:.2e}", d.energy_closure());
                    if tt4 >= 1500.0 { assert!((d.hp.spin_up + d.lp.spin_up) / (d.station("5").far * 43.0e6) > 1e-4) }
                }
            }
        }
    }
}

/// An INDEPENDENT route: the anchor's two-shaft hand route (`scratch-archive/rung112/hand_two_shafts.py`, written before
/// this code) on this model's own perfect-gas constants (`hand_two_on_model_constants.py` beside it). `(Tt4, n, k, bypass,
/// fan ratio, thrust per total air, TSFC mg/(N.s), pt5/pt2, air %, HP and LP blade speeds)`. The thrust carries that route's own rounded gas
/// constant (2.5e-4, the same on the uncooled engines); the rest owes nothing to it.
#[test]
fn the_hand_route_agrees_on_the_perfect_gas() {
    for (tt4, n, k, alpha, pi_f, f, tsfc, pt5, air, u_h, u_l) in [
        (1500.0, 3, 0.5, 0.0, 1.6, 705.316, 29.8877, 3.809545, 5.8414, 362.72, 106.47),
        (1600.0, 2, 1.0, 0.0, 1.6, 753.444, 30.6498, 4.033708, 7.2799, 363.27, 150.49),
        (1800.0, 3, 0.0, 0.0, 1.6, 813.907, 31.9171, 4.230220, 13.3488, 374.18, 107.58),
        (1500.0, 3, 0.5, 6.0, 1.6, 141.891, 21.3341, 1.239864, 5.3522, 362.08, 284.66),
        (1800.0, 4, 0.5, 3.0, 2.0, 268.549, 24.0265, 2.124218, 13.9102, 354.87, 218.56),
        (2100.0, 2, 0.5, 1.0, 3.0, 533.337, 29.0545, 3.413400, 17.7598, 319.37, 348.28),
    ] {
        let d = charged(&design(GasModel::Perfect, tt4, alpha, pi_f, false), &Charge { stages: n, pre_swirl: k, tol: 1e-11, ..film() }).unwrap();
        let p = d.performance();
        println!("{tt4} n {n} bypass {alpha}: thrust {:+.1e}, TSFC {:+.1e}, pt5 {:+.1e}, air {:.4} against {air}, blades {:.2} {:.2} against {u_h} {u_l}",
                 rel(p.specific_thrust, f), rel(p.tsfc * 1e6, tsfc), rel(d.station("5").pt / d.station("2").pt, pt5), 100.0 * d.total_share, d.hp.blade_speed, d.lp.blade_speed);
        assert!(rel(p.specific_thrust, f).abs() < 3e-4 && rel(p.tsfc * 1e6, tsfc).abs() < 3e-4);
        assert!((d.station("5").pt / d.station("2").pt - pt5).abs() < 1.5e-6 * pt5);
        assert!((100.0 * d.total_share - air).abs() < 3e-4);
        assert!((d.hp.blade_speed - u_h).abs() < 0.01 && (d.lp.blade_speed - u_l).abs() < 0.01);
    }
}

/// Gates 5 and 8: where no row needs air the answer IS the page's lumped design, bit for bit; every other path is taken.
#[test]
fn no_air_is_todays_design_and_every_path_is_reached() {
    reset_counts();
    let mut dry = 0;
    for gas in GasModel::ALL {
        for (alpha, pi_f) in FANS {
            let s = design(gas, 950.0, alpha, pi_f, false);
            let (d, u) = (charged(&s, &film()).unwrap(), uncooled(&s));
            assert_eq!(d.path, Path::Uncooled);
            let (a, b) = (&d.result, &u);
            assert!(a.core.v9 == b.core.v9 && a.core.t9 == b.core.t9 && a.core_thrust == b.core_thrust && a.fan_thrust == b.fan_thrust);
            assert!(a.core.performance.specific_thrust == b.core.performance.specific_thrust && a.core.performance.tsfc == b.core.performance.tsfc);
            assert_eq!(a.core.stations.len(), b.core.stations.len());
            for ((la, x), (lb, y)) in a.core.stations.iter().zip(&b.core.stations) { assert!(la == lb && same(x, y), "{la}") }
            dry += 1;
        }
    }
    assert_eq!(counts(), [dry, 0, 0, 0]);
    let on = |tt4: f64, n: usize| charged(&design(GasModel::ThermallyPerfect, tt4, 0.0, 1.6, false), &Charge { stages: n, ..film() }).unwrap();
    assert_eq!(on(1050.0, 3).path, Path::VaneOnly);
    assert_eq!(on(1300.0, 2).path, Path::OneBlock);
    assert_eq!(on(1800.0, 3).path, Path::Split);
    assert_eq!(counts(), [dry, 1, 1, 1]);
}

/// Gate 9: no step where a row's air begins. The start is the lumped engine, so this also says that the split turbine
/// composes back to it. On the equilibrium gas the mixer re-balances the chemistry (D18), a warming that belongs to the gas
/// and not to the air: the same for a billionth of the air as for ten times that, and under 0.2 K.
#[test]
fn air_begins_without_a_step() {
    std::thread::scope(|sc| for gas in GasModel::ALL { sc.spawn(move || {
        for (alpha, pi_f) in [(0.0, 1.6), (6.0, 1.6)] {
            let s = design(gas, 1500.0, alpha, pi_f, false);
            let none = at_shares(&s, &film(), &[0.0; 6]);
            for r in 0..6 {
                let step = |e: f64| {
                    let mut eps = [0.0; 6];
                    eps[r] = e;
                    let d = at_shares(&s, &film(), &eps);
                    (d.station("5").tt - none.station("5").tt, rel(d.station("5").pt, none.station("5").pt))
                };
                let (dt, dp) = step(1e-9);
                let (bt, bp) = if gas == GasModel::Equilibrium { (0.2, 1e-3) } else { (1e-4, 1e-7) };
                if gas == GasModel::Equilibrium { assert!((step(1e-8).0 - dt).abs() < 1e-4, "row {r}: the step grows with the air") }
                assert!(dt.abs() < bt && dp.abs() < bp, "{gas:?} bypass {alpha} row {r}: {dt:.2e} K, {dp:.2e}");
            }
        }
    }); });
}

/// The one-shaft turbine as a check on the split one. With the fan ratio chosen so that the LP shaft does one stage's share
/// of the work, the two-shaft engine's wheels all do EQUAL work, and with nothing charged for spin-up it is the one-shaft
/// engine of part 1 but for one choice (anchor § 3.3): the page's efficiency is held as ONE number there and as two here,
/// split on the uncooled design. So with no air they agree to round-off, and the gap in pressure grows with the air.
#[test]
fn equal_wheels_make_the_one_shaft_turbine() {
    let ch = Charge { stages: 2, pre_swirl: 1.0, ..film() };
    let gap = |vane: f64| {
        let eps = [vane, 0.0, 0.0, 0.0];
        let at = |pi_f: f64| at_shares(&design(GasModel::ThermallyPerfect, 1500.0, 0.0, pi_f, false), &ch, &eps);
        let (mut lo, mut hi) = (1.1, 9.0);
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            let d = at(mid);
            if d.lp.dh_stage < d.hp.dh_stage { lo = mid } else { hi = mid }
        }
        let d = at(lo);
        let s = design(GasModel::ThermallyPerfect, 1500.0, 0.0, 1.0, false);
        let one = try_design_at_shares(&s.gas.gas(), s.pi_c, s.tt4, s.losses(), &ch, &s.flight(), s.mdot, &eps).unwrap();
        assert!(rel(d.hp.dh_stage, one.dh_stage).abs() < 1e-9 && rel(d.lp.blade_speed, one.blade_speed).abs() < 1e-9);
        assert!(rel(d.station("5").tt, one.station("5").tt).abs() < 1e-10);
        rel(d.station("5").pt, one.station("5").pt)
    };
    let (none, half, full) = (gap(0.0), gap(0.015), gap(0.03));
    println!("station 5 pressure, split against one efficiency: {none:.1e} with no air, {half:.2e} at 1.5 %, {full:.2e} at 3 %");
    assert!(none.abs() < 1e-11 && (full / half - 2.0).abs() < 0.2 && full.abs() < 2e-4);
}

/// Gate 12 and D45: every row that takes air sits AT its limit, every other inside it; every later vane's tap is an
/// HP-compressor stage with 2 % to spare; the LP compressor passes all the air.
#[test]
fn every_row_is_held_and_every_tap_is_on_the_hp_compressor() {
    let totals = std::sync::Mutex::new((0, 0, 0));
    std::thread::scope(|sc| for gas in [GasModel::Perfect, GasModel::ThermallyPerfect, GasModel::Equilibrium] { let totals = &totals; sc.spawn(move || {
        for (alpha, pi_f) in [(0.0, 1.6), (6.0, 1.6), (1.0, 3.0)] {
            for n in [2, 3, 5] {
                for tt4 in [1300.0, 1500.0, 2000.0] {
                    let d = charged(&design(gas, tt4, alpha, pi_f, false), &Charge { tol: 1e-11, stages: n, ..film() }).unwrap();
                    let c = d.compressor.as_ref().unwrap();
                    assert!(c.tt.iter().all(|t| *t > d.s25.tt) && c.pt.iter().all(|p| *p > d.s25.pt), "an LP stage is on the list");
                    assert_eq!(d.station("25").mdot, d.station("2").mdot);
                    let mut t = totals.lock().unwrap();
                    for (i, r) in d.rows.iter().enumerate() {
                        if r.share > 0.0 {
                            assert!((r.metal - r.limit).abs() < 1e-4, "{gas:?} {tt4} row {i}: {} of {}", r.metal, r.limit);
                            t.0 += 1;
                        } else { assert!(r.metal <= r.limit + 1e-4); t.1 += 1; }
                        if r.row == Row::Vane && r.stage > 1 {
                            assert!(r.coolant_pt >= (1.0 + TAP_MARGIN) * d.stages[r.stage - 1].inlet.pt);
                            if let Some(k) = r.tap { assert!(k < c.len() && r.coolant_tt < d.station("3").tt); t.2 += 1; }
                        } else { assert!(r.tap.is_none() && r.coolant_tt == d.station("3").tt); }
                    }
                }
            }
        }
    }); });
    let (held, dry, on_taps) = *totals.lock().unwrap();
    println!("rows held at their limit {held}, needing no air {dry}, tapped vanes {on_taps}");
    assert!(held > 100 && dry > 10 && on_taps > 20);
}

/// The opening design's shape: the compressor's five stages drawn as 1 + 4 (§ 3.3's hand figure), the HP stage doing most
/// of the work, D43's tolerance against one a million times finer.
#[test]
fn the_opening_design() {
    for gas in [GasModel::ThermallyPerfect, GasModel::Equilibrium] {
        let s = design(gas, 1500.0, 0.0, 1.6, false);
        let (d, fine) = (charged(&s, &film()).unwrap(), charged(&s, &Charge { tol: 1e-12, ..film() }).unwrap());
        assert_eq!(d.compressor_stages().unwrap(), (1, 4));
        assert_eq!(d.compressor.as_ref().unwrap().len(), 4);
        let hp = d.hp.dh_stage / (d.hp.dh_stage + 2.0 * d.lp.dh_stage);
        println!("{gas:?}: HP share {hp:.3}, blades {:.0} and {:.0} m/s, air {:.3} %, rows {:?}, passes {}", d.hp.blade_speed, d.lp.blade_speed,
                 100.0 * d.total_share, d.rows.iter().map(|r| (100_000.0 * r.share).round() / 1000.0).collect::<Vec<_>>(), d.passes);
        assert!((0.8..0.9).contains(&hp));
        assert!(rel(d.performance().specific_thrust, fine.performance().specific_thrust).abs() < 5e-6);
        assert!((d.total_share - fine.total_share).abs() < 6.0 * SHARE_TOL);
    }
}

/// A census of the knobs: every design either runs or is refused in words; none crashes, and every one settles. A design
/// today's page refuses is not asked.
#[test]
fn no_design_crashes() {
    let fans = [(0.0, 1.05), (0.0, 1.6), (0.0, 4.0), (0.5, 1.6), (3.0, 1.3), (3.0, 3.0), (6.0, 1.6), (6.0, 2.2), (10.0, 1.5), (15.0, 1.3)];
    let tally = std::sync::Mutex::new((0usize, 0usize, std::collections::BTreeMap::<String, usize>::new()));
    std::thread::scope(|sc| for part in 0..4 { let (tally, fans) = (&tally, &fans); sc.spawn(move || {
        let mut i = 0;
        for gas in [GasModel::Perfect, GasModel::ThermallyPerfect] { for pi_c in [3.0, 5.0, 10.0, 12.25, 20.0, 40.0] { for (alpha, pi_f) in fans {
            for standing in [false, true] { for tt4 in [1000.0, 1200.0, 1500.0, 1900.0, 2300.0] { for n in [2, 3, 6] {
                i += 1;
                if i % 4 != part { continue }
                let s = Settings { pi_c, ..design(gas, tt4, *alpha, *pi_f, standing) };
                if turbojet::sandbox::precheck(&s).is_err() { continue }
                let today = std::panic::catch_unwind(|| build_turbofan(s.gas.gas(), s.pi_c, s.tt4, s.p0, s.losses(), s.fan()).try_run(&s.flight(), s.mdot).is_ok());
                if !today.unwrap_or(false) { continue }
                let r = std::panic::catch_unwind(|| charged(&s, &Charge { stages: n, ..film() }).map(|d| d.passes))
                    .unwrap_or_else(|_| panic!("CRASH {s:?} n {n}"));
                let mut t = tally.lock().unwrap();
                match r {
                    Ok(p) => { t.0 += 1; t.1 = t.1.max(p) }
                    Err(e) => {
                        assert!(!e.0.contains("did not settle"), "{s:?} n {n}: {}", e.0);
                        *t.2.entry(e.0.chars().filter(|c| !c.is_ascii_digit()).take(70).collect()).or_default() += 1
                    }
                }
            } } }
        } } }
    }); });
    let t = tally.into_inner().unwrap();
    println!("ran {}, most passes {}, refused {:#?}", t.0, t.1, t.2);
    assert!(t.0 > 1000);
}

/// Gate 13 and D42: what two shafts cannot take, in words, before any model call.
#[test]
fn what_two_shafts_cannot_take_is_refused_in_words() {
    let says = |s: &Settings, n: usize, words: &str| match charged(s, &Charge { stages: n, ..film() }) {
        Ok(_) => panic!("ran, but should say {words:?}"),
        Err(e) => assert!(e.0.contains(words), "{:?} does not say {words:?}", e.0),
    };
    let tp = GasModel::ThermallyPerfect;
    says(&design(tp, 1500.0, 0.0, 1.6, false), 1, "one turbine stage on each shaft at least");
    says(&design(tp, 1500.0, 2.0, 1.0, false), 3, "needs a fan pressure rise");
    says(&Settings { pi_c: 3.0, ..design(tp, 1500.0, 0.0, 3.5, false) }, 3, "must stay below the whole compressor's");
}

// =====================================================================================================================
// THE PREDICTION (§ 4.2, P7) — the bars are the anchor's
// =====================================================================================================================

#[test]
fn p7_a_fan_can_flip_the_sign_at_low_temperature() {
    let change = |s: &Settings| {
        assert!(s.alpha > 0.0 || s.pi_f > 1.0, "every cell is a two-shaft design");
        let (d, u) = (charged(s, &film()).unwrap(), uncooled(s).core.performance);
        let lp_air: f64 = d.rows[2..].iter().map(|r| r.share).sum();
        let p = d.performance();
        (100.0 * rel(p.specific_thrust, u.specific_thrust), 100.0 * rel(p.tsfc, u.tsfc), d.total_share, lp_air)
    };
    let (mut hit, mut of, mut lp_rows) = (0, 0, 0);
    let mut cell = |ok: bool, what: String| { of += 1; if ok { hit += 1 } println!("P7 {} {what}", if ok { "HIT " } else { "MISS" }); };
    for gas in [GasModel::Equilibrium, GasModel::ThermallyPerfect] {
        let g = gas.key();
        // (a) the turbofan, bypass 6
        let t: Vec<(f64, f64)> = (0..=12).map(|i| 1200.0 + 50.0 * i as f64)
            .map(|tt4| { let c = change(&design(gas, tt4, 6.0, 1.6, false)); assert!(c.2 > 0.0); (tt4, c.1) }).collect();
        println!("P7 {g} turbofan TSFC change, %: {}", t.iter().map(|(a, b)| format!("{a:.0}:{b:+.2}")).collect::<Vec<_>>().join(" "));
        cell(t[0].1 > 0.0, format!("{g} (a) 1200 K above uncooled: {:+.2} %", t[0].1));
        cell(t[12].1 < 0.0, format!("{g} (a) 1800 K below uncooled: {:+.2} %", t[12].1));
        let flips: Vec<(f64, f64)> = t.windows(2).filter(|w| (w[0].1 > 0.0) != (w[1].1 > 0.0)).map(|w| (w[0].0, w[1].0)).collect();
        cell(flips.len() == 1 && flips[0].0 >= 1250.0 && flips[0].1 <= 1650.0, format!("{g} (a) one sign change, inside 1250-1650 K: {flips:?}"));
        // (b) the opening design
        let b = [1300.0, 1500.0, 1800.0].map(|tt4| (tt4, change(&design(gas, tt4, 0.0, 1.6, false))));
        cell(t[6].1.abs() < b[1].1.1.abs() && t[6].1 < 0.0 && b[1].1.1 < 0.0,
             format!("{g} (a) 1500 K: the fan saves less, {:+.2} % against {:+.2} %", t[6].1, b[1].1.1));
        for (tt4, c) in &b {
            if c.3 > 0.0 { lp_rows += 1 }
            cell(c.1 <= -0.1, format!("{g} (b) {tt4} K: thrust {:+.2} %, TSFC {:+.2} %, air {:.2} % ({:.2} % in the LP turbine)", c.0, c.1, 100.0 * c.2, 100.0 * c.3));
        }
        cell((-13.0..=-2.1).contains(&b[1].1.0), format!("{g} (b) 1500 K thrust {:+.2} %", b[1].1.0));
        let s = design(gas, 1500.0, 0.0, 1.0, false);
        let one = try_charged_design(&s.gas.gas(), s.pi_c, s.tt4, s.losses(), &film(), &s.flight(), s.mdot).unwrap().total_share;
        cell(b[1].1.2 < one, format!("{g} (b) air {:.2} % on two shafts, {:.2} % on one", 100.0 * b[1].1.2, 100.0 * one));
    }
    println!("P7: {hit} of {of}; opening-design cells with air in the LP turbine: {lp_rows} of 6");
    assert_eq!((hit, of), (18, 18), "the first run's score moved");
    assert!(lp_rows >= 1, "VACUOUS: no LP row takes air");
}
