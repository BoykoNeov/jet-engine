use turbojet::{charged_cooling::Charge, engine::FlightCondition, flown_cooling::{Hardware, Shares}, flown_two_cooling::FlownTwoCooling, sandbox::{FlySettings, GasModel, Settings}, hp_vane::HpVane, gas::Abort};
type E = FlownTwoCooling;
fn make(f: &FlySettings, s: &Settings, ch: Charge, fixed: bool) -> Result<E, Abort> {
    let hw = Hardware { pi_c: s.pi_c, tt4: s.tt4, losses: s.losses(), flight: s.flight(), mdot: s.mdot };
    E::try_new(&GasModel::Equilibrium.gas(), &s.gas.gas(), hw, s.fan(), f.fan_map.map().with_phi_surge(f.phi_surge_fan), f.map.map().with_phi_surge(f.phi_surge), HpVane::Pin, ch, if fixed { Shares::Fixed } else { Shares::ReSet })
}
fn at(e: &E, fl: &FlightCondition, t: f64) -> Result<Vec<f64>, String> {
    let x = e.try_point(fl, t).map_err(|e| e.0)?; let p = &x.point;
    Ok(vec![p.thrust, p.performance.tsfc, p.n_hp_map, p.n_fan_map, p.pi_hpc, p.pi_f, p.alpha, p.mdot_core, x.total_share(), x.over_limit()])
}
fn main() {
    // gas, alpha, design Tt4, stages, fixed, flight, throttle -> the point at 13 digits
    for gas in [GasModel::Perfect, GasModel::ThermallyPerfect, GasModel::Reacting, GasModel::Equilibrium] {
        let eq = gas == GasModel::Equilibrium;
        for alpha in [0.0, 6.0] { for td in [1500.0, 1700.0] { for n in [2usize, 3] { for fixed in [false, true] {
            if eq && (td != 1500.0 || n != 3) { continue }
            let d = Settings { alpha, tt4: td, ..Settings::defaults() };
            let f = FlySettings { design: Settings { gas, ..d }, gas, tt4: d.tt4, t0: d.t0, p0: d.p0, m0: d.m0, ..FlySettings::defaults() };
            let s = f.capture();
            let ch = Charge { stages: n, tol: 1e-10, ..Charge::default() };
            let e = match make(&f, &s, ch, fixed) { Ok(e) => e, Err(_) => { println!("{gas:?} {alpha} {td} {n} {fixed} NODESIGN"); continue } };
            for (k, fl) in [d.flight(), FlightCondition::new(288.15, 101_325.0, 0.0)].iter().enumerate() {
                for tt4 in if eq { vec![1200.0, 1600.0] } else { vec![750.0, 900.0, 1050.0, 1200.0, 1350.0, 1500.0, 1650.0, 1740.0, 1800.0, 2000.0] } {
                    print!("{gas:?} {alpha} {td} {n} {fixed} {k} {tt4} ");
                    match at(&e, fl, tt4) { Ok(v) => println!("{}", v.iter().map(|x| format!("{x:.12e}")).collect::<Vec<_>>().join(" ")),
                                            Err(m) => println!("REFUSED {}", m.chars().take(60).collect::<String>().replace(' ', "_")) }
                }
            }
        } } } }
    }
}
