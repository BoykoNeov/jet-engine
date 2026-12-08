//! Rung 112 anchor 3.4 probe (D27 per-stage onsets; adapted from onset_step.rs, adds the TWO-THIRDS place)
//! Rung 112 anchor 3.1 probe: the step D18 brings at the onset of blade air on the equilibrium gas.
//! The rotor-exit gas (frozen since station 4) re-equilibrated at the mixer with ZERO air added:
//! hold its absolute (scale-B) enthalpy and pressure, solve T with the composition re-solved.
//! Two mixer places: after the whole turbine (station 5, two-shaft-like) and after ONE THIRD of the
//! turbine's temperature drop (D21's 3 stages; interstage pressure from the frozen isentropic relation,
//! an approximation for sizing only).
use turbojet::engine::build_turbojet;
use turbojet::gas::Gas;
use turbojet::sandbox::Settings;

fn species(comp: &[(&'static str, f64)], name: &str) -> f64 {
    let tot: f64 = comp.iter().map(|&(_, n)| n).sum();
    comp.iter().find(|&&(s, _)| s == name).map(|&(_, n)| n / tot).unwrap_or(0.0)
}

fn main() {
    let s = Settings::defaults();
    println!("defaults: pi_c {} Tt4 {} M0 {} T0 {} p0 {} mdot {}", s.pi_c, s.tt4, s.m0, s.t0, s.p0, s.mdot);
    println!("{:>6} {:>8} | {:>8} {:>9} {:>9} {:>9} | {:>8} {:>9} {:>9}",
             "Tt4", "f", "T_mix", "p_mix", "T_out", "dT", "CO_4", "CO_mix", "OH_mix");
    for &tt4 in &[1111.0, 1150.0, 1200.0, 1250.0, 1300.0, 1350.0] {
        let eng = build_turbojet(Gas::reacting_equilibrium(), s.pi_c, tt4, s.p0, s.losses());
        let r = eng.run(&s.flight(), s.mdot);
        let (s4, s5) = (r.station("4").clone(), r.station("5").clone());
        let g = &eng.gas;
        let f = s4.far;
        let comp4 = g.freeze_equilibrium(f, s4.tt, s4.pt);
        let t_third = s4.tt - (s4.tt - s5.tt) / 3.0;
        let p_third = s4.pt * g.pr_t(t_third, f) / g.pr_t(s4.tt, f);
        let t_two = s4.tt - 2.0 * (s4.tt - s5.tt) / 3.0;
        let p_two = s4.pt * g.pr_t(t_two, f) / g.pr_t(s4.tt, f);
        for (t_in, p_in) in [(t_third, p_third), (t_two, p_two), (s5.tt, s5.pt)] {
            let h_in = g.h_products_abs_b(&comp4, t_in);
            let res = |t: f64| g.h_products_abs_b(&g.equilibrium_composition(f, t, p_in), t) - h_in;
            let (mut lo, mut hi) = (t_in - 20.0, t_in + 200.0);
            assert!(res(lo) < 0.0 && res(hi) > 0.0, "bracket at Tt4 {tt4}");
            for _ in 0..200 { let m = 0.5 * (lo + hi); if res(m) < 0.0 { lo = m } else { hi = m } }
            let t_out = 0.5 * (lo + hi);
            let comp_out = g.equilibrium_composition(f, t_out, p_in);
            println!("{:>6.0} {:>8.5} | {:>8.2} {:>9.0} {:>9.3} {:>9.4} | {:>8.2e} {:>9.2e} {:>9.2e}",
                     tt4, f, t_in, p_in, t_out, t_out - t_in,
                     species(&comp4, "CO"), species(&comp_out, "CO"), species(&comp_out, "OH"));
        }
    }
}
