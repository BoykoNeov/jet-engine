//! RUNG 112 — THE COOLING AIR CHARGED, part 3: two shafts and the turbofan at the design point (`src/charged_two.rs`).
//! Anchor: `docs/plans/rung112-anchor-cooling-charged.md` — § 3.3's gates and P7 of § 4.2, its bars frozen before this code
//! existed (`cargo test --release --test rung112_two -- --nocapture` prints every cell).

use turbojet::charged_cooling::{try_charged_design, Charge, Path, TAP_MARGIN};
use turbojet::charged_two::{lp_compressor_stages, try_two_shaft_at_shares, try_two_shaft_design, try_two_shaft_design_placed,
                            TwoShaftDesign};
use turbojet::gas::Abort;
use turbojet::metal_temperature::MetalLimit;
use turbojet::sandbox::{FlySettings, GasModel, NozzleMode, Settings};
use turbojet::sandbox_two_shaft::two_shafts;
use turbojet::turbofan::{build_turbofan, TurbofanResult, NO_CORE_PRESSURE};

fn design(gas: GasModel, alpha: f64, tt4: f64) -> Settings { Settings { gas, alpha, tt4, ..Settings::defaults() } }
fn film() -> Charge { Charge::default() }
fn charged(s: &Settings, ch: &Charge) -> Result<TwoShaftDesign, Abort> {
    try_two_shaft_design(&s.gas.gas(), s.pi_c, s.tt4, s.losses(), s.fan(), ch, &s.flight(), s.mdot)
}
fn uncooled(s: &Settings) -> TurbofanResult {
    build_turbofan(s.gas.gas(), s.pi_c, s.tt4, s.p0, s.losses(), s.fan()).try_run(&s.flight(), s.mdot).unwrap()
}
fn at_shares(s: &Settings, ch: &Charge, eps: &[f64]) -> TwoShaftDesign {
    try_two_shaft_at_shares(&s.gas.gas(), s.pi_c, s.tt4, s.losses(), s.fan(), ch, &s.flight(), s.mdot, eps).unwrap()
}
fn rel(a: f64, b: f64) -> f64 { a / b - 1.0 }

/// Gate 4 on two shafts: the whole engine's energy closes, both streams, every gas, cruise and standing, three nozzles.
#[test]
fn the_engines_energy_closes_on_every_gas() {
    let (mut lp, mut wall) = (0, 0);
    for gas in GasModel::ALL {
        for alpha in [0.0, 3.0, 6.0] {
            for (tt4, nozzle) in [(1300.0, NozzleMode::Expanded), (1500.0, NozzleMode::Convergent), (1800.0, NozzleMode::Convergent)] {
                for standing in [false, true] {
                    let mut s = Settings { nozzle, ..design(gas, alpha, tt4) };
                    if standing { (s.t0, s.p0, s.m0, s.p_exit) = (288.15, 101_325.0, 0.0, 101_325.0) }
                    let d = match charged(&s, &Charge { pre_swirl: 0.0, ..film() }) {
                        Ok(d) => d,
                        // The fan's own wall: a cool core under a big bypass stream.
                        Err(e) => { assert!(e.0 == NO_CORE_PRESSURE && alpha == 6.0 && tt4 == 1300.0, "{}", e.0); wall += 1; continue }
                    };
                    assert!(d.energy_closure().abs() < 1e-6, "{gas:?} {alpha} {tt4}: {:.2e}", d.energy_closure());
                    lp += usize::from(d.paths[1] == Path::Split);
                    if tt4 >= 1500.0 { assert!(d.spin_up[0] / (d.fuel() * 43.0e6) > 1e-4) }
                }
            }
        }
    }
    assert!(lp > 20 && wall <= 10, "the LP turbine split {lp} times; refused {wall}");
}

/// Gates 5 and 9: no air anywhere is today's run, bit for bit; a trace of air lands on it.
#[test]
fn no_air_is_todays_engine_and_a_trace_of_air_lands_on_it() {
    for gas in GasModel::ALL {
        for alpha in [0.0, 3.0] {
            let s = design(gas, alpha, 990.0);
            let (d, r) = (charged(&s, &film()).unwrap(), uncooled(&s));
            assert!(d.paths == [Path::Uncooled; 2] && d.total_share == 0.0);
            assert!(d.performance.specific_thrust == r.core.performance.specific_thrust && d.performance.tsfc == r.core.performance.tsfc
                    && d.v9 == r.core.v9 && d.station("5").pt == r.core.station("5").pt && d.core_thrust == r.core_thrust);
            let hot = design(gas, alpha, 1500.0);
            let (d, r) = (at_shares(&hot, &film(), &[1e-9; 6]), uncooled(&hot));
            let off = rel(d.performance.specific_thrust, r.core.performance.specific_thrust);
            // The equilibrium mixer re-balances its gas (D18): a hair of warming, not a jump.
            assert!(off.abs() < if gas == GasModel::Equilibrium { 1e-3 } else { 2e-7 }, "{gas:?} {alpha}: {off:.1e}");
        }
    }
}

/// Gate 12 and D45: every row at its limit or dry within it; every tap on an HP-compressor stage with 2 % to spare; the
/// opening design's five compressor stages, now drawn 1 + 4.
#[test]
fn metal_taps_and_stages() {
    let ch = Charge { tol: 1e-11, ..film() };
    let mut tapped = 0;
    for (alpha, pi_f, pi_c) in [(0.0, 1.6, 10.0), (6.0, 1.6, 10.0), (0.0, 3.0, 12.0), (2.0, 2.5, 25.0)] {
        for tt4 in [1300.0, 1500.0, 1800.0] {
            for n in 2..=5 {
                let s = Settings { pi_f, pi_c, ..design(GasModel::Perfect, alpha, tt4) };
                let Ok(d) = charged(&s, &Charge { stages: n, ..ch }) else { panic!("{alpha} {pi_f} {pi_c} {tt4} n {n}") };
                let k = d.compressor.as_ref().unwrap();
                assert!(k.pt.iter().all(|p| *p > d.station("25").pt) && k.pt[k.len() - 1] == d.station("3").pt);
                for (r, x) in d.rows.iter().enumerate() {
                    if x.share > 0.0 { assert!((x.metal - x.limit).abs() < 1e-4) } else { assert!(x.metal <= x.limit + 1e-4) }
                    if let Some(t) = x.tap {
                        tapped += 1;
                        assert!(r % 2 == 0 && r > 0 && x.coolant_pt == k.pt[t - 1] && x.coolant_pt > d.station("25").pt);
                        assert!(x.coolant_pt >= (1.0 + TAP_MARGIN) * d.stages[r / 2].inlet.pt);
                    }
                }
            }
        }
    }
    assert!(tapped > 40, "{tapped}");
    let d = charged(&design(GasModel::Perfect, 0.0, 1500.0), &ch).unwrap();
    assert_eq!((lp_compressor_stages(&d).unwrap(), d.compressor.as_ref().unwrap().len()), (1, 4));
    assert_eq!((d.rows[2].tap, d.rows[4].tap), (Some(2), Some(2)));
}

/// An INDEPENDENT route: the anchor's two-shaft hand route (`scratch-archive/rung112/hand_two_shafts.py`, written before this
/// code) on this model's perfect-gas constants (`hand_two_on_model_constants.py`). `(Tt4, bypass, fan ratio, n, k, thrust,
/// TSFC mg/(N.s), air %, HP blade speed, LP blade speed, coolants of vanes 2, 3, 4)`. It uses one polytropic turbine efficiency
/// for every rotor, hence 1e-3 on the performance; the air, the blade speeds and the taps owe nothing to that.
#[test]
#[allow(clippy::type_complexity)]
fn the_hand_route_agrees_on_the_perfect_gas() {
    let cells: [(f64, f64, f64, usize, f64, [f64; 5], &[f64]); 6] = [
        (1500.0, 0.0, 1.6, 3, 0.5, [705.431, 29.8829, 5.8414, 362.72, 106.47], &[460.1, 460.1]),
        (1500.0, 6.0, 1.6, 3, 0.5, [142.006, 21.3168, 5.3522, 362.08, 284.66], &[460.1, 395.8]),
        (1800.0, 0.0, 1.6, 3, 0.0, [814.146, 31.9078, 13.3488, 374.18, 107.58], &[524.4, 524.4]),
        (1800.0, 6.0, 1.6, 4, 0.5, [167.564, 22.2095, 13.1053, 371.38, 233.84], &[524.4, 460.1, 395.8]),
        (1500.0, 2.0, 2.5, 3, 0.5, [297.074, 23.6498, 5.8552, 325.93, 268.72], &[519.6, 450.4]),
        (2100.0, 0.0, 1.6, 2, 0.5, [926.440, 33.7468, 17.0364, 375.58, 151.87], &[524.4]),
    ];
    for (tt4, alpha, pi_f, n, k, [f, tsfc, air, uh, ul], taps) in cells {
        let s = Settings { pi_f, ..design(GasModel::Perfect, alpha, tt4) };
        let d = charged(&s, &Charge { stages: n, pre_swirl: k, ..film() }).unwrap();
        assert!(rel(d.performance.specific_thrust, f).abs() < 1e-3 && rel(d.performance.tsfc * 1e6, tsfc).abs() < 1e-3);
        assert!((100.0 * d.total_share - air).abs() < 3e-4 && (d.blade_speed[0] - uh).abs() < 0.01 && (d.blade_speed[1] - ul).abs() < 0.01);
        assert!(taps.iter().enumerate().all(|(j, t)| (d.rows[2 * j + 2].coolant_tt - t).abs() < 0.1), "{tt4} {alpha} taps");
    }
}

/// D36: the same design with its taps carried from another gas; from its own gas it is the same design.
#[test]
fn taps_carry_to_another_gas() {
    for alpha in [0.0, 6.0] {
        let s = design(GasModel::Equilibrium, alpha, 1500.0);
        let place = charged(&s, &film()).unwrap().placement();
        for (gas, same) in [(GasModel::Equilibrium, true), (GasModel::ThermallyPerfect, false)] {
            let t = Settings { gas, ..s };
            let d = try_two_shaft_design_placed(&gas.gas(), t.pi_c, t.tt4, t.losses(), t.fan(), &film(), &t.flight(), t.mdot, &place).unwrap();
            let own = charged(&t, &film()).unwrap();
            let off = rel(d.performance.specific_thrust, own.performance.specific_thrust).abs();
            assert!(off < if same { 1e-6 } else { 1e-3 }, "{gas:?} {alpha}: {off:.1e}");
            assert!(d.rows.iter().zip(&own.rows).all(|(a, b)| a.tap == b.tap));
        }
    }
}

/// Gate 13 on two shafts, in words.
#[test]
fn what_cannot_be_built_is_refused_in_words() {
    let says = |s: &Settings, ch: &Charge, words: &str| match charged(s, ch) {
        Ok(_) => panic!("ran, but should say {words:?}"),
        Err(e) => assert!(e.0.contains(words), "{:?} does not say {words:?}", e.0),
    };
    let s = design(GasModel::ThermallyPerfect, 0.0, 1500.0);
    says(&s, &Charge { stages: 1, ..film() }, "at least one turbine stage on each shaft");
    says(&Settings { pi_c: 1.5, ..s }, &film(), "nothing is left");
    says(&Settings { alpha: 15.0, tt4: 1300.0, ..s }, &film(), NO_CORE_PRESSURE);
    says(&Settings { tt4: 2300.0, ..s }, &Charge { limit: MetalLimit::gauntner_1985(8.0), ..film() }, "one row may take");
}

/// P7 — what a fan, and a second shaft, change about the cooling bill (design points; `n` 3, `π_c` 10).
#[test]
fn p7_the_fan_and_the_split_turbine() {
    let (mut hits, mut of) = (0, 0);
    let mut score = |ok: bool, what: String| { of += 1; hits += usize::from(ok); println!("P7 {} {what}", if ok { "HIT " } else { "MISS" }) };
    for gas in [GasModel::Equilibrium, GasModel::ThermallyPerfect] {
        // (TSFC %, thrust %, air %) charged against uncooled; every cell flies two shafts and cools an LP row where it must.
        let cell = |alpha: f64, tt4: f64| {
            let s = design(gas, alpha, tt4);
            assert!(two_shafts(&FlySettings::at_design(s)));
            let (d, r) = (charged(&s, &film()).unwrap(), uncooled(&s));
            let lp: f64 = d.rows[2..].iter().map(|r| r.share).sum();
            (100.0 * rel(d.performance.tsfc, r.core.performance.tsfc),
             100.0 * rel(d.performance.specific_thrust, r.core.performance.specific_thrust), 100.0 * d.total_share, lp)
        };
        let (cold, hot) = (cell(6.0, 1200.0), cell(6.0, 1800.0));
        assert!(cold.2 > 0.0 && hot.3 > 0.0, "vacuous");
        score(cold.0 > 0.0, format!("{gas:?} (a) turbofan 1200 K: TSFC {:+.2} %", cold.0));
        score(hot.0 < 0.0, format!("{gas:?} (a) turbofan 1800 K: TSFC {:+.2} %", hot.0));
        let line: Vec<(f64, f64)> = (0..=12).map(|i| 1200.0 + 50.0 * i as f64).map(|t| (t, cell(6.0, t).0)).collect();
        let flips: Vec<f64> = line.windows(2).filter(|w| w[0].1 > 0.0 && w[1].1 <= 0.0).map(|w| w[0].0).collect();
        println!("        TSFC {}", line.iter().map(|(t, x)| format!("{t}: {x:+.2}")).collect::<Vec<_>>().join(", "));
        score(flips.len() == 1 && (1250.0..=1600.0).contains(&flips[0]), format!("{gas:?} (a) the sign changes above {flips:?} K"));
        let (fan, open) = (cell(6.0, 1500.0), cell(0.0, 1500.0));
        score(fan.0.abs() < open.0.abs() && open.0 < 0.0, format!("{gas:?} (a) 1500 K: the fan's TSFC {:+.2} % against {:+.2} %", fan.0, open.0));
        for tt4 in [1300.0, 1500.0, 1800.0] {
            let x = cell(0.0, tt4);
            assert!(tt4 < 1500.0 || x.3 > 0.0, "vacuous");
            score(x.0 <= -0.1, format!("{gas:?} (b) opening design {tt4} K: TSFC {:+.2} % (LP rows {:.2} % of the air)", x.0, 100.0 * x.3));
        }
        score((-13.0..=-2.1).contains(&open.1), format!("{gas:?} (b) 1500 K: thrust {:+.2} %", open.1));
        let s = Settings { pi_f: 1.0, ..design(gas, 0.0, 1500.0) };
        let one = 100.0 * try_charged_design(&gas.gas(), s.pi_c, s.tt4, s.losses(), &film(), &s.flight(), s.mdot).unwrap().total_share;
        score(open.2 < one, format!("{gas:?} (b) air: two shafts {:.2} %, one shaft {one:.2} %", open.2));
    }
    println!("P7: {hits} of {of}");
    assert_eq!((hits, of), (18, 18), "P7: the first run's score moved");
}
