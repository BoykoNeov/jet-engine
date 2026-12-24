//! RUNG 112 — THE COOLING AIR CHARGED, part 2: the one-shaft engine off design and in a slam (`src/flown_cooling.rs`).
//! Anchor: `docs/plans/rung112-anchor-cooling-charged.md` § 3.5; part 1's gates are `tests/rung112.rs`.
//!
//! The gates of § 4.1 a flown one-shaft engine can reach (no credit), then § 4.2's P4 and P8 — bars frozen before any
//! code existed — with every number printed (`cargo test --release --test rung112_flown -- --nocapture`). BOTH MISS IN
//! PART, for one reason: a design point holds its pressure ratio and a flown engine does not. The tests hold the scores
//! as measured, and the reason.

use turbojet::atmosphere::standard;
use turbojet::charged_cooling::{try_design_at_shares, Charge, TAP_MARGIN};
use turbojet::components::choked_mfp;
use turbojet::engine::{FlightCondition, Losses, Performance};
use turbojet::flown_cooling::{CooledInstant, CooledPoint, FlownCooling, Hardware, Shares, Start, Throttle, VALVE_CLOSE};
use turbojet::hp_vane::HpVane;
use turbojet::metal_temperature::MetalLimit;
use turbojet::sandbox::{GasModel, MapShape, NozzleMode, Settings};
use turbojet::spool::Instant;

const ROWS: HpVane = HpVane::Rows { reaction: 0.3 };

/// The page's opening design on ONE shaft, as *Fly it* captures it.
fn design(gas: GasModel, pi_c: f64, tt4: f64) -> Settings {
    Settings { gas, pi_c, tt4, pi_f: 1.0, nozzle: NozzleMode::Convergent, ..Settings::defaults() }
}
fn engine(s: &Settings, law: HpVane, ch: Charge, shares: Shares) -> FlownCooling {
    let hw = Hardware { pi_c: s.pi_c, tt4: s.tt4, losses: s.losses(), flight: s.flight(), mdot: s.mdot };
    FlownCooling::try_new(&GasModel::Equilibrium.gas(), &s.gas.gas(), hw, MapShape::Flow.map(), law, ch, shares).unwrap()
}
fn opening(shares: Shares) -> FlownCooling {
    engine(&design(GasModel::ThermallyPerfect, 10.0, 1500.0), HpVane::Pin, Charge::default(), shares)
}
fn cruise() -> FlightCondition { Settings::defaults().flight() }
fn rel(a: f64, b: f64) -> f64 { a / b - 1.0 }
fn bits(i: &Instant) -> Vec<u64> {
    [i.nu, i.tt4, i.pi_c, i.mdot_air, i.f, i.pi_t, i.tt5, i.phi, i.thrust, i.m9].iter().map(|x| x.to_bits()).collect()
}
fn ramp(a: f64, b: f64, s: f64) -> f64 { a + (b - a) * (s / 0.5).clamp(0.0, 1.0) }

// =====================================================================================================================
// THE GATES
// =====================================================================================================================

/// Gate 7: at the design flight and throttle the flown engine IS the cooled design — each gas, both vane laws, both
/// share modes, and a design whose nozzle is unchoked (rung 110's sizing rule).
#[test]
fn flown_at_its_design_point_it_is_the_design() {
    let fine = Charge { tol: 1e-10, ..Charge::default() };
    for (gas, pi_c, law) in [(GasModel::Perfect, 10.0, HpVane::Pin), (GasModel::ThermallyPerfect, 10.0, ROWS),
                             (GasModel::Reacting, 10.0, HpVane::Pin), (GasModel::ThermallyPerfect, 20.0, HpVane::Pin)] {
        for shares in [Shares::ReSet, Shares::Fixed] {
            for (standing, pi_c, tt4) in [(false, pi_c, 1500.0), (true, 2.4, 1250.0)] {
                let mut s = design(gas, pi_c, tt4);
                if standing { (s.t0, s.p0, s.m0, s.p_exit) = (288.15, 101_325.0, 0.0, 101_325.0) }
                let e = engine(&s, law, fine, shares);
                assert!(e.design.total_share > 0.0 && (e.design.p9 <= s.p0 + 1e-6) == standing);
                let p = e.try_point(&s.flight(), tt4, None).unwrap();
                let (i, d) = (&p.at.inst, &e.design);
                let why = format!("{gas:?} {law:?} {shares:?} pi_c {pi_c}: nu {} pi {}", i.nu, i.pi_c);
                assert!((i.nu - 1.0).abs() < 2e-8 && rel(i.pi_c, pi_c).abs() < 2e-7 && rel(i.mdot_air, s.mdot).abs() < 1e-7, "{why}");
                assert!(rel(p.performance.specific_thrust, d.performance.specific_thrust).abs() < 1e-7, "{why}");
                assert!(rel(p.performance.tsfc, d.performance.tsfc).abs() < 1e-7, "{why}");
                for (a, b) in p.at.rows.iter().zip(&d.rows) {
                    assert!((a.share - b.share).abs() < 1e-8 && a.tap == b.tap && (a.metal - b.metal).abs() < 1e-4, "{why}");
                }
            }
        }
    }
}

/// The equilibrium gas too, at the page's own tolerance.
#[test]
fn the_equilibrium_gas_returns_to_its_design() {
    let s = design(GasModel::Equilibrium, 10.0, 1500.0);
    let e = engine(&s, HpVane::Pin, Charge::default(), Shares::Fixed);
    let p = e.try_point(&s.flight(), 1500.0, None).unwrap();
    assert!((p.at.inst.nu - 1.0).abs() < 1e-6);
    assert!(rel(p.performance.specific_thrust, e.design.performance.specific_thrust).abs() < 1e-6);
    assert!(rel(p.performance.tsfc, e.design.performance.tsfc).abs() < 1e-6);
}

/// Gate 8 (and 5): a design that needs no air keeps today's throats, and every flown point and slam instant below the
/// onset is today's, bit for bit, under both vane laws and both ways to move the throttle.
#[test]
fn a_cold_engine_is_todays_engine() {
    let fl = cruise();
    for law in [HpVane::Pin, ROWS] {
        for shares in [Shares::ReSet, Shares::Fixed] {
            let s = design(GasModel::ThermallyPerfect, 10.0, 950.0);
            let e = engine(&s, law, Charge::default(), shares);
            let mut f = turbojet::sandbox::FlySettings::at_design(Settings { gas: GasModel::Equilibrium, ..s });
            f.hp_vane = law;
            let today = turbojet::sandbox::fly_solver(&f);
            today.march_below_choke.set(true);
            let (m, t) = (&e.st.inner.inner, &today.inner.inner);
            assert_eq!((m.a4.to_bits(), m.a8.to_bits()), (t.a4.to_bits(), t.a8.to_bits()));
            for tt4 in [700.0, 850.0, 950.0] {
                let c = e.try_equilibrium(&fl, tt4, None).unwrap();
                assert!(c.uncooled && bits(&c.inst) == bits(&today.equilibrium(&fl, tt4, None)), "{law:?} {tt4}");
            }
            let (a, b) = (e.try_equilibrium(&fl, 700.0, None).unwrap(), e.try_equilibrium(&fl, 940.0, None).unwrap());
            for fuel in [false, true] {
                let at = |x: f64| if fuel { ramp(a.fuel, b.fuel, x) } else { ramp(700.0, 940.0, x) };
                let mine = e.slam(&fl, |x| if fuel { Throttle::Fuel(at(x)) } else { Throttle::Tt4(at(x)) }, a.inst.nu, &a.open,
                                  0.8, 0.02, None);
                let theirs = if fuel { today.integrate_fuel(&fl, at, a.inst.nu, 0.8, 0.02, None) }
                             else { today.integrate(&fl, at, a.inst.nu, 0.8, 0.02, None) };
                let cold = mine.points.iter().take_while(|p| p.at.uncooled).count();
                assert!(cold >= 8 && (fuel || cold == mine.points.len()), "{law:?} fuel {fuel}: {cold}");
                for (p, q) in mine.points.iter().take(cold).zip(&theirs) {
                    assert!(p.at.inst.nu.to_bits() == q.nu.to_bits() && p.at.inst.phi.to_bits() == q.phi.to_bits());
                }
            }
        }
    }
}

/// Gate 11: a point is the same to the share tolerance from zero shares and from someone else's.
#[test]
fn a_point_does_not_depend_on_where_its_shares_start() {
    let (e, fl) = (opening(Shares::ReSet), cruise());
    let hot: Start = (&e.try_instant(&fl, 1.0, Throttle::Tt4(2100.0), None).unwrap()).into();
    for tt4 in [1020.0, 1200.0, 1500.0, 1900.0] {
        for nu in [0.85, 1.0, 1.05] {
            let zero = e.try_instant(&fl, nu, Throttle::Tt4(tt4), None).unwrap();
            let warm = e.try_instant_from(&fl, nu, Throttle::Tt4(tt4), None, &hot).unwrap();
            for (a, b) in zero.rows.iter().zip(&warm.rows) { assert!((a.share - b.share).abs() < 2e-6, "{tt4} {nu}") }
            assert!((zero.inst.phi - warm.inst.phi).abs() < 1e-5 && rel(zero.inst.thrust, warm.inst.thrust).abs() < 1e-5);
        }
        // And where no air is needed the warm start still ends on today's instant.
        let c = e.try_instant_from(&fl, 0.8, Throttle::Tt4(900.0), None, &hot).unwrap();
        assert!(c.uncooled && bits(&c.inst) == bits(&e.try_instant(&fl, 0.8, Throttle::Tt4(900.0), None).unwrap().inst));
    }
}

/// The two ways to hold a throttle are one engine: metering the fuel a commanded temperature burns gives its state back
/// (rung 35's control-invariance, now with the burner starved of the turbine's air).
#[test]
fn metering_the_fuel_gives_the_same_state() {
    let fl = cruise();
    for shares in [Shares::ReSet, Shares::Fixed] {
        let e = engine(&design(GasModel::ThermallyPerfect, 10.0, 1500.0), HpVane::Pin, Charge { tol: 1e-11, ..Charge::default() }, shares);
        for (nu, tt4) in [(0.9, 1300.0), (1.0, 1500.0), (0.95, 1700.0)] {
            let a = e.try_instant(&fl, nu, Throttle::Tt4(tt4), None).unwrap();
            let b = e.try_instant(&fl, nu, Throttle::Fuel(a.fuel), None).unwrap();
            assert!(rel(b.inst.tt4, tt4).abs() < 1e-8 && rel(b.inst.thrust, a.inst.thrust).abs() < 1e-8);
            assert!((a.inst.phi - b.inst.phi).abs() < 1e-8);
        }
    }
}

/// Independent bookkeeping on the station table, far from design, choked and not: both throats pass exactly their gas,
/// and air in + fuel = jet + the bearings' loss.
#[test]
fn both_throats_and_the_energy_close_off_design() {
    let mut unchoked = 0;
    for gas in [GasModel::Perfect, GasModel::ThermallyPerfect, GasModel::Reacting] {
        for shares in [Shares::ReSet, Shares::Fixed] {
            let s = design(gas, 10.0, 1500.0);
            let e = engine(&s, HpVane::Pin, Charge::default(), shares);
            let (m, g) = (&e.st.inner.inner, s.gas.gas());
            for (h, m0) in [(0.0, 0.0), (11_000.0, 0.85), (15_000.0, 1.6)] {
                let (t0, p0) = standard(h);
                for tt4 in [850.0, 1000.0, 1300.0, 1800.0] {
                    let p = e.try_point(&FlightCondition::new(t0, p0, m0), tt4, None).unwrap();
                    let st = |l: &str| p.stations.iter().find(|x| x.0 == l).unwrap().1;
                    let (s2, s3, s4, s5, i) = (st("2"), st("3"), st("4"), st("5"), &p.at.inst);
                    if i.m9 < 0.98 { unchoked += 1 }
                    let vane = m.a4 * s4.pt * choked_mfp(&g, s4.tt, s4.far) / s4.tt.sqrt();
                    assert!(rel(vane, s4.mdot).abs() < 1e-9, "A4 {gas:?} {shares:?} {tt4}: {:.1e}", rel(vane, s4.mdot));
                    assert!(rel(s5.mdot, i.mdot_air + p.at.fuel).abs() < 1e-12, "air lost");
                    // The jet's total enthalpy is station 5's. Tapped air took only its own share of the shaft's work.
                    let work: f64 = i.mdot_air * (g.h_c(s3.tt) - g.h_c(s2.tt))
                        - p.at.rows.iter().map(|r| r.share * i.mdot_air * (g.h_c(s3.tt) - g.h_c(r.coolant_tt))).sum::<f64>();
                    let heat = p.at.fuel * m.eta_b * g.hpr();
                    let left = i.mdot_air * g.h_c(s2.tt) + heat - s5.mdot * g.h_t(s5.tt, s5.far) - work * (1.0 / m.eta_m - 1.0)
                        - i.mdot_air * i.p_net_spec / m.eta_m;     // what the shaft root left over
                    assert!((left / heat).abs() < 1e-8, "{gas:?} {shares:?} {h} {tt4}: {:.1e}", left / heat);
                }
            }
        }
    }
    assert!(unchoked >= 3, "no unchoked point tested: {unchoked}");
}

/// Gates 9 and 12: air begins without a step in thrust, and re-set metal never passes its limit — steady, and at every
/// instant of a fuel slam whose temperature overshoots; the FIXED engine's metal does pass it there (D20's reading).
#[test]
fn reset_metal_holds_and_air_begins_without_a_step() {
    let (r, f, fl) = (opening(Shares::ReSet), opening(Shares::Fixed), cruise());
    let thrust = |t: f64| r.try_equilibrium(&fl, t, None).unwrap();
    let first = (0..200).map(|i| 920.0 + 0.5 * i as f64).find(|t| !thrust(*t).uncooled).expect("an onset");
    assert!(first > 922.0);
    let (a, b, c) = (thrust(first - 1.0).inst.thrust, thrust(first - 0.5).inst.thrust, thrust(first).inst.thrust);
    println!("air begins at {first} K; thrust {a:.4} {b:.4} {c:.4} N");
    assert!(((c - b) / (b - a) - 1.0).abs() < 0.05);

    let slam = |e: &FlownCooling| {
        let (p, q) = (e.try_equilibrium(&fl, 1100.0, None).unwrap(), e.try_equilibrium(&fl, 1500.0, None).unwrap());
        let s = e.slam(&fl, |s| Throttle::Fuel(ramp(p.fuel, q.fuel, s)), p.inst.nu, &p.open, 2.5, 0.02, None);
        assert!(s.stop.is_none() && s.points.len() == 126);
        let peak = |g: fn(&CooledInstant) -> f64| s.points.iter().map(|p| g(&p.at)).fold(f64::NEG_INFINITY, f64::max);
        (peak(|c| c.inst.tt4), peak(CooledInstant::total_share), peak(CooledInstant::over_limit))
    };
    let (x, y) = (slam(&r), slam(&f));
    println!("fuel slam 1100 -> 1500 K. Re-set: peak {:.0} K, air {:.2} %, metal {:+.2} K. Fixed: peak {:.0} K, metal {:+.0} K",
             x.0, 100.0 * x.1, x.2, y.0, y.2);
    assert!(x.2 < 0.05 && y.2 > 100.0 && x.0 > 1600.0 && x.1 > r.design.total_share);
}

/// Gate 13, flown: a technology that runs out of air is refused in words, on the throttle that asks too much.
#[test]
fn what_cannot_be_held_is_refused_in_words() {
    let s = design(GasModel::Perfect, 10.0, 1500.0);
    let poor = Charge { limit: MetalLimit::gauntner_1985(3.0), ..Charge::default() };
    let e = engine(&s, HpVane::Pin, poor, Shares::ReSet);
    let words = e.try_equilibrium(&s.flight(), 2600.0, None).unwrap_err().0;
    println!("{words}");
    assert!(words.starts_with("rung-112: at ") && words.contains("compressor's air"));
    assert!(e.try_equilibrium(&s.flight(), 1600.0, None).is_ok());
}

/// Rung 33's two balances, cooled: at a compressor ratio of 2 standing, the DESIGN itself is the unstable one (faster
/// means more spare power), so the flown engine settles on the stable balance above it.
#[test]
fn a_weak_design_settles_on_the_stable_balance() {
    let mut s = design(GasModel::Perfect, 2.0, 1250.0);
    (s.t0, s.p0, s.m0, s.p_exit) = (288.15, 101_325.0, 0.0, 101_325.0);
    let e = engine(&s, HpVane::Pin, Charge { tol: 1e-12, ..Charge::default() }, Shares::ReSet);
    let phi = |nu: f64| e.try_instant(&s.flight(), nu, Throttle::Tt4(1250.0), None).unwrap().inst.phi;
    assert!(phi(1.0).abs() < 1e-9 && phi(1.001) > phi(0.999));
    let nu = e.try_equilibrium(&s.flight(), 1250.0, None).unwrap().inst.nu;
    assert!(nu > 1.01 && phi(nu + 0.001) < phi(nu - 0.001), "{nu}");
}

/// D35/D37 in a slam: a design whose vane-3 tap barely clears its 2 %, accelerated at 20 km until the tap runs short.
/// The valve is a state: every recorded instant obeys its rule, and it moves once, not at every step.
#[test]
fn the_valve_is_a_state_in_a_slam() {
    let e = engine(&design(GasModel::ThermallyPerfect, 19.5, 1500.0), HpVane::Pin, Charge::default(), Shares::ReSet);
    let (t0, p0) = standard(20_000.0);
    let fl = FlightCondition::new(t0, p0, 0.3);
    let from = e.try_equilibrium(&fl, 1450.0, None).unwrap();
    assert!(!from.open[4]);
    let s = e.slam(&fl, |s| Throttle::Tt4(ramp(1450.0, 1800.0, s)), from.inst.nu, &from.open, 2.5, 0.02, None);
    assert!(s.stop.is_none());
    let moves = s.points.windows(2).filter(|w| w[0].at.open != w[1].at.open).count();
    for p in &s.points {
        let (open, m) = (p.at.open[4], p.at.margin[4].unwrap());
        // An instant that has just switched is re-solved once, so it may read across its line by the switch's own effect.
        assert!(if open { m <= VALVE_CLOSE + 0.005 } else { m >= TAP_MARGIN - 1e-6 }, "s {} open {open} margin {m}", p.s);
        assert!(!open || p.at.rows[4].coolant_tt == p.at.inst.tt3);
    }
    println!("valve moves in the slam: {moves}; it ends {}", if s.points.last().unwrap().at.open[4] { "open" } else { "shut" });
    assert!(moves == 1 && s.points.last().unwrap().at.open[4]);
}

// =====================================================================================================================
// THE PREDICTIONS (§ 4.2; the bars are the anchor's, frozen 2026-12-08)
// =====================================================================================================================

/// P4 — re-set against fixed at design, at the design flight. SCORED 9 of 16: thrust 6 of 6, metal 3 of 3; the FUEL
/// signs 0 of 6 and the 1600 K thrust gap past its window. The bar borrowed design points, which hold their pressure
/// ratio. At one pressure ratio the extra air does what it said (`shares alone`); flown, that air also holds the shaft
/// back, and the lost pressure ratio costs more fuel than the air saves, at every throttle.
#[test]
fn p4_reset_against_fixed() {
    let (a, b, fl) = (opening(Shares::ReSet), opening(Shares::Fixed), cruise());
    let s = design(GasModel::ThermallyPerfect, 10.0, 1500.0);
    let (mut thrust, mut fuel, mut metal, mut size) = (0, 0, 0, 0);
    for tt4 in [1200.0, 1300.0, 1400.0, 1600.0, 1700.0, 1800.0] {
        let (x, y) = (a.try_point(&fl, tt4, None).unwrap(), b.try_point(&fl, tt4, None).unwrap());
        let (df, dt) = (rel(x.at.inst.thrust, y.at.inst.thrust), rel(x.performance.tsfc, y.performance.tsfc));
        // The same two engines as DESIGNS: `e`'s air at `at`'s pressure ratio and efficiencies.
        let des = |e: &CooledPoint, at: &CooledPoint| -> Performance {
            let l = Losses { eta_c: at.at.inst.eta_c, eta_t: at.at.inst.eta_t, ..s.losses() };
            let eps: Vec<f64> = e.at.rows.iter().map(|r| r.share).collect();
            try_design_at_shares(&s.gas.gas(), at.at.inst.pi_c, tt4, l, &Charge { taps: false, ..Charge::default() }, &fl,
                                 s.mdot, &eps).unwrap().performance
        };
        let shares_alone = rel(des(&x, &y).tsfc, des(&y, &y).tsfc);
        let ratio_alone = rel(des(&x, &x).tsfc, des(&x, &y).tsfc);
        let below = tt4 < 1500.0;
        println!("{tt4} K: thrust {:+.2} %, TSFC {:+.3} % (shares alone {:+.2}, pressure ratio alone {:+.2}); pi_c {:.2} vs {:.2}; \
                  fixed metal {:+.0} K", 100.0 * df, 100.0 * dt, 100.0 * shares_alone, 100.0 * ratio_alone, x.at.inst.pi_c,
                 y.at.inst.pi_c, y.at.over_limit());
        thrust += ((df > 0.0) == below) as i32;
        fuel += ((dt > 0.0) == below) as i32;
        if !below { metal += (40.0..=160.0).contains(&(y.at.over_limit() / (tt4 - 1500.0) * 100.0)) as i32 }
        if tt4 == 1600.0 { size += (-0.05..=-0.01).contains(&df) as i32 }
        // The reason, held: the shares alone have the predicted sign, the pressure ratio the other, and it wins.
        assert!((shares_alone > 0.0) == below && (ratio_alone < 0.0) == below && ratio_alone.abs() > shares_alone.abs());
        assert!((x.at.inst.pi_c > y.at.inst.pi_c) == below);
    }
    println!("P4: thrust {thrust}/6, fuel {fuel}/6, metal {metal}/3, size {size}/1");
    assert_eq!((thrust, fuel, metal, size), (6, 0, 3, 0));
}

/// P8 — the exit-air valve on the near-rule designs. The anchor's row reads two ways and both whole grids are scanned
/// (`scratch-archive/rung112/p8_scan_1240.txt`, `p8_scan.txt`). As written (every ratio on a 1240 K design): (a) the
/// thrust step is inside 0.3 % at 0 of 45 switches, (b) the no-balance zone inside 10 K at 36 of 45, worst 16.3 K. On
/// 1500 K designs: 9 of 45 and 45 of 45. It misses for P4's reason: the estimate priced the lost saving at a held
/// pressure ratio, and the flown shaft slows. Here one flight of each is re-found and re-bisected.
#[test]
fn p8_the_valve_steps_more_than_predicted() {
    let (t0, p0) = standard(20_000.0);
    let fl = FlightCondition::new(t0, p0, 0.3);
    let (mut a_hits, mut b_hits, mut n) = (0, 0, 0);
    for (pi_c, tt4_d, windows) in [(10.25, 1500.0, &[(1340.0, 1355.0), (1530.0, 1545.0)][..]), (12.25, 1500.0, &[(1550.0, 1565.0), (1725.0, 1740.0)][..]),
                            (19.5, 1500.0, &[(1630.0, 1645.0)][..]), (19.5, 1240.0, &[(2180.0, 2220.0)][..])] {
        let e = engine(&design(GasModel::ThermallyPerfect, pi_c, tt4_d), HpVane::Pin, Charge::default(), Shares::ReSet);
        let at = |t: f64| e.try_equilibrium(&fl, t, None);
        for &(lo, hi) in windows {
            let (x, y) = (at(lo).unwrap(), at(hi).unwrap());
            let row = (0..6).find(|r| x.open[*r] != y.open[*r]).expect("a switch in the window");
            assert!(!x.open[row] && x.rows[row].share > 0.0);
            // The last throttle that balances on the starting side's valves.
            let edge = |mut good: f64, mut bad: f64, open: &[bool]| {
                while (good - bad).abs() > 0.01 {
                    let mid = 0.5 * (good + bad);
                    if at(mid).is_ok_and(|c| c.open == open) { good = mid } else { bad = mid }
                }
                good
            };
            let (a, b) = (edge(lo, hi, &x.open), edge(hi, lo, &y.open));
            let words = at(0.5 * (a + b)).unwrap_err().0;
            assert!(words.contains("sits at its switch point"), "{words}");
            let step = rel(at(b).unwrap().inst.thrust, at(a).unwrap().inst.thrust);
            println!("pi_c {pi_c} at {tt4_d} K: vane {} switches at {a:.1} K; thrust {:+.2} %, no balance for {:.1} K", row / 2 + 1, 100.0 * step, b - a);
            n += 1;
            a_hits += (step.abs() <= 0.003) as i32;
            b_hits += (b - a <= 10.0) as i32;
        }
    }
    println!("P8 here: (a) {a_hits}/{n}, (b) {b_hits}/{n}");
    assert_eq!((a_hits, b_hits, n), (1, 5, 6));
}

/// Every refusal across a whole valve zone names the valve, wherever the root search happened to stop inside it.
#[test]
fn the_whole_zone_is_refused_as_the_valve() {
    let e = engine(&design(GasModel::ThermallyPerfect, 19.5, 1500.0), HpVane::Pin, Charge::default(), Shares::ReSet);
    let (t0, p0) = standard(11_000.0);
    let fl = FlightCondition::new(t0, p0, 0.6);
    let mut inside = 0;
    for i in 0..=26 {
        let tt4 = 1652.8 + 0.2 * i as f64;
        if let Err(x) = e.try_equilibrium(&fl, tt4, None) {
            assert!(x.0.contains("sits at its switch point"), "{}", x.0);
            inside += 1;
        }
    }
    assert!((17..=20).contains(&inside), "{inside}");          // the scan's zone: 1653.56 to 1657.23 K
}
