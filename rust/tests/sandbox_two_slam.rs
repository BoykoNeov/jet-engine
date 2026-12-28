//! RUNG 111 step 4 (anchor D8): *Fly it*'s slam on two shafts, at bypass 0 — the plant is *Fly it*'s own engine.

use std::time::Instant;
use turbojet::hp_vane::HpVane;
use turbojet::sandbox::{FlySettings, GasModel, MapShape, Settings};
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
    SlamSettings { fly, from, to, ramp, settle, mode, weights: false }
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
    // Every setting the two builds read: the opening charts, then other chart shapes and stall lines, and the HP vane
    // law on (the plant and `build` set each through their own call).
    let mut all = cases();
    let tp = all[2].1;
    all.push(("shapes".into(), FlySettings { fan_map: MapShape::ALL[1], map: MapShape::ALL[2], phi_surge_fan: 0.7,
                                             phi_surge: 0.6, ..tp }));
    all.push(("vane law".into(), FlySettings { hp_vane: HpVane::law(), ..tp }));
    all.push(("vane law standing".into(), FlySettings { hp_vane: HpVane::law(), ..all[3].1 }));
    for (name, fly) in all {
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

/// PROBE: the rebuild at the plant's equilibrium (no afterburner) against Fly it's station table.
#[test]
#[ignore]
fn probe_rebuild_vs_fly_stations() {
    for (name, fly) in cases() {
        let f = build(&fly).unwrap().ft;
        let core = plant(&fly).unwrap();
        let fl = fly.flight();
        let b = &core.inner.inner.base;
        for tt4 in [1500.0, 1200.0, 900.0, 750.0] {
            let (i, _, _) = core.inner.try_equilibrium(&fl, tt4, None).unwrap();
            let c = &i.close;
            let (st, _v0, gas) = b.try_core_stations(&fl, c.pi_lpc, c.pi_hpc, tt4, c.mdot_air, c.eta_lpc, c.eta_hpc,
                                                     i.eta_hpt, i.eta_lpt).unwrap();
            let p = f.try_match(&fl, tt4).unwrap();
            let s5 = st.last().unwrap().1;
            let (exit, _) = turbojet::afterburner::lp_exit(b, &gas, &turbojet::gas::FlowState { mdot: c.mdot_air, ..s5 },
                                                           fl.p0).unwrap();
            let mut worst = (0.0f64, "");
            let s9 = turbojet::gas::FlowState { mdot: exit.state.mdot * (1.0 + exit.state.far), ..exit.state };
            for (l, s) in st.iter().chain(std::iter::once(&("9", s9))) {
                let q = p.station(l);
                for (a, bb) in [(s.tt, q.tt), (s.pt, q.pt), (s.mdot, q.mdot), (s.far, q.far)] {
                    let r = if bb == 0.0 { a.abs() } else { ((a - bb) / bb).abs() };
                    if r > worst.0 { worst = (r, l) }
                }
            }
            println!("{name} {tt4}: worst {:.1e} at {}; s5.mdot/mdot_air {:.6}, fly s9 mdot/core {:.6}", worst.0, worst.1,
                     s5.mdot / c.mdot_air, p.station("9").mdot / p.mdot_core);
        }
    }
}

use turbojet::afterburner::AbMode;
use turbojet::sandbox_two_slam::{ab_point, fit_of, fly_ab, plant_with};

/// The afterburner's opening rule on two shafts (rung 102's): the design lit on the Design view, flown at its own point
/// with the nozzle opened by the rule, IS the Design view's lit run — and the dry point beside it is the design.
#[test]
fn lit_and_opened_by_the_rule_at_its_own_point_is_the_design_views_lit_run() {
    for gas in [GasModel::Perfect, GasModel::ThermallyPerfect] {
        let d = Settings { gas, ..Settings::defaults() };
        let fly = FlySettings { gas, ab: Some(AbMode::Lit), a8_match: true, ..FlySettings::at_design(d) };
        let design = turbojet::sandbox::run(&Settings { afterburner: true, ..fly.capture() }).unwrap_or_else(|e| panic!("{}", e.0));
        let (_, p, dry) = fly_ab(&fly).unwrap_or_else(|e| panic!("{}", e.0));
        let want = design.result.performance.specific_thrust * fly.capture().mdot;
        let r = |a: f64, b: f64| ((a - b) / b).abs();
        println!("{gas:?}: lit thrust {:.3} vs design {want:.3} ({:.1e}); tsfc {:.3e}; speeds {:.12} {:.12}; dry {:.3}",
                 p.point.thrust, r(p.point.thrust, want), r(p.point.performance.tsfc, design.result.performance.tsfc),
                 p.point.n_fan_map, p.point.n_hp_map, dry.point.thrust);
        assert!(r(p.point.thrust, want) < 1e-6 && r(p.point.performance.tsfc, design.result.performance.tsfc) < 1e-6);
        assert!((p.point.n_fan_map - 1.0).abs() < 1e-6 && (p.point.n_hp_map - 1.0).abs() < 1e-6);
        for l in ["7", "9"] {
            let (a, b) = (p.point.station(l), design.result.stations.iter().find(|(x, _)| *x == l).unwrap().1);
            assert!(r(a.tt, b.tt) < 1e-6 && r(a.pt, b.pt) < 1e-6, "station {l}");
        }
    }
}

/// Matched, the core stays where the dry engine sits (the LP turbine's exit unmoved); held at the dry size, lighting
/// moves the shafts and costs thrust holding the burner temperature (rung 102's sign) — both gases, cruise and standing.
#[test]
fn matched_leaves_the_core_held_moves_it() {
    for (name, fly) in cases() {
        for tt4 in [1500.0, 1200.0] {
            let lit = FlySettings { ab: Some(AbMode::Lit), tt7: 1900.0, tt4, ..fly };
            let (_, m, dry) = fly_ab(&FlySettings { a8_match: true, ..lit }).unwrap_or_else(|e| panic!("{name} {}", e.0));
            let r = |a: f64, b: f64| ((a - b) / b).abs();
            assert!(r(m.point.n_fan_map, dry.point.n_fan_map) < 1e-9 && r(m.point.n_hp_map, dry.point.n_hp_map) < 1e-9,
                    "{name} {tt4}: matched moved the core");
            assert!(m.point.thrust > dry.point.thrust, "{name} {tt4}: matched lit adds thrust");
            // Standing, the lit gas cannot get out of the dry-size throat: refused in the afterburner's own words.
            let h = match fly_ab(&lit) {
                Ok((_, h, _)) => h,
                Err(e) if name.contains("standing") && e.0.starts_with("With the nozzle at 1.00") => {
                    println!("{name} {tt4}: held refused in words: {}", &e.0[..80]);
                    continue;
                }
                Err(e) => panic!("{name} {tt4}: {}", e.0),
            };
            println!("{name} {tt4}: dry {:.0} N, matched {:.0} N (throat x{:.3}), held {:.0} N; nu dry {:.4}/{:.4} held \
                      {:.4}/{:.4}", dry.point.thrust, m.point.thrust, m.a8_ratio, h.point.thrust, dry.point.n_fan_map,
                     dry.point.n_hp_map, h.point.n_fan_map, h.point.n_hp_map);
            assert!(h.point.thrust < dry.point.thrust, "{name} {tt4}: held lit costs thrust");
            assert!(r(h.point.n_fan_map, dry.point.n_fan_map) > 1e-4, "{name} {tt4}: held lit moves the LP shaft");
        }
    }
}

/// Fitted and unlit with the dry throat is the dry point; not fitted is the plain reply, byte for byte; the reply's
/// readouts reach the page (stations 7 and 9, the leg, the block).
#[test]
fn the_two_shaft_afterburner_reply() {
    let fly = FlySettings { tt4: 1300.0, ..cases()[2].1 };
    let lit = FlySettings { ab: Some(AbMode::Lit), tt7: 1900.0, ..fly };
    let call = |s: &FlySettings| turbojet::sandbox::call(&format!(r#"{{"op":"fly","fly":{}}}"#, s.to_json().dump_compact()));
    let j = turbojet::visuals::Json::parse(&call(&lit));
    let ab = j.get("afterburner").unwrap_or_else(|| panic!("{j:?}"));
    assert!(matches!(ab.get("mode"), Some(turbojet::visuals::Json::Str(m)) if m == "lit"));
    assert!(ab.get("dry").and_then(|d| d.get("two")).is_some() && j.get("two").is_some());
    assert!(matches!(j.get("ts_afterburner"), Some(turbojet::visuals::Json::List(l)) if l.len() > 3));
    // Unlit, the dry throat: the point IS the dry one beside it.
    let (_, u, dry) = fly_ab(&FlySettings { ab: Some(AbMode::Unlit), ..lit }).unwrap();
    assert_eq!(u.point.thrust.to_bits(), dry.point.thrust.to_bits());
    // Unlit with the throat opened: refused in words.
    let no = turbojet::visuals::Json::parse(&call(&FlySettings { ab: Some(AbMode::Unlit), a8_ratio: 1.3, ..lit }));
    assert!(matches!(no.get("reason"), Some(turbojet::visuals::Json::Str(m)) if m.contains("light-off")), "{no:?}");
    // The running-line point reads the same lit engine as the reply.
    let core = plant_with(&lit, Some(fit_of(&lit))).unwrap();
    let f = build(&lit).unwrap().ft;
    let p = ab_point(&core, &f, &lit.flight(), lit.tt4, 1.0).unwrap();
    let rpj = turbojet::visuals::Json::parse(&turbojet::sandbox::call(&format!(r#"{{"op":"running_point","fly":{}}}"#,
                                                                             lit.to_json().dump_compact())));
    let Some(turbojet::visuals::Json::Float(th)) = rpj.get("thrust") else { panic!("{rpj:?}") };
    assert_eq!(th.to_bits(), p.point.thrust.to_bits());
}

/// PROBE: one request from `PROBE_REQ` (a file holding the request line).
#[test]
#[ignore]
fn probe_request() {
    let q = std::fs::read_to_string(std::env::var("PROBE_REQ").unwrap()).unwrap();
    let r = turbojet::sandbox::call(q.trim());
    for k in ["\"thrust\"", "\"stall_fan\"", "\"stall_hp\"", "\"nu_fan\"", "\"nu_hp\"", "\"dry\""] {
        for (i, _) in r.match_indices(k) { println!("{}", &r[i..(i + 160).min(r.len())]); }
    }
}

/// Gate 10's slam half (D9): a turbofan's slam is refused in words, through the page's own request (the slam on a
/// turbofan is rung 114's), and its bypass-0 twin runs: the refusal is the bypass air's, not the two shafts'.
#[test]
fn a_turbofan_slam_is_refused_in_words_and_its_bypass_0_twin_runs() {
    use turbojet::sandbox::call;
    use turbojet::visuals::Json;
    for (alpha, refused) in [(6.0, true), (0.0, false)] {
        let d = Settings { gas: GasModel::ThermallyPerfect, alpha, ..Settings::defaults() };
        let fly = FlySettings { gas: GasModel::ThermallyPerfect, ..FlySettings::at_design(d) };
        let req = format!(r#"{{"op":"slam","slam":{{"fly":{},"from":1100.0,"to":1500.0,"ramp":0.5,"settle":3.0,"mode":"fuel"}}}}"#,
                          fly.to_json().dump_compact());
        let r = Json::parse(&call(&req));
        let ok = matches!(r.get("ok"), Some(Json::Int(1)));
        let why = match r.get("reason") { Some(Json::Str(s)) => s.clone(), _ => String::new() };
        if refused {
            assert!(!ok && why.contains("slam on a turbofan is not modelled yet") && why.contains("rung 114"), "bypass {alpha}: {why}");
        } else {
            assert!(ok && r.get("two").is_some(), "bypass {alpha} does not slam two shafts: {why}");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The slams that PANICKED until 2026-12-27 (rung 112's anchor § 15): a solver's trial point left the gas's range where
// the running point did not. One case per cause, from a random census of 4 000; the rule is *Fly it*'s own answer.
// ---------------------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn census(gas: GasModel, (pi_c, tt4, pi_f): (f64, f64, f64), (t0, p0, m0): (f64, f64, f64), from: f64, to: f64) -> SlamSettings {
    let fly = FlySettings { gas, t0, p0, m0, design: Settings { pi_c, tt4, pi_f, ..Settings::defaults() }, ..FlySettings::defaults() };
    slam_at(fly, from, to, 0.5, 0.5, ThrottleMode::Temperature)
}

/// Both ends of a slam that runs are *Fly it*'s own points.
fn ends_are_fly_its(s: &SlamSettings) {
    let sv = TwoSlamSolver::new(s).unwrap_or_else(|e| panic!("{}", e.0));
    for (tt4, e) in [(s.from, sv.start), (s.to, sv.end)] {
        let (_, st) = turbojet::sandbox_two_shaft::fly(&s.at(tt4)).unwrap_or_else(|e| panic!("{}", e.0));
        assert!((e.thrust / st.point.thrust - 1.0).abs() < 1e-7, "{tt4} K: {} against {}", e.thrust, st.point.thrust);
        assert!((e.nu_hp / st.point.n_hp_map - 1.0).abs() < 1e-8 && (e.nu_lp / st.point.n_fan_map - 1.0).abs() < 1e-8);
    }
}

fn refusal(s: &SlamSettings) -> String {
    match slam(s) { Err(e) => e.0, Ok(_) => panic!("the slam ran") }
}

/// The rich wall and the HP face off the gas tables: the trial flow, not the engine, needed too much fuel or fell below
/// the tables. The slam now RUNS, between *Fly it*'s points.
#[test]
fn a_hot_two_shaft_slam_runs_where_only_a_trial_flow_failed() {
    ends_are_fly_its(&census(GasModel::Reacting, (27.1, 1568.0, 2.92), (242.72, 79_699.0, 0.115), 2277.0, 2130.0));
    ends_are_fly_its(&census(GasModel::Reacting, (17.26, 1405.0, 2.62), (225.34, 27_903.0, 1.904), 1022.0, 2126.0));
    ends_are_fly_its(&census(GasModel::Reacting, (36.51, 1083.0, 1.8), (277.17, 21_397.0, 1.937), 1791.0, 2131.0));
    let s = census(GasModel::Reacting, (27.1, 1568.0, 2.92), (242.72, 79_699.0, 0.115), 2277.0, 2130.0);
    assert!(slam(&s).unwrap_or_else(|e| panic!("{}", e.0)).stop.is_none(), "and it runs to its end");
}

/// Hot of a cool design the engine draws more than the closures' 2.5 times its design airflow. The slam says so; it must
/// not start from the balance's second root, a tenth of design speed, which the shafts run away from.
#[test]
fn a_slam_past_the_flow_searched_is_refused_not_started_from_the_slow_root() {
    let s = census(GasModel::ThermallyPerfect, (37.78, 1119.0, 2.94), (267.38, 44_276.0, 0.0), 1837.0, 1130.0);
    let (i, _, _) = plant(&s.fly).unwrap_or_else(|e| panic!("{}", e.0)).inner
        .try_equilibrium(&s.fly.flight(), 1837.0, None).expect("the slow root is what rung 40's search lands on");
    assert!(i.nu_lp < 0.2 && i.sp_thrust > 0.0, "{} {}", i.nu_lp, i.sp_thrust);
    let m = refusal(&s);
    assert!(m.starts_with("At the starting throttle (1837 K): The engine runs here (see Fly it), drawing"), "{m}");
}

#[test]
fn a_design_with_no_work_for_the_high_pressure_compressor_or_no_thrust_is_refused_in_words() {
    let m = refusal(&census(GasModel::ThermallyPerfect, (2.19, 1415.0, 2.89), (221.9, 21_212.0, 0.5), 900.0, 1200.0));
    assert!(m.contains("must be below the whole compressor's"), "{m}");
    for pi_f in [1.0, 1.47] {
        let s = census(GasModel::Perfect, (39.88, 1000.4, pi_f), (217.45, 51_302.0, 0.8), 1061.0, 1400.0);
        let m = turbojet::sandbox_transient::slam_precheck(&s).map_err(|e| e.0).err().unwrap_or_else(|| {
            if pi_f > 1.0 { refusal(&s) } else {
                match turbojet::sandbox_transient::slam(&s) { Err(e) => e.0, Ok(_) => panic!("ran") }
            }
        });
        assert!(m.starts_with("The design does not run: The efficiency bookkeeping failed"), "{m}");
    }
}
