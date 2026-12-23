// Anchor § 11: every valve switch on two shafts, bisected to 0.01 K (copy into rust/examples/ to run; about a minute).
use turbojet::charged_cooling::*; use turbojet::charged_fly::*; use turbojet::charged_two_fly::*; use turbojet::engine::FlightCondition;
use turbojet::sandbox::*;
fn main() {
    let which: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    let mut k = 0;
    for (alpha, pi_c) in [(0.0, 10.0), (3.0, 10.0), (6.0, 10.0), (0.0, 20.0)] { for td in [1300.0, 1500.0] {
        let d = Settings { alpha, pi_c, tt4: td, ..Settings::defaults() };
        let fly = FlySettings { design: d, ..FlySettings::defaults() };
        let s = fly.capture();
        let e = TwoChargedEngine::try_new(&GasModel::Equilibrium.gas(), &s.gas.gas(), s.pi_c, s.tt4, s.losses(), s.fan(),
            &Charge::default(), Air::ReSet, &s.flight(), s.mdot, fly.fan_map.map().with_phi_surge(fly.phi_surge_fan),
            fly.map.map().with_phi_surge(fly.phi_surge)).unwrap();
        for (t0, p0, m0) in [(250.0, 50e3, 0.85), (288.15, 101325.0, 0.0), (216.65, 19e3, 0.6)] {
            k += 1;
            if k % 4 != which { continue }
            let fl = FlightCondition::new(t0, p0, m0);
            let at = |t: f64| -> (Option<Vec<bool>>, f64, f64) { match e.try_steady(&fl, t) {
                Ok(p) => (Some(p.valves()), p.point.performance.specific_thrust, p.point.n_hp_map),
                Err(x) if x.0.starts_with(AT_SWITCH) => (None, f64::NAN, f64::NAN),
                Err(x) => panic!("{}", x.0) } };
            let (mut t, mut a) = (1000.0, at(1000.0));
            while t < 2000.0 {
                let b = at(t + 20.0);
                if a.0 != b.0 {
                    let edge = |same: &dyn Fn(&Option<Vec<bool>>) -> bool, mut lo: f64, mut hi: f64| {
                        while hi - lo > 0.01 { let m = 0.5 * (lo + hi); if same(&at(m).0) { lo = m } else { hi = m } } (lo, hi) };
                    let (l, _) = edge(&|x| *x == a.0, t, t + 20.0);
                    let (_, h) = edge(&|x| *x != b.0, t, t + 20.0);
                    let (p, q, r) = (at(l), at(h), at(l - 1.0));
                    let slope = (p.1 / r.1 - 1.0) * (h - l);
                    println!("a{alpha} c{pi_c} d{td} M{m0} at {l:.2}: zone {:.2} K, thrust {:+.3} %, HP speed {:+.3} % {:?}->{:?}", h - l,
                             100.0 * (q.1 / p.1 - 1.0 - slope), 100.0 * (q.2 / p.2 - 1.0), a.0.as_ref().map(|v| v.iter().filter(|x| **x).count()), b.0.as_ref().map(|v| v.iter().filter(|x| **x).count()));
                }
                t += 20.0; a = b;
            }
        }
    } }
}
