//! Rung 112 — COST PROBE (throwaway). What does re-setting the cooling shares at every point / every slam
//! instant cost, on the two-shaft perfect-gas rig where every piece exists? EXISTING code only; the
//! per-instant fixed point is assembled here from public pieces (rung 93's `of_shares` + `try_need`,
//! its `shares_for` copied), on the Controls slam's own recorded trajectory.
use std::time::Instant;
use turbojet::metal_temperature::{self as mt, MetalInputs, MetalLimit, Row, TECHNOLOGIES};
use turbojet::sandbox_blades::BladeSettings;
use turbojet::sandbox_controls::{self, ControlsSettings, CONTROL_SHAPES};
use turbojet::sandbox_cooling::CoolingSettings;
use turbojet::turbine_cooling::TurbineCooling;

const TOL: f64 = 1e-12;
thread_local! { static FIRST6: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; static FIRST9: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
const MAXP: usize = 200;
const TRIAL: f64 = TurbineCooling::SHARE_MAX * (1.0 - 1e-9);

fn shares_for(w_v: f64, w_b: f64, f: f64) -> (f64, f64) {
    let a = 1.0 + f;
    let det = (1.0 + w_v * a) * (1.0 + w_b * a) - w_v * a * (w_b * a - w_b);
    (w_v * a / det, w_b * a * (1.0 + w_v) / det)
}

fn lim() -> MetalLimit {
    MetalLimit::new(TECHNOLOGIES[2].1, mt::allowable(Row::Vane, 1985.0, 1.0e4), mt::allowable(Row::Blade, 1985.0, 1.0e4))
}

fn ms(d: std::time::Duration) -> f64 { d.as_secs_f64() * 1e3 }

fn main() {
    let lim = lim();
    let gas = BladeSettings::defaults().gas.gas();

    // ---------------------------------------------------------------- A. steady (Cool the turbine's fixed engine)
    println!("A. STEADY — Cool the turbine's Fixed engine (rig A), film 1985/10 000 h");
    let cs = CoolingSettings::defaults();
    let fe = cs.fixed();
    let fl = BladeSettings::defaults().flight();
    for tt4 in [1100.0, 1300.0, 1500.0, 1800.0, 2100.0] {
        let reps = 5;
        let t = Instant::now();
        for _ in 0..reps { let _ = fe.try_point(TurbineCooling::new(0.05, 0.03), &fl, tt4); }
        let one = ms(t.elapsed()) / reps as f64;
        let t = Instant::now();
        let mut passes = 0;
        let mut ok = true;
        for _ in 0..reps {
            match fe.try_limited(&lim, &fl, tt4) { Ok(l) => passes = l.passes, Err(e) => { ok = false; println!("   {tt4} refused: {}", e.0); break; } }
        }
        let lim_t = ms(t.elapsed()) / reps as f64;
        if ok {
            println!("  Tt4 {tt4:6.0}: one fixed-share point {one:7.2} ms | re-set point {lim_t:8.2} ms ({passes} passes) => x{:.1}", lim_t / one);
        }
    }

    // ---------------------------------------------------------------- B/C. the Controls slam
    for shape in 0..CONTROL_SHAPES.len() {
        println!("\nB/C. CONTROLS SLAM — default settings, map shape {}", CONTROL_SHAPES[shape]);
        let mk = |e1: f64, e2: f64| {
            let mut s = ControlsSettings::defaults();
            s.shape = shape; s.cool_vane = e1; s.cool_blade = e2;
            s
        };
        for (label, e1, e2) in [("uncooled", 0.0, 0.0), ("fixed 5 % / 3 %", 0.05, 0.03)] {
            let s = mk(e1, e2);
            let t = Instant::now();
            let sv = match sandbox_controls::build(&s) { Ok(v) => v, Err(e) => { println!("  {label}: build refused {e:?}"); continue; } };
            let tb = ms(t.elapsed());
            let reps = 3;
            let t = Instant::now();
            let mut n = 0;
            for _ in 0..reps { n = sv.march().len(); }
            let tm = ms(t.elapsed()) / reps as f64;
            println!("  {label:<16}: build {tb:7.1} ms, march {tm:8.1} ms, {n} points");
        }

        // C. the per-instant fixed point on the 5/3 trajectory.
        let mut sv = match sandbox_controls::build(&mk(0.05, 0.03)) { Ok(v) => v, Err(_) => continue };
        let pts = sv.march();
        // one reread's cost, shares fixed
        let t = Instant::now();
        for p in &pts { let _ = sv.reread(p); }
        let t_rr = ms(t.elapsed()) / pts.len() as f64;
        let t = Instant::now();
        let _ = sv.march();
        let t_march = ms(t.elapsed());
        println!("  one instant re-read (5/3): {t_rr:.3} ms; the march = {:.0} re-reads' worth", t_march / t_rr);

        let mut warm = (0.0_f64, 0.0_f64);
        let (mut cold_tot, mut warm_tot, mut cold_max, mut warm_max) = (0usize, 0usize, 0usize, 0usize);
        let (mut peak_e1, mut peak_e2, mut peak_tot, mut peak_tt4) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        let mut fails = 0;
        let (mut c6, mut c9) = (0usize, 0usize);
        let mut tw = 0.0;
        for (k, p) in pts.iter().enumerate() {
            let mut solve = |start: (f64, f64)| -> Result<(usize, (f64, f64), f64), String> {
                let (mut e1, mut e2) = start;
                for pass in 1..=MAXP {
                    let cool = TurbineCooling::new(e1.min(TRIAL), e2.min(TRIAL));
                    sv.core.fuel.inner.inner.base.cooling = Some(cool);
                    let i = sv.reread(p).map_err(|e| e.0)?;
                    let b = &i.base;
                    let inp = MetalInputs::of_shares(&gas, b.tt4, b.close.tt3, b.close.f, b.close.customer.unwrap_or(0.0), cool);
                    let wv = mt::try_need(Row::Vane, inp.tt4, inp.tt3, lim.vane, lim.factor).map_err(|e| e.0)?;
                    let wb = mt::try_need(Row::Blade, inp.tt41, inp.tt3, lim.blade, lim.factor).map_err(|e| e.0)?;
                    let (n1, n2) = shares_for(wv, wb, b.close.f);
                    let d = (n1 - e1).abs().max((n2 - e2).abs());
                    if d <= 1e-6 && FIRST6.with(|c| c.get()) == 0 { FIRST6.with(|c| c.set(pass)); }
                    if d <= 1e-9 && FIRST9.with(|c| c.get()) == 0 { FIRST9.with(|c| c.set(pass)); }
                    if (n1 - e1).abs() <= TOL && (n2 - e2).abs() <= TOL {
                        return Ok((pass, (n1, n2), b.tt4));
                    }
                    e1 = n1;
                    e2 = n2;
                }
                Err("no settle in 200 passes".into())
            };
            FIRST6.with(|c| c.set(0)); FIRST9.with(|c| c.set(0));
            match solve((0.0, 0.0)) {
                Ok((pc, _, _)) => { cold_tot += pc; cold_max = cold_max.max(pc);
                    c6 += FIRST6.with(|c| c.get()); c9 += FIRST9.with(|c| c.get()); }
                Err(e) => { fails += 1; if fails <= 3 { println!("   point {k} s {:.3} cold: {e}", p.s); } continue; }
            }
            let t = Instant::now();
            match solve(warm) {
                Ok((pw, e, tt4)) => {
                    tw += ms(t.elapsed());
                    warm_tot += pw; warm_max = warm_max.max(pw);
                    warm = e;
                    if e.0 > peak_e1 { peak_e1 = e.0; }
                    if e.1 > peak_e2 { peak_e2 = e.1; }
                    if e.0 + e.1 > peak_tot { peak_tot = e.0 + e.1; peak_tt4 = tt4; }
                }
                Err(e) => { fails += 1; if fails <= 3 { println!("   point {k} s {:.3} warm: {e}", p.s); } }
            }
        }
        let n = pts.len() - fails;
        println!("  re-set at every recorded point ({n} settled, {fails} failed):");
        println!("    passes from zero:           mean {:.1}, max {cold_max}; to 1e-9: mean {:.1}; to 1e-6: mean {:.1}", cold_tot as f64 / n as f64, c9 as f64 / n as f64, c6 as f64 / n as f64);
        println!("    passes from previous point: mean {:.1}, max {warm_max}  (time {:.3} ms a point)", warm_tot as f64 / n as f64, tw / n as f64);
        println!("    peak shares: vane {:.4}, blade {:.4}, total {:.4} at Tt4 {peak_tt4:.0} K (caps {} / {})",
                 peak_e1, peak_e2, peak_tot, TurbineCooling::SHARE_MAX, TurbineCooling::TOTAL_MAX);
        println!("    ESTIMATE: re-set slam ~ fixed-share march x mean passes = {:.0} ms (zero start) / {:.0} ms (warm start)",
                 t_march * cold_tot as f64 / n as f64, t_march * warm_tot as f64 / n as f64);
    }
}
