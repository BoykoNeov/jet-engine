//! RUNG 112 — THE COOLING AIR CHARGED, part 4: two shafts and the turbofan FLOWN and slammed (`src/charged_two_fly.rs`).
//! Anchor: `docs/plans/rung112-anchor-cooling-charged.md` § 3.5's gates on two shafts (§ 4.1: 6–9, 11–13); measured in § 11.

use turbojet::charged_cooling::{Charge, TAP_MARGIN};
use turbojet::charged_fly::{Air, Throttle, AT_SWITCH};
use turbojet::charged_two_fly::{TwoChargedEngine, TwoFlown, NO_EQUILIBRIUM_FUEL, NO_FAN_SLAM};
use turbojet::components::choked_mfp;
use turbojet::engine::FlightCondition;
use turbojet::hp_vane::HpVane;
use turbojet::sandbox::{FlySettings, GasModel, Settings};
use turbojet::sandbox_transient::DS;

fn fly(gas: GasModel, d: Settings) -> FlySettings {
    FlySettings { design: Settings { gas, ..d }, gas, tt4: d.tt4, t0: d.t0, p0: d.p0, m0: d.m0, ..FlySettings::defaults() }
}
fn opening(alpha: f64, tt4: f64) -> Settings { Settings { alpha, tt4, ..Settings::defaults() } }
fn engine(gas: GasModel, d: Settings, ch: Charge, air: Air) -> TwoChargedEngine {
    let f = fly(gas, d);
    let s = f.capture();
    TwoChargedEngine::try_new(&GasModel::Equilibrium.gas(), &s.gas.gas(), s.pi_c, s.tt4, s.losses(), s.fan(), &ch, air, &s.flight(),
                              s.mdot, f.fan_map.map().with_phi_surge(f.phi_surge_fan), f.map.map().with_phi_surge(f.phi_surge))
        .unwrap_or_else(|e| panic!("{}", e.0))
}
fn cruise() -> FlightCondition { Settings::defaults().flight() }
fn standing() -> FlightCondition { FlightCondition::new(288.15, 101_325.0, 0.0) }
fn rel(a: f64, b: f64) -> f64 { a / b - 1.0 }
fn thrust(p: &TwoFlown) -> f64 { p.point.performance.specific_thrust }
fn nu(p: &TwoFlown) -> [f64; 2] { [p.point.n_hp_map, p.point.n_fan_map] }

/// Gate 7 (D38): at its design flight and throttle the engine returns to the cooled design it was sized as — every gas, a
/// turbojet and two turbofans, both air modes, cruise and standing.
#[test]
fn the_engine_returns_to_its_cooled_design() {
    let mut unchoked = 0;
    for gas in GasModel::ALL {
        for alpha in [0.0, 2.0, 6.0] {
            for still in [false, true] {
                if gas == GasModel::Equilibrium && still { continue }
                let mut d = opening(alpha, 1500.0);
                if still { (d.t0, d.p0, d.m0, d.p_exit) = (288.15, 101_325.0, 0.0, 101_325.0) }
                for air in [Air::ReSet, Air::Fixed] {
                    let e = engine(gas, d, Charge::default(), air);
                    let (x, q) = (e.try_steady(&d.flight(), 1500.0).unwrap(), &e.design);
                    assert!(q.total_share > 0.04);
                    unchoked += usize::from(x.point.core_exit.m9 < 0.999);
                    let off = [nu(&x)[0] - 1.0, nu(&x)[1] - 1.0, rel(x.point.pi_f, d.pi_f), rel(x.point.pi_f * x.point.pi_hpc, d.pi_c),
                               rel(x.point.mdot_core, d.mdot), rel(thrust(&x), q.performance.specific_thrust),
                               rel(x.point.performance.tsfc, q.performance.tsfc), x.point.alpha - alpha];
                    let air_off = x.shares().iter().zip(&q.rows).map(|(a, b)| (a - b.share).abs()).fold(0.0, f64::max);
                    assert!(off.iter().all(|o| o.abs() < 3e-5) && air_off < 3e-6, "{gas:?} {alpha} {still} {air:?}: {off:?} {air_off:.1e}");
                    if air == Air::Fixed { assert!(off.iter().all(|o| o.abs() < 1e-8), "{gas:?} {alpha} {still}: {off:?}") }
                }
            }
        }
    }
    assert!(unchoked >= 2, "no design left its core nozzle unchoked: {unchoked}");
}

/// Two INDEPENDENT routes to one steady point. The steady loop finds the compressors from the shafts; the slam's closure (rung
/// 40's) runs both charts forward at given speeds and never reads a shaft. Handed the steady point's speeds it must find
/// both shafts balanced, and the same air and thrust. Choked and unchoked, both air modes, both ways of driving it.
#[test]
fn the_slams_closure_balances_both_shafts_at_the_steady_point() {
    let mut unchoked = 0;
    for (gas, tt4s) in [(GasModel::Perfect, &[750.0, 850.0, 1000.0, 1200.0, 1500.0, 1700.0][..]), (GasModel::ThermallyPerfect, &[750.0, 850.0, 1200.0, 1700.0]),
                        (GasModel::Reacting, &[1200.0, 1700.0]), (GasModel::Equilibrium, &[1200.0])] {
        for air in [Air::ReSet, Air::Fixed] {
            let e = engine(gas, opening(0.0, 1500.0), Charge { tol: 1e-9, ..Charge::default() }, air);
            for fl in [cruise(), standing()] {
                for &t in tt4s {
                    let x = e.try_steady(&fl, t).unwrap();
                    unchoked += usize::from(x.point.core_exit.m9 < 0.999);
                    let fuel = x.point.performance.tsfc * thrust(&x) * x.point.mdot_core;
                    for thr in [Throttle::Temperature(t), Throttle::Fuel(fuel)] {
                        if gas == GasModel::Equilibrium && thr == Throttle::Fuel(fuel) {
                            let why = e.try_instant_from(&fl, nu(&x), thr, &x.valves(), &x.shares()).unwrap_err().0;
                            assert_eq!(why, NO_EQUILIBRIUM_FUEL);
                            continue;
                        }
                        let i = e.try_instant_from(&fl, nu(&x), thr, &x.valves(), &x.shares()).unwrap();
                        let off = [i.rate[0], i.rate[1], rel(i.mdot, x.point.mdot_core), rel(i.sp_thrust, thrust(&x)), rel(i.tt4, t),
                                   rel(i.pi[0], x.point.pi_hpc), rel(i.pi[1], x.point.pi_f)];
                        assert!(off.iter().all(|o| o.abs() < 3e-7), "{gas:?} {air:?} {t} {thr:?}: {off:?}");
                    }
                }
            }
        }
    }
    assert!(unchoked >= 8, "the nozzle never unchoked: {unchoked}");
}

/// The turbofan has no slam to check it against, so its books are done again here from the outputs: three fixed throats and
/// the fan's, and both shafts, on the perfect gas.
#[test]
fn a_flown_turbofans_throats_and_shafts_close() {
    for air in [Air::ReSet, Air::Fixed] {
        for alpha in [2.0, 6.0] {
            let e = engine(GasModel::Perfect, opening(alpha, 1500.0), Charge { tol: 1e-9, taps: false, ..Charge::default() }, air);
            let (d, g) = (&e.design, e.ft.core().unwrap().gas());
            let w = |s: &turbojet::gas::FlowState| s.mdot * s.tt.sqrt() / s.pt;
            let nozzle = |s: &turbojet::gas::FlowState, p9: f64, t9: f64, v9: f64| s.mdot / (p9 / t9 * v9);
            for (fl, tt4) in [(cruise(), 1100.0), (cruise(), 1700.0), (standing(), 1300.0)] {
                let x = e.try_steady(&fl, tt4).unwrap();
                let p = &x.point;
                // Vane 1 choked on the burner's gas; the LP turbine's flow on rung 104's ellipse; the nozzle on everything.
                assert!(rel(w(p.station("4")) / choked_mfp(g, tt4, x.burner_far), w(d.station("4")) / choked_mfp(g, 1500.0, d.station("4").far)).abs() < 1e-8);
                let ellipse = |s45: &turbojet::gas::FlowState, s5: &turbojet::gas::FlowState| w(s45) / (1.0 - (s5.pt / s45.pt).powi(2)).sqrt();
                assert!(rel(ellipse(p.station("45"), p.station("5")), ellipse(d.station("45"), d.station("5"))).abs() < 1e-8);
                let c = &p.core_exit;
                assert!(rel(nozzle(p.station("5"), c.p9, c.t9, c.v9), nozzle(d.station("5"), d.p9, d.t9, d.v9)).abs() < 1e-8);
                // Each shaft: its rotors, less its blades' spin-up (k = 1/2), through the bearings, is its compressor's work.
                let m = p.mdot_core;
                let rotor = |j: usize| x.stages[j].after_vane.mdot / m * x.dh_stage[usize::from(j > 0)];
                let spin = |j: usize| 0.5 * (d.blade_speed[usize::from(j > 0)] * nu(&x)[usize::from(j > 0)]).powi(2) * x.shares()[2 * j + 1];
                let core = e.ft.core().unwrap();
                let (h2, h25, h3) = (g.h_c(p.station("2").tt), g.h_c(p.station("25").tt), g.h_c(p.station("3").tt));
                let fan = p.alpha * (g.h_c(p.fan.as_ref().unwrap().s13.tt) - h2);
                assert!(rel(core.eta_m * (rotor(0) - spin(0)), h3 - h25).abs() < 1e-8);
                let lp: f64 = (1..3).map(|j| rotor(j) - spin(j)).sum();
                assert!(rel(core.fan.unwrap().bypass.eta_m_lp * lp, h25 - h2 + fan).abs() < 1e-8);
            }
        }
    }
}

/// Newton on the pair of stage works lands where the nested search does.
#[test]
fn newton_finds_the_nested_searchs_root() {
    for alpha in [0.0, 6.0] {
        let e = engine(GasModel::Perfect, opening(alpha, 1500.0), Charge { tol: 1e-9, ..Charge::default() }, Air::ReSet);
        for fl in [cruise(), standing()] {
            for tt4 in [1000.0, 1300.0, 1600.0] {
                let a = e.try_steady(&fl, tt4).unwrap();
                e.nested.set(true);
                let b = e.try_steady(&fl, tt4).unwrap();
                e.nested.set(false);
                assert!(rel(thrust(&a), thrust(&b)).abs() < 1e-8 && (a.total_share - b.total_share).abs() < 3e-9, "{alpha} {tt4}");
            }
        }
    }
}

/// Gates 6 and 8: a design that needs no air flies and slams as today's page does, bit for bit; and a cooled design's own
/// cold point is its uncooled engine's.
#[test]
fn no_air_is_todays_engine() {
    use turbojet::sandbox_transient::{SlamSettings, ThrottleMode};
    for gas in [GasModel::Perfect, GasModel::Reacting] {
        for alpha in [0.0, 1.0] {
            let d = opening(alpha, 950.0);
            let e = engine(gas, d, Charge::default(), Air::ReSet);
            assert_eq!(e.design.total_share, 0.0);
            let f = fly(gas, d);
            let today = turbojet::sandbox_two_shaft::build(&f).unwrap().ft;
            for tt4 in [850.0, 950.0] {
                let (a, b) = (e.try_steady(&cruise(), tt4).unwrap(), today.try_match(&cruise(), tt4).unwrap());
                assert_eq!(a.point.thrust.to_bits(), b.thrust.to_bits());
                assert_eq!(a.point.performance.tsfc.to_bits(), b.performance.tsfc.to_bits());
            }
            if alpha > 0.0 { continue }
            for mode in [ThrottleMode::Temperature, ThrottleMode::Fuel] {
                let s = SlamSettings { fly: f, from: 850.0, to: 950.0, mode, ramp: 0.2, settle: 0.8, ..SlamSettings::defaults() };
                let sv = turbojet::sandbox_two_slam::TwoSlamSolver::new(&s).unwrap();
                let old = sv.march();
                let ramp = |lo: f64, hi: f64, s: f64| if s <= 0.0 { lo } else if s >= 0.2 { hi } else { lo + (hi - lo) * (s / 0.2) };
                let mut start = e.try_steady(&cruise(), 850.0).unwrap();
                (start.point.n_hp_map, start.point.n_fan_map) = (sv.start.nu_hp, sv.start.nu_lp);
                let new = e.slam(&cruise(), |s| match mode {
                    ThrottleMode::Temperature => Throttle::Temperature(ramp(850.0, 950.0, s)),
                    ThrottleMode::Fuel => Throttle::Fuel(ramp(sv.start.fuel, sv.end.fuel, s)),
                }, &start, 1.0, DS);
                assert!(new.stop.is_none() && new.points.len() == old.len());
                for ((_, a), (_, b)) in new.points.iter().zip(&old) {
                    assert_eq!([a.nu[0], a.nu[1], a.sp_thrust * a.mdot, a.tt4].map(f64::to_bits), [b.nu_hp, b.nu_lp, b.thrust, b.tt4].map(f64::to_bits));
                }
            }
        }
    }
    let e = engine(GasModel::Perfect, opening(3.0, 1500.0), Charge::default(), Air::ReSet);
    let (a, b) = (e.try_steady(&cruise(), 900.0).unwrap(), e.ft.try_match(&cruise(), 900.0).unwrap());
    assert!(a.total_share == 0.0 && a.point.thrust.to_bits() == b.thrust.to_bits());
}

/// Gate 9: where the first row starts to need air nothing jumps.
#[test]
fn nothing_jumps_where_the_first_row_starts_to_need_air() {
    let e = engine(GasModel::Perfect, opening(6.0, 1500.0), Charge { tol: 1e-10, ..Charge::default() }, Air::ReSet);
    let (mut lo, mut hi) = (900.0, 1100.0);
    while hi - lo > 1e-5 {
        let m = 0.5 * (lo + hi);
        if e.try_steady(&cruise(), m).unwrap().total_share == 0.0 { lo = m } else { hi = m }
    }
    let (a, b) = (e.try_steady(&cruise(), lo).unwrap(), e.try_steady(&cruise(), hi).unwrap());
    assert!(b.total_share > 0.0 && b.total_share < 1e-6 && rel(thrust(&b), thrust(&a)).abs() < 1e-6, "{:.2e}", rel(thrust(&b), thrust(&a)));
}

/// Gate 11: an instant does not depend on where its shares started.
#[test]
fn an_instant_does_not_depend_on_its_start() {
    let e = engine(GasModel::Perfect, opening(0.0, 1500.0), Charge::default(), Air::ReSet);
    for nu in [[1.0, 1.0], [0.9, 0.95], [1.05, 0.9]] {
        let at = |g: f64| e.try_instant_from(&cruise(), nu, Throttle::Temperature(1600.0), &[false; 6], &[g; 6]).unwrap();
        let (a, b) = (at(0.0), at(0.03));
        assert!((a.total_share - b.total_share).abs() < 1.2e-5 && rel(a.sp_thrust, b.sp_thrust).abs() < 2e-5);
    }
}

/// A cooled slam: it lands on its steady end; re-set air follows the overshoot and holds the metal, fixed air does not.
#[test]
fn a_cooled_slam_lands_on_its_steady_end() {
    let (from, to) = (1100.0, 1500.0);
    let mut peaks = Vec::new();
    for air in [Air::ReSet, Air::Fixed] {
        let e = engine(GasModel::Perfect, opening(0.0, 1500.0), Charge::default(), air);
        let (a, b) = (e.try_steady(&cruise(), from).unwrap(), e.try_steady(&cruise(), to).unwrap());
        let fuel = |p: &TwoFlown| p.point.performance.tsfc * thrust(p) * p.point.mdot_core;
        let run = e.slam(&cruise(), |s| Throttle::Fuel(fuel(&a) + (fuel(&b) - fuel(&a)) * (s / 0.2f64).min(1.0)), &a, 8.0, DS);
        assert!(run.stop.is_none());
        let last = &run.points.last().unwrap().1;
        assert!(rel(last.sp_thrust, thrust(&b)).abs() < 1e-3 && (last.nu[1] - nu(&b)[1]).abs() < 1e-3);
        let hot = |i: &turbojet::charged_two_fly::TwoInstant| i.rows.iter().map(|r| r.metal - r.limit).fold(f64::MIN, f64::max);
        let over = run.points.iter().map(|p| hot(&p.1)).fold(f64::MIN, f64::max);
        let peak = run.points.iter().map(|p| p.1.tt4).fold(0.0, f64::max);
        println!("{air:?}: peak {peak:.0} K, metal over its limit by {over:.0} K, most air {:.2} %",
                 100.0 * run.points.iter().map(|p| p.1.total_share).fold(0.0, f64::max));
        assert!(peak > to + 100.0 && if air == Air::ReSet { over < 0.1 } else { over > 50.0 });
        peaks.push(peak);
    }
    assert!(peaks[0] < peaks[1], "the extra air dilutes the overshoot's gas: {peaks:?}");
}

/// D35/D37 on two shafts: the opening design's valve — a zone with no steady balance, tap air below it, exit air above it.
#[test]
fn the_opening_designs_valve() {
    let f = FlySettings::defaults();
    let e = engine(f.gas, f.design, Charge::default(), Air::ReSet);
    let (a, z, b) = (e.try_steady(&cruise(), 1735.0).unwrap(), e.try_steady(&cruise(), 1740.0), e.try_steady(&cruise(), 1747.0).unwrap());
    let on = |p: &TwoFlown| p.valves().iter().filter(|v| **v).count();
    assert!(on(&a) == 0 && on(&b) == 1 && z.unwrap_err().0.starts_with(AT_SWITCH));
    assert!(a.rows.iter().all(|r| r.share == 0.0 || r.margin.is_none_or(|m| m >= TAP_MARGIN)));
    assert!(b.total_share > a.total_share && nu(&b)[0] < nu(&a)[0]);
}

/// Gate 13: the refusals, in words.
#[test]
fn refusals() {
    let fan = engine(GasModel::Perfect, opening(6.0, 1500.0), Charge::default(), Air::ReSet);
    let why = |e: &TwoChargedEngine, fl: FlightCondition, t: f64| e.try_steady(&fl, t).unwrap_err().0;
    let x = fan.try_steady(&cruise(), 1500.0).unwrap();
    assert_eq!(fan.try_instant_from(&cruise(), nu(&x), Throttle::Temperature(1500.0), &x.valves(), &x.shares()).unwrap_err().0, NO_FAN_SLAM);
    fan.ft.core().unwrap().set_hp_vane(HpVane::law());
    assert!(why(&fan, cruise(), 1500.0).contains("vanes choked only"));
    let jet = engine(GasModel::Perfect, opening(0.0, 1500.0), Charge::default(), Air::ReSet);
    // Past the correlation's caps, in the air's own words.
    let w = (26..45).find_map(|t| jet.try_steady(&cruise(), 100.0 * t as f64).err()).expect("no throttle too hot to cool").0;
    assert!(w.starts_with("rung-112") && w.contains("air"), "{w}");
    println!("{w}");
    // Too much air taken, always: standing still at a low throttle this turbofan cannot keep itself running (the fold, § 11).
    let hot = engine(GasModel::Perfect, opening(6.0, 1800.0), Charge { stages: 2, pre_swirl: 0.0, ..Charge::default() }, Air::Fixed);
    assert!(hot.try_steady(&standing(), 1050.0).is_ok());
    assert!(why(&hot, standing(), 1000.0).contains("cannot keep itself running"));
}
