//! RUNG 112, part 6 — the cooled TWO-SHAFT engine's throttle slam (`flown_two_cooling::slam`; anchor § 15). Bypass 0.

use turbojet::charged_cooling::{Charge, TAP_MARGIN};
use turbojet::engine::FlightCondition;
use turbojet::flown_cooling::{Hardware, Shares, Throttle, VALVE_CLOSE};
use turbojet::flown_two_cooling::{FlownTwoCooling, TwoCooledInstant, TwoCooledPoint, NO_EQUILIBRIUM_SLAM, NO_FAN_SLAM};
use turbojet::hp_vane::HpVane;
use turbojet::sandbox::{FlySettings, GasModel, Settings};
use turbojet::sandbox_transient::{SlamSettings, ThrottleMode, DS};
use turbojet::sandbox_two_slam::TwoSlamSolver;

fn fly(gas: GasModel, d: Settings) -> FlySettings {
    FlySettings { gas, design: Settings { gas, ..d }, ..FlySettings::defaults() }
}
fn opening(alpha: f64, tt4: f64) -> Settings { Settings { alpha, tt4, ..Settings::defaults() } }
fn engine_on(gas: GasModel, d: Settings, ch: Charge, air: Shares, law: HpVane) -> FlownTwoCooling {
    let s = fly(gas, d);
    let c = s.capture();
    let hw = Hardware { pi_c: c.pi_c, tt4: c.tt4, losses: c.losses(), flight: c.flight(), mdot: c.mdot };
    FlownTwoCooling::try_new(&c.gas.gas(), &c.gas.gas(), hw, c.fan(), s.fan_map.map(), s.map.map(), law, ch, air)
        .unwrap_or_else(|e| panic!("{}", e.0))
}
fn engine(gas: GasModel, air: Shares) -> FlownTwoCooling {
    engine_on(gas, opening(0.0, 1500.0), Charge::default(), air, HpVane::Pin)
}
fn cruise() -> FlightCondition { Settings::defaults().flight() }
fn standing() -> FlightCondition { FlightCondition::new(288.15, 101_325.0, 0.0) }
fn rel(a: f64, b: f64) -> f64 { (a / b - 1.0).abs() }
fn nu(p: &TwoCooledPoint) -> [f64; 2] { [p.point.n_hp_map, p.point.n_fan_map] }
fn thrust(i: &TwoCooledInstant) -> f64 { i.sp_thrust * i.mdot }
fn fuel(p: &TwoCooledPoint) -> f64 { p.point.station("4").far * (1.0 - p.total_share()) * p.point.mdot_core }
fn ramp(a: f64, b: f64, r: f64, s: f64) -> f64 { if s <= 0.0 { a } else if s >= r { b } else { a + (b - a) * (s / r) } }

/// The slam's closure never reads a shaft balance. Put at a steady point's speeds and valves it finds both shafts balanced and
/// the steady solver's thrust, fuel and air: two routes to one state. Vane law and unchoked nozzle included.
#[test]
fn at_a_steady_points_speeds_both_shafts_stand_still() {
    for gas in [GasModel::Perfect, GasModel::ThermallyPerfect, GasModel::Reacting] {
        for (air, law) in [(Shares::ReSet, HpVane::Pin), (Shares::Fixed, HpVane::Pin), (Shares::ReSet, HpVane::law())] {
            let on = |pi_c| engine_on(gas, Settings { pi_c, ..opening(0.0, 1500.0) }, Charge { tol: 1e-9, ..Charge::default() }, air, law);
            let (e, weak) = (on(10.0), on(3.0));
            let mut unchoked = 0;
            for (e, fl, tt4) in [(&e, cruise(), 1200.0), (&e, cruise(), 1500.0), (&e, cruise(), 1650.0), (&e, standing(), 1500.0),
                                 (&weak, standing(), 1250.0), (&weak, standing(), 1400.0)] {
                let p = e.try_point(&fl, tt4).unwrap_or_else(|x| panic!("{gas:?} {air:?} {tt4}: {}", x.0));
                for thr in [Throttle::Tt4(tt4), Throttle::Fuel(fuel(&p))] {
                    let i = e.try_instant(&fl, nu(&p), thr, &p.open, &p.shares()).unwrap_or_else(|x| panic!("{gas:?} {air:?} {tt4} {thr:?}: {}", x.0));
                    let gaps = [i.rate[0].abs(), i.rate[1].abs(), rel(thrust(&i), p.point.thrust), rel(i.fuel, fuel(&p)),
                                rel(i.tt4, tt4), rel(i.pi[0], p.point.pi_hpc), rel(i.pi[1], p.point.pi_f)];
                    assert!(gaps.iter().all(|g| *g < 1e-6), "{gas:?} {air:?} {law:?} {tt4} {thr:?}: {gaps:?}");
                    assert!(i.total_share() > 0.0);
                    unchoked += !i.choked as usize;
                }
            }
            assert!(unchoked > 0, "no unchoked nozzle among the points");
        }
    }
}

/// Off balance too: metering an instant's own fuel gives back the state its temperature gave; and where the shares, or the
/// turbine search, start does not matter.
#[test]
fn an_instant_is_one_state_however_it_is_asked_for() {
    for law in [HpVane::Pin, HpVane::law()] {
        let e = engine_on(GasModel::ThermallyPerfect, opening(0.0, 1500.0), Charge { tol: 1e-9, ..Charge::default() }, Shares::ReSet, law);
        for speeds in [[1.0, 1.0], [0.9, 0.95], [1.02, 0.9]] {
            let at = |thr, g: f64| e.try_instant(&cruise(), speeds, thr, &[false; 6], &[g; 6]).unwrap_or_else(|x| panic!("{speeds:?}: {}", x.0));
            let a = at(Throttle::Tt4(1600.0), 0.0);
            assert!(a.total_share() > 0.02 && a.rate[0].abs() + a.rate[1].abs() > 1e-3);
            for b in [at(Throttle::Tt4(1600.0), 0.03), at(Throttle::Fuel(a.fuel), 0.0)] {
                assert!(rel(thrust(&a), thrust(&b)) < 1e-7 && rel(a.tt4, b.tt4) < 1e-7 && (a.total_share() - b.total_share()).abs() < 1e-7);
                assert!((a.rate[0] - b.rate[0]).abs() < 1e-7 && (a.rate[1] - b.rate[1]).abs() < 1e-7);
            }
        }
    }
}

/// THE REDUCE: a design that needs no air slams as today's two-shaft engine, bit for bit, both throttle modes, both vanes.
#[test]
fn a_slam_that_needs_no_air_is_todays() {
    for (gas, law) in [(GasModel::Perfect, HpVane::Pin), (GasModel::Reacting, HpVane::Pin), (GasModel::Perfect, HpVane::law())] {
        let e = engine_on(gas, opening(0.0, 950.0), Charge::default(), Shares::ReSet, law);
        assert_eq!(e.design.total_share, 0.0);
        for mode in ThrottleMode::ALL {
            let f = FlySettings { hp_vane: law, ..fly(gas, opening(0.0, 950.0)) };
            let sv = TwoSlamSolver::new(&SlamSettings { fly: f, from: 850.0, to: 950.0, ramp: 0.2, settle: 0.8, mode, weights: false })
                .unwrap_or_else(|x| panic!("{}", x.0));
            let old = sv.march();
            let mut start = e.try_point(&cruise(), 850.0).unwrap();
            (start.point.n_hp_map, start.point.n_fan_map) = (sv.start.nu_hp, sv.start.nu_lp);
            let new = e.slam(&cruise(), |s| match mode {
                ThrottleMode::Temperature => Throttle::Tt4(ramp(850.0, 950.0, 0.2, s)),
                ThrottleMode::Fuel => Throttle::Fuel(ramp(sv.start.fuel, sv.end.fuel, 0.2, s)),
            }, &start, 1.0, DS);
            assert!(new.stop.is_none() && new.points.len() == old.len() && old.len() == 51);
            for ((_, a), (_, b)) in new.points.iter().zip(&old) {
                assert_eq!([a.nu[0], a.nu[1], thrust(a), a.tt4, a.fuel].map(f64::to_bits),
                           [b.nu_hp, b.nu_lp, b.thrust, b.tt4, b.fuel].map(f64::to_bits));
            }
        }
    }
}

/// A slam lands on its steady end; re-set air holds the metal through the fuel overshoot, fixed air lets it past its limit.
#[test]
fn a_slam_lands_on_its_steady_end() {
    for gas in [GasModel::Perfect, GasModel::Reacting] {
        let mut peaks = Vec::new();
        for air in [Shares::ReSet, Shares::Fixed] {
            let e = engine(gas, air);
            let (a, b) = (e.try_point(&cruise(), 1100.0).unwrap(), e.try_point(&cruise(), 1500.0).unwrap());
            let run = e.slam(&cruise(), |s| Throttle::Fuel(ramp(fuel(&a), fuel(&b), 0.5, s)), &a, 8.0, DS);
            assert!(run.stop.is_none() && run.points.len() == 401);
            let last = &run.points.last().unwrap().1;
            assert!(rel(thrust(last), b.point.thrust) < 1e-3 && (last.nu[1] - nu(&b)[1]).abs() < 1e-3, "{air:?}");
            let top = |f: &dyn Fn(&TwoCooledInstant) -> f64| run.points.iter().map(|p| f(&p.1)).fold(f64::MIN, f64::max);
            let (peak, over, most) = (top(&|i| i.tt4), top(&|i| i.over_limit()), top(&|i| i.total_share()));
            println!("{gas:?} {air:?}: peak {peak:.0} K, metal {over:+.0} K past its limit, most air {:.2} %", 100.0 * most);
            assert!(peak > 1550.0 && if air == Shares::ReSet { over < 0.1 } else { over > 30.0 });
            peaks.push(peak);
            // Half the step moves the peak and the run's end by little: the numbers above are not the step's.
            let fine = e.slam(&cruise(), |s| Throttle::Fuel(ramp(fuel(&a), fuel(&b), 0.5, s)), &a, 3.0, DS / 2.0);
            let fp = fine.points.iter().map(|p| p.1.tt4).fold(f64::MIN, f64::max);
            let (x, y) = (&run.points[150].1, &fine.points[300].1);
            println!("  half step: peak {:+.1e} K, thrust at 3 {:.1e}", fp - peak, rel(thrust(x), thrust(y)));
            assert!((fp - peak).abs() < 0.05 && rel(thrust(x), thrust(y)) < 1e-6);
        }
        assert!(peaks[0] < peaks[1], "{peaks:?}");
    }
}

/// D37: the opening design's valve, taken through its switch: it moves once, and every instant obeys its rule.
#[test]
fn the_valve_is_a_state() {
    let e = engine(GasModel::ThermallyPerfect, Shares::ReSet);
    let start = e.try_point(&cruise(), 1600.0).unwrap();
    assert!(start.open.iter().all(|o| !o));
    let run = e.slam(&cruise(), |s| Throttle::Tt4(ramp(1600.0, 1850.0, 0.5, s)), &start, 2.5, DS);
    assert!(run.stop.is_none());
    let moves = run.points.windows(2).filter(|w| w[0].1.open != w[1].1.open).count();
    for (s, i) in &run.points {
        for r in 0..6 {
            let Some(m) = i.margin[r].filter(|_| i.rows[r].share > 0.0) else { continue };
            assert!(if i.open[r] { m <= VALVE_CLOSE + 0.005 } else { m >= TAP_MARGIN - 1e-6 }, "s {s} row {r} margin {m}");
        }
    }
    assert_eq!(moves, 1);
}

/// Refused, or stopped, in words, with where it happened.
#[test]
fn refusals_and_stops() {
    let fan = engine_on(GasModel::Perfect, opening(6.0, 1500.0), Charge::default(), Shares::ReSet, HpVane::Pin);
    let why = |e: &FlownTwoCooling| e.try_instant(&cruise(), [1.0; 2], Throttle::Tt4(1500.0), &[false; 6], &[0.0; 6]).unwrap_err().0;
    assert_eq!(why(&fan), NO_FAN_SLAM);
    assert_eq!(why(&engine(GasModel::Equilibrium, Shares::ReSet)), NO_EQUILIBRIUM_SLAM);
    // Past what the metal can be held at: the march ends there and says which row.
    let e = engine(GasModel::Perfect, Shares::ReSet);
    let a = e.try_point(&cruise(), 1500.0).unwrap();
    let run = e.slam(&cruise(), |s| Throttle::Tt4(ramp(1500.0, 4500.0, 0.5, s)), &a, 1.0, DS);
    let stop = run.stop.expect("no cooling holds 4500 K");
    println!("s {:.2}: {}", stop.s, stop.why.0);
    assert!(stop.s > 0.0 && stop.s <= 0.5 && !run.points.is_empty() && stop.why.0.starts_with("rung-112") && stop.why.0.contains("air"));
}
