//! Rung 113, before any rung-113 code: WHICH ENGINE does each registered prediction reach on today's page, and are the
//! turbine's two walls (anchor § 3.2, D6) where the anchor assumed? Existing code + § 3.2's two formulas.
//! NO inertia and NO time constant is computed here: P1-P7's answers are not seen.
use turbojet::sandbox::{Settings, GasModel};
use turbojet::charged_cooling::*;
use turbojet::charged_two_shaft::*;
use turbojet::sandbox_cutaway as cut;
use turbojet::metal_temperature::Row;

/// § 7 O1: cast B-1900, Larson-Miller C = 20; MPa at metal temperature t for `life` hours. (P in thousands)
fn sigma(t: f64, life: f64) -> (f64, f64) {
    let p = t * (20.0 + life.log10()) / 1000.0;
    ((6.2432 + 0.25688 * p - 0.01088 * p * p).exp(), p)
}
const RHO_B: f64 = 8221.0; // B-1900 density is NOT in the anchor (a gap): 718's stands in
struct Shaft { name: &'static str, omega: f64, r_c: f64 }

/// Static state at axial speed vx behind a rotor (zero exit swirl), exact perfect-gas relation at the local cp.
fn annulus(gas: &turbojet::gas::Gas, e: &turbojet::gas::FlowState, vx: f64) -> Option<(f64, f64)> {
    let (cp, r) = (gas.cp_t_at(e.tt, e.far), gas.r_t_at(e.far));
    let t = e.tt - vx * vx / (2.0 * cp);
    if t <= 0.0 { return None }
    let g = cp / (cp - r);
    Some((e.mdot / (e.pt * (t / e.tt).powf(cp / r) / (r * t) * vx), vx / (g * r * t).sqrt()))
}
const TAPER: f64 = 0.727;
fn walls(_l: &str, gas: &turbojet::gas::Gas, sh: &Shaft, stages: &[StageGas], rows: &[RowReading], u0: f64, dh: f64, _c: bool) {
    use std::f64::consts::PI;
    println!("  {} turbine: n {}, blade speed at psi 2 {:.0} m/s, mean radius {:.2} x compressor tip", sh.name, stages.len(), u0, u0 / sh.omega / sh.r_c);
    for (j, st) in stages.iter().enumerate() {
        let (b, e) = (&rows[2 * j + 1], &st.after_rotor);
        let hot = { let t = 0.92 * b.gas_tt + 250.0 / 3.0; t + 0.13 * (t - b.coolant_tt) };
        let (allowed, _) = sigma(b.metal, 1e4);
        println!("    stage {} blade: hot spot with no air {:.0} K (P {:.1}), held at {:.0} K, allowed {:.0} MPa at 10000 h", b.stage, hot, hot * 0.024, b.metal, allowed);
        for x in [1.0, 1.5, 2.0, 3.0] {
            let u = x * u0;
            let vx = dh / u / 60f64.to_radians().tan();      // zero exit swirl, AT THIS STAGE COUNT: psi = dh/u^2 falls
            let Some((a, m)) = annulus(gas, e, vx) else { continue };
            let (r, stress) = (u / sh.omega, TAPER * RHO_B * sh.omega * sh.omega * a / (2.0 * PI) / 1e6);
            let h = a / (2.0 * PI * r);
            // life at this stress: invert sigma(P)
            let ls = stress.ln(); let q = 0.25688f64.powi(2) - 4.0 * 0.01088 * (ls - 6.2432);
            let p = (0.25688 + q.sqrt()) / (2.0 * 0.01088);
            println!("      radius x{x:.1}: psi {:.2}  exit Mach {:.2}  annulus {:.3} m2  hub/tip {:.2}  tapered root stress {:.0} MPa  life 10^{:.1} h", dh / u / u, m, a, (r - h / 2.0) / (r + h / 2.0), stress, p * 1000.0 / b.metal - 20.0);
        }
        // the largest annulus that lasts 10000 h, and the exit Mach it needs (no radius in it)
        let amax = allowed * 1e6 * 2.0 * PI / (TAPER * RHO_B * sh.omega * sh.omega);
        let need = (1..200).map(|i| i as f64 * 5.0).find_map(|v| annulus(gas, e, v).filter(|q| q.1 < 1.0 && q.0 <= amax).map(|q| (v, q.1)));
        match need { Some((v, m)) => println!("      10000 h needs annulus <= {amax:.3} m2: exit axial speed {v:.0} m/s, Mach {m:.2}; at psi 2 that is a stator angle of {:.0} deg", (dh / u0 / v).atan().to_degrees()),
                     None => println!("      10000 h needs annulus <= {amax:.3} m2: NOT PASSABLE even at Mach 1") }
    }
}

fn one(label: &str, s: &Settings, stages: usize) {
    let s = Settings { pi_f: 1.0, alpha: 0.0, cooling: true, cool_stages: stages as f64, ..*s };
    let g = s.gas.gas();
    let d = match try_charged_design(&g, s.pi_c, s.tt4, s.losses(), &s.charge().ok().unwrap(), &s.flight(), s.mdot) { Ok(d) => d, Err(e) => { println!("{label}: {}", e.0); return } };
    let (run, _) = turbojet::sandbox::run_with_gas(&s).ok().unwrap();
    let c = cut::compressor(&s, &run).ok().unwrap();
    println!("{label} [{:?}] pi_c {} Tt4 {} M0 {:.2}: compressor K {} U_m {:.1} tip {:.1} m/s r_tip {:.3} m rpm {:.0} binding {:?} | air {:.2}% path {:?}", s.gas, s.pi_c, s.tt4, s.m0, c.sizing.k, c.sizing.u_m, c.sizing.u_tip, c.r_tip, c.rpm, c.sizing.binding, 100.0 * d.total_share, d.path);
    let sh = Shaft { name: "turbine", omega: c.sizing.u_tip / c.r_tip, r_c: c.r_tip };
    if d.stages.is_empty() { println!("  no stage states on this path"); return }
    walls("one shaft", &d.gas, &sh, &d.stages, &d.rows, d.blade_speed, d.dh_stage, true);
}

fn two(label: &str, s: &Settings, stages: usize) {
    let s = Settings { cooling: true, cool_stages: stages as f64, ..*s };
    let g = s.gas.gas();
    let d = match try_two_shaft_design(&g, s.pi_c, s.tt4, s.losses(), s.fan(), &s.charge().ok().unwrap(), &s.flight(), s.mdot) { Ok(d) => d, Err(e) => { println!("{label}: {}", e.0); return } };
    let (run, _) = turbojet::sandbox::run_with_gas(&s).ok().unwrap();
    let Some((l, h)) = cut::split_compressor(&s, &run).ok().unwrap() else { println!("{label}: not split"); return };
    println!("{label} [{:?}] pi_c {} fan {} Tt4 {} bypass {}: air {:.2}%", s.gas, s.pi_c, s.pi_f, s.tt4, s.alpha, 100.0 * d.total_share);
    for (n, c) in [("LPC", &l), ("HPC", &h)] {
        println!("  {n} K {} U_m {:.1} tip {:.1} r_tip {:.3} rpm {:.0} {:?}", c.sizing.k, c.sizing.u_m, c.sizing.u_tip, c.r_tip, c.rpm, c.sizing.binding);
    }
    for (n, c, t, st, rows) in [("HP", &h, &d.hp, &d.stages[..1], &d.rows[..2]), ("LP", &l, &d.lp, &d.stages[1..], &d.rows[2..])] {
        let sh = Shaft { name: n, omega: c.sizing.u_tip / c.r_tip, r_c: c.r_tip };
        println!("  {n} shaft work {:.1} kJ/kg", t.shaft_work / 1e3);
        walls("two shafts", &d.gas, &sh, st, rows, t.blade_speed, t.dh_stage, true);
    }
}

/// P2 AS REGISTERED: M_rel,lim 1.0, no cooling air (limits out of reach, so every blade runs at its own hot spot). The
/// shaft speed is a scored P2 quantity: NOT printed. Stress and hub/tip do not depend on the airflow.
fn p2(pi_c: f64, stages: usize) {
    use turbojet::blade_speed::{size, BladeKnobs};
    let s = Settings { pi_c, tt4: 1100.0, m0: 0.0, t0: 288.15, p0: 101325.0, gas: GasModel::Perfect, pi_f: 1.0, cool_stages: stages as f64, ..Settings::defaults() };
    let g = s.gas.gas();
    let ch = Charge { limit: turbojet::metal_temperature::MetalLimit::new(1.0, 5000.0, 5000.0), ..s.charge().ok().unwrap() };
    let d = try_charged_design(&g, s.pi_c, s.tt4, s.losses(), &ch, &s.flight(), s.mdot).unwrap();
    let run = turbojet::sandbox::run(&s).ok().unwrap();
    let duty = cut::duty(&s, &run);
    let kn = BladeKnobs { m_rel_lim: 1.0, ..BladeKnobs::default() };
    let z = size(duty, kn).unwrap();
    let st2 = run.result.station("2");
    let r = cut::tip_radius(s.mdot, st2.tt, st2.pt, z.m_abs, duty.gamma, duty.cp * (duty.gamma - 1.0) / duty.gamma, kn.h);
    println!("P2 as registered, pi_c {pi_c}, turbine stages {stages}: path {:?}, compressor stages {}", d.path, z.k);
    walls("", &d.gas, &Shaft { name: "P2", omega: z.u_tip / r, r_c: r }, &d.stages, &d.rows, d.blade_speed, d.dh_stage, false);
}

/// The candidate rule: exit axial Mach a knob (sets the annulus), radius = the larger of the loading wall and a hub/tip floor.
fn rule(name: &str, gas: &turbojet::gas::Gas, om: f64, r_c: f64, st: &[StageGas], rows: &[RowReading], u0: f64, dh: f64) {
    use std::f64::consts::PI;
    for mach in [0.4, 0.5, 0.6] { for floor in [0.5, 0.7] {
        let need: Vec<(f64, f64)> = st.iter().map(|x| (1..400).map(|i| i as f64 * 2.0).find_map(|v| annulus(gas, &x.after_rotor, v).filter(|q| q.1 >= mach).map(|q| (v, q.0))).unwrap()).collect();
        let amax = need.iter().map(|x| x.1).fold(0.0, f64::max);
        let r_floor = 0.5 * (1.0 + floor) * (amax / PI / (1.0 - floor * floor)).sqrt();
        let u = u0.max(r_floor * om);
        print!("  {name} exit Mach {mach} hub/tip >= {floor}: U {:.0} m/s ({} binds), psi {:.2}, radius {:.2} x compressor tip, life", u, if u > u0 { "hub/tip" } else { "loading" }, dh / u / u, u / om / r_c);
        for (j, n) in need.iter().enumerate() {
            let stress = TAPER * RHO_B * om * om * n.1 / (2.0 * PI) / 1e6;
            let q = 0.25688f64.powi(2) - 4.0 * 0.01088 * (stress.ln() - 6.2432);
            let p = (0.25688 + q.sqrt()) / (2.0 * 0.01088);
            print!("  10^{:.1} h ({stress:.0} MPa, stator {:.0} deg)", p * 1000.0 / rows[2 * j + 1].metal - 20.0, (dh / u / n.0).atan().to_degrees());
        }
        println!();
    }}
}
fn candidate() {
    let s = Settings { cooling: true, ..Settings::defaults() };
    let g = s.gas.gas();
    let d = try_two_shaft_design(&g, s.pi_c, s.tt4, s.losses(), s.fan(), &s.charge().ok().unwrap(), &s.flight(), s.mdot).unwrap();
    let (run, _) = turbojet::sandbox::run_with_gas(&s).ok().unwrap();
    let (l, h) = cut::split_compressor(&s, &run).ok().unwrap().unwrap();
    println!("Candidate rule, opening engine (two shafts, 1 + 2 turbine stages)");
    rule("HP", &d.gas, h.sizing.u_tip / h.r_tip, h.r_tip, &d.stages[..1], &d.rows[..2], d.hp.blade_speed, d.hp.dh_stage);
    rule("LP", &d.gas, l.sizing.u_tip / l.r_tip, l.r_tip, &d.stages[1..], &d.rows[2..], d.lp.blade_speed, d.lp.dh_stage);
    for n in [1, 3] {
        let s = Settings { pi_f: 1.0, cool_stages: n as f64, ..s };
        let d = try_charged_design(&g, s.pi_c, s.tt4, s.losses(), &s.charge().ok().unwrap(), &s.flight(), s.mdot).unwrap();
        let (run, _) = turbojet::sandbox::run_with_gas(&s).ok().unwrap();
        let c = cut::compressor(&s, &run).ok().unwrap();
        println!("Candidate rule, one shaft (fan ratio 1), {n} turbine stage(s)");
        rule("one", &d.gas, c.sizing.u_tip / c.r_tip, c.r_tip, &d.stages, &d.rows, d.blade_speed, d.dh_stage);
    }
}

fn main() {
    let d = Settings::defaults();
    println!("page defaults: pi_c {} Tt4 {} mdot {} T0 {:.1} p0 {:.0} M0 {} fan {} gas {:?}\n", d.pi_c, d.tt4, d.mdot, d.t0, d.p0, d.m0, d.pi_f, d.gas);
    for n in [1, 3] { one("P5 one shaft", &d, n) }
    println!();
    for n in [2, 3] { two("P7/opening", &d, n) }
    println!();
    for pi_c in [4.0, 5.0, 6.0] { for n in [1, 3] { p2(pi_c, n) } }
    println!();
    candidate();
}
