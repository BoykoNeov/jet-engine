//! ARCHIVED 2026-12-08 from W:/temp/claude/rung112-tap/src/main.rs (a scratch crate depending on the turbojet crate by path;
//! run modes: none = parts 1+2, `slams`, `near`, `checks`). The first run divided by the Instant's pi_t (Mattingly: pt5/pt4 < 1)
//! in the slam re-evaluation and printed -20/-57 % margins; fixed before every archived output (tap_slams.txt is the fixed run).
//! Rung 112 anchor, O15 follow-up (D30–D34): two measurements before § 4.
//!
//! (1) THE OFF-DESIGN MARGIN. Each later turbine vane j (j = 2..n) is fed from a whole compressor stage k_j, placed
//!     AT DESIGN as the lowest stage exit whose total pressure is >= 1.02 x the vane's inlet total pressure (D31, D32;
//!     the compressor's stage count K is rung 85's own sizing, equal work per stage, D34). The place is hardware: held
//!     off design. Off design, does the tap's pressure stay above its vane's? Two conventions for where an interstage
//!     tap's pressure goes off design (the model has one compressor map, no stage stack):
//!       W  — the tap keeps its share of the compressor's WORK (k/K, equal work per stage); its pressure follows by
//!            the point's polytropic exponent (fitted to the whole compressor's ratio and temperature rise);
//!       P  — NPSS/pyCycle: the tap keeps its share of the compressor's pressure RISE, (p_k - p2)/(p3 - p2).
//!     The turbine side, both conventions: equal work per kilogram per stage (§ 3.4), pressure by the point's
//!     polytropic exponent fitted to the whole turbine. UNCOOLED runs (sizing estimate: the cooled engine moves the
//!     interstage pressures a little; the margin is a RATIO of two pressures from the same run).
//!     Grid: the page's one-shaft Fly it (thermally-perfect gas, the default design with no fan), throttle
//!     600-2400 K, altitude 0-20 km, Mach 0-3.5, refusals skipped; then slams (both throttle modes) re-evaluated at
//!     each recorded instant.
//! (2) THE STEP where a tap moves stage, on the Design view's own knobs (equilibrium gas): sweep design pi_c and Tt4,
//!     report each change of K or of a tap's stage, with the tapped air's temperature and the vane's air need either
//!     side (Gauntner, rung 93's constants, pattern 0.13, coolant = the tap's temperature).
use std::panic;
use turbojet::atmosphere::standard;
use turbojet::blade_speed::{face_props, size, BladeKnobs, SpoolDuty};
use turbojet::gas::Gas;
use turbojet::metal_temperature::{MetalLimit, COEFF, ENDWALL, EXPONENT, PATTERN_BLADE, SAFETY};
use turbojet::sandbox::{fly, fly_solver, run_with_gas, FlySettings, GasModel, MapShape, Settings};
use turbojet::sandbox_transient::{slam, SlamSettings, ThrottleMode};

const MARGIN: f64 = 0.02;

/// A later vane's need over the gas entering it (Gauntner; rung 93's constants; no 0.30 hot spot).
fn need_later_vane(t_in: f64, tc: f64, lim: f64, factor: f64) -> f64 {
    let t = t_in + SAFETY;
    let hot = t + PATTERN_BLADE * (t - tc);
    let y = (hot - tc) / (lim - tc) - 1.0;
    if y <= 0.0 { 0.0 } else { ENDWALL * COEFF * factor * y.powf(EXPONENT) }
}

/// The four stations a tap needs.
#[derive(Clone, Copy)]
struct Pt { tt2: f64, pt2: f64, tt3: f64, pt3: f64, tt4: f64, pt4: f64, tt5: f64, pt5: f64, far: f64 }

/// Compressor: temperature and pressure at work share `w` (0 = face, 1 = exit), polytropic fit to the whole.
fn comp_at(g: &Gas, p: &Pt, w: f64) -> (f64, f64) {
    let (h2, h3) = (g.h_c(p.tt2), g.h_c(p.tt3));
    let t = g.t_from_h_c(h2 + w * (h3 - h2));
    let lr = (g.pr_c(t) / g.pr_c(p.tt2)).ln() / (g.pr_c(p.tt3) / g.pr_c(p.tt2)).ln();
    (t, p.pt2 * (p.pt3 / p.pt2).powf(lr))
}

/// The tap's temperature at a held pressure share `fp` (convention P): invert the same polytropic line.
fn comp_t_at_p(g: &Gas, p: &Pt, fp: f64) -> f64 {
    let ptap = p.pt2 + fp * (p.pt3 - p.pt2);
    let lr = (ptap / p.pt2).ln() / (p.pt3 / p.pt2).ln();
    let pr = g.pr_c(p.tt2) * (g.pr_c(p.tt3) / g.pr_c(p.tt2)).powf(lr);
    g.t_from_pr_c(pr)
}

/// Turbine: temperature and pressure after work share `w` (0 = station 4, 1 = station 5), polytropic fit.
fn turb_at(g: &Gas, p: &Pt, w: f64) -> (f64, f64) {
    let (h4, h5) = (g.h_t(p.tt4, p.far), g.h_t(p.tt5, p.far));
    let t = g.t_from_h_t(h4 - w * (h4 - h5), p.far);
    let lr = (g.pr_t(t, p.far) / g.pr_t(p.tt4, p.far)).ln() / (g.pr_t(p.tt5, p.far) / g.pr_t(p.tt4, p.far)).ln();
    (t, p.pt4 * (p.pt5 / p.pt4).powf(lr))
}

/// Rung 85's stage count for this design.
fn stage_count(g: &Gas, p: &Pt) -> usize {
    let (gamma, cp) = face_props(g, p.tt2);
    let duty = SpoolDuty { tt: p.tt2, dh: g.h_c(p.tt3) - g.h_c(p.tt2), l: MapShape::Flow.map().l, gamma, cp };
    size(duty, BladeKnobs::default()).expect("sizes").k
}

/// The design taps: for each later vane j = 2..n, (stage k_j, its pressure share, its design margin).
#[derive(Clone, Debug)]
struct Tap { j: usize, k: usize, kk: usize, frac_p: f64, margin_d: f64, t_tap: f64 }

fn place_taps(g: &Gas, p: &Pt, n: usize) -> Vec<Tap> {
    let kk = stage_count(g, p);
    (2..=n).map(|j| {
        let (_, pv) = turb_at(g, p, (j - 1) as f64 / n as f64);
        let mut k = kk;
        for s in 1..=kk {
            if comp_at(g, p, s as f64 / kk as f64).1 >= (1.0 + MARGIN) * pv { k = s; break; }
        }
        let (t_tap, ptap) = comp_at(g, p, k as f64 / kk as f64);
        Tap { j, k, kk, frac_p: (ptap - p.pt2) / (p.pt3 - p.pt2), margin_d: ptap / pv - 1.0, t_tap }
    }).collect()
}

/// Off design: each tap's margin under W and P, its temperature under W, and whether its vane needs air.
fn margins(g: &Gas, p: &Pt, n: usize, taps: &[Tap], lim: &MetalLimit) -> Vec<(f64, f64, f64, bool)> {
    taps.iter().map(|t| {
        let (t_in, pv) = turb_at(g, p, (t.j - 1) as f64 / n as f64);
        let (tw, pw) = comp_at(g, p, t.k as f64 / t.kk as f64);
        let pp = p.pt2 + t.frac_p * (p.pt3 - p.pt2);
        let tp = comp_t_at_p(g, p, t.frac_p);
        let needs = need_later_vane(t_in, tw.min(tp), lim.vane, lim.factor) > 0.0;
        (pw / pv - 1.0, pp / pv - 1.0, tw, needs)
    }).collect()
}

fn pt_of(r: &turbojet::engine::EngineResult) -> Pt {
    let (s2, s3, s4, s5) = (r.station("2"), r.station("3"), r.station("4"), r.station("5"));
    Pt { tt2: s2.tt, pt2: s2.pt, tt3: s3.tt, pt3: s3.pt, tt4: s4.tt, pt4: s4.pt, tt5: s5.tt, pt5: s5.pt, far: s4.far }
}

#[derive(Default, Clone, Copy)]
struct Worst { m: f64, at: (f64, f64, f64), needs: bool }

/// (4) The advisor's checks. (a) The closed form: while the turbine is choked the vane's inlet is a fixed share `v` of
/// pt3, and the tap's (convention P) is `f + (1-f)/pi_c`, so `1 + m = (1 + m_d)(f + (1-f)/pi_c)/(f + (1-f)/pi_c,d)·(v_d/v)`
/// — checked against the flown margin, with the `v` drift reported. (b) The page's largest `pi_c/pi_c,d` over the
/// Fly-it grid for several designs, and the design margin a tap would need to stay >= 0 there. (c) The flights where a
/// near-rule tap goes negative at or below its design throttle. (d) The two gases' tap placement along the sweeps.
/// (e) A rough thrust/fuel figure for the step, from the model's own sensitivity (eta_c proxy).
fn checks(lim: &MetalLimit) {
    println!("=== (4a,b,c) closed form, page-wide pi_c ratio, flights of negative cells (convention P; n = 3 unless noted)");
    let mut rmax_all: f64 = 0.0;
    for (n, pi_c, tt4d) in [(3usize, 10.0, 1500.0), (3, 10.25, 1500.0), (3, 12.25, 1500.0), (3, 19.5, 1500.0), (3, 10.0, 1240.0),
                            (3, 5.0, 1500.0), (3, 30.0, 1500.0), (3, 10.0, 2000.0), (2, 10.0, 1810.0), (4, 25.0, 1500.0)] {
        let base = FlySettings::at_design(Settings { pi_c, tt4: tt4d, pi_f: 1.0, ..Settings::defaults() });
        let Ok(Ok(od)) = panic::catch_unwind(|| fly(&base)) else { println!("design {pi_c} {tt4d} does not fly"); continue };
        let g = base.gas.gas();
        let pd = pt_of(&od.design);
        let pcd = pd.pt3 / pd.pt2;
        let taps = place_taps(&g, &pd, n);
        let vd: Vec<f64> = taps.iter().map(|t| turb_at(&g, &pd, (t.j - 1) as f64 / n as f64).1 / pd.pt3).collect();
        let (mut rmax, mut rmin, mut err_max, mut vdrift): (f64, f64, f64, f64) = (0.0, f64::INFINITY, 0.0, 0.0);
        let mut negs: Vec<String> = Vec::new();
        for alt in [0.0, 5000.0, 11000.0, 15000.0, 20000.0] {
            let (t0, p0) = standard(alt);
            for m0 in [0.0, 0.3, 0.6, 0.85, 1.2, 1.6, 2.0, 2.5, 3.0, 3.5] {
                for tt4 in (0..=18).map(|i| 600.0 + 100.0 * i as f64) {
                    let s = FlySettings { tt4, t0, p0, m0, ..base };
                    let Ok(Ok(o)) = panic::catch_unwind(|| fly(&s)) else { continue };
                    let p = pt_of(&o.result);
                    let pc = p.pt3 / p.pt2;
                    rmax = rmax.max(pc / pcd); rmin = rmin.min(pc / pcd);
                    for ((t, &vdi), (_, mp, _, needs)) in taps.iter().zip(&vd).zip(margins(&g, &p, n, &taps, lim)) {
                        let v = turb_at(&g, &p, (t.j - 1) as f64 / n as f64).1 / p.pt3;
                        let f = t.frac_p;
                        let pred = (1.0 + t.margin_d) * (f + (1.0 - f) / pc) / (f + (1.0 - f) / pcd) * (vdi / v) - 1.0;
                        err_max = err_max.max((pred - mp).abs());
                        if o.point.choked { vdrift = vdrift.max((v / vdi - 1.0).abs()); }
                        if needs && mp < 0.0 && tt4 <= tt4d + 1e-9 {
                            negs.push(format!("v{} Tt4 {:.0} {:.0}m M{:.2} {:+.2}%", t.j, tt4, alt, m0, 100.0 * mp));
                        }
                    }
                }
            }
        }
        rmax_all = rmax_all.max(rmax);
        let tapdesc: Vec<String> = taps.iter().map(|t| format!("v{} st {}/{} f {:.3} m_d {:+.2}%", t.j, t.k, t.kk, t.frac_p, 100.0 * t.margin_d)).collect();
        println!("\nn {n} design pi_c {pi_c} Tt4 {tt4d}: {}", tapdesc.join("; "));
        println!("   pi_c/pi_c,d over the grid: {:.3} .. {:.3}; closed form vs flown margin, worst |error| {:.3} points; vane-share drift while choked {:.2} %",
                 rmin, rmax, 100.0 * err_max, 100.0 * vdrift);
        // the design margin needed for zero at rmax, for this tap's f
        for t in &taps {
            let f = t.frac_p;
            let need = (f + (1.0 - f) / pcd) / (f + (1.0 - f) / (rmax * pcd)) - 1.0;
            println!("   v{}: design margin needed to stay >= 0 at pi_c/pi_c,d = {:.3}: {:+.2} % (rule gives {:+.2} %)", t.j, rmax, 100.0 * need, 100.0 * t.margin_d);
        }
        if negs.is_empty() { println!("   no negative cell at or below the design throttle where the vane needs air"); }
        else { println!("   {} negative cells at/below design throttle (vane needs air): {}", negs.len(), negs.join(" | ")); }
    }
    println!("\nlargest pi_c/pi_c,d seen over these designs: {rmax_all:.3}");

    println!("\n=== (4d) tap placement, equilibrium (Design/Engine view) vs thermally-perfect (Fly it capture), n = 3");
    let mut dis = 0; let mut tot = 0;
    let mut sweep: Vec<Settings> = (0..=148).map(|i| Settings { pi_c: 3.0 + 0.25 * i as f64, ..Settings::defaults() }).collect();
    sweep.extend((0..=110).map(|i| Settings { tt4: 1100.0 + 10.0 * i as f64, ..Settings::defaults() }));
    for s in sweep {
        let Ok(Ok((oe, ge))) = panic::catch_unwind(|| run_with_gas(&s)) else { continue };
        let fs = FlySettings::at_design(Settings { pi_f: 1.0, ..s });
        let Ok(Ok(of)) = panic::catch_unwind(|| fly(&fs)) else { continue };
        let te = place_taps(&ge, &pt_of(&oe.result), 3);
        let tf = place_taps(&fs.gas.gas(), &pt_of(&of.design), 3);
        tot += 1;
        let a: Vec<(usize, usize)> = te.iter().map(|t| (t.k, t.kk)).collect();
        let b: Vec<(usize, usize)> = tf.iter().map(|t| (t.k, t.kk)).collect();
        if a != b { dis += 1; println!("   pi_c {:.2} Tt4 {:.0}: equilibrium {:?} vs thermally-perfect {:?}", s.pi_c, s.tt4, a, b); }
    }
    println!("   {dis} of {tot} designs disagree");

    println!("\n=== (4e) rough thrust/fuel per unit of compressor work saved (eta_c proxy, default design, equilibrium)");
    let s0 = Settings::defaults();
    let r0 = run_with_gas(&s0).unwrap().0.result.performance;
    for x in [0.001f64, 0.0025, 0.005] {
        let s1 = Settings { eta_c: s0.eta_c / (1.0 - x), ..s0 };
        let r1 = run_with_gas(&s1).unwrap().0.result.performance;
        println!("   compressor work -{:.2} %: specific thrust {:+.3} %, fuel per thrust {:+.3} %", 100.0 * x,
                 100.0 * (r1.specific_thrust / r0.specific_thrust - 1.0), 100.0 * (r1.tsfc / r0.tsfc - 1.0));
    }
}

/// (3) The designs whose taps sit CLOSEST to the 2 % rule at design (the default's taps have 27–36 % to spare, so
/// its grid cannot show how a near-2 % tap fares). Sweep the Fly design's pi_c and Tt4 (thermally-perfect capture,
/// n = 2, 3, 4), keep each design with a tap under 3 % at design, and fly it over a coarser grid.
fn near_designs(lim: &MetalLimit) {
    println!("=== (3) NEAR-RULE DESIGNS flown (one-shaft Fly it, thermally-perfect gas)");
    let mut designs = Vec::new();
    for n in [2usize, 3, 4] {
        let mut cands: Vec<(f64, f64)> = (0..=104).map(|i| (4.0 + 0.25 * i as f64, 1500.0)).collect();
        cands.extend((0..=90).map(|i| (10.0, 1100.0 + 10.0 * i as f64)));
        for (pi_c, tt4) in cands {
            let base = FlySettings::at_design(Settings { pi_c, tt4, pi_f: 1.0, ..Settings::defaults() });
            let Ok(Ok(od)) = panic::catch_unwind(|| fly(&base)) else { continue };
            let g = base.gas.gas();
            let taps = place_taps(&g, &pt_of(&od.design), n);
            if taps.iter().any(|t| t.margin_d < 0.03) { designs.push((n, pi_c, tt4, base, taps)); }
        }
    }
    println!("{} near-rule designs (any tap under 3 % at design)", designs.len());
    let mut overall = [f64::INFINITY; 2];
    for (n, pi_c, tt4d, base, taps) in &designs {
        let tt4d = *tt4d;
        let g = base.gas.gas();
        let mut lo = vec![[(f64::INFINITY, 0.0, 0.0, 0.0); 2]; taps.len()];
        let mut le = vec![[f64::INFINITY; 2]; taps.len()];
        let mut neg = vec![[f64::INFINITY; 2]; taps.len()];
        let (mut ran, mut refused) = (0, 0);
        for alt in [0.0, 11000.0, 20000.0] {
            let (t0, p0) = standard(alt);
            for m0 in [0.0, 0.85, 2.0, 3.0] {
                let mut ts: Vec<f64> = (0..=12).map(|i| 600.0 + 150.0 * i as f64).collect();
                ts.extend([0.0, 50.0, 100.0, 200.0, 300.0].map(|d| tt4d + d));
                for tt4 in ts {
                    let s = FlySettings { tt4, t0, p0, m0, ..*base };
                    match panic::catch_unwind(|| fly(&s)) {
                        Ok(Ok(o)) => {
                            ran += 1;
                            for (i, (mw, mp, _, needs)) in margins(&g, &pt_of(&o.result), *n, taps, lim).into_iter().enumerate() {
                                if !needs { continue; }
                                for (c, m) in [(0usize, mw), (1, mp)] {
                                    if m < lo[i][c].0 { lo[i][c] = (m, tt4, alt, m0); }
                                    if tt4 <= tt4d + 1e-9 && m < le[i][c] { le[i][c] = m; }
                                    if m < 0.0 && tt4 < neg[i][c] { neg[i][c] = tt4; }
                                }
                            }
                        }
                        _ => refused += 1,
                    }
                }
            }
        }
        let cols: Vec<String> = taps.iter().zip(&lo).map(|(t, l)| {
            for c in 0..2 { overall[c] = overall[c].min(l[c].0); }
            let f = |x: (f64, f64, f64, f64)| if x.0.is_finite() { format!("{:+.2} % (Tt4 {:.0}, {:.0} m, M {:.2})", 100.0 * x.0, x.1, x.2, x.3) } else { "never needs air".into() };
            format!("vane {} [st {}/{}, design {:+.2} %] W {} | P {}", t.j, t.k, t.kk, 100.0 * t.margin_d, f(l[0]), f(l[1]))
        }).collect();
        let extra: Vec<String> = taps.iter().enumerate().map(|(i, t)| format!("vane {}: at/below design throttle W {:+.2} P {:+.2} %; first negative throttle W {} P {}",
            t.j, 100.0 * le[i][0], 100.0 * le[i][1],
            if neg[i][0].is_finite() { format!("{:.0} K", neg[i][0]) } else { "none".into() },
            if neg[i][1].is_finite() { format!("{:.0} K", neg[i][1]) } else { "none".into() })).collect();
        println!("n {n} pi_c {pi_c:.2} Tt4 {tt4d:.0} ({ran} ran, {refused} refused): {}", cols.join(" ;; "));
        println!("      {}", extra.join(" ;; "));
    }
    println!("lowest margin anywhere a vane NEEDS air: W {:+.2} %, P {:+.2} %", 100.0 * overall[0], 100.0 * overall[1]);
}

fn main() {
    panic::set_hook(Box::new(|_| {}));
    let lim = MetalLimit::gauntner_1985(1.0);
    let base = FlySettings::one_shaft();
    let g = base.gas.gas();
    let od = fly(&base).expect("design flies");
    let pd = pt_of(&od.design);

    println!("=== (1) OFF-DESIGN MARGIN — the page's one-shaft Fly it, default design (pi_c {}, Tt4 {}), gas {:?}",
             base.design.pi_c, base.design.tt4, base.gas.key());
    let only_slams = std::env::args().any(|a| a == "slams");
    if std::env::args().any(|a| a == "checks") {
        checks(&lim);
        return;
    }
    if std::env::args().any(|a| a == "near") {
        near_designs(&lim);
        return;
    }
    for n in [2usize, 3, 4] {
        if only_slams && n != 3 { continue; }
        let taps = place_taps(&g, &pd, n);
        println!("\n-- turbine stages n = {n}; compressor stages K = {}", taps[0].kk);
        for t in &taps {
            println!("   vane {}: tap at compressor stage {} of {}, pressure share {:.3}, design margin {:+.2} %, tap {:.1} K (Tt3 {:.1} K)",
                     t.j, t.k, t.kk, t.frac_p, 100.0 * t.margin_d, t.t_tap, pd.tt3);
        }
        // worst[j][conv][needs-only?]
        let mut worst = vec![[Worst { m: f64::INFINITY, ..Default::default() }; 4]; taps.len()];
        let (mut ran, mut refused) = (0, 0);
        if !only_slams {
        for alt in [0.0, 5000.0, 11000.0, 15000.0, 20000.0] {
            let (t0, p0) = standard(alt);
            for m0 in [0.0, 0.3, 0.6, 0.85, 1.2, 1.6, 2.0, 2.5, 3.0, 3.5] {
                let mut tt4 = 600.0;
                while tt4 <= 2400.0 + 1e-9 {
                    let s = FlySettings { tt4, t0, p0, m0, ..base };
                    match panic::catch_unwind(|| fly(&s)) {
                        Ok(Ok(o)) => {
                            ran += 1;
                            let p = pt_of(&o.result);
                            for (i, (mw, mp, _tw, needs)) in margins(&g, &p, n, &taps, &lim).into_iter().enumerate() {
                                for (c, m) in [(0usize, mw), (1, mp)] {
                                    if m < worst[i][c].m { worst[i][c] = Worst { m, at: (tt4, alt, m0), needs }; }
                                    if needs && m < worst[i][c + 2].m { worst[i][c + 2] = Worst { m, at: (tt4, alt, m0), needs }; }
                                }
                            }
                        }
                        _ => refused += 1,
                    }
                    tt4 += 100.0;
                }
            }
        }
        }
        println!("   steady grid: {ran} points ran, {refused} refused/failed");
        for (i, t) in taps.iter().enumerate() {
            for (c, name) in [(0, "W (work share held)"), (1, "P (pressure share held, NPSS)")] {
                let a = worst[i][c];
                let b = worst[i][c + 2];
                println!("   vane {} {:<30}: lowest margin {:+.2} % at Tt4 {:.0} K, {:.0} m, M {:.2} (needs air there: {}); \
                          lowest where it NEEDS air {}",
                         t.j, name, 100.0 * a.m, a.at.0, a.at.1, a.at.2, a.needs,
                         if b.m.is_finite() { format!("{:+.2} % at Tt4 {:.0} K, {:.0} m, M {:.2}", 100.0 * b.m, b.at.0, b.at.1, b.at.2) }
                         else { "— never needs air on the grid".to_string() });
            }
        }
        if n == 3 {
            // A throttle line at the design flight, to see the trend.
            println!("   throttle line at the design flight (n = 3): Tt4, pi_c, turbine ratio, choked?, margins W/P per vane, needs?");
            let mut tt4 = 600.0;
            while tt4 <= 2400.0 + 1e-9 {
                let s = FlySettings { tt4, ..base };
                if let Ok(Ok(o)) = panic::catch_unwind(|| fly(&s)) {
                    let p = pt_of(&o.result);
                    let ms = margins(&g, &p, n, &taps, &lim);
                    let cols: Vec<String> = ms.iter().map(|(w, pp, _, nd)| format!("{:+6.2}/{:+6.2}{}", 100.0 * w, 100.0 * pp, if *nd { "*" } else { " " })).collect();
                    println!("     {:6.0} {:6.2} {:6.3} {:5} {}", tt4, p.pt3 / p.pt2, p.pt4 / p.pt5, o.point.choked, cols.join("  "));
                }
                tt4 += 100.0;
            }
            // Slams, re-evaluated at each recorded instant.
            println!("   slams (n = 3): lowest margin over the march, W / P, per vane; * = the vane needs air at that instant");
            for (alt, m0) in [(None, None), (Some(0.0), Some(0.0)), (Some(11000.0), Some(2.0))] {
                let mut fly_s = base;
                if let (Some(a), Some(m)) = (alt, m0) { let (t0, p0) = standard(a); fly_s = FlySettings { t0, p0, m0: m, ..base }; }
                for mode in ThrottleMode::ALL {
                    for (from, to) in [(base.design.tt4 - 400.0, base.design.tt4), (800.0, base.design.tt4 + 200.0), (base.design.tt4, 900.0)] {
                        for ramp in [0.0, 0.5, 2.0] {
                            let ss = SlamSettings { fly: fly_s, from, to, ramp, settle: 3.0, mode };
                            let Ok(Ok(out)) = panic::catch_unwind(|| slam(&ss)) else {
                                println!("     {:?} {} {from}->{to} ramp {ramp}: refused/failed", alt, mode.key()); continue };
                            let st = fly_solver(&fly_s);
                            let cmap = fly_s.map.map().with_phi_surge(fly_s.phi_surge);
                            let fl = fly_s.flight();
                            let mut lo = vec![(f64::INFINITY, f64::INFINITY, false, false); taps.len()];
                            let mut evals = 0;
                            for tp in &out.points {
                                let ins = panic::catch_unwind(panic::AssertUnwindSafe(|| {
                                    st.try_instant_marched(&fl, tp.nu, tp.tt4, Some(&cmap)).ok()
                                        .or_else(|| st.try_instant_below_choke(&fl, tp.nu, tp.tt4, Some(&cmap)).ok())
                                })).ok().flatten();
                                let Some(i) = ins else { continue };
                                evals += 1;
                                let pt3 = i.pt2 * i.pi_c;
                                let pt4 = pt3 * fly_s.design.pi_b;
                                let p = Pt { tt2: i.tt2, pt2: i.pt2, tt3: i.tt3, pt3, tt4: i.tt4, pt4, tt5: i.tt5, pt5: pt4 * i.pi_t, far: i.f /* Mattingly: pi_t = pt5/pt4 < 1 */ };
                                for (k, (w, pp, _, nd)) in margins(&g, &p, n, &taps, &lim).into_iter().enumerate() {
                                    if w < lo[k].0 { lo[k].0 = w; lo[k].2 = nd; }
                                    if pp < lo[k].1 { lo[k].1 = pp; lo[k].3 = nd; }
                                }
                            }
                            let cols: Vec<String> = lo.iter().map(|(w, pp, nw, np)| format!("{:+6.2}{}/{:+6.2}{}", 100.0 * w, if *nw { "*" } else { " " }, 100.0 * pp, if *np { "*" } else { " " })).collect();
                            println!("     flight {:<22} {:<11} {:4.0}->{:4.0} ramp {:3.1}: {} instants of {}: {}",
                                     format!("{:?}/{:?}", alt, m0), mode.key(), from, to, ramp, evals, out.points.len(), cols.join("  "));
                        }
                    }
                }
            }
        }
    }

    println!("\n=== (2) THE STEP WHERE A TAP MOVES — Design view (equilibrium gas), n = 3");
    for (knob, lo, hi, step) in [("pi_c", 3.0, 40.0, 0.25), ("Tt4", 1100.0, 2200.0, 10.0)] {
        println!("\n-- sweep design {knob} {lo}..{hi} step {step}");
        let mut prev: Option<(f64, Vec<Tap>, Vec<f64>, f64)> = None;
        let mut x = lo;
        while x <= hi + 1e-9 {
            let s = if knob == "pi_c" { Settings { pi_c: x, ..Settings::defaults() } } else { Settings { tt4: x, ..Settings::defaults() } };
            if let Ok(Ok((o, gas))) = panic::catch_unwind(|| run_with_gas(&s)) {
                let p = pt_of(&o.result);
                let taps = place_taps(&gas, &p, 3);
                let needs: Vec<f64> = taps.iter().map(|t| {
                    let (t_in, _) = turb_at(&gas, &p, (t.j - 1) as f64 / 3.0);
                    need_later_vane(t_in, t.t_tap, lim.vane, lim.factor)
                }).collect();
                let dh = gas.h_c(p.tt3) - gas.h_c(p.tt2);
                if let Some((px, pt, pn, _)) = &prev {
                    let moved = pt.iter().zip(&taps).any(|(a, b)| a.k != b.k || a.kk != b.kk);
                    if moved {
                        for ((a, b), (na, nb)) in pt.iter().zip(&taps).zip(pn.iter().zip(&needs)) {
                            // compressor work saved by the tap, per kg of core air, as a share of the compressor's work
                            let save = |t: &Tap, nd: f64| nd * (gas.h_c(p.tt3) - gas.h_c(t.t_tap)) / dh;
                            println!("   {knob} {:.2} -> {:.2}: vane {} stage {}/{} -> {}/{}; tap {:.1} -> {:.1} K (Tt3 {:.1}); \
                                      need {:.3} -> {:.3} % ; work saved {:.3} -> {:.3} % of compressor work; margin {:+.2} -> {:+.2} %",
                                     px, x, a.j, a.k, a.kk, b.k, b.kk, a.t_tap, b.t_tap, p.tt3, 100.0 * na, 100.0 * nb,
                                     100.0 * save(a, *na), 100.0 * save(b, *nb), 100.0 * a.margin_d, 100.0 * b.margin_d);
                        }
                    }
                }
                prev = Some((x, taps, needs, dh));
            }
            x += step;
        }
    }
}
