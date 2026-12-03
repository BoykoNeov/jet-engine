//! RUNG 111 step 4 (anchor D8): *Fly it*'s slam on two shafts, at bypass 0 — the plant is *Fly it*'s own engine.

use std::time::Instant;
use turbojet::sandbox::{FlySettings, GasModel, Settings};
use turbojet::sandbox_two_shaft::build;
use turbojet::sandbox_two_slam::plant;

/// The design and flights the identity gate reads: the opening design on each gas, at its own (cruise) flight and
/// standing at sea level.
fn cases() -> Vec<(String, FlySettings)> {
    let mut out = Vec::new();
    for gas in [GasModel::Perfect, GasModel::ThermallyPerfect] {
        let d = Settings { gas, ..Settings::defaults() };
        let cruise = FlySettings { gas, ..FlySettings::at_design(d) };
        let standing = FlySettings { t0: 288.15, p0: 101_325.0, m0: 0.0, ..cruise };
        out.push((format!("{gas:?} cruise"), cruise));
        out.push((format!("{gas:?} standing"), standing));
    }
    out
}

/// PROBE: the plant's steady point (rung 40's equilibrium) against *Fly it*'s (rung 39's match on the same engine).
#[test]
#[ignore]
fn probe_equilibrium_vs_fly() {
    for (name, s) in cases() {
        let fly = build(&s).unwrap_or_else(|e| panic!("{}", e.0));
        let core = plant(&s).unwrap_or_else(|e| panic!("{}", e.0));
        let fl = s.flight();
        for tt4 in [1500.0, 1300.0, 1100.0, 1000.0, 900.0, 800.0, 700.0] {
            let t = Instant::now();
            let f = fly.ft.try_match(&fl, tt4);
            let tf = t.elapsed().as_secs_f64();
            let t = Instant::now();
            let e = core.inner.try_equilibrium(&fl, tt4, None);
            let te = t.elapsed().as_secs_f64();
            match (f, e) {
                (Ok(p), Ok((i, _, n))) => {
                    let r = |a: f64, b: f64| (a - b) / b;
                    println!("{name} {tt4}: nu_lp {:.1e} nu_hp {:.1e} pi_lpc {:.1e} pi_hpc {:.1e} thrust {:.1e} \
                              (fly {:.0} ms, eq {:.0} ms, {n} passes; nu {:.4} {:.4})",
                             r(i.nu_lp, p.n_fan_map), r(i.nu_hp, p.n_hp_map), r(i.close.pi_lpc, p.pi_f),
                             r(i.close.pi_hpc, p.pi_hpc), r(i.sp_thrust * i.close.mdot_air, p.thrust),
                             tf * 1e3, te * 1e3, p.n_fan_map, p.n_hp_map);
                }
                (f, e) => println!("{name} {tt4}: fly {:?} | eq {:?}",
                                   f.map(|p| p.thrust).map_err(|e| e.0.chars().take(120).collect::<String>()),
                                   e.map(|x| x.0.nu_hp).map_err(|e| e.0.chars().take(120).collect::<String>())),
            }
        }
    }
}

use turbojet::sandbox_transient::{SlamSettings, ThrottleMode};
use turbojet::sandbox_two_slam::{slam, TwoSlamSolver};
use turbojet::fuel_transient::FuelLimiters;

fn slam_at(fly: FlySettings, from: f64, to: f64, ramp: f64, settle: f64, mode: ThrottleMode) -> SlamSettings {
    SlamSettings { fly, from, to, ramp, settle, mode }
}

/// The re-read points ARE the march's own evaluations, and the replay IS the march's step — bit for bit, both modes.
#[test]
fn the_reread_points_and_the_replay_are_the_marchs_own() {
    for (_, fly) in cases().into_iter().take(2) {
        for mode in ThrottleMode::ALL {
            let s = slam_at(fly, 1100.0, 1500.0, 0.5, 0.5, mode);
            let sv = TwoSlamSolver::new(&s).unwrap_or_else(|e| panic!("{}", e.0));
            let pts = sv.march();
            assert_eq!(pts.len(), s.expected_points());
            let fl = fly.flight();
            let nu0 = (sv.start.nu_lp, sv.start.nu_hp);
            let raw: Vec<[f64; 9]> = match mode {
                ThrottleMode::Temperature => sv.core.inner.integrate(&fl, |x| (sv.schedule)(x), nu0, s.s_end(), 0.02).iter()
                    .map(|p| [p.s, p.nu_lp, p.nu_hp, p.tt4, p.pi_lpc, p.pi_hpc, p.phi_lp, p.phi_hp, p.mdot_air]).collect(),
                ThrottleMode::Fuel => sv.core.integrate_fuel(&fl, |x| (sv.schedule)(x), nu0, s.s_end(), 0.02,
                                                             &FuelLimiters { below_ceiling: true, ..FuelLimiters::default() })
                    .iter().map(|p| [p.s, p.nu_lp, p.nu_hp, p.tt4, p.pi_lpc, p.pi_hpc, p.phi_lp, p.phi_hp, p.mdot_air]).collect(),
            };
            for (k, ((s_, p), r)) in pts.iter().zip(&raw).enumerate() {
                let mine = [*s_, p.nu_lp, p.nu_hp, p.tt4, p.pi_lpc, p.pi_hpc, p.phi_lp, p.phi_hp, p.mdot_air];
                assert_eq!(mine.map(f64::to_bits), r.map(f64::to_bits), "{mode:?} point {k}");
                if k + 1 < pts.len() {
                    let (a, b) = sv.replay_step(p.nu_lp, p.nu_hp, *s_).unwrap();
                    assert_eq!((a.to_bits(), b.to_bits()), (raw[k + 1][1].to_bits(), raw[k + 1][2].to_bits()),
                               "{mode:?} step {k}");
                }
            }
        }
    }
}

/// The slam's endpoints sit on *Fly it*'s points: both charts' coordinates (the map reads `m`, `π`) and the thrust.
#[test]
fn the_slams_endpoints_are_fly_its_points() {
    for (name, fly) in cases() {
        for (from, to) in [(1100.0, 1500.0), (1500.0, 900.0)] {
            let sv = TwoSlamSolver::new(&slam_at(fly, from, to, 0.5, 1.0, ThrottleMode::Temperature))
                .unwrap_or_else(|e| panic!("{}", e.0));
            let f = build(&fly).unwrap().ft;
            for (tt4, e) in [(from, sv.start), (to, sv.end)] {
                let p = f.try_match(&fly.flight(), tt4).unwrap();
                let r = |a: f64, b: f64| ((a - b) / b).abs();
                let worst = [r(e.nu_lp, p.n_fan_map), r(e.nu_hp, p.n_hp_map), r(e.pi_lpc, p.pi_f), r(e.pi_hpc, p.pi_hpc),
                             r(e.m_lp, p.n_fan_corr * p.phi_fan), r(e.m_hp, p.n_hp_corr * p.phi_hp), r(e.thrust, p.thrust)]
                    .into_iter().fold(0.0, f64::max);
                assert!(worst < 1e-9, "{name} {tt4}: {worst:e}");
            }
        }
    }
}

/// PROBE: timing and stops over the check grid (every gas, both modes, a slam and a chop; cruise and standing) and the
/// measured stops.
#[test]
#[ignore]
fn probe_slam_census() {
    let mut grid = Vec::new();
    for gas in [GasModel::Perfect, GasModel::ThermallyPerfect, GasModel::Reacting, GasModel::ForkB] {
        let d = Settings { gas, ..Settings::defaults() };
        let cruise = FlySettings { gas, ..FlySettings::at_design(d) };
        let standing = FlySettings { t0: 288.15, p0: 101_325.0, m0: 0.0, ..cruise };
        for (fname, fly) in [("cruise", cruise), ("standing", standing)] {
            for mode in ThrottleMode::ALL {
                for (from, to, ramp, settle) in [(1100.0, 1500.0, 0.5, 3.0), (1500.0, 1000.0, 0.1, 1.5),
                                                 (1000.0, 1500.0, 0.1, 3.0), (1500.0, 640.0, 0.06, 3.0),
                                                 (800.0, 1500.0, 0.02, 3.0)] {
                    grid.push((format!("{gas:?} {fname} {mode:?} {from}->{to} r{ramp}"),
                               slam_at(fly, from, to, ramp, settle, mode)));
                }
            }
        }
    }
    for (name, s) in grid {
        let t = Instant::now();
        let r = slam(&s);
        let ms = t.elapsed().as_secs_f64() * 1e3;
        match r {
            Ok(o) => {
                let peak = o.points.iter().map(|(_, p)| p.tt4).fold(f64::MIN, f64::max);
                let minphi = o.points.iter().map(|(_, p)| p.phi_lp.min(p.phi_hp)).fold(f64::MAX, f64::min);
                println!("{name}: {ms:.0} ms, {}/{} pts, peak {peak:.1} K, min phi {minphi:.3}{}", o.points.len(),
                         s.expected_points(),
                         o.stop.map(|st| format!(", STOP {} at s={:.3}: {}", st.kind.key(), st.failure.s,
                                                 st.failure.message.chars().take(160).collect::<String>()))
                             .unwrap_or_default());
            }
            Err(e) => println!("{name}: {ms:.0} ms, REFUSED: {}", e.0.chars().take(200).collect::<String>()),
        }
    }
}
