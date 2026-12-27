//! RUNG 112, part 8 — the charged rig's STEADY solve (`charged_steady`), the one *Size the blades* flies: the model's own
//! gates (anchor § 17). The page's are in `tests/sandbox_blades_charged.rs`.

use turbojet::blade_speed::{build, shape_maps, BladeKnobs, Lever, Machine, SHAPES};
use turbojet::bleed_transient::{build_scheduled_bleed, LeverArm};
use turbojet::charged_rig::{self as rig, RigCharge, RigCooling};
use turbojet::charged_steady::shares_of;
use turbojet::engine::FlightCondition;
use turbojet::flown_cooling::Shares;
use turbojet::gas::Gas;
use turbojet::hp_vane::HpVane;
use turbojet::metal_temperature::{self as mt, MetalInputs, MetalLimit};
use turbojet::sandbox_blades::{BladeGas, BladeSettings};
use turbojet::sandbox_controls::{control_maps, CONTROL_SHAPES};
use turbojet::stator_transient::ScheduledStatorTransient;
use turbojet::turbine_cooling::{TurbineCooling, TurbineCoolingMatcher};
use turbojet::turbine_law::TurbineLaw;
use turbojet::two_spool::{IdleRule, Spool, TwoSpoolEngine, TwoSpoolMapCore, TwoSpoolMapResult};

fn film() -> MetalLimit { MetalLimit::gauntner_1985(1.0) }
fn charge(shares: Shares) -> RigCharge { RigCharge { limit: film(), loading: 2.0, pre_swirl: 0.5, shares } }
fn fd() -> FlightCondition { BladeSettings::defaults().flight() }
fn bare(gas: BladeGas) -> TwoSpoolEngine { BladeSettings { gas, ..BladeSettings::defaults() }.design() }
fn charged(gas: BladeGas, c: RigCharge) -> TwoSpoolEngine { bare(gas).try_with_charged_cooling(c, &fd(), 1.0).unwrap() }
fn close(a: f64, b: f64, tol: f64, what: &str) { assert!((a / b - 1.0).abs() < tol, "{what}: {a} against {b}") }
fn machine(e: &TwoSpoolEngine, shape: usize) -> Machine {
    let (ml, mh) = shape_maps(SHAPES[shape]).unwrap();
    build(e, fd(), ml, mh, BladeKnobs::default(), BladeKnobs::default()).unwrap().for_pages()
}
fn metal(gas: &Gas, r: &TwoSpoolMapResult) -> mt::MetalReading {
    mt::read(&MetalInputs::of_shares(gas, r.base.tt4, r.base.station("3").tt, r.base.station("4").far, 0.0, shares_of(r)), &film())
}

/// Q2: the *Controls* engine's transient plant settles where the steady solve does — no line of either is in the other's
/// loop. Both ways of holding the air, every law the turbines have, choked and not.
#[test]
fn the_steady_solve_is_the_transient_plants_equilibrium() {
    let mut worst = 0.0f64;
    for shares in [Shares::ReSet, Shares::Fixed] {
        for (law, vane) in [(TurbineLaw::default(), HpVane::default()), (TurbineLaw::Pin, HpVane::default()),
                            (TurbineLaw::default(), HpVane::Rows { reaction: 0.5 })] {
            for shape in CONTROL_SHAPES {
                let (ml, mh) = control_maps(shape).unwrap();
                let e = bare(BladeGas::Perfect).with_turbine_law(law).with_hp_vane(vane)
                    .try_with_charged_cooling(charge(shares), &fd(), 1.0).unwrap();
                let steady = TwoSpoolMapCore::new(e.clone(), fd(), 1.0, ml, mh);
                steady.base.below_choke.set(true);
                let ScheduledStatorTransient::Full(c) =
                    build_scheduled_bleed(e, fd(), 1.0, Some(ml), Some(mh), 1.0, &LeverArm::default()) else { unreachable!() };
                c.fuel.inner.inner.base.idle_rule.set(IdleRule::Accept);
                for tt4 in [800.0, 1000.0, 1200.0, 1500.0, 1700.0] {
                    let r = steady.try_match_point(&fd(), tt4).unwrap();
                    let i = c.fuel.inner.try_equilibrium(&fd(), tt4, None).unwrap().0;
                    let (a, b) = (shares_of(&r), i.close.cooling.unwrap_or(TurbineCooling::new(0.0, 0.0)));
                    for (x, y) in [(r.n_lp_ratio, i.nu_lp), (r.n_hp_ratio, i.nu_hp), (r.base.thrust / r.base.mdot_air, i.sp_thrust),
                                   (r.base.station("45").tt, i.tt45), (1.0 + a.vane, 1.0 + b.vane), (1.0 + a.blade, 1.0 + b.blade)] {
                        worst = worst.max((x / y - 1.0).abs());
                        assert!((x / y - 1.0).abs() < 1e-7, "{shares:?} {law:?} {vane:?} {shape} {tt4} K: {x} against {y}");
                    }
                }
            }
        }
    }
    println!("Q2 worst gap: {worst:.2e}");
}

/// At its design throttle every machine is its cooled design: both gases, every lever, five map shapes.
#[test]
fn every_machine_returns_to_its_cooled_design() {
    for gas in BladeGas::ALL {
        for shares in [Shares::ReSet, Shares::Fixed] {
            let e = charged(gas, charge(shares));
            let d = e.charged.clone().unwrap();
            let tol = if gas == BladeGas::Perfect { 1e-9 } else { 1e-7 };
            for shape in 0..SHAPES.len() {
                if gas == BladeGas::ThermallyPerfect && shape > 0 { continue }
                let m = machine(&e, shape);
                for lever in [Lever::Lumped, Lever::AllRows, Lever::FrontRow] {
                    let r = m.plant(lever, Spool::Lp).core.core.try_match_point(&fd(), 1500.0).unwrap();
                    close(r.n_lp_ratio, 1.0, tol, "LP speed");
                    close(r.n_hp_ratio, 1.0, tol, "HP speed");
                    close(r.base.thrust, d.run.performance.specific_thrust, 10.0 * tol, "thrust");
                    close(shares_of(&r).vane, d.cooling.design.vane, 100.0 * tol, "vane share");
                    close(shares_of(&r).blade, d.cooling.design.blade, 100.0 * tol, "blade share");
                }
            }
        }
    }
}

/// No spin-up, on rung 91's throats and shares: rung 91's steady matcher.
#[test]
fn no_spin_up_on_rung_91s_engine_is_rung_91() {
    let cool = TurbineCooling::new(0.05, 0.03);
    for shape in CONTROL_SHAPES {
        let (ml, mh) = control_maps(shape).unwrap();
        let e = bare(BladeGas::Perfect).with_turbine_cooling(cool);
        let old = TurbineCoolingMatcher::new(e.clone(), fd(), 1.0, ml, mh, 0.0);
        let mut new = TwoSpoolMapCore::new(e, fd(), 1.0, ml, mh);
        new.base.charged = Some(RigCooling { rule: RigCharge { pre_swirl: 1.0, ..charge(Shares::Fixed) }, u2_d: 2.0e5, design: cool });
        for tt4 in [1100.0, 1300.0, 1500.0, 1650.0] {
            let (a, b) = (old.match_point(&fd(), tt4).base, new.try_match_point(&fd(), tt4).unwrap());
            for (x, y) in [(a.n_lp_ratio, b.n_lp_ratio), (a.n_hp_ratio, b.n_hp_ratio), (a.base.thrust, b.base.thrust)] {
                close(x, y, 1e-10, "rung 91");
            }
        }
    }
}

/// Re-set, the metal sits at its limit wherever air is taken, the lever moved or not, on both gases; where none is, rung
/// 39's own body solves the point (counted). Held, the air follows neither throttle nor lever.
#[test]
fn the_metal_is_held_with_the_lever_moved() {
    for gas in BladeGas::ALL {
        let throttles: &[f64] = if gas == BladeGas::Perfect { &[850.0, 1100.0, 1300.0, 1500.0] } else { &[1200.0] };
        for (lever, spool) in [(Lever::Lumped, Spool::Lp), (Lever::AllRows, Spool::Hp), (Lever::FrontRow, Spool::Lp)] {
            let g = gas.gas();
            let m = machine(&charged(gas, charge(Shares::ReSet)), 0);
            let held = machine(&charged(gas, charge(Shares::Fixed)), 0);
            for &tt4 in throttles {
                for v in [0.0, 0.2] {
                    let set = |m: &Machine| {
                        let p = m.plant(lever, spool);
                        let p = if spool == Spool::Lp { p.at_setting(v, 0.0) } else { p.at_setting(0.0, v) };
                        p.core.core.base.below_choke.set(true);
                        p.core.core.try_match_point(&fd(), tt4).unwrap()
                    };
                    rig::reset_counts();
                    let r = set(&m);
                    let [took, none] = rig::counts();
                    let over = metal(&g, &r).over();
                    if tt4 < 900.0 {
                        assert!(!shares_of(&r).is_active() && none > 0 && over <= 0.0);
                    } else {
                        assert!(shares_of(&r).is_active() && took > 0 && over.abs() < 1e-6, "{gas:?} {lever:?} {tt4}: {over}");
                    }
                    let (a, d) = (shares_of(&set(&held)), held.design.cooling.unwrap());
                    assert!((a.vane - d.vane).abs() < 1e-12 && (a.blade - d.blade).abs() < 1e-12);
                }
            }
        }
    }
}

/// Near the most air a row may take, hotter cooling air asks for so much more of itself that plain passes swing for ever
/// (this design, 1735–1865 K, found by the page's random sweep): every throttle settles, and the air falls smoothly.
#[test]
fn a_heavily_cooled_engine_settles_at_every_throttle() {
    let s = BladeSettings { pi_lpc: 1.426, pi_hpc: 16.5, tt4: 1877.7, cooling: Some(Shares::ReSet), ..BladeSettings::defaults() };
    let limit = MetalLimit::new(film().factor, film().vane, film().blade);
    let need = |lim: MetalLimit| s.design().try_with_charged_cooling(RigCharge { limit: lim, ..charge(Shares::ReSet) }, &fd(), 1.0);
    // Lower the metal's limits until the design sits just under the 25 % a row may take.
    let (mut lo, mut hi) = (0.0, 300.0);
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        if need(MetalLimit::new(limit.factor, limit.vane - mid, limit.blade - mid)).is_ok() { lo = mid } else { hi = mid }
    }
    let e = need(MetalLimit::new(limit.factor, limit.vane - lo, limit.blade - lo)).unwrap();
    assert!(e.charged.as_ref().unwrap().cooling.design.vane.max(e.charged.as_ref().unwrap().cooling.design.blade) > 0.2);
    let plant = machine(&e, 0).plant(Lever::Lumped, Spool::Lp);
    let mut last = f64::INFINITY;
    for k in 0..30 {
        let r = plant.core.core.try_match_point(&fd(), 1877.7 - 15.0 * k as f64).unwrap_or_else(|e| panic!("{k}: {}", e.0));
        let now = shares_of(&r).total();
        assert!(now < last, "{k}: {now} after {last}");
        last = now;
    }
}

/// Two compressors whose own delivery is just under the blades' limit (from the same sweep): trial passes overshoot the limit
/// from 1430 K down, where the engine runs, and used to be believed.
#[test]
fn a_trial_too_hot_to_cool_is_not_the_engines_answer() {
    let mut last = f64::INFINITY;
    let s = BladeSettings { pi_lpc: 5.596, pi_hpc: 18.965, tt4: 1707.4, cooling: Some(Shares::ReSet), ..BladeSettings::defaults() };
    let hot = s.design().try_with_charged_cooling(RigCharge { limit: MetalLimit::new(film().factor, 1344.98, 1289.0), ..charge(Shares::ReSet) },
                                                  &fd(), 1.0).unwrap();
    let plant = machine(&hot, 0).plant(Lever::Lumped, Spool::Lp);
    for k in 0..45 {
        let tt4 = 1707.4 - 10.0 * k as f64;
        let r = plant.core.core.try_match_point(&fd(), tt4).unwrap_or_else(|e| panic!("{tt4}: {}", e.0));
        let now = shares_of(&r).total();
        assert!(now < last, "{tt4}: {now} after {last}");
        last = now;
    }
}
