//! Rung 113 P1 / P1b (anchor § 8.4, cell pinned and pushed first): the model's own small fuel-step time constant, in tau.
//! Existing code only: rung 34/35's spool, as the page's one-shaft slam builds it.
use turbojet::sandbox::{FlySettings, GasModel, NozzleMode, Settings};
use turbojet::sandbox_transient::{SlamSettings, SlamSolver, ThrottleMode};

fn tau_small(sv: &SlamSolver, tt4: f64, ds: f64, up: f64) -> Result<(f64, f64, f64), String> {
    let fl = sv.settings.fly.flight();
    let c = Some(&sv.cmap);
    let a = sv.st.try_equilibrium(&fl, tt4, c).map_err(|e| e.0)?;
    let fuel = a.f * a.mdot_air * up;
    let b = sv.st.equilibrium_fuel(&fl, fuel, c);
    let pts = sv.st.integrate_fuel(&fl, |_| fuel, a.nu, 12.0, ds, c);
    let goal = a.nu + (1.0 - (-1f64).exp()) * (b.nu - a.nu);
    let k = pts.iter().position(|p| (p.nu - goal) * (b.nu - a.nu) >= 0.0).ok_or("never got there")?;
    let (p, q) = (&pts[k - 1], &pts[k]);
    let last = pts.last().unwrap().nu;
    if ((last - b.nu) / (b.nu - a.nu)).abs() > 1e-3 { return Err(format!("march ends at {last}, steady is {}", b.nu)) }
    Ok((a.nu, p.s + (q.s - p.s) * (goal - p.nu) / (q.nu - p.nu), (b.nu / a.nu - 1.0) / (up - 1.0)))
}

fn cell(name: &str, d: Settings, gas: GasModel, sweep: bool) {
    let fly = FlySettings { gas, ..FlySettings::at_design(Settings { pi_f: 1.0, ..d }) };
    let s = SlamSettings { fly, from: d.tt4, to: d.tt4, mode: ThrottleMode::Fuel, ..SlamSettings::defaults() };
    let sv = match SlamSolver::new(&s) { Ok(v) => v, Err(e) => { println!("{name}: {}", e.0); return } };
    match (tau_small(&sv, d.tt4, 0.005, 1.01), tau_small(&sv, d.tt4, 0.0025, 1.01), tau_small(&sv, d.tt4, 0.005, 0.99)) {
        (Ok(x), Ok(h), Ok(dn)) => println!("{name}: nu {:.4}  63% time {:.4} tau (half the step {:.4}; -1% fuel {:.4})  speed change per fuel change {:.3}", x.0, x.1, h.1, dn.1, x.2),
        e => { println!("{name}: {e:?}"); return }
    }
    if !sweep { return }
    let fl = sv.settings.fly.flight();
    let mut rows = Vec::new();
    for i in 0..6 {
        let want = 1.0 - 0.05 * i as f64;
        let (mut lo, mut hi) = (0.45 * d.tt4, 1.1 * d.tt4);
        for _ in 0..50 {
            let m = 0.5 * (lo + hi);
            match sv.st.try_equilibrium(&fl, m, Some(&sv.cmap)) { Ok(e) if e.nu > want => hi = m, _ => lo = m }
        }
        let t = 0.5 * (lo + hi);
        match tau_small(&sv, t, 0.005, 1.01) {
            Ok(x) => { rows.push((x.0, x.1)); println!("   nu {:.4} (Tt4 {:.0} K): {:.4} tau, x nu = {:.4}, against nu 1: {:+.1} %", x.0, t, x.1, x.0 * x.1, 100.0 * (x.0 * x.1 / (rows[0].0 * rows[0].1) - 1.0)) }
            Err(e) => println!("   nu {want}: {e}"),
        }
    }
}

fn main() {
    let d = Settings::defaults();
    let rm = |pi_c| Settings { pi_c, tt4: 1100.0, m0: 0.0, t0: 288.15, p0: 101325.0, ..d };
    let g = GasModel::ThermallyPerfect;
    cell("PINNED pi_c 5, 1100 K, sea-level static", rm(5.0), g, true);
    cell("  sensitivity pi_c 4", rm(4.0), g, true);
    cell("  sensitivity pi_c 6", rm(6.0), g, true);
    cell("  sensitivity convergent nozzle", Settings { nozzle: NozzleMode::Convergent, ..rm(5.0) }, g, true);
    cell("  sensitivity page design, fan ratio 1, no charge", d, g, true);
}
