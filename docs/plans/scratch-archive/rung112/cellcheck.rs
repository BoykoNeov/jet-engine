//! Rung 112 § 4: does every prediction cell RUN today, uncooled (the switch does not exist yet)?
//! Existing code only; measures no predicted quantity.
use turbojet::sandbox::{fly, run, FlySettings, GasModel, Settings};

fn design(gas: GasModel, pi_c: f64, tt4: f64, stand: bool) -> Settings {
    let d = Settings::defaults();
    let (t0, p0, m0) = if stand { (288.15, 101_325.0, 0.0) } else { (d.t0, d.p0, d.m0) };
    Settings { gas, pi_c, tt4, t0, p0, m0, p_exit: p0, pi_f: 1.0, ..d }
}

fn main() {
    let mut bad = 0;
    let mut n = 0;
    std::panic::set_hook(Box::new(|_| {}));
    let mut tally = |name: &str, f: &dyn Fn() -> Result<(), String>| {
        n += 1;
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f())) {
            Ok(Ok(())) => {}
            Ok(Err(e)) => { bad += 1; println!("REFUSED {name}: {}", e.chars().take(160).collect::<String>()); }
            Err(p) => { bad += 1; let m = p.downcast_ref::<String>().cloned().or(p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default(); println!("PANIC {name}: {}", m.chars().take(120).collect::<String>()); }
        }
    };
    // P1 / P2 / P3 base cells: 5 gases x pi x Tt4 x flight, one shaft (pi_f 1)
    for g in GasModel::ALL {
        for pi in [5.0, 10.0, 20.0] {
            for tt4 in [1300.0, 1500.0, 1800.0, 2100.0] {
                for st in [false, true] {
                    tally(&format!("P1 {g:?} pi {pi} Tt4 {tt4} stand {st}"), &|| run(&design(g, pi, tt4, st)).map(|_| ()).map_err(|e| e.0));
                }
            }
        }
    }
    // P10: equilibrium, Tt4 1100..2400
    for i in 0..14 {
        let tt4 = 1100.0 + 100.0 * i as f64;
        tally(&format!("P10 Tt4 {tt4}"), &|| run(&design(GasModel::Equilibrium, 10.0, tt4, false)).map(|_| ()).map_err(|e| e.0));
    }
    // P6: afterburner lit, two gases x Tt4 x Tt7
    for g in [GasModel::Equilibrium, GasModel::ThermallyPerfect] {
        for tt4 in [1300.0, 1500.0, 1800.0] {
            for tt7 in [1900.0, 2000.0, 2200.0] {
                let s = Settings { afterburner: true, tt7, ..design(g, 10.0, tt4, false) };
                tally(&format!("P6 {g:?} Tt4 {tt4} Tt7 {tt7}"), &|| run(&s).map(|_| ()).map_err(|e| e.0));
            }
        }
    }
    // P7: turbofan alpha 6, pi_f 1.6, Tt4 1200..1800 by 50, plus alpha 0 at 1500
    for g in [GasModel::Equilibrium, GasModel::ThermallyPerfect] {
        for i in 0..13 {
            let tt4 = 1200.0 + 50.0 * i as f64;
            let s = Settings { alpha: 6.0, pi_f: 1.6, ..design(g, 10.0, tt4, false) };
            tally(&format!("P7 {g:?} Tt4 {tt4}"), &|| run(&s).map(|_| ()).map_err(|e| e.0));
        }
    }
    // P4: Fly it, ONE shaft (pi_f 1), throttle 1200..1800
    for tt4 in [1200.0, 1300.0, 1400.0, 1500.0, 1600.0, 1700.0, 1800.0] {
        let fs = FlySettings { tt4, ..FlySettings::one_shaft() };
        tally(&format!("P4 fly Tt4 {tt4}"), &|| fly(&fs).map(|_| ()).map_err(|e| e.0));
    }
    // P8: near-rule designs, one shaft, 11/15/20 km x Mach 0/0.3/0.6, throttle at 0.8, 1.0, 1.3 x design
    let atm = [(216.65, 22_632.1), (216.65, 12_044.6), (216.65, 5_474.9)];
    for (pi, tt4d) in [(10.25, 1500.0), (12.25, 1500.0), (19.5, 1500.0), (10.0, 1240.0)] {
        for (t0, p0) in atm {
            for m0 in [0.0, 0.3, 0.6] {
                for k in [0.8, 1.0, 1.3] {
                    let d = Settings { pi_c: pi, tt4: tt4d, pi_f: 1.0, ..Settings::defaults() };
                    let fs = FlySettings { tt4: tt4d * k, t0, p0, m0, ..FlySettings::at_design(d) };
                    tally(&format!("P8 pi {pi} Tt4d {tt4d} p0 {p0} M {m0} x{k}"), &|| fly(&fs).map(|_| ()).map_err(|e| e.0));
                }
            }
        }
    }
    println!("cells {n}, refused {bad}");
}
