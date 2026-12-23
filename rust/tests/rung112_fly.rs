//! RUNG 112 — THE COOLING AIR CHARGED, part 2: the one-shaft engine flown and slammed (`src/charged_fly.rs`).
//! Anchor: `docs/plans/rung112-anchor-cooling-charged.md` — § 4.1's gates 7, 8, 11, 12, 13 and P4, P8 of § 4.2, their
//! bars frozen before this code existed (`cargo test --release --test rung112_fly -- --nocapture` prints every cell).

use turbojet::atmosphere::standard;
use turbojet::charged_cooling::{try_design_at_shares, Charge, Path, SHARE_TOL};
use turbojet::charged_fly::{Air, ChargedEngine, Flown, Throttle, AT_SWITCH, VALVE_CLOSES};
use turbojet::engine::FlightCondition;
use turbojet::hp_vane::HpVane;
use turbojet::map::ComponentMap;
use turbojet::matcher::Branch;
use turbojet::metal_temperature::MetalLimit;
use turbojet::sandbox::{fly_solver, FlySettings, GasModel, MapShape, NozzleMode, Settings};

fn design(gas: GasModel, pi_c: f64, tt4: f64) -> Settings {
    Settings { gas, pi_c, tt4, pi_f: 1.0, nozzle: NozzleMode::Convergent, ..Settings::defaults() }
}
fn film() -> Charge { Charge::default() }
fn cmap() -> ComponentMap { MapShape::Flow.map().with_phi_surge(0.65) }
/// The taps placed on `own`, as the page's design gas; the engine flown on `s.gas`.
fn engine(own: GasModel, s: &Settings, ch: &Charge, air: Air) -> ChargedEngine {
    ChargedEngine::try_new(&own.gas(), &s.gas.gas(), s.pi_c, s.tt4, s.losses(), ch, air, &s.flight(), s.mdot, MapShape::Flow.map())
        .unwrap()
}
/// The page's own case: designed on the equilibrium gas, flown on the thermally perfect one.
fn page(pi_c: f64, tt4: f64, air: Air) -> ChargedEngine {
    engine(GasModel::Equilibrium, &design(GasModel::ThermallyPerfect, pi_c, tt4), &film(), air)
}
fn cruise() -> FlightCondition { Settings::defaults().flight() }
fn at(km: f64, m0: f64) -> FlightCondition { let (t, p) = standard(1000.0 * km); FlightCondition::new(t, p, m0) }
fn rel(a: f64, b: f64) -> f64 { a / b - 1.0 }
fn ramp(lo: f64, hi: f64, r: f64) -> impl Fn(f64) -> f64 {
    move |s| if s <= 0.0 { lo } else if s >= r { hi } else { lo + (hi - lo) * (s / r) }
}

/// Gate 7 (D38): flown at its design flight and throttle the engine returns to the cooled design it was sized as — every
/// gas, both air modes, choked and unchoked designs, cruise and standing.
#[test]
fn the_engine_returns_to_its_cooled_design() {
    let mut unchoked = 0;
    for gas in [GasModel::Perfect, GasModel::ThermallyPerfect, GasModel::Reacting, GasModel::ForkB, GasModel::Equilibrium] {
        for (pi, tt4, standing) in [(10.0, 1500.0, false), (10.0, 1500.0, true), (2.2, 1250.0, true)] {
            if gas == GasModel::Equilibrium && standing { continue }
            let mut s = design(gas, pi, tt4);
            if standing { (s.t0, s.p0, s.m0, s.p_exit) = (288.15, 101_325.0, 0.0, 101_325.0) }
            for air in [Air::ReSet, Air::Fixed] {
                let e = engine(GasModel::Equilibrium, &s, &film(), air);
                let (x, d) = (e.try_steady(&s.flight(), tt4, &cmap()).unwrap(), &e.design);
                assert!(d.total_share > 0.01);
                if x.inst.branch == Branch::Subsonic { unchoked += 1 }
                let off = [x.inst.nu - 1.0, rel(x.inst.pi_c, pi), rel(x.inst.mdot_air, s.mdot),
                           rel(x.inst.sp_thrust, d.performance.specific_thrust), rel(x.tsfc(), d.performance.tsfc)];
                let air_off = x.rows.iter().zip(&d.rows).map(|(a, b)| (a.share - b.share).abs()).fold(0.0, f64::max);
                assert!(off.iter().all(|o| o.abs() < 2e-5) && air_off < 3e-6, "{gas:?} {pi} {air:?}: {off:?}, air {air_off:.1e}");
            }
        }
    }
    assert!(unchoked >= 4, "no design left its nozzle unchoked: {unchoked}");
}

/// An INDEPENDENT route to a flown point: part 1's design march, given the pressure ratio, efficiencies and shares the
/// flown engine settled at, solves its turbine from the SHAFT; the flown engine solved it from the NOZZLE. Same jet
/// (on a fine share tolerance: at the page's the shaft itself balances to about 1e-6).
#[test]
fn a_flown_point_is_a_design_at_its_own_pressure_ratio() {
    let ch = Charge { taps: false, tol: 1e-11, ..film() };
    for gas in [GasModel::Perfect, GasModel::ThermallyPerfect] {
        for air in [Air::ReSet, Air::Fixed] {
            let e = engine(gas, &design(gas, 10.0, 1500.0), &ch, air);
            for tt4 in [1200.0, 1400.0, 1700.0, 2000.0] {
                let x = e.try_steady(&cruise(), tt4, &cmap()).unwrap();
                // The design sizes its blades from the stage work; a flown wheel turns at the shaft's speed.
                let u = e.design.blade_speed * x.inst.nu;
                let s = Settings { eta_c: x.inst.eta_c, eta_t: x.inst.eta_t, ..design(gas, x.inst.pi_c, tt4) };
                let ch = Charge { loading: x.dh_stage / (u * u), ..ch };
                let d = try_design_at_shares(&gas.gas(), s.pi_c, tt4, s.losses(), &ch, &cruise(), s.mdot, &x.shares()).unwrap();
                assert!(rel(d.performance.specific_thrust, x.inst.sp_thrust).abs() < 1e-7
                        && rel(d.performance.tsfc, x.tsfc()).abs() < 1e-7 && rel(d.station("5").pt / d.station("4").pt, x.inst.pi_t).abs() < 1e-7,
                        "{gas:?} {air:?} {tt4}: {:.1e} {:.1e}", rel(d.performance.specific_thrust, x.inst.sp_thrust), rel(d.performance.tsfc, x.tsfc()));
            }
        }
    }
}

/// Gate 8: a design that needs no air is today's engine, bit for bit — its throats, every point below the onset, a slam.
#[test]
fn no_air_at_design_is_todays_engine() {
    let s = design(GasModel::ThermallyPerfect, 10.0, 950.0);
    let e = engine(GasModel::ThermallyPerfect, &s, &film(), Air::ReSet);
    let today = fly_solver(&FlySettings::at_design(s));
    let (a, b) = (&e.st.inner.inner, &today.inner.inner);
    assert!(a.a4 == b.a4 && a.a8 == b.a8 && e.design.path == Path::Uncooled);
    for fl in [cruise(), at(11.0, 0.3)] {
        for tt4 in [620.0, 750.0, 900.0, 950.0, 970.0] {
            let (x, y) = (e.try_steady(&fl, tt4, &cmap()).unwrap(), today.equilibrium(&fl, tt4, Some(&cmap())));
            assert!(x.path == Path::Uncooled && x.inst.nu == y.nu && x.inst.thrust == y.thrust && x.inst.f == y.f && x.inst.tt5 == y.tt5,
                    "{fl:?} {tt4}: {:?} air {:.2e}", x.path, x.total_share);
        }
    }
    let (t, start) = (ramp(750.0, 950.0, 0.5), e.try_steady(&cruise(), 750.0, &cmap()).unwrap());
    today.march_below_choke.set(true);
    let y = today.integrate(&cruise(), &t, start.inst.nu, 2.0, 0.02, Some(&cmap()));
    let x = e.slam(&cruise(), |s| Throttle::Temperature(t(s)), &start, 2.0, 0.02, &cmap());
    assert!(x.stop.is_none() && x.points.len() == y.len());
    assert!(x.points.iter().zip(&y).all(|(p, q)| p.nu == q.nu && p.at.inst.phi == q.phi && p.at.inst.sp_thrust == q.sp_thrust));
    // A cold point of a HOT design runs today's equations too, on the cooled design's (different) throats.
    let hot = page(10.0, 1500.0, Air::ReSet);
    let (x, y) = (hot.try_steady(&cruise(), 800.0, &cmap()).unwrap(), hot.st.equilibrium(&cruise(), 800.0, Some(&cmap())));
    assert!(x.path == Path::Uncooled && x.inst.nu == y.nu && x.inst.thrust == y.thrust);
}

/// Gate 11: from no air, from the converged air and from twice the air — the same point.
#[test]
fn a_point_does_not_depend_on_where_its_shares_started() {
    let e = page(10.0, 1500.0, Air::ReSet);
    for (tt4, nu) in [(1150.0, 0.9), (1500.0, 0.97), (1800.0, 1.03)] {
        for thr in [Throttle::Temperature(tt4), Throttle::Fuel(0.3 * tt4 / 1500.0)] {
            let run = |g: &[f64]| e.try_instant_from(&cruise(), nu, thr, &cmap(), &[false; 6], true, g).unwrap();
            let zero = run(&[0.0; 6]);
            for scale in [1.0, 2.0, 0.5] {
                let w = run(&zero.shares().iter().map(|x| scale * x).collect::<Vec<_>>());
                let air = w.shares().iter().zip(zero.shares()).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
                assert!(air <= 2.0 * SHARE_TOL && (w.inst.phi - zero.inst.phi).abs() < 1e-5, "{thr:?} x{scale}: {air:.1e}");
            }
        }
    }
}

/// Gate 12, flown (fine tolerance): under re-set air every row sits at its limit or, dry, within it.
#[test]
fn flown_metal_is_held_at_its_limit() {
    let e = engine(GasModel::Perfect, &design(GasModel::Perfect, 10.0, 1500.0), &Charge { tol: 1e-11, ..film() }, Air::ReSet);
    let (mut held, mut dry) = (0, 0);
    for fl in [cruise(), at(0.0, 0.0), at(15.0, 0.6)] {
        for i in 0..14 {
            let Ok(x) = e.try_steady(&fl, 1000.0 + 100.0 * i as f64, &cmap()) else { continue };
            for r in &x.rows {
                if r.share > 0.0 { assert!((r.metal - r.limit).abs() < 1e-4); held += 1 } else { assert!(r.metal <= r.limit + 1e-4); dry += 1 }
            }
        }
    }
    assert!(held > 100 && dry > 10, "{held} {dry}");
}

/// A run of throttles has no hole in it: where the engine runs at both neighbours it runs between them. (The uncooled
/// engine's speed starts the search; where the cooled engine cannot be evaluated at that speed, one point was once lost.)
#[test]
fn the_running_line_has_no_holes() {
    let e = page(19.5, 1500.0, Air::ReSet);
    for i in 0..=26 {
        let tt4 = 1100.0 + 50.0 * i as f64;
        if let Err(x) = e.try_steady(&at(11.0, 0.0), tt4, &cmap()) { panic!("{tt4}: {}", x.0) }
    }
}

/// Gate 13: the refusals, in words — D37's, the caps, and the combination not built.
#[test]
fn flown_refusals_are_in_words() {
    let says = |r: Result<Flown, turbojet::gas::Abort>, words: &str| match r {
        Ok(_) => panic!("ran, but should say {words:?}"),
        Err(e) => assert!(e.0.contains(words), "{:?} does not say {words:?}", e.0),
    };
    says(page(12.25, 1500.0, Air::ReSet).try_steady(&at(11.0, 0.3), 1734.0, &cmap()), AT_SWITCH);
    let worse = Charge { limit: MetalLimit::gauntner_1985(8.0), ..film() };
    let e = engine(GasModel::Perfect, &design(GasModel::Perfect, 10.0, 1500.0), &worse, Air::ReSet);
    says(e.try_steady(&cruise(), 2400.0, &cmap()), "of the compressor's air");
    let e = page(10.0, 1500.0, Air::ReSet);
    e.st.inner.inner.set_hp_vane(HpVane::law());
    says(e.try_steady(&cruise(), 1500.0, &cmap()), "vanes choked only");
}

/// The slam: it starts balanced and settles onto the steady point; re-set air holds the metal through the overshoot, fixed
/// air lets it pass the limit; metered fuel overshoots LESS than the same engine on fixed air (more air, thinner fuel).
#[test]
fn slams_settle_and_the_air_holds_the_metal() {
    let mut peak = Vec::new();
    for air in [Air::ReSet, Air::Fixed] {
        let e = page(10.0, 1500.0, air);
        let (a, b) = (e.try_steady(&cruise(), 1100.0, &cmap()).unwrap(), e.try_steady(&cruise(), 1500.0, &cmap()).unwrap());
        assert!(a.inst.phi.abs() < 1e-7);
        for fuel in [false, true] {
            let (t, w) = (ramp(1100.0, 1500.0, 0.5), ramp(a.fuel_flow(), b.fuel_flow(), 0.5));
            let z = e.slam(&cruise(), |s| if fuel { Throttle::Fuel(w(s)) } else { Throttle::Temperature(t(s)) }, &a, 6.0, 0.02, &cmap());
            assert!(z.stop.is_none() && z.points.len() == 301);
            assert!((z.points[300].nu - b.inst.nu).abs() < 3e-4, "{air:?}: {}", z.points[300].nu);
            let over = z.points.iter().map(|p| p.at.hottest().1).fold(f64::MIN, f64::max);
            let hot = z.points.iter().map(|p| p.at.inst.tt4).fold(0.0, f64::max);
            let most = z.points.iter().map(|p| p.at.total_share).fold(0.0, f64::max);
            println!("{air:?}, fuel metered {fuel}: peak Tt4 {hot:.1} K, air {:.2} %, metal {over:+.1} K from its limit", 100.0 * most);
            if air == Air::ReSet { assert!(over < 0.1) } else if fuel { assert!(over > 100.0) }
            if fuel { peak.push(hot) }
        }
    }
    assert!(peak[0] < peak[1] && peak[0] > 1550.0);
}

/// D37 in a slam: across a switch point the valve is a state — it opens once on the way up, closes once on the way down,
/// and between the two throttles sits the gap (its margin is over 2 % and under 2.5 % while it stays open).
#[test]
fn the_valve_is_a_state_in_a_slam() {
    let (e, fl) = (page(12.25, 1500.0, Air::ReSet), at(11.0, 0.3));
    let moves = |from: f64, to: f64| {
        let (start, t) = (e.try_steady(&fl, from, &cmap()).unwrap(), ramp(from, to, 1.0));
        let z = e.slam(&fl, |s| Throttle::Temperature(t(s)), &start, 5.0, 0.02, &cmap());
        assert!(z.stop.is_none());
        let v: Vec<bool> = z.points.iter().map(|p| p.at.rows[4].on_exit_air).collect();
        let gap = z.points.iter().filter(|p| p.at.rows[4].on_exit_air && (0.02..VALVE_CLOSES).contains(&p.at.rows[4].margin.unwrap())).count();
        println!("{from} -> {to}: valve moved {} times, {gap} instants inside the gap", v.windows(2).filter(|w| w[0] != w[1]).count());
        (v[0], v[v.len() - 1], v.windows(2).filter(|w| w[0] != w[1]).count(), gap)
    };
    let (up, down) = (moves(1450.0, 1650.0), moves(1650.0, 1450.0));
    assert!((up.0, up.1, up.2) == (false, true, 1) && (down.0, down.1, down.2) == (true, false, 1) && down.3 > 0);
}

/// P4 — re-set against fixed at design, on the design flight. **The thrust and metal signs hold; the fuel signs and the size
/// do not**, and the reason is measured here. The estimate took P1's slopes from DESIGN points, which hold the pressure
/// ratio. Flown, more cooling air also slows the shaft, and the lower pressure ratio takes back more fuel per thrust than the
/// air saved, and air flow with it.
#[test]
fn p4_the_sign_flips_at_the_design_throttle() {
    let (reset, fixed) = (page(10.0, 1500.0, Air::ReSet), page(10.0, 1500.0, Air::Fixed));
    let (mut thrust, mut tsfc, mut metal, mut size, mut sides) = (0, 0, 0, 0, [0, 0]);
    let hit = |ok: bool, n: &mut i32| { if ok { *n += 1 } if ok { "HIT " } else { "MISS" } };
    for tt4 in [1200.0, 1300.0, 1400.0, 1600.0, 1700.0, 1800.0] {
        let (a, b) = (reset.try_steady(&cruise(), tt4, &cmap()).unwrap(), fixed.try_steady(&cruise(), tt4, &cmap()).unwrap());
        let above = tt4 > 1500.0;
        sides[above as usize] += 1;
        let (df, ds) = (100.0 * rel(a.inst.thrust, b.inst.thrust), 100.0 * rel(a.tsfc(), b.tsfc()));
        println!("P4 {} {tt4}: thrust {df:+.2} % (per kg of air {:+.2} %)", hit(if above { df < 0.0 } else { df > 0.0 }, &mut thrust),
                 100.0 * rel(a.inst.sp_thrust, b.inst.sp_thrust));
        println!("P4 {} {tt4}: TSFC {ds:+.3} %, pi_c {:.2} against {:.2}", hit(if above { ds < 0.0 } else { ds > 0.0 }, &mut tsfc),
                 a.inst.pi_c, b.inst.pi_c);
        if above {
            let per = b.hottest().1 / (tt4 - 1500.0) * 100.0;
            println!("P4 {} {tt4}: fixed metal {:+.1} K over, {per:.1} per 100 K", hit((40.0..=160.0).contains(&per), &mut metal), b.hottest().1);
        }
        if tt4 == 1600.0 { println!("P4 {} 1600: size {df:+.2} % against -1 to -5", hit((-5.0..=-1.0).contains(&df), &mut size)) }
        // Why: the two effects taken one at a time, as designs (air alone at the fixed engine's pressure ratio; then the
        // pressure ratio). The air alone keeps P1's sign; the pressure ratio's is the opposite and larger.
        let tsfc_of = |pi: &Flown, air: &Flown| {
            let s = Settings { eta_c: pi.inst.eta_c, ..design(GasModel::ThermallyPerfect, pi.inst.pi_c, tt4) };
            try_design_at_shares(&s.gas.gas(), s.pi_c, tt4, s.losses(), &Charge { taps: false, ..film() }, &cruise(), s.mdot, &air.shares())
                .unwrap().performance.tsfc
        };
        let (air, ratio) = (rel(tsfc_of(&b, &a), tsfc_of(&b, &b)), rel(tsfc_of(&a, &a), tsfc_of(&b, &a)));
        println!("        as designs: the air alone {:+.2} %, the pressure ratio {:+.2} %", 100.0 * air, 100.0 * ratio);
        assert!((air < 0.0) == above && (ratio > 0.0) == above && ratio.abs() > air.abs());
    }
    println!("P4: thrust {thrust} of 6, TSFC {tsfc} of 6, metal {metal} of 3, size {size} of 1");
    assert!(sides == [3, 3], "vacuous");
    assert_eq!((thrust, tsfc, metal, size), (6, 0, 3, 0), "P4: the first run's score moved");
}

/// P8 — the exit-air valve on the near-rule designs. The full scan (5 K, 700–2400 K, 36 flights, seven minutes on four
/// cores) is `scratch-archive/rung112/valve_scan.rs`, its output `valve_scan.txt`; here every switch it found is flown again:
/// the tap feeds just below, nothing balances in the middle, exit air feeds just above. Changes on a vane that takes no air
/// yet (the 1240 K design's nine: its vane 2 begins on exit air) are not switches: nothing was being fed.
///
/// **(b) holds, (a) does not**, for P4's reason: the estimate priced the switch at a held pressure ratio; flown, the exit
/// air's extra compressor work also slows the shaft, and most of the thrust lost is AIR FLOW.
#[test]
fn p8_the_valve_is_a_thin_gap_but_not_a_small_step() {
    let text = include_str!("../../docs/plans/scratch-archive/rung112/valve_scan.txt");
    let (mut cases, mut flight) = (Vec::new(), [0.0; 4]);
    let (mut quiet, mut flights) = (0, 0);
    for l in text.lines() {
        if let Some(h) = l.strip_prefix("pi ") {
            let head = h.split(':').next().unwrap().replace(" design ", " ").replace(" K, ", " ").replace(" km Mach ", " ");
            for (x, w) in flight.iter_mut().zip(head.split(' ')) { *x = w.parse().unwrap() }
            flights += 1;
        } else if let Some(z) = l.trim().strip_prefix("zone ") {
            let (a, rest) = z.split_once("..").unwrap();
            cases.push((flight, a.parse::<f64>().unwrap(), rest.split(' ').next().unwrap().parse::<f64>().unwrap()));
        } else if l.contains("no zone") { quiet += 1 }
    }
    assert_eq!((flights, quiet, cases.len()), (36, 9, 45));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|sc| for _ in 0..4 {
        sc.spawn(|| while let Some(&([pi, tt4, km, m0], lo, hi)) = cases.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            let (e, fl) = (page(pi, tt4, Air::ReSet), at(km, m0));
            let run = |t: f64| e.try_steady(&fl, t, &cmap());
            // The archive prints two decimals of a 0.01 K bracket.
            let (a, b) = (run(lo - 0.01).unwrap(), run(hi + 0.02).unwrap());
            let turned: Vec<usize> = (0..6).filter(|r| a.rows[*r].on_exit_air != b.rows[*r].on_exit_air).collect();
            assert!(turned.len() == 1 && b.rows[turned[0]].on_exit_air && a.rows[turned[0]].share > 0.0, "{pi} {km} {m0} {lo}");
            match run(0.5 * (lo + hi)) { Err(x) => assert!(x.0.contains(AT_SWITCH)), Ok(_) => panic!("{pi} {km} {m0}: balances inside the gap") }
            done.lock().unwrap().push((pi, km, m0, lo, hi - lo, 100.0 * rel(b.inst.thrust, a.inst.thrust), 100.0 * rel(b.inst.mdot_air, a.inst.mdot_air)));
        });
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by(|a, b| a.partial_cmp(b).unwrap());
    for (pi, km, m0, lo, w, df, dm) in &done {
        println!("P8 {} pi {pi} {km} km Mach {m0}, {lo:.1} K: thrust {df:+.3} % (air flow {dm:+.3} %), gap {w:.2} K",
                 if df.abs() <= 0.3 { "HIT " } else { "MISS" });
        assert!(*df < 0.0 && dm / df > 0.5);
    }
    let (small, thin) = (done.iter().filter(|d| d.5.abs() <= 0.3).count(), done.iter().filter(|d| d.4 <= 10.0).count());
    println!("P8: (a) {small} of {}, (b) {thin} of {}", done.len(), done.len());
    assert_eq!((small, thin, done.len()), (9, 45, 45), "P8: the first run's score moved");
}
