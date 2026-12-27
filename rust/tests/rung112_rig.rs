//! RUNG 112, part 7 — the cooling air charged on the *Controls* rig: the model's own gates (anchor § 4.1, § 16).
//! The page's are in `tests/sandbox_controls_charged.rs`.

use turbojet::bleed_transient::{build_scheduled_bleed, BleedSchedule, LeverArm};
use turbojet::charged_rig::{self as rig, RigCharge};
use turbojet::customer_bleed::CustomerBleed;
use turbojet::engine::FlightCondition;
use turbojet::flown_cooling::Shares;
use turbojet::hp_vane::HpVane;
use turbojet::metal_temperature::{self as mt, MetalInputs, MetalLimit};
use turbojet::sandbox_blades::BladeSettings;
use turbojet::shaft_offtake::{Demand, ShaftOfftake};
use turbojet::stator_transient::{ScheduledStatorCore, ScheduledStatorTransient};
use turbojet::turbine_cooling::{self as tc, TurbineCooling};
use turbojet::turbine_law::TurbineLaw;
use turbojet::two_spool::{IdleRule, TwoSpoolEngine};
use turbojet::two_spool_transient::Instant2;

const MDOT: f64 = 1.0;

fn film() -> MetalLimit { MetalLimit::gauntner_1985(1.0) }
fn charge(shares: Shares) -> RigCharge { RigCharge { limit: film(), loading: 2.0, pre_swirl: 0.5, shares } }
fn fd() -> FlightCondition { BladeSettings::defaults().flight() }
fn bare() -> TwoSpoolEngine { BladeSettings::defaults().design() }
fn charged(c: RigCharge) -> TwoSpoolEngine { bare().try_with_charged_cooling(c, &fd(), MDOT).unwrap() }

fn plant_on(e: TwoSpoolEngine, shape: usize, lever: LeverArm) -> ScheduledStatorCore {
    let (ml, mh) = turbojet::sandbox_controls::control_maps(turbojet::sandbox_controls::CONTROL_SHAPES[shape]).unwrap();
    let ScheduledStatorTransient::Full(c) = build_scheduled_bleed(e, fd(), MDOT, Some(ml), Some(mh), 1.0, &lever) else {
        unreachable!()
    };
    c.fuel.inner.inner.base.idle_rule.set(IdleRule::Accept);
    c
}
fn plant(e: TwoSpoolEngine) -> ScheduledStatorCore { plant_on(e, 0, LeverArm::default()) }
fn eq(c: &ScheduledStatorCore, tt4: f64) -> Instant2 { c.fuel.inner.try_equilibrium(&fd(), tt4, None).unwrap().0 }
fn close(a: f64, b: f64, tol: f64, what: &str) { assert!((a / b - 1.0).abs() < tol, "{what}: {a} against {b}") }
fn metal(i: &Instant2) -> mt::MetalReading {
    let cool = i.close.cooling.unwrap_or(TurbineCooling::new(0.0, 0.0));
    let gas = BladeSettings::defaults().gas.gas();
    mt::read(&MetalInputs::of_shares(&gas, i.tt4, i.close.tt3, i.close.f, i.close.customer.unwrap_or(0.0), cool), &film())
}

/// Gate 7 on the rig (D38): at the design flight and throttle the plant returns the cooled design, both ways of holding the
/// air, on every law the turbines have. The cooled design closes its own energy balance.
#[test]
fn the_plant_returns_its_cooled_design() {
    for shares in [Shares::ReSet, Shares::Fixed] {
        for (law, vane) in [(TurbineLaw::default(), HpVane::default()), (TurbineLaw::Pin, HpVane::default()),
                            (TurbineLaw::default(), HpVane::Rows { reaction: 0.5 })] {
            for shape in 0..4 {
                let e = bare().with_turbine_law(law).with_hp_vane(vane).try_with_charged_cooling(charge(shares), &fd(), MDOT).unwrap();
                let d = e.charged.clone().unwrap();
                let i = eq(&plant_on(e, shape, LeverArm::default()), 1500.0);
                close(i.nu_hp, 1.0, 1e-9, "HP speed");
                close(i.nu_lp, 1.0, 1e-9, "LP speed");
                close(i.sp_thrust, d.run.performance.specific_thrust, 1e-8, "thrust");
                close(i.tt45, d.run.station("45").tt, 1e-9, "Tt45");
                let (c, want) = (i.close.cooling.unwrap(), d.cooling.design);
                close(c.vane, want.vane, 1e-8, "vane share");
                close(c.blade, want.blade, 1e-8, "blade share");
                assert!(metal(&i).over().abs() < 1e-6, "the design's metal sits at its limit: {}", metal(&i).over());
            }
        }
    }
    // All the fuel's heat leaves in the jet but the shafts' friction, so the spin-up is lost nowhere.
    let (r, g) = (charged(charge(Shares::ReSet)).charged.unwrap().run, bare().gas);
    let [s0, s3, s4, s5] = ["0", "3", "4", "5"].map(|l| *r.station(l));
    let eta_b = match bare().components.iter().find(|(l, _)| *l == "4").unwrap().1 {
        turbojet::components::Component::Burner(b) => b.eta_b,
        _ => unreachable!(),
    };
    let heat = eta_b * g.hpr() * s4.mdot * s4.far / (1.0 + s4.far);
    let friction = (1.0 / bare().eta_m - 1.0) * MDOT * (g.h_c(s3.tt) - g.h_c(s0.tt));
    close(s5.mdot * g.h_t(s5.tt, s5.far), MDOT * g.h_c(s0.tt) + heat - friction, 1e-9, "the engine's energy balance");
}

/// Gate 6: the pumping saved whole, on rung 91's own throats and shares — rung 91's plant, bit for bit.
#[test]
fn no_spin_up_on_rung_91s_engine_is_rung_91() {
    let cool = TurbineCooling::new(0.05, 0.03);
    let old = plant(bare().with_turbine_cooling(cool));
    let mut new = plant(bare().with_turbine_cooling(cool));
    new.fuel.inner.inner.base.charged = Some(rig::RigCooling {
        rule: RigCharge { pre_swirl: 1.0, ..charge(Shares::Fixed) }, u2_d: 2.0e5, design: cool });
    for tt4 in [900.0, 1200.0, 1500.0, 1650.0] {
        let (a, b) = (eq(&old, tt4), eq(&new, tt4));
        for (x, y) in [(a.nu_lp, b.nu_lp), (a.nu_hp, b.nu_hp), (a.sp_thrust, b.sp_thrust), (a.tt45, b.tt45), (a.pt_hp, b.pt_hp)] {
            assert_eq!(x.to_bits(), y.to_bits());
        }
        let (tt2, pt2, _) = old.fuel.inner.inlet(&fd());
        let mf = 0.95 * a.close.f * a.close.mdot_air;
        let f = |c: &ScheduledStatorCore| c.fuel.try_close_fuel(a.nu_lp, a.nu_hp, mf, tt2, pt2).unwrap().tt4;
        assert_eq!(f(&old).to_bits(), f(&new).to_bits());
    }
}

/// D15 off design: the metal sits at its limit where air is taken; colder, none is, and the uncooled bodies solve the point
/// on the cooled throats (counted). The fuel closure at a steady point's own fuel finds that point again, whatever the
/// customer, the valve and the generator take.
#[test]
fn re_set_shares_hold_the_metal_everywhere_and_both_closures_agree() {
    let loads: [fn(TwoSpoolEngine) -> TwoSpoolEngine; 5] = [
        |e| e, |e| e.with_customer_bleed(CustomerBleed::share(0.05)), |e| e.with_customer_bleed(CustomerBleed::amount(0.05)),
        |e| e.with_shaft_offtake(ShaftOfftake::hp(Demand::power(0.02))), |e| e.with_shaft_offtake(ShaftOfftake::lp(Demand::share(0.05))),
    ];
    for load in loads {
        for lever in [LeverArm::default(), LeverArm::scheduled(BleedSchedule::new(0.10, 0.65))] {
            let c = plant_on(load(charged(charge(Shares::ReSet))), 0, lever);
            for tt4 in [850.0, 1100.0, 1300.0, 1500.0, 1700.0] {
                rig::reset_counts();
                let i = eq(&c, tt4);
                let [took, none] = rig::counts();
                match i.close.cooling {
                    Some(cool) => {
                        assert!(cool.is_active() && took > 0);
                        let m = metal(&i);
                        for (row, lim, w) in [(m.vane, m.limit.vane, cool.vane), (m.blade, m.limit.blade, cool.blade)] {
                            assert!(if w > 0.0 { (row - lim).abs() < 1e-6 } else { row <= lim }, "{tt4} K: {row} against {lim}");
                        }
                    }
                    None => assert!(none > 0 && metal(&i).over() <= 0.0, "{tt4} K takes no air and is over its limit"),
                }
                assert_eq!(i.close.cooling.is_none(), tt4 < 900.0, "{tt4} K");
                let (tt2, pt2, _) = c.fuel.inner.inlet(&fd());
                let f = c.fuel.try_close_fuel(i.nu_lp, i.nu_hp, i.close.f * i.close.mdot_air, tt2, pt2).unwrap();
                close(f.tt4, tt4, 1e-7, "the fuel closure's burner temperature");
            }
        }
    }
}

/// D20: held at the design's shares, the air follows no throttle; the metal then reads over its limit hotter than design.
/// A design that needs no air is today's engine: no charge at all.
#[test]
fn frozen_shares_hold_and_a_cold_design_is_not_charged() {
    let c = plant(charged(charge(Shares::Fixed)));
    let d = c.fuel.inner.inner.base.cooling.unwrap();
    for tt4 in [900.0, 1300.0, 1700.0] {
        let i = eq(&c, tt4);
        assert_eq!(i.close.cooling, Some(d));
        assert_eq!(metal(&i).over() > 0.0, tt4 > 1500.0, "{tt4} K");
    }
    let cool_metal = MetalLimit::new(1.0, 2500.0, 2500.0);
    let e = charged(RigCharge { limit: cool_metal, ..charge(Shares::Fixed) });
    assert!(e.charged.is_none() && e.cooling.is_none());
    // Re-set, the rule stays on (a hotter point may need air) and costs a cold point nothing: today's engine, bit for bit.
    let warm = plant(charged(RigCharge { limit: cool_metal, ..charge(Shares::ReSet) }));
    let (a, b) = (eq(&plant(bare()), 1300.0), eq(&warm, 1300.0));
    close(a.nu_hp, b.nu_hp, 1e-10, "an engine that needs no air");
    close(a.sp_thrust, b.sp_thrust, 1e-10, "an engine that needs no air");
}

/// The answer does not depend on where the search starts, and refusals are in words: no air can hold this metal; the
/// steady matchers do not work the shares out.
#[test]
fn one_answer_from_every_start_and_refusals_in_words() {
    let c = plant(charged(charge(Shares::ReSet)));
    let want = eq(&c, 1400.0);
    for s in [0.8, 0.9, 1.05] {
        let i = c.fuel.inner.try_equilibrium(&fd(), 1400.0, Some((s, s))).unwrap().0;
        close(i.nu_hp, want.nu_hp, 1e-9, "HP speed");
        close(i.close.cooling.unwrap().vane, want.close.cooling.unwrap().vane, 1e-7, "vane share");
    }
    let e = bare().try_with_charged_cooling(RigCharge { limit: MetalLimit::new(8.0, 950.0, 900.0), ..charge(Shares::ReSet) }, &fd(), MDOT);
    assert!(e.err().unwrap().0.contains("past the 25 %"));
    let e = bare().try_with_charged_cooling(RigCharge { limit: MetalLimit::new(1.0, 500.0, 500.0), ..charge(Shares::ReSet) }, &fd(), MDOT);
    assert!(e.err().unwrap().0.contains("at or below the cooling air"));
    let (ml, mh) = turbojet::sandbox_controls::control_maps(turbojet::sandbox_controls::CONTROL_SHAPES[0]).unwrap();
    for shares in [Shares::ReSet, Shares::Fixed] {
        let m = tc::TurbineCoolingMatcher::new(charged(charge(shares)), fd(), MDOT, ml, mh, 0.0);
        assert!(m.try_match_point(&fd(), 1400.0).err().unwrap().0.contains("rung-112"));
    }
}
