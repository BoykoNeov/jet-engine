//! RUNG 112 — THE COOLING AIR CHARGED, part 4: two shafts and the turbofan FLOWN (`src/flown_two_cooling.rs`).
//! Anchor: `docs/plans/rung112-anchor-cooling-charged.md` § 3.5's gates on two shafts (§ 4.1: 6–9, 13); measured in § 13.

use turbojet::charged_cooling::{Charge, TAP_MARGIN};
use turbojet::components::choked_mfp;
use turbojet::engine::FlightCondition;
use turbojet::flown_cooling::{Hardware, Shares};
use turbojet::flown_two_cooling::{FlownTwoCooling, TwoCooledPoint};
use turbojet::gas::FlowState;
use turbojet::hp_vane::HpVane;
use turbojet::sandbox::{FlySettings, GasModel, Settings};

fn fly(gas: GasModel, d: Settings) -> FlySettings {
    FlySettings { design: Settings { gas, ..d }, gas, tt4: d.tt4, t0: d.t0, p0: d.p0, m0: d.m0, ..FlySettings::defaults() }
}
fn opening(alpha: f64, tt4: f64) -> Settings { Settings { alpha, tt4, ..Settings::defaults() } }
fn engine_on(gas: GasModel, d: Settings, ch: Charge, air: Shares, law: HpVane) -> FlownTwoCooling {
    let f = fly(gas, d);
    let s = f.capture();
    let hw = Hardware { pi_c: s.pi_c, tt4: s.tt4, losses: s.losses(), flight: s.flight(), mdot: s.mdot };
    FlownTwoCooling::try_new(&GasModel::Equilibrium.gas(), &s.gas.gas(), hw, s.fan(), f.fan_map.map().with_phi_surge(f.phi_surge_fan),
                             f.map.map().with_phi_surge(f.phi_surge), law, ch, air).unwrap_or_else(|e| panic!("{}", e.0))
}
fn engine(gas: GasModel, d: Settings, ch: Charge, air: Shares) -> FlownTwoCooling { engine_on(gas, d, ch, air, HpVane::Pin) }
fn tight() -> Charge { Charge { tol: 1e-9, ..Charge::default() } }
fn cruise() -> FlightCondition { Settings::defaults().flight() }
fn standing() -> FlightCondition { FlightCondition::new(288.15, 101_325.0, 0.0) }
fn rel(a: f64, b: f64) -> f64 { a / b - 1.0 }
fn nu(p: &TwoCooledPoint) -> [f64; 2] { [p.point.n_hp_map, p.point.n_fan_map] }

/// How far the flown engine is from the cooled design it was sized as, over everything it reports.
fn return_gap(e: &FlownTwoCooling, d: &Settings) -> (f64, f64, TwoCooledPoint) {
    let (x, q) = (e.try_point(&d.flight(), d.tt4).unwrap_or_else(|e| panic!("{}", e.0)), &e.design);
    let (p, r) = (&x.point, &q.result.core.performance);
    let off = [nu(&x)[0] - 1.0, nu(&x)[1] - 1.0, rel(p.pi_f, d.pi_f), rel(p.pi_f * p.pi_hpc, d.pi_c), rel(p.mdot_core, d.mdot),
               rel(p.performance.specific_thrust, r.specific_thrust), rel(p.performance.tsfc, r.tsfc), p.alpha - d.alpha];
    let air = x.shares().iter().zip(&q.rows).map(|(a, b)| (a - b.share).abs()).fold(0.0, f64::max);
    (off.iter().fold(0.0, |a, o| o.abs().max(a)), air, x)
}

/// Gate 7 (D38): at its design flight and throttle the engine returns to the cooled design it was sized as: every gas, a
/// turbojet and two turbofans, both air settings, cruise and standing.
#[test]
fn the_engine_returns_to_its_cooled_design() {
    let mut unchoked = 0;
    for gas in GasModel::ALL {
        for alpha in [0.0, 2.0, 6.0] {
            for still in [false, true] {
                if gas == GasModel::Equilibrium && still { continue }
                let mut d = opening(alpha, 1500.0);
                if still { (d.t0, d.p0, d.m0, d.p_exit) = (288.15, 101_325.0, 0.0, 101_325.0) }
                for air in [Shares::ReSet, Shares::Fixed] {
                    let e = engine(gas, d, Charge::default(), air);
                    let (off, share, x) = return_gap(&e, &d);
                    assert!(e.design.total_share > 0.04);
                    unchoked += usize::from(x.point.core_exit.m9 < 0.999);
                    assert!(off < if air == Shares::Fixed { 1e-8 } else { 3e-5 } && share < 3e-6, "{gas:?} {alpha} {still} {air:?}: {off:.1e} {share:.1e}");
                }
            }
        }
    }
    assert!(unchoked >= 2, "no design left its core nozzle unchoked: {unchoked}");
}

/// D39: rung 105's vane law sees the burner's gas and the HP turbine's expansion, so it works on the cooled engine too: the
/// design comes back, and off it the law moves the answer only a little (rung 105's verdict), but does move it.
#[test]
fn the_hp_vane_law_flies_cooled() {
    let d = opening(0.0, 1500.0);
    for air in [Shares::ReSet, Shares::Fixed] {
        let (law, pin) = (engine_on(GasModel::Perfect, d, tight(), air, HpVane::law()), engine(GasModel::Perfect, d, tight(), air));
        assert!(return_gap(&law, &d).0 < 1e-7);
        for (fl, t) in [(cruise(), 1650.0), (standing(), 850.0)] {
            let (a, b) = (law.try_point(&fl, t).unwrap(), pin.try_point(&fl, t).unwrap());
            let by = rel(a.point.thrust, b.point.thrust).abs();
            println!("{air:?} {t}: the vane law moves the thrust by {:.4} %", 100.0 * by);
            assert!(by > 1e-9 && by < 0.02, "{by:.2e}");
            books_close(&law, &a, HpVane::law());
        }
    }
}

/// The books done again from the outputs alone, on the perfect gas: vane 1 (when pinned) on the burner's gas, the LP turbine
/// on rung 104's ellipse, the nozzle on everything, and both shafts with the tapped air leaving early.
fn books_close(e: &FlownTwoCooling, x: &TwoCooledPoint, law: HpVane) {
    let (d, core, p) = (&e.design, &e.ft.map_core().unwrap().base, &x.point);
    let g = core.gas();
    let w = |s: &FlowState| s.mdot * s.tt.sqrt() / s.pt;
    let (s4, d4) = (p.station("4"), d.station("4"));
    if law == HpVane::Pin {
        assert!(rel(w(s4) / choked_mfp(g, s4.tt, s4.far), w(d4) / choked_mfp(g, d4.tt, d4.far)).abs() < 1e-8);
    }
    let ellipse = |a: &FlowState, b: &FlowState| w(a) / (1.0 - (b.pt / a.pt).powi(2)).sqrt();
    assert!(rel(ellipse(p.station("45"), p.station("5")), ellipse(d.station("45"), d.station("5"))).abs() < 1e-8);
    let nozzle = |s: &FlowState, p9: f64, t9: f64, v9: f64| s.mdot / (p9 / t9 * v9);
    let (c, k) = (&p.core_exit, &d.result.core);
    assert!(rel(nozzle(p.station("5"), c.p9, c.t9, c.v9), nozzle(d.station("5"), k.p9, k.t9, k.v9)).abs() < 1e-8);
    // Each shaft: its rotors, less its blades' spin-up, through the bearings, is its compressor's work.
    let speed = [d.hp.blade_speed, d.lp.blade_speed];
    let made = |j: usize| {
        let i = usize::from(j > 0);
        x.stages[j].after_vane.mdot / p.mdot_core * x.dh_stage[i]
            - (1.0 - e.charge.pre_swirl) * (speed[i] * nu(x)[i]).powi(2) * x.shares()[2 * j + 1]
    };
    let h = |s: &str| g.h_c(p.station(s).tt);
    let early: f64 = x.rows.iter().filter(|r| r.tap.is_some()).map(|r| r.share * (h("3") - g.h_c(r.coolant_tt))).sum();
    assert!(rel(core.eta_m * made(0), h("3") - h("25") - early).abs() < 1e-8);
    let (eta_l, blown) = match (&core.fan, &p.fan) {
        (Some(f), Some(o)) => (f.bypass.eta_m_lp, p.alpha * (g.h_c(o.s13.tt) - h("2"))),
        _ => (core.eta_m, 0.0),
    };
    let lp: f64 = (1..x.stages.len()).map(made).sum();
    assert!(rel(eta_l * lp, h("25") - h("2") + blown).abs() < 1e-8);
}

#[test]
fn the_throats_and_both_shafts_close() {
    let (mut unchoked, mut tapped) = (0, 0);
    for air in [Shares::ReSet, Shares::Fixed] {
        for alpha in [0.0, 2.0, 6.0] {
            let e = engine(GasModel::Perfect, opening(alpha, 1500.0), tight(), air);
            for (fl, tt4) in [(cruise(), 1100.0), (cruise(), 1700.0), (standing(), 1050.0), (standing(), 1300.0)] {
                let x = e.try_point(&fl, tt4).unwrap();
                assert!(x.total_share() > 0.0);
                unchoked += usize::from(x.point.core_exit.m9 < 0.999);
                tapped += usize::from(x.rows.iter().any(|r| r.tap.is_some() && r.share > 0.0));
                books_close(&e, &x, HpVane::Pin);
            }
        }
    }
    assert!(unchoked >= 4 && tapped >= 8, "{unchoked} unchoked, {tapped} tapped");
}

/// Newton on the pair of stage works lands where the nested search does.
#[test]
fn newton_finds_the_nested_searchs_root() {
    for alpha in [0.0, 6.0] {
        let e = engine(GasModel::Perfect, opening(alpha, 1500.0), tight(), Shares::ReSet);
        for fl in [cruise(), standing()] {
            for tt4 in [1050.0, 1300.0, 1600.0] {
                e.nested.set(false);
                let a = e.try_point(&fl, tt4).unwrap();
                e.nested.set(true);
                let b = e.try_point(&fl, tt4).unwrap();
                assert!(rel(a.point.thrust, b.point.thrust).abs() < 1e-8 && (a.total_share() - b.total_share()).abs() < 3e-9, "{alpha} {tt4}");
            }
        }
    }
}

/// Gates 6 and 8: a design that needs no air flies as today's page does, bit for bit; and a cooled design's own cold point
/// is its uncooled engine's.
#[test]
fn no_air_is_todays_engine() {
    for gas in [GasModel::Perfect, GasModel::ThermallyPerfect, GasModel::Reacting] {
        for alpha in [0.0, 1.0] {
            let d = opening(alpha, 950.0);
            let today = turbojet::sandbox_two_shaft::build(&fly(gas, d)).unwrap().ft;
            for air in [Shares::ReSet, Shares::Fixed] {
                let e = engine(gas, d, Charge::default(), air);
                assert_eq!(e.design.total_share, 0.0);
                for tt4 in [850.0, 950.0] {
                    let (a, b) = (e.try_point(&cruise(), tt4).unwrap(), today.try_match(&cruise(), tt4).unwrap());
                    assert!(a.gas.is_none());
                    let bits = |p: &turbojet::flown_turbofan::FlownPoint| [p.thrust, p.performance.tsfc, p.n_hp_map, p.n_fan_map, p.mdot_core, p.alpha].map(f64::to_bits);
                    assert_eq!(bits(&a.point), bits(&b));
                }
            }
        }
    }
    let e = engine(GasModel::Perfect, opening(3.0, 1500.0), Charge::default(), Shares::ReSet);
    let (a, b) = (e.try_point(&cruise(), 900.0).unwrap(), e.ft.try_match(&cruise(), 900.0).unwrap());
    assert!(a.total_share() == 0.0 && a.point.thrust.to_bits() == b.thrust.to_bits());
}

/// Gate 9: where the first row starts to need air nothing jumps.
#[test]
fn nothing_jumps_where_the_first_row_starts_to_need_air() {
    for alpha in [0.0, 6.0] {
        let e = engine(GasModel::Perfect, opening(alpha, 1500.0), Charge { tol: 1e-10, ..Charge::default() }, Shares::ReSet);
        let (mut lo, mut hi) = (900.0, 1100.0);
        while hi - lo > 1e-5 {
            let m = 0.5 * (lo + hi);
            if e.try_point(&cruise(), m).unwrap().total_share() == 0.0 { lo = m } else { hi = m }
        }
        let (a, b) = (e.try_point(&cruise(), lo).unwrap(), e.try_point(&cruise(), hi).unwrap());
        let jump = rel(b.point.thrust, a.point.thrust).abs();
        assert!(b.total_share() > 0.0 && b.total_share() < 1e-6 && jump < 1e-6, "{jump:.2e}");
    }
}

/// D35/D37 on two shafts: the opening design's valve: a zone with no steady balance, tap air below it, exit air above it.
#[test]
fn the_opening_designs_valve() {
    let f = FlySettings::defaults();
    let e = engine(f.gas, f.design, Charge::default(), Shares::ReSet);
    let (a, z, b) = (e.try_point(&cruise(), 1735.0).unwrap(), e.try_point(&cruise(), 1740.0), e.try_point(&cruise(), 1747.0).unwrap());
    let on = |p: &TwoCooledPoint| p.open.iter().filter(|v| **v).count();
    assert!(on(&a) == 0 && on(&b) == 1 && z.unwrap_err().0.contains("sits at its switch point"));
    assert!(a.rows.iter().zip(&a.margin).all(|(r, m)| r.share == 0.0 || m.is_none_or(|m| m >= TAP_MARGIN)));
    assert!(b.total_share() > a.total_share() && nu(&b)[0] < nu(&a)[0]);
}

/// Gate 13: the refusals, in words: past the correlation's caps, and past the end of the running line.
#[test]
fn refusals() {
    let jet = engine(GasModel::Perfect, opening(0.0, 1500.0), Charge::default(), Shares::ReSet);
    let w = (26..45).find_map(|t| jet.try_point(&cruise(), 100.0 * t as f64).err()).expect("no throttle too hot to cool").0;
    assert!(w.starts_with("rung-112") && w.contains("air"), "{w}");
    // Too much air taken, always: standing still at a low throttle this turbofan cannot keep itself running.
    let hot = engine(GasModel::Perfect, opening(6.0, 1800.0), Charge { stages: 2, pre_swirl: 0.0, ..Charge::default() }, Shares::Fixed);
    assert!(hot.try_point(&standing(), 1050.0).is_ok());
    let w = hot.try_point(&standing(), 1000.0).unwrap_err().0;
    assert!(w.contains("cannot keep itself running"), "{w}");
}
