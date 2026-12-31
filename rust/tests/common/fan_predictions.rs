//! RUNG 111 — the anchor's pre-registered predictions (§ 3), scored one engine design at a time.
//! One test program per design (`rung111_predictions_{0,2,6,10,6_default}.rs`), so that the gate can deal them to
//! different machines. The frozen counts of all five sit in [`FROZEN`], and add up to the whole grid's in [`WHOLE`].
#![allow(dead_code)]

use std::panic::{catch_unwind, AssertUnwindSafe};

use crate::charts::*;
use turbojet::engine::FlightCondition;
use turbojet::flown_turbofan::{FlownPoint, FlownStall};
use turbojet::gas::Gas;
use turbojet::map::ComponentMap;

// --- § 3: the predictions ------------------------------------------------------------------------------------------

const P_TT4: [f64; 7] = [1500.0, 1400.0, 1300.0, 1200.0, 1100.0, 1000.0, 900.0];
const P_FLIGHTS: [&str; 3] = ["cruise", "standing", "climb"];
fn p_flight(i: usize) -> FlightCondition { [cruise(), sls(), climb()][i] }

/// One scored point: the charted engine with both stall margins, the P1 isolation (`πcH` with both fan efficiencies
/// −0.01 over `πcH` as flown, at the point's own `(Tt2, pt2, Tt4, f, pt4)`), and the fan nozzle's state.
#[derive(Clone, Debug)]
struct PCell {
    st: Result<FlownStall, String>,
    p1: Option<f64>,
}

fn guarded<T>(f: impl FnOnce() -> Result<T, turbojet::gas::Abort>) -> Result<T, String> {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(Ok(x)) => Ok(x),
        Ok(Err(e)) => Err(e.0),
        Err(_) => Err("PANIC".into()),
    }
}

/// Every count one design's score freezes: `[HIT, MISS]` for the claims, plain counts for the refusals.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counts {
    pub refused: usize,
    pub p1: [usize; 2], pub p1z: [usize; 2],
    pub p2a: [usize; 2], pub p2b: [usize; 2],
    pub p3: [usize; 2], pub p3z: [usize; 2],
    pub p4n: [usize; 2], pub p4m: [usize; 2],
    pub p5f: [usize; 2], pub p5h: [usize; 2],
    pub p6: [usize; 2],
    /// Charted refusals where the flat-chart engine flies; the flat-chart engine's own refusals.
    pub flat: [usize; 2],
    /// P1's fan points: refused; lowered but under the 1e-4 bar.
    pub p1_refused: [usize; 2],
    /// Refusals among the MISSes of P2(b), P3, P4, P5, P6.
    pub refusals: [usize; 5],
}

/// The whole grid's, FROZEN at the first run (2026-12-03), HIT / MISS; a refused point scores MISS (anchor § 3). What each
/// MISS means is `docs/rung111-spec.md` § 3's. The refusal splits were measured the same day (the second run): the 73
/// charted refusals are 54 where the FLAT engine refuses too (rung 110's own standing edge) and 19 where only the shaped
/// charts do.
pub const WHOLE: Counts = Counts {
    refused: 73, p1: [1385, 127], p1z: [0, 378], p2a: [226, 108], p2b: [359, 73], p3: [179, 253], p3z: [216, 0],
    p4n: [161, 55], p4m: [89, 127], p5f: [162, 6], p5h: [138, 30], p6: [1727, 73],
    flat: [19, 6], p1_refused: [73, 54], refusals: [73, 37, 55, 6, 73],
};

/// One design's, in the order of [`DESIGNS`]; read off the whole-grid run, whose printed lines the five programs repeat.
pub const FROZEN: [Counts; 5] = [
    Counts {
        refused: 0, p1: [0, 0], p1z: [0, 378], p2a: [0, 0], p2b: [0, 0],
        p3: [0, 0], p3z: [216, 0], p4n: [0, 0], p4m: [0, 0], p5f: [0, 0],
        p5h: [0, 0], p6: [360, 0], flat: [0, 0], p1_refused: [0, 0], refusals: [0, 0, 0, 0, 0],
    },
    Counts {
        refused: 36, p1: [342, 36], p1z: [0, 0], p2a: [0, 108], p2b: [72, 36],
        p3: [0, 0], p3z: [0, 0], p4n: [36, 18], p4m: [36, 18], p5f: [38, 4],
        p5h: [24, 18], p6: [324, 36], flat: [0, 4], p1_refused: [36, 0], refusals: [36, 0, 18, 4, 36],
    },
    Counts {
        refused: 18, p1: [360, 18], p1z: [0, 0], p2a: [90, 0], p2b: [90, 18],
        p3: [54, 90], p3z: [0, 0], p4n: [36, 18], p4m: [36, 18], p5f: [40, 2],
        p5h: [32, 10], p6: [342, 18], flat: [0, 2], p1_refused: [18, 0], refusals: [18, 18, 18, 2, 18],
    },
    Counts {
        refused: 15, p1: [327, 51], p1z: [0, 0], p2a: [54, 0], p2b: [93, 15],
        p3: [57, 87], p3z: [0, 0], p4n: [39, 15], p4m: [3, 51], p5f: [42, 0],
        p5h: [42, 0], p6: [345, 15], flat: [15, 0], p1_refused: [15, 36], refusals: [15, 15, 15, 0, 15],
    },
    Counts {
        refused: 4, p1: [356, 22], p1z: [0, 0], p2a: [82, 0], p2b: [104, 4],
        p3: [68, 76], p3z: [0, 0], p4n: [50, 4], p4m: [14, 40], p5f: [42, 0],
        p5h: [40, 2], p6: [356, 4], flat: [4, 0], p1_refused: [4, 18], refusals: [4, 4, 4, 0, 4],
    },
];

/// The five designs' frozen counts add up to the whole grid's, and each two-sided claim is scored somewhere (anchor § 3).
pub fn frozen_counts_add_up() {
    fn add<const N: usize>(a: [usize; N], b: [usize; N]) -> [usize; N] { std::array::from_fn(|i| a[i] + b[i]) }
    let sum = FROZEN.iter().fold(Counts::default(), |a, b| Counts {
        refused: a.refused + b.refused,
        p1: add(a.p1, b.p1), p1z: add(a.p1z, b.p1z), p2a: add(a.p2a, b.p2a), p2b: add(a.p2b, b.p2b),
        p3: add(a.p3, b.p3), p3z: add(a.p3z, b.p3z), p4n: add(a.p4n, b.p4n), p4m: add(a.p4m, b.p4m),
        p5f: add(a.p5f, b.p5f), p5h: add(a.p5h, b.p5h), p6: add(a.p6, b.p6), flat: add(a.flat, b.flat),
        p1_refused: add(a.p1_refused, b.p1_refused), refusals: add(a.refusals, b.refusals),
    });
    assert_eq!(sum, WHOLE);
    assert!(sum.p2a[0] + sum.p2a[1] >= 1, "P2(a) is VACUOUS: no cruise step with the fan nozzle choked at both ends");
}

/// Score design `d` of [`DESIGNS`] on both gases, all nine chart pairs, three flights and seven throttles.
pub fn score(d: usize) {
    let fans = || (d >= 1).then_some(d).into_iter(); // the designs with a fan: this one, or none
    let p_gases: [(&str, fn() -> Gas); 2] = [("thermally_perfect", Gas::thermally_perfect),
                                            ("equilibrium", Gas::reacting_equilibrium)];
    // grid[gas][design][shape pair][flight][tt4]; flat[gas][design][flight][tt4]
    type Grid = Vec<Vec<Vec<Vec<Vec<PCell>>>>>;
    let mut grid: Grid = vec![vec![vec![]; DESIGNS.len()]; 2];
    let mut flat: Vec<Vec<Vec<Vec<Result<FlownPoint, String>>>>> = vec![vec![vec![]; DESIGNS.len()]; 2];
    let shape_list = shapes();
    std::thread::scope(|sc| {
        let mut hs = vec![];
        for (gi, &(_, g)) in p_gases.iter().enumerate() {
            for (di, (alpha, pi_f)) in [(d, DESIGNS[d])] {
                hs.push((gi, di, sc.spawn(move || {
                    let mut pairs = vec![];
                    for (_, fm) in shape_list {
                        for (_, hm) in shape_list {
                            let ft = fly(g, alpha, pi_f, fm, hm);
                            let mut weak = fly(g, alpha, pi_f, fm, hm);
                            if let Some(b) = weak.core_mut() {
                                b.eta_lpc -= 0.01;
                                if let Some(fh) = b.fan.as_mut() { fh.bypass.eta_f -= 0.01 }
                            }
                            let mut flights = vec![];
                            for fi in 0..3 {
                                let fl = p_flight(fi);
                                let mut row = vec![];
                                for tt4 in P_TT4 {
                                    let st = guarded(|| ft.try_stall(&fl, tt4));
                                    let p1 = st.as_ref().ok().and_then(|s| p1_isolation(&ft, &weak, &s.point, &fl, tt4));
                                    row.push(PCell { st, p1 });
                                }
                                flights.push(row);
                            }
                            pairs.push(flights);
                        }
                    }
                    let ft = fly(g, alpha, pi_f, ComponentMap::flat(), ComponentMap::flat());
                    let flat_rows: Vec<Vec<Result<FlownPoint, String>>> = (0..3).map(|fi| {
                        P_TT4.iter().map(|&t| guarded(|| ft.try_match(&p_flight(fi), t))).collect()
                    }).collect();
                    (pairs, flat_rows)
                })));
            }
        }
        for (gi, di, h) in hs {
            let (pairs, flat_rows) = h.join().expect("a prediction thread panicked");
            grid[gi][di] = pairs;
            flat[gi][di] = flat_rows;
        }
    });

    let names = shapes().map(|(n, _)| n);
    let pair_name = |si: usize| format!("{}/{}", names[si / 3], names[si % 3]);
    let tag = |gi: usize, di: usize, si: usize, fi: usize| {
        format!("{} ({},{}) {} {}", p_gases[gi].0, DESIGNS[di].0, DESIGNS[di].1, pair_name(si), P_FLIGHTS[fi])
    };
    let mut refused = 0;
    for gi in 0..2 { for di in [d] { for si in 0..9 { for fi in 0..3 { for (ti, c) in grid[gi][di][si][fi].iter().enumerate() {
        match &c.st {
            Ok(s) => println!("PT {} Tt4 {:.0}: alpha {:.4} pi_f {:.4} pi_cH {:.4} | fan n {:.4} phi {:.4} SM {:+.4} | \
                               HP n {:.4} phi {:.4} SM {:+.4} | core choked {} fan choked {:?} | TSFC {:.4e} | P1 {:+.3e}",
                              tag(gi, di, si, fi), P_TT4[ti], s.point.alpha, s.point.pi_f, s.point.pi_hpc,
                              s.point.n_fan_corr, s.point.phi_fan, s.fan.value(), s.point.n_hp_corr, s.point.phi_hp,
                              s.hp.value(), s.point.core_choked(p_flight(fi).p0), s.point.fan_choked(p_flight(fi).p0),
                              s.point.performance.tsfc, c.p1.unwrap_or(f64::NAN)),
            Err(e) => { refused += 1; println!("PT {} Tt4 {:.0}: REFUSED {}", tag(gi, di, si, fi), P_TT4[ti],
                                               e.chars().take(120).collect::<String>()) }
        }
    } } } } }
    println!("points: {} flown, {refused} refused", 2 * 9 * 3 * 7 - refused);

    // P1 — the second arrow.
    let (mut p1, mut p1z) = ([0usize; 2], [0usize; 2]);
    let (mut p1_refused, mut p1_neg_under_bar) = (0usize, 0usize);
    for gi in 0..2 { for di in [d] { for si in 0..9 { for fi in 0..3 { for c in &grid[gi][di][si][fi] {
        let v = c.p1;
        if DESIGNS[di].0 > 0.0 {
            p1[usize::from(!matches!(v, Some(x) if x <= -1e-4))] += 1;
            if c.st.is_err() { p1_refused += 1 }
            if matches!(v, Some(x) if x < 0.0 && x > -1e-4) { p1_neg_under_bar += 1 }
        } else {
            p1z[usize::from(v != Some(0.0))] += 1;
        }
    } } } } }
    println!("P1 the second arrow: fan points {} HIT / {} MISS ({p1_refused} refused, {p1_neg_under_bar} lowered but under the 1e-4 bar); bypass 0 unchanged {} HIT / {} MISS", p1[0], p1[1], p1z[0], p1z[1]);

    // P2 — the fan's own nozzle.
    let (mut p2a, mut p2b) = ([0usize; 2], [0usize; 2]);
    let mut p2b_refused = 0;
    for gi in 0..2 { for di in fans() { for si in 0..9 {
        let cr = &grid[gi][di][si][0];
        for k in 0..6 {
            match (&cr[k].st, &cr[k + 1].st) {
                (Ok(a), Ok(b)) if a.point.fan_choked(cruise().p0) == Some(true)
                                  && b.point.fan_choked(cruise().p0) == Some(true) => {
                    let ok = b.point.phi_fan >= a.point.phi_fan - 1e-9;
                    if !ok { println!("P2a MISS {} {}→{}: phi {:.6} → {:.6}", tag(gi, di, si, 0), P_TT4[k], P_TT4[k + 1],
                                      a.point.phi_fan, b.point.phi_fan) }
                    p2a[usize::from(!ok)] += 1;
                }
                (Ok(_), Ok(_)) => {}
                _ => p2a[1] += 1,
            }
        }
        let sl = &grid[gi][di][si][1];
        for k in 0..6 {
            let ok = matches!((&sl[k].st, &sl[k + 1].st), (Ok(a), Ok(b)) if b.point.phi_fan < a.point.phi_fan);
            if sl[k].st.is_err() || sl[k + 1].st.is_err() { p2b_refused += 1 }
            if !ok { println!("P2b MISS {} {}→{}", tag(gi, di, si, 1), P_TT4[k], P_TT4[k + 1]) }
            p2b[usize::from(!ok)] += 1;
        }
    } } }
    println!("P2 a fan's nozzle sets its exposure: (a) cruise, choked {} HIT / {} MISS; (b) standing {} HIT / {} MISS",
             p2a[0], p2a[1], p2b[0], p2b[1]);

    // P3 — which compressor is nearest stall at part throttle.
    let (mut p3, mut p3z) = ([0usize; 2], [0usize; 2]);
    let mut p3_flights = [0usize; 2];
    let mut p3_refused = 0;
    for gi in 0..2 { for di in [d] { for si in 0..9 { for fi in 0..3 { for ti in 3..7 {
        let c = &grid[gi][di][si][fi][ti];
        if DESIGNS[di] == (0.0, 1.6) {
            let ok = matches!(&c.st, Ok(s) if s.fan.value() < s.hp.value());
            p3z[usize::from(!ok)] += 1;
        } else if DESIGNS[di].0 >= 6.0 && fi < 2 {
            p3_flights[fi] += 1;
            if c.st.is_err() { p3_refused += 1 }
            let ok = matches!(&c.st, Ok(s) if if fi == 0 { s.hp.value() < s.fan.value() }
                                              else { s.fan.value() < s.hp.value() });
            p3[usize::from(!ok)] += 1;
        }
    } } } } }
    println!("P3 nearest stall: fans (HP in cruise, fan standing) {} HIT / {} MISS; bypass 0 (the LP) {} HIT / {} MISS",
             p3[0], p3[1], p3z[0], p3z[1]);

    // P4 — Fig. 8-84 on charts with a fan.
    let (mut p4n, mut p4m) = ([0usize; 2], [0usize; 2]);
    let mut p4_refused = 0;
    for gi in 0..2 { for di in fans() { for si in 0..9 { for fi in 0..3 {
        let row = &grid[gi][di][si][fi];
        match (&row[0].st, &row[6].st) {
            (Ok(a), Ok(b)) => {
                let (a, b) = (&a.point, &b.point);
                let okn = a.n_fan_corr - b.n_fan_corr > a.n_hp_corr - b.n_hp_corr;
                let (mfa, mfb, mha, mhb) = (a.phi_fan * a.n_fan_corr, b.phi_fan * b.n_fan_corr,
                                            a.phi_hp * a.n_hp_corr, b.phi_hp * b.n_hp_corr);
                let okm = mfa - mfb > mha - mhb;
                if !(okn && okm) { println!("P4 {} speed {okn} flow {okm}: fan n {:.4}→{:.4} m {mfa:.4}→{mfb:.4}; \
                                             HP n {:.4}→{:.4} m {mha:.4}→{mhb:.4}", tag(gi, di, si, fi),
                                            a.n_fan_corr, b.n_fan_corr, a.n_hp_corr, b.n_hp_corr) }
                p4n[usize::from(!okn)] += 1;
                p4m[usize::from(!okm)] += 1;
            }
            _ => { p4n[1] += 1; p4m[1] += 1; p4_refused += 1 }
        }
    } } } }
    println!("P4 Fig. 8-84 with a fan: speed {} HIT / {} MISS; flow {} HIT / {} MISS", p4n[0], p4n[1], p4m[0], p4m[1]);

    // P5 — the textbook's speeds are the flat chart's.
    let (mut p5f, mut p5h) = ([0usize; 2], [0usize; 2]);
    let mut p5w: [f64; 2] = [0.0, 0.0];
    let mut p5_refused = 0;
    for gi in 0..2 { for di in fans() { for fi in 0..3 { for r in &flat[gi][di][fi] {
        match r {
            Ok(p) => {
                let (df, dh) = ((p.n_fan_map - p.n_fan).abs(), (p.n_hp_map - p.n_hp).abs());
                p5w = [p5w[0].max(df), p5w[1].max(dh)];
                p5f[usize::from(!(df <= 0.005))] += 1;
                p5h[usize::from(!(dh <= 0.005))] += 1;
                if !(dh <= 0.005) { println!("P5 HP MISS {} ({},{}) {} Tt4 {}: chart {:.4} similarity {:.4}",
                                             p_gases[gi].0, DESIGNS[di].0, DESIGNS[di].1, P_FLIGHTS[fi], p.tt4,
                                             p.n_hp_map, p.n_hp) }
            }
            Err(_) => { p5f[1] += 1; p5h[1] += 1; p5_refused += 1 }
        }
    } } } }
    println!("P5 flat chart = textbook speeds: fan {} HIT / {} MISS (worst {:.4}); HP {} HIT / {} MISS (worst {:.4})",
             p5f[0], p5f[1], p5w[0], p5h[0], p5h[1], p5w[1]);

    // P6 — a chart only costs fuel.
    let mut p6 = [0usize; 2];
    let mut p6_refused = 0;
    for gi in 0..2 { for di in [d] { for si in 0..9 { for fi in 0..3 { for ti in 0..7 {
        if fi == 0 && ti == 0 { continue } // the design point
        let ok = match (&grid[gi][di][si][fi][ti].st, &flat[gi][di][fi][ti]) {
            (Ok(s), Ok(f)) => s.point.performance.tsfc >= f.performance.tsfc,
            _ => false,
        };
        if !ok { println!("P6 MISS {} Tt4 {}", tag(gi, di, si, fi), P_TT4[ti]) }
        if grid[gi][di][si][fi][ti].st.is_err() || flat[gi][di][fi][ti].is_err() { p6_refused += 1 }
        p6[usize::from(!ok)] += 1;
    } } } } }
    println!("P6 a chart only costs fuel: {} HIT / {} MISS", p6[0], p6[1]);

    // Vacuity guards (anchor § 3): each two-sided claim scored somewhere (P2(a)'s: `frozen_counts_add_up`).
    if DESIGNS[d].0 > 0.0 { assert!(p2b[0] + p2b[1] >= 1) }
    if DESIGNS[d].0 >= 6.0 { assert!(p3_flights[0] >= 1 && p3_flights[1] >= 1) }
    // Refusals, split from physics (spec § 3): every charted refusal, and whether the FLAT-chart engine flies there.
    let mut flat_flies_where_charted_refuses = 0;
    let mut flat_refused = 0;
    for gi in 0..2 { for di in [d] { for fi in 0..3 { for ti in 0..7 {
        let f_ok = flat[gi][di][fi][ti].is_ok();
        if !f_ok { flat_refused += 1; println!("FLAT REFUSED {} ({},{}) {} Tt4 {}", p_gases[gi].0, DESIGNS[di].0,
                                                DESIGNS[di].1, P_FLIGHTS[fi], P_TT4[ti]) }
        for si in 0..9 {
            if grid[gi][di][si][fi][ti].st.is_err() && f_ok { flat_flies_where_charted_refuses += 1 }
        }
    } } } }
    println!("refusals: charted {refused} (flat flies at {flat_flies_where_charted_refuses} of them); flat {flat_refused} of 42");
    let refused_in = |claim: &str, n: usize| println!("  {claim}: {n} of its MISSes are refusals");
    refused_in("P1 fan points", p1_refused);
    refused_in("P2(b)", p2b_refused);
    refused_in("P3 (fans)", p3_refused);
    refused_in("P4 (both halves)", p4_refused);
    refused_in("P5 (flat-chart refusals, both halves)", p5_refused);
    refused_in("P6", p6_refused);
    let counts = Counts {
        refused, p1, p1z, p2a, p2b, p3, p3z, p4n, p4m, p5f, p5h, p6,
        flat: [flat_flies_where_charted_refuses, flat_refused], p1_refused: [p1_refused, p1_neg_under_bar],
        refusals: [p2b_refused, p3_refused, p4_refused, p5_refused, p6_refused],
    };
    println!("COUNTS {counts:?}");
    assert_eq!(counts, FROZEN[d]);
}
