//! Why P1 lands at 0.45 tau: at a steady point with the FUEL held, how the compressor's and turbine's power move with speed.
//! tau_small = 1 / (d ln P_c/d ln nu - d ln P_t/d ln nu) * (P_ref nu^2 / P_c), a linearisation that must give the marched time back.
use turbojet::sandbox::{FlySettings, GasModel, Settings};
use turbojet::sandbox_transient::{SlamSettings, SlamSolver, ThrottleMode};
fn main() {
    let d = Settings { pi_f: 1.0, ..Settings::defaults() };
    let rm = Settings { pi_c: 5.0, tt4: 1100.0, m0: 0.0, t0: 288.15, p0: 101325.0, ..d };
    for (name, d, ts) in [("pinned", rm, vec![1100.0, 1004.0, 914.0, 847.0, 758.0]), ("page", d, vec![1500.0, 941.0])] {
        let fly = FlySettings { gas: GasModel::ThermallyPerfect, ..FlySettings::at_design(d) };
        let sv = SlamSolver::new(&SlamSettings { fly, from: d.tt4, to: d.tt4, mode: ThrottleMode::Fuel, ..SlamSettings::defaults() }).ok().unwrap();
        let (fl, c, gas) = (sv.settings.fly.flight(), Some(&sv.cmap), d.gas.gas());
        let _ = gas;
        let g = GasModel::ThermallyPerfect.gas();
        for t in ts {
            let e = sv.st.try_equilibrium(&fl, t, c).unwrap();
            let fuel = e.f * e.mdot_air; let h = 1e-4;
            let at = |nu: f64| { let i = sv.st.try_instant_fuel_marched(&fl, nu, fuel, c).unwrap();
                let pc = i.mdot_air * (g.h_c(i.tt3) - g.h_c(i.tt2)); let net = i.mdot_air * i.p_net_spec; (pc, net + pc, i.phi, i.mdot_air, i.tt4) };
            let (a, b) = (at(e.nu * (1.0 - h)), at(e.nu * (1.0 + h)));
            let sl = |x: f64, y: f64| (y / x).ln() / ((1.0 + h) / (1.0 - h)).ln();
            let rate = -(b.2 - a.2) / (2.0 * h * e.nu);
            println!("{name} Tt4 {t:.0}: nu {:.3} {:?}  slopes with speed at held fuel: compressor power {:.2}, turbine power {:.2} (airflow {:.2}, Tt4 {:.2}); compressor power over design {:.3}; 1/rate {:.4} tau",
                e.nu, e.branch, sl(a.0, b.0), sl(a.1, b.1), sl(a.3, b.3), sl(a.4, b.4), at(e.nu).0 / sv.st.p_ref, 1.0 / rate);
        }
    }
}
