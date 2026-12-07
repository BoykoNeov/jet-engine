//! Rung 112 anchor 3.4 probe (advisor check): do the LATER turbine stages need cooling by the model's own
//! correlation? Gauntner's COOLIT gives every row after the first stator the pattern factor 0.13; a later
//! VANE sees its inlet gas + safety, a later BLADE 0.92 x its inlet gas + safety (rung 93's rules).
//! Uncooled design runs of the page's default engine (equilibrium gas), three stages of equal temperature
//! drop (sizing; the cooled engine's first-stage coolant would lower these a little). Coolant: Tt3.
//! Limits: the page's defaults (full-coverage film, 1985 materials, 10 000 h).
use turbojet::engine::build_turbojet;
use turbojet::gas::Gas;
use turbojet::metal_temperature::{try_need, MetalLimit, Row, COEFF, ENDWALL, EXPONENT, PATTERN_BLADE, SAFETY};
use turbojet::sandbox::Settings;

/// A later vane: no 0.30 combustor hot spot, Gauntner's 0.13 for every other row.
fn need_later_vane(t_in: f64, tc: f64, lim: f64, factor: f64) -> f64 {
    let t = t_in + SAFETY;
    let hot = t + PATTERN_BLADE * (t - tc);
    let y = (hot - tc) / (lim - tc) - 1.0;
    if y <= 0.0 { 0.0 } else { ENDWALL * COEFF * factor * y.powf(EXPONENT) }
}

fn main() {
    let s = Settings::defaults();
    let lim = MetalLimit::gauntner_1985(1.0);
    println!("limits: vane {:.1} K, blade {:.1} K (full-coverage film, FACTOR 1)", lim.vane, lim.blade);
    println!("{:>6} {:>7} | {:>7} {:>7} {:>7} | {:>12} {:>12} | {:>13} {:>13} | {:>13} {:>13}",
             "Tt4", "Tt3", "T_st2", "T_st3", "Tt5", "need V1 %", "need B1 %", "need V2 %", "need B2 %",
             "need V3 %", "need B3 %");
    for &tt4 in &[1000.0, 1100.0, 1200.0, 1300.0, 1400.0, 1500.0, 1650.0, 1800.0] {
        let eng = build_turbojet(Gas::reacting_equilibrium(), s.pi_c, tt4, s.p0, s.losses());
        let r = eng.run(&s.flight(), s.mdot);
        let (t3, t4, t5) = (r.station("3").tt, r.station("4").tt, r.station("5").tt);
        let drop = (t4 - t5) / 3.0;
        let (t_st2, t_st3) = (t4 - drop, t4 - 2.0 * drop);
        let v1 = try_need(Row::Vane, t4, t3, lim.vane, lim.factor).unwrap();
        let b1 = try_need(Row::Blade, t4, t3, lim.blade, lim.factor).unwrap(); // rotor inlet ~ Tt4 (no vane air mixed)
        let v2 = need_later_vane(t_st2, t3, lim.vane, lim.factor);
        let b2 = try_need(Row::Blade, t_st2, t3, lim.blade, lim.factor).unwrap();
        let v3 = need_later_vane(t_st3, t3, lim.vane, lim.factor);
        let b3 = try_need(Row::Blade, t_st3, t3, lim.blade, lim.factor).unwrap();
        println!("{:>6.0} {:>7.1} | {:>7.1} {:>7.1} {:>7.1} | {:>12.3} {:>12.3} | {:>13.3} {:>13.3} | {:>13.3} {:>13.3}",
                 tt4, t3, t_st2, t_st3, t5, 100.0 * v1, 100.0 * b1, 100.0 * v2, 100.0 * b2, 100.0 * v3, 100.0 * b3);
    }
}
