//! Rung 118, the chart alone: two compressor charts read off NASA's tests. Anchor: `docs/plans/rung118-anchor-measured-charts.md`, § 3.
//! No engine flies on them here. Each gate prints what it measured.

use turbojet::map::ComponentMap;
use turbojet::measured_chart::{MeasuredChart, Pairing, Place};

fn both() -> [&'static MeasuredChart; 2] { [MeasuredChart::fan(), MeasuredChart::core()] }

fn table(text: &str) -> Vec<Vec<String>> {
    text.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).skip(1)
        .map(|l| l.trim_end().split('\t').map(str::to_string).collect()).collect()
}

/// The chart at a speed between two tested ones: `(β, n)` on a grid that misses the readings as well as hitting the lines.
fn grid(c: &MeasuredChart, nb: usize, nn: usize) -> Vec<Place> {
    let (lo, hi) = c.speeds();
    let mut v = Vec::new();
    for i in 0..=nb {
        for j in 0..=nn {
            v.push(c.at(i as f64 / nb as f64, lo + (hi - lo) * j as f64 / nn as f64).unwrap());
        }
    }
    v
}

/// Gate 2, the chart's half: the design point is the reference reading, and is found from its own flow and rise.
#[test]
fn the_design_point_is_the_reference_reading() {
    for c in both() {
        let p = c.find(1.0, 1.0).unwrap();
        println!("{}: {p:?}", c.name);
        for v in [p.n, p.phi, p.psi] { assert!((v - 1.0).abs() < 1e-8, "{v}"); }
        assert!(p.deta.abs() < 1e-8);
        // An engine's own rounding must not push its design point off the chart's top edge.
        for e in [-1e-9, 1e-9] { assert!(c.find(1.0 + e, 1.0 + e).is_ok() && c.find(1.0 - e, 1.0 + e).is_ok()); }
    }
}

/// Gate 3, the fan: every tabulated row, looked up by its own flow and temperature rise alone, comes back.
#[test]
fn every_row_of_the_fan_reads_back() {
    let c = MeasuredChart::fan();
    let (mut dt, mut de, mut dp) = (0.0f64, 0.0f64, 0.0f64);
    let rows = table(include_str!("../data/nasa_two_stage_fan.tsv"));
    assert_eq!(rows.len(), 21);
    for r in rows {
        let x = |i: usize| r[i].parse::<f64>().unwrap();
        let (pr, tr, eta, flow, pct) = (x(2), x(3), x(4), x(5), x(6));
        let s = pct / 100.3;
        // At the line's own n: the reading's spread about its line's mean speed is taken out by the scaling.
        let line = c.lines.iter().min_by(|a, b| (a.n - s).abs().total_cmp(&(b.n - s).abs())).unwrap();
        assert!((line.n - s).abs() < 0.005);
        let p = c.find(flow / 34.266 / s * line.n, (tr - 1.0) / 0.337 / (s * s) * line.n * line.n).unwrap();
        assert!((p.n - line.n).abs() < 1e-6, "reading {}: n {} on a line at {}", r[1], p.n, line.n);
        let (t, e) = (1.0 + p.psi * s * s * 0.337, 0.841 + p.deta);
        dt = dt.max((t - tr).abs());
        de = de.max((e - eta).abs());
        dp = dp.max(((1.0 + e * (t - 1.0)).powf(3.5) / pr - 1.0).abs());
    }
    println!("fan: temperature ratio within {dt:.1e}, efficiency {de:.1e}, pressure ratio {:.2} %", 100.0 * dp);
    assert!(dt < 0.0005 && de < 0.0005, "the table's last digit");
    // The pressure ratio cannot be held to ITS last digit: the table's own three columns disagree by this much (γ 1.4).
    assert!(dp < 0.008, "{dp}");
}

/// Gate 3, 74A: every digitised pressure comes back; its temperature is made from the pressure, so this tests the reader only.
#[test]
fn every_pressure_of_74a_reads_back() {
    let c = MeasuredChart::core();
    let rows = table(include_str!("../data/nasa_74a_three_stage.tsv"));
    let (mut worst, mut seen) = (0.0f64, 0);
    let (eta_ref, top) = (0.8542, 29.36);
    let rise_ref = (4.357f64.powf(0.4 / 1.4) - 1.0) / eta_ref;
    for r in rows.iter().filter(|r| r[1] != "eff") {
        let (n, flow, pr) = (r[0].parse::<f64>().unwrap() / 100.0, r[2].parse::<f64>().unwrap(), r[3].parse::<f64>().unwrap());
        let line = c.lines.iter().find(|l| (l.n - n).abs() < 1e-9).unwrap();
        let gap = line.nodes.iter().filter(|a| (a.phi - flow / top / n).abs() < 1e-9).map(|a| {
            // `places`, not `find`: one reading sits in the fold of gate 4.
            let p = c.places(a.phi * n, a.psi * n * n).into_iter().find(|p| (p.n - n).abs() < 1e-6).unwrap();
            ((1.0 + (eta_ref + p.deta) * p.rise() * rise_ref).powf(3.5) - pr).abs()
        }).fold(f64::MAX, f64::min);
        worst = worst.max(gap);
        seen += 1;
    }
    println!("74A: {seen} pressures back within {worst:.1e}");
    assert_eq!(seen, 91);
    assert!(worst < 0.003, "the digitising error");
}

/// Gate 4: one speed for each flow and rise. Counted twice: by the search, and by the area a small step in `(β, n)` sweeps in
/// `(flow, rise)`, which changes sign where the chart folds over, whatever the search says. The fan has no fold. 74A has one, in the
/// last 6 % of its lines between 95 and 100 % speed: two digitised points stepping back. There `find` refuses and names both speeds (D4).
#[test]
fn each_flow_and_rise_has_one_speed() {
    for c in both() {
        let fan = std::ptr::eq(c, MeasuredChart::fan());
        // 74A's fold, and the sound points its two sheets lie over.
        let corner = |b: f64, n: f64| !fan && b > 0.93 && n > 0.949;
        let (mut off, mut many, mut apart) = (0.0f64, 0, 0.0f64);
        let all = grid(c, 307, 211);
        for p in &all {
            let got = c.places(p.m(), p.rise());
            assert!(!got.is_empty(), "{}: lost its own point {p:?}", c.name);
            if got.len() > 1 {
                many += 1;
                apart = apart.max(got[got.len() - 1].n - got[0].n);
                assert!(corner(p.beta, p.n), "{}: {got:?}", c.name);
                assert!(c.find(p.m(), p.rise()).unwrap_err().0.contains("the test does not say which"));
            }
            off = off.max(got.iter().map(|q| (q.n - p.n).abs()).fold(f64::MAX, f64::min));
        }
        let (lo, hi) = c.speeds();
        let (mut folded, mut from, h) = (0, (1.0f64, 1.0f64), 1e-6);
        for i in 0..2000 {
            for j in 0..200 {
                let (b, n) = ((i as f64 + 0.5) / 2000.0, lo + (hi - lo) * (j as f64 + 0.5) / 200.0);
                let (p, q, r) = (c.at(b, n).unwrap(), c.at(b + h, n).unwrap(), c.at(b, n + h).unwrap());
                let area = (q.m() - p.m()) * (r.rise() - p.rise()) - (r.m() - p.m()) * (q.rise() - p.rise());
                if area <= 0.0 {
                    folded += 1;
                    from = (from.0.min(b), from.1.min(n));
                    assert!(corner(b, n), "{}: folded at beta {b}, n {n}", c.name);
                }
            }
        }
        println!("{}: {} points, {many} with more than one speed (up to {apart:.4} apart), n back within {off:.1e}; folded {:.2} %, from {from:?}",
                 c.name, all.len(), folded as f64 / 4000.0);
        assert!(off < 1e-5, "{off}");
        assert_eq!(fan, many == 0 && folded == 0);
        assert!(apart < 0.005 && (folded as f64) < 0.0002 * 400_000.0);
    }
}

/// Gate 5, the chart's half: rung 34's formula, sampled as if it had been tested, inverts to what the formula itself gives, and the
/// gap closes as the samples are refined. The lines end at a different `φ` at each speed, as the real ones do.
#[test]
fn a_formula_sampled_as_a_test_comes_back() {
    let f = ComponentMap::surge_flow();
    let (td, mut last) = (1.5, f64::MAX);
    for k in [4usize, 8, 16, 32] {
        let lines = (0..=k).map(|j| {
            let n = 0.5 + 0.6 * j as f64 / k as f64;
            let (a, b) = (0.60 + 0.3 * n * n, 1.5 - 0.2 * n);
            let pts = (0..=2 * k).map(|i| {
                let phi = a + (b - a) * i as f64 / (2 * k) as f64;
                (phi, f.psi(phi), f.eta_c_at(0.0, phi, n))
            }).collect();
            (n, pts)
        }).collect();
        let c = MeasuredChart::from_lines("sampled", lines);
        let (mut dn, mut de) = (0.0f64, 0.0f64);
        for i in 0..40 {
            for j in 0..40 {
                let n = 0.53 + 0.54 * i as f64 / 39.0;
                let phi = 0.98 + 0.27 * j as f64 / 39.0;
                let (m, rise) = (phi * n, f.psi(phi) * n * n);
                let want = f.try_solve_n(m, 1.0 + rise * (td - 1.0), td).unwrap();
                let p = c.find(m, rise).unwrap();
                dn = dn.max((p.n - want).abs());
                de = de.max((p.deta - f.eta_c_at(0.0, m / want, want)).abs());
            }
        }
        println!("{k} gaps: speed within {dn:.1e}, efficiency {de:.1e}");
        // Straight pieces: half the step, a quarter of the error.
        assert!(dn.max(de) < 0.35 * last, "{dn} {de} after {last}");
        last = dn.max(de);
    }
    assert!(last < 1e-4, "{last}");
}

/// Gate 6: just outside each edge the refusal names that edge; just inside there is an answer.
#[test]
fn each_edge_refuses_by_name() {
    for c in both() {
        let (lo, hi) = c.speeds();
        let says = |m: f64, rise: f64, want: &str| {
            let e = c.find(m, rise).expect_err(want).0;
            assert!(e.starts_with("outside NASA's test") && e.contains(want), "wanted {want:?}, got: {e}");
        };
        for j in 1..40 {
            let n = lo + (hi - lo) * j as f64 / 40.0;
            let (s, e) = (c.at(0.0, n).unwrap(), c.at(1.0, n).unwrap());
            says(s.m() * 0.995, s.rise() * 1.005, "past the stall line");
            says(e.m() * 1.005, e.rise() * 0.995, "past the last reading");
            let b = j as f64 / 40.0;
            let (t, l) = (c.at(b, hi).unwrap(), c.at(b, lo).unwrap());
            says(t.m() * 1.005, t.rise() * 1.010, "faster than the fastest");
            says(l.m() * 0.995, l.rise() * 0.990, "slower than the slowest");
            assert!(c.find(t.m() * 0.997, t.rise() * 0.994).is_ok());
        }
        assert!(c.at(0.5, lo - 0.01).unwrap_err().0.contains("slower"));
        assert!(c.at(0.5, hi + 0.01).unwrap_err().0.contains("faster"));
        assert!(c.stall(0.3).is_err() && c.largest_phi(1.2).is_err() && c.at(f64::NAN, 0.8).is_err() && c.at(0.5, f64::NAN).is_err());
        assert!(c.find(f64::NAN, 1.0).is_err());
    }
}

/// The chart's own table, as the anchor's § 5 prints it (speed: stall `φ`, largest `φ`, best efficiency less the reference's).
#[test]
fn the_anchors_table() {
    let want: [&[(f64, f64, f64, f64)]; 2] = [
        &[(0.500, 0.770, 0.967, 0.034), (0.697, 0.814, 0.998, 0.022), (0.799, 0.828, 0.993, 0.030), (0.901, 0.908, 1.006, 0.021),
          (1.000, 0.982, 1.008, 0.005)],
        &[(0.500, 0.692, 0.941, 0.006), (0.600, 0.728, 0.955, 0.025), (0.700, 0.836, 0.970, 0.045), (0.800, 0.860, 1.026, 0.038),
          (0.850, 0.913, 1.095, 0.033), (0.900, 0.906, 1.076, 0.026), (0.950, 0.934, 1.075, 0.021), (1.000, 0.927, 1.035, 0.006)],
    ];
    for (c, w) in both().into_iter().zip(want) {
        assert_eq!(c.lines.len(), w.len());
        for (l, &(n, stall, most, best)) in c.lines.iter().zip(w) {
            let top = l.nodes.iter().map(|a| a.deta).fold(f64::MIN, f64::max);
            for (got, want) in [(l.n, n), (c.stall(l.n).unwrap().phi, stall), (c.largest_phi(l.n).unwrap(), most), (top, best)] {
                assert!((got - want).abs() < 0.00055, "{} at {n}: {got} for {want}", c.name);
            }
        }
    }
}

/// Gate 7, the chart's half: what the two simpler ways of pairing 74A's plots would change.
#[test]
fn what_the_pairing_is_worth() {
    let a = MeasuredChart::core();
    for (other, most) in [(Pairing::Length, 0.05), (Pairing::Flow, 0.05)] {
        let b = MeasuredChart::core_paired(other);
        let mut worst = [(0.0f64, 0.0, 0.0); 2];
        for (l, k) in a.lines.iter().zip(&b.lines) {
            for (x, y) in l.nodes.iter().zip(&k.nodes) {
                let end = usize::from(x.beta > 0.6);
                let d = y.deta - x.deta;
                if d.abs() > worst[end].0.abs() { worst[end] = (d, l.n, x.beta); }
            }
        }
        println!("{other:?} less Both, (change in efficiency, n, beta): first 0.6 of the line {:.4?}, the rest {:.4?}", worst[0], worst[1]);
        assert!(worst.iter().all(|w| w.0 != 0.0 && w.0.abs() < most));
    }
}
