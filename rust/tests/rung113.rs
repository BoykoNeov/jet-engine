//! RUNG 113 — REAL SECONDS, part 1: the rotors' weights (`src/rotor_inertia.rs`).
//! Anchor: `docs/plans/rung113-anchor-real-seconds.md` — the bars of § 4 on the cells of § 9.4, both frozen before this code
//! existed. A bar that missed is asserted AS a miss, at its measured value (`-- --nocapture` prints every number).

use std::f64::consts::PI;
use turbojet::charged_cooling::{try_charged_design, Charge, ChargedDesign};
use turbojet::charged_two_shaft::{try_two_shaft_design, TwoShaftDesign};
use turbojet::metal_temperature::MetalLimit;
use turbojet::rotor_inertia::*;
use turbojet::sandbox::{GasModel, Settings};

fn opening(pi_f: f64, stages: f64) -> Settings { Settings { pi_f, cool_stages: stages, cooling: true, ..Settings::defaults() } }
fn one(s: &Settings, ch: &Charge) -> ChargedDesign {
    try_charged_design(&s.gas.gas(), s.pi_c, s.tt4, s.losses(), ch, &s.flight(), s.mdot).unwrap()
}
fn two(s: &Settings) -> TwoShaftDesign {
    try_two_shaft_design(&s.gas.gas(), s.pi_c, s.tt4, s.losses(), s.fan(), &s.charge().ok().unwrap(), &s.flight(), s.mdot).unwrap()
}
fn page_limit() -> MetalLimit { Charge::default().limit }
fn no_limit() -> MetalLimit { MetalLimit::new(1.0, 5000.0, 5000.0) }

/// One of the RM's engines rebuilt: sea-level static, 1100 K, tip Mach 1, no cooling air, one turbine stage.
fn rm(pi_c: f64, power: f64) -> Rotor { rm_at(pi_c, power, 5000.0) }
/// The same, weighed with its blades' limit at `blade` K.
fn rm_at(pi_c: f64, power: f64, blade: f64) -> Rotor {
    let s = Settings { pi_f: 1.0, cool_stages: 1.0, pi_c, tt4: 1100.0, m0: 0.0, t0: 288.15, p0: 101_325.0, gas: GasModel::ThermallyPerfect,
                       ..Settings::defaults() };
    let ch = Charge { limit: no_limit(), ..s.charge().ok().unwrap() };
    let mut kn = RotorKnobs::default();
    kn.blade.m_rel_lim = 1.0;
    let per_kg = one(&s, &ch).compressor_work;
    let r = try_one_shaft(&one(&Settings { mdot: power / per_kg, ..s }, &ch), &MetalLimit::new(1.0, 5000.0, blade), &kn).unwrap();
    assert!((r.p_ref / power - 1.0).abs() < 1e-9);
    r
}
/// `(name, I kg·m², rpm, power W)` — NACA RM E51K21 p. 9 in SI.
const RM: [(&str, f64, f64, f64); 3] = [("A", 22.10, 7794.0, 9.91e6), ("B", 3.25, 12_500.0, 3.89e6), ("C", 7.35, 11_500.0, 7.20e6)];

fn near(got: f64, want: f64, what: &str) { assert!((got / want - 1.0).abs() < 2e-3, "{what}: {got}, recorded {want}") }

fn show(name: &str, r: &Rotor) {
    println!("{name}: I {:.3} kg m2, mass {:.0} kg, {:.0} rpm, tau {:.3} s, turbine share {:.1} %, turbine blade speed {:.0} m/s{}",
             r.inertia(), r.mass(), r.rpm(), r.tau(), 100.0 * r.turbine_share(), r.turbine_speed, if r.floor_binds { " (hub/tip floor)" } else { "" });
    for (what, rows) in [("compressor", &r.compressor), ("turbine", &r.turbine)] {
        for q in rows.iter() {
            println!("   {what}: radii {:.3}-{:.3} m, blades {:.2} kg {:.4} kg m2, disc {:.2} kg {:.4} kg m2, rim {:.1} mm, root {:.0} MPa {:?}",
                     q.r_hub, q.r_tip, q.blade_mass, q.blade_inertia, q.disc_mass, q.disc_inertia, 1e3 * q.rim, q.root_stress / 1e6, q.turbine);
        }
    }
}

// ------------------------------------------------------------------------------------------------ gates

#[test]
fn the_disc_is_the_constant_stress_disc() {
    // Radial equilibrium itself, marched inward from the rim: d(t·r·σ)/dr = t·σ − ρω²r²t, i.e. t' = −ρω²r·t/σ.
    let (rho, s, r, pull) = (4429.0, 827.4e6, 0.2, 3.0e6);
    for w in [1.0, 800.0, 2500.0] {
        let (rim, mass, inertia) = disc(rho, s, w, r, pull);
        assert!((s * rim * 2.0 * PI * r / pull - 1.0).abs() < 1e-14, "the rim does not carry the blades");
        let (n, mut t, mut m, mut i) = (20_000, rim, 0.0, 0.0);
        let h = r / n as f64;
        for k in 0..n {
            let x = r - (k as f64 + 0.5) * h;
            let mid = t * (1.0 + 0.5 * h * rho * w * w * (x + 0.25 * h) / s);
            m += 2.0 * PI * rho * mid * x * h;
            i += 2.0 * PI * rho * mid * x * x * x * h;
            t += h * rho * w * w * x * mid / s;
        }
        assert!((m / mass - 1.0).abs() < 1e-6 && (i / inertia - 1.0).abs() < 1e-6, "w {w}: {m} {mass} {i} {inertia}");
    }
    let (rim, _, flat) = disc(rho, s, 1e-3, r, pull);
    assert!((flat / (0.5 * PI * rho * rim * r.powi(4)) - 1.0).abs() < 1e-9, "the slow disc is not a flat one");
}

#[test]
fn seconds_grow_with_the_square_root_of_the_airflow() {
    let s = opening(1.0, 3.0);
    let ch = s.charge().ok().unwrap();
    let at = |mdot: f64| try_one_shaft(&one(&Settings { mdot, ..s }, &ch), &page_limit(), &RotorKnobs::default()).unwrap();
    let (a, b) = (at(20.0), at(80.0));
    assert!((b.tau() / a.tau() - 2.0).abs() < 1e-9 && (b.omega / a.omega - 0.5).abs() < 1e-9, "{} {}", a.tau(), b.tau());
}

#[test]
fn every_turbine_does_its_work_on_blades_that_stop_at_a_hub() {
    let mut floor = [0, 0];
    for (pi_f, n) in [(1.0, 1.0), (1.0, 3.0), (1.0, 6.0), (1.6, 2.0), (1.6, 3.0), (2.5, 4.0)] {
        let s = opening(pi_f, n);
        let rotors = if pi_f > 1.0 {
            let (l, h) = try_two_shaft(&two(&s), &page_limit(), &RotorKnobs::default()).unwrap();
            vec![l, h]
        } else {
            vec![try_one_shaft(&one(&s, &s.charge().ok().unwrap()), &page_limit(), &RotorKnobs::default()).unwrap()]
        };
        for r in &rotors {
            floor[r.floor_binds as usize] += 1;
            let least = r.turbine.iter().map(|q| q.r_hub / q.r_tip).fold(1.0, f64::min);
            assert!(least >= 0.68 - 1e-9 && (!r.floor_binds || (least - 0.68).abs() < 1e-9), "hub/tip {least}");
            for q in &r.turbine {
                let t = q.turbine.unwrap();
                assert!(t.loading <= 2.0 + 1e-9 && (r.floor_binds || (t.loading - 2.0).abs() < 1e-9), "loading {}", t.loading);
                assert!(t.hollow, "every blade of the opening design takes air");
            }
            assert_eq!(r.compressor.len(), r.sizing.k);
        }
    }
    assert!(floor[0] > 0 && floor[1] > 0, "both walls must be met: {floor:?}");
}

#[test]
fn no_radius_relieves_a_turbine_blade() {
    // § 8.1 / D47: speed and exit Mach fix the annulus, and the annulus the pull. Only the blade's own taper is left to move.
    let d = one(&opening(1.0, 1.0), &opening(1.0, 1.0).charge().ok().unwrap());
    let at = |hub_tip: f64| try_one_shaft(&d, &page_limit(), &RotorKnobs { hub_tip, ..Default::default() }).unwrap();
    let (a, b) = (at(0.68), at(0.9));
    assert!(b.turbine_speed > 1.3 * a.turbine_speed, "{} {}", a.turbine_speed, b.turbine_speed);
    let ratio = b.turbine[0].root_stress / a.turbine[0].root_stress;
    assert!((0.97..1.03).contains(&ratio), "{ratio}");
}

#[test]
fn the_life_curve_gives_back_its_own_test_and_refuses_beyond_its_data() {
    // TP-1781's raw row: 117.2 MPa at 1255 K broke after 624.1 h. The curve's scatter is 0.065 in ln σ.
    let Life::Hours(h) = life(117.2e6, 1255.0) else { panic!("inside the data") };
    assert!((300.0..1300.0).contains(&h), "{h}");
    assert_eq!(life(900e6, 1172.0), Life::ShorterThanData);
    assert_eq!(life(10e6, 1172.0), Life::LongerThanData);
}

#[test]
fn refusals_are_in_words() {
    let s = opening(1.6, 3.0);
    let e = try_two_shaft(&two(&Settings { alpha: 1.0, ..s }), &page_limit(), &RotorKnobs::default()).unwrap_err();
    assert!(e.0.contains("fan is not weighed"), "{}", e.0);
    let d = one(&opening(1.0, 1.0), &opening(1.0, 1.0).charge().ok().unwrap());
    for kn in [RotorKnobs { exit_mach: 1.2, ..Default::default() }, RotorKnobs { hub_tip: 1.0, ..Default::default() },
               RotorKnobs { safety: f64::NAN, ..Default::default() }] {
        assert!(try_one_shaft(&d, &page_limit(), &kn).unwrap_err().0.contains("must be between"));
    }
}

#[test]
fn every_radius_law_builds_a_rotor() {
    let d = one(&opening(1.0, 1.0), &opening(1.0, 1.0).charge().ok().unwrap());
    let at = |flowpath| try_one_shaft(&d, &page_limit(), &RotorKnobs { flowpath, ..Default::default() }).unwrap();
    let (hub, mean, tip) = (at(Flowpath::Hub), at(Flowpath::Mean), at(Flowpath::Tip));
    let sum = |r: &Rotor| r.compressor.iter().map(RotorRow::inertia).sum::<f64>();
    println!("compressor I at constant hub {:.4}, mean {:.4}, tip {:.4}; tau {:.3} / {:.3} / {:.3} s", sum(&hub), sum(&mean), sum(&tip), hub.tau(), mean.tau(), tip.tau());
    // The three share the front row and every row's annulus.
    for r in [&hub, &tip] {
        assert!((r.compressor[0].inertia() / mean.compressor[0].inertia() - 1.0).abs() < 1e-12);
        for (a, b) in r.compressor.iter().zip(&mean.compressor) {
            assert!(((a.r_tip.powi(2) - a.r_hub.powi(2)) / (b.r_tip.powi(2) - b.r_hub.powi(2)) - 1.0).abs() < 1e-12);
        }
    }
    let last = |r: &Rotor| r.compressor.last().unwrap().r_tip;
    assert!(last(&hub) < last(&mean) && last(&mean) < last(&tip));
}

/// § 8.3: the page's switch off is an engine cooled for free — run with its limits out of reach, weighed at the page's.
#[test]
fn an_engine_cooled_for_free_is_weighed_as_cooled() {
    let at = |tt4: f64| {
        let s = Settings { tt4, ..opening(1.0, 3.0) };
        let ch = Charge { limit: no_limit(), ..s.charge().ok().unwrap() };
        let d = one(&s, &ch);
        assert_eq!(d.total_share, 0.0);
        try_one_shaft(&d, &page_limit(), &RotorKnobs::default()).unwrap()
    };
    let (hot, cold) = (at(1500.0), at(950.0));
    println!("cooled for free: tau {:.3} s at 1500 K, {:.3} s at 950 K", hot.tau(), cold.tau());
    for q in &hot.turbine { let t = q.turbine.unwrap(); assert!(t.hollow && t.metal == page_limit().blade) }
    for q in &cold.turbine { let t = q.turbine.unwrap(); assert!(!t.hollow && t.metal < page_limit().blade) }
    assert!(hot.tau() > 0.0 && cold.tau() > 0.0);
}

// ------------------------------------------------------------------------------------------------ the predictions

#[test]
fn p2_and_p4_the_three_1952_engines() {
    for pi_c in [4.0, 5.0, 6.0] {
        for (name, i, rpm, power) in RM {
            let r = rm(pi_c, power);
            if name == "B" { show(&format!("pi_c {pi_c} engine B"), &r) }
            println!("P2 pi_c {pi_c} {name}: rpm {:+.1} %  I/I_pub {:.3}  tau {:.3} s (published {:.3})", 100.0 * (r.rpm() / rpm - 1.0), r.inertia() / i,
                     r.tau(), i * (rpm * PI / 30.0).powi(2) / power);
        }
    }
    // Scored on pi_c 5. rpm within ±30 %: 3 of 3. I/I_pub in [0.3, 1.0]: 1 of 3. tau in [0.7, 2.2] s: 3 of 3.
    let got = RM.map(|(_, i, rpm, power)| { let r = rm(5.0, power); (r.rpm() / rpm, r.inertia() / i, r.tau()) });
    for ((got, want), (name, ..)) in got.iter().zip([(0.959, 1.044, 1.427), (0.955, 0.685, 0.894), (0.763, 1.412, 1.216)]).zip(RM) {
        for (g, w) in [(got.0, want.0), (got.1, want.1), (got.2, want.2)] { near(g, w, name) }
    }
    assert_eq!(got.iter().filter(|g| (g.0 - 1.0).abs() <= 0.30).count(), 3);
    assert_eq!(got.iter().filter(|g| (0.3..=1.0).contains(&g.1)).count(), 1, "P2's inertia bar missed on A and C");
    assert_eq!(got.iter().filter(|g| (0.7..=2.2).contains(&g.2)).count(), 3);
    // P4 (≥ 1.2) by construction, no credit: only the power differs, so the spread is √(9.91/3.89).
    assert!((got[0].2 / got[1].2 - (9.91f64 / 3.89).sqrt()).abs() < 1e-6);
}

#[test]
fn p5_and_p6_the_opening_design_on_one_shaft() {
    for n in [1.0, 3.0] {
        let s = opening(1.0, n);
        let r = try_one_shaft(&one(&s, &s.charge().ok().unwrap()), &page_limit(), &RotorKnobs::default()).unwrap();
        show(&format!("P5/P6 {n} stage(s)"), &r);
        // P5 [0.4, 2.0] s: a hit on the scored engine (1 stage). P6 40–70 %: a MISS there, 76 %.
        let (tau, share) = if n == 1.0 { (0.441, 0.760) } else { (0.334, 0.683) };
        near(r.tau(), tau, "P5");
        near(r.turbine_share(), share, "P6");
    }
}

#[test]
fn p7_the_two_shafts_of_the_opening_design() {
    for n in [3.0, 2.0] {
        let (l, h) = try_two_shaft(&two(&opening(1.6, n)), &page_limit(), &RotorKnobs::default()).unwrap();
        show(&format!("P7 {n} stages, LP"), &l);
        show(&format!("P7 {n} stages, HP"), &h);
        println!("P7 {n} stages: rho = {:.3}", l.tau() / h.tau());
        near(l.tau() / h.tau(), if n == 3.0 { 1.751 } else { 1.797 }, "P7, bar [1, 3]: a hit");
    }
}

/// Two sensitivities, never bars: what decides P2's miss, and § 3.3's discs sized to 1.2 × rung 85's REDLINE.
#[test]
fn the_two_sensitivities() {
    // The RM's engines with the E3 blade's own metal share (hollow) in place of its solid outline: only the turbine row changes.
    for ((name, i, _, power), want) in RM.into_iter().zip([0.615, 0.404, 0.832]) {
        let solid = rm(5.0, power);
        let q = &solid.turbine[0];
        assert!(!q.turbine.unwrap().hollow);
        // Same design, its limit just under the blade's hot spot: the same metal temperature to 0.01 K, hollow.
        let hollow = rm_at(5.0, power, q.turbine.unwrap().metal - 0.01);
        assert!(hollow.turbine[0].turbine.unwrap().hollow && hollow.omega == solid.omega);
        println!("P2 {name} hollow: I/I_pub {:.3} (solid {:.3})", hollow.inertia() / i, solid.inertia() / i);
        near(hollow.inertia() / i, want, name);
    }
    // A disc at k times the speed is a disc at a safety factor k² (§ 3.3 (iii)).
    let d = one(&opening(1.0, 1.0), &opening(1.0, 1.0).charge().ok().unwrap());
    let base = try_one_shaft(&d, &page_limit(), &RotorKnobs::default()).unwrap();
    let red = try_one_shaft(&d, &page_limit(), &RotorKnobs { safety: base.sizing.redline.powi(2), ..Default::default() }).unwrap();
    println!("discs at 1.2 x redline ({:.3}): I {:.3} against {:.3}, tau {:.3} against {:.3} s", base.sizing.redline, red.inertia(), base.inertia(), red.tau(), base.tau());
    assert!(red.inertia() > base.inertia());
}
