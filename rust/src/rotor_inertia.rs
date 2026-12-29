//! RUNG 113 — REAL SECONDS (part 1: the MODEL). Each rotor gets a weight, so its response time `τ` gets a length in seconds.
//!
//! Anchor: `docs/plans/rung113-anchor-real-seconds.md` — § 9 is the rule as built, § 2 / § 7 / § 9.0 the sources, § 4 the
//! bars and § 9.4 their cells, all committed before this file existed.
//!
//! # The governing equations, and why they hold
//!
//! ```text
//! seconds     τ = I·ω²/P_ref               the march is dν/ds = P/(P_ref·ν); I·ω·dω/dt = P gives t = τ·s exactly
//! annulus     A = ṁ/(ρ·V_x)                continuity, axial flow, at every rotor row
//! turbine r   max(√(Δh/ψ)/ω, ½(1+f)·√(A_max/π(1−f²)))   a least speed for the work; blades that stop at a hub
//! blades      F = ω²∫ρ·a(r)·r dr,  I = ∫ρ·a(r)·r² dr     a(r) the row's total metal section, tapered
//! disc        σ·t(r_h)·2π·r_h = F,  t(r) = t(r_h)·e^{a(r_h² − r²)},  a = ρω²/2σ     equal stress everywhere
//! ```
//!
//! Blade LIFE is a reading, never a wall (D47): the exit Mach number and the shaft speed fix the blades' stress, and no radius
//! relieves it (at a fixed stator angle a larger turbine would even have longer blades and MORE stress, § 8.1).
//!
//! # Reduce
//!
//! It reads a finished design and nothing in the cycle, the matchers or the marches calls it, so no earlier number can move.

use std::f64::consts::PI;

use crate::blade_speed::{face_props, size, BladeKnobs, Sizing, SpoolDuty, TI64_DENSITY, TI64_YIELD};
use crate::charged_cooling::{try_expand_from, ChargedDesign, CompressorStages, RowReading, StageGas, Stream};
use crate::charged_two_shaft::TwoShaftDesign;
use crate::gas::{Abort, FlowState, Gas};
use crate::metal_temperature::{hot_spot, MetalLimit, Row};
use crate::two_spool::TwoSpoolEngine;

/// Cast B-1900, the turbine's blades, kg/m³ (Donachie Table 5).
pub const B1900_DENSITY: f64 = 8220.0;
/// INCONEL 718, the turbine's discs: density, and AMS 5662/5663's least 0.2 % yield at 1200 °F (125 ksi), Pa.
pub const IN718_DENSITY: f64 = 8221.0;
pub const IN718_YIELD: f64 = 861.8e6;
/// Rotor 37 (NASA TP 1659): solidity at mid-span, thickness over chord at root / mean / tip, span over chord.
const R37_SOLIDITY: f64 = 1.471;
const R37_TC: [f64; 3] = [0.081, 0.054, 0.031];
const R37_ASPECT: f64 = 1.19;
/// The E3 HP turbine blade (NASA CR-165608): outline area over the mean axial chord squared, and the metal's share of the
/// outline, at root / mean / tip.
const E3_SECTION: [f64; 3] = [0.4529, 0.3162, 0.2183];
const E3_METAL: [f64; 3] = [0.45, 0.53, 0.54];
/// Zweifel's loading coefficient (NASA SP-290 Vol. 2).
const ZWEIFEL: f64 = 0.9;
/// B-1900's rupture curve `ln σ[MPa] = a + bP + cP²`, `P = T(20 + log₁₀ hours)/1000`, and the `P` its data span.
const CREEP: [f64; 3] = [6.2432, 0.25688, -0.01088];
const CREEP_P: (f64, f64) = (23.778, 31.140);

/// What stays the same from compressor row to row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Flowpath { #[default] Mean, Tip, Hub }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotorKnobs {
    /// The compressor's sizing (rung 85's knobs); its `overspeed` sizes the discs too.
    pub blade: BladeKnobs,
    pub flowpath: Flowpath,
    /// Axial Mach leaving each turbine rotor: sets the blade length.
    pub exit_mach: f64,
    /// The turbine's least hub-to-tip ratio.
    pub hub_tip: f64,
    /// Turbine blade height over axial chord.
    pub turbine_aspect: f64,
    /// Discs are sized at yield over this, at rung 85's `blade.overspeed` times the design speed (14 CFR 33.27): one knob, one rule.
    pub safety: f64,
}

impl Default for RotorKnobs {
    fn default() -> Self {
        RotorKnobs { blade: BladeKnobs::default(), flowpath: Flowpath::Mean, exit_mach: 0.35, hub_tip: 0.68,
                     turbine_aspect: 6.276 / 2.946, safety: 1.0 }
    }
}

fn no<T>(m: impl std::fmt::Display) -> Result<T, Abort> { Err(Abort(format!("rung-113: {m}"))) }

impl RotorKnobs {
    fn check(&self) -> Result<(), Abort> {
        let within = |name: &str, v: f64, lo: f64, hi: f64| {
            if v >= lo && v <= hi { Ok(()) } else { no(format!("{name} must be between {lo} and {hi}: got {v}.")) }
        };
        within("the turbine's exit Mach number", self.exit_mach, 0.1, 0.9)?;
        within("the turbine's hub-to-tip ratio", self.hub_tip, 0.3, 0.95)?;
        within("the turbine blades' height over axial chord", self.turbine_aspect, 0.5, 10.0)?;
        within("the discs' safety factor", self.safety, 1.0, 5.0)
    }
}

/// How long a turbine blade's root lasts at design speed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Life {
    Hours(f64),
    /// Beyond the test data on the lasting / the failing side: no number is given.
    LongerThanData,
    ShorterThanData,
}

/// One row of rotor blades on its disc.
#[derive(Clone, Copy, Debug)]
pub struct RotorRow {
    pub r_hub: f64,
    pub r_tip: f64,
    /// Blade and disc mass (kg) and polar inertia (kg·m²).
    pub blade_mass: f64,
    pub disc_mass: f64,
    pub blade_inertia: f64,
    pub disc_inertia: f64,
    /// The disc's thickness at its rim, m.
    pub rim: f64,
    /// The blades' root stress at design speed, Pa.
    pub root_stress: f64,
    /// Turbine rows only: loading `Δh/U²`, the metal's temperature, whether the blades are hollow (cooled), and their life.
    pub turbine: Option<TurbineRow>,
}

#[derive(Clone, Copy, Debug)]
pub struct TurbineRow { pub loading: f64, pub metal: f64, pub hollow: bool, pub life: Life }

impl RotorRow {
    pub fn inertia(&self) -> f64 { self.blade_inertia + self.disc_inertia }
    pub fn mass(&self) -> f64 { self.blade_mass + self.disc_mass }
}

/// One shaft's rotor.
#[derive(Clone, Debug)]
pub struct Rotor {
    pub omega: f64,
    /// The design compressor power every march divides by, W.
    pub p_ref: f64,
    pub sizing: Sizing,
    pub compressor: Vec<RotorRow>,
    pub turbine: Vec<RotorRow>,
    /// The turbine's mean blade speed, m/s, and whether the hub/tip floor (not the loading) set it.
    pub turbine_speed: f64,
    pub floor_binds: bool,
}

impl Rotor {
    pub fn inertia(&self) -> f64 { self.compressor.iter().chain(&self.turbine).map(RotorRow::inertia).sum() }
    pub fn mass(&self) -> f64 { self.compressor.iter().chain(&self.turbine).map(RotorRow::mass).sum() }
    pub fn rpm(&self) -> f64 { self.omega * 30.0 / PI }
    /// Seconds in one unit of the model's time.
    pub fn tau(&self) -> f64 { self.inertia() * self.omega * self.omega / self.p_ref }
    /// The turbine's share of the inertia.
    pub fn turbine_share(&self) -> f64 { self.turbine.iter().map(RotorRow::inertia).sum::<f64>() / self.inertia() }
}

// =========================================================================================
// BLADES AND DISCS
// =========================================================================================

/// `∫ a(r)·r^n dr` from hub to tip, `a` the parabola through its root / mean / tip values: exact (three-point Gauss, for a
/// polynomial of degree at most 4).
fn moment(a: [f64; 3], hub: f64, tip: f64, n: i32) -> f64 {
    let (m, h) = (0.5 * (hub + tip), 0.5 * (tip - hub));
    let x = 0.6f64.sqrt();
    [(-x, 5.0 / 9.0), (0.0, 8.0 / 9.0), (x, 5.0 / 9.0)].iter().map(|&(x, w)| {
        let area = a[1] + 0.5 * (a[2] - a[0]) * x + (0.5 * (a[0] + a[2]) - a[1]) * x * x;
        w * area * (m + h * x).powi(n)
    }).sum::<f64>() * h
}

/// `1 − e^{−x}(1 + x)` over `x²`, and `1 − e^{−x}` over `x`: the disc's two integrals, by series where they cancel.
fn disc_factors(x: f64) -> (f64, f64) {
    if x < 1e-3 {
        (0.5 - x / 3.0 + x * x / 8.0, 1.0 - 0.5 * x + x * x / 6.0)
    } else {
        ((1.0 - (-x).exp() * (1.0 + x)) / (x * x), -(-x).exp_m1() / x)
    }
}

/// A solid disc at one stress `s` everywhere, spinning at `w`, carrying `pull` on its rim at `r`: `(rim thickness, mass, inertia)`.
pub fn disc(density: f64, s: f64, w: f64, r: f64, pull: f64) -> (f64, f64, f64) {
    let rim = pull / (s * 2.0 * PI * r);
    let x = density * w * w * r * r / (2.0 * s);
    let (i, m) = disc_factors(x);
    let scale = PI * density * rim * r * r * x.exp();
    (rim, scale * m, scale * r * r * i)
}

struct Material { density: f64, disc_density: f64, disc_yield: f64 }

/// Blades of total metal section `a` (root / mean / tip, m²) between two radii, and the disc that holds them.
fn row(kn: &RotorKnobs, mat: &Material, w: f64, a: [f64; 3], hub: f64, tip: f64) -> RotorRow {
    let pull = |w: f64| mat.density * w * w * moment(a, hub, tip, 1);
    let ws = kn.blade.overspeed * w;
    let (rim, disc_mass, disc_inertia) = disc(mat.disc_density, mat.disc_yield / kn.safety, ws, hub, pull(ws));
    RotorRow { r_hub: hub, r_tip: tip, blade_mass: mat.density * moment(a, hub, tip, 0), disc_mass,
               blade_inertia: mat.density * moment(a, hub, tip, 2), disc_inertia, rim, root_stress: pull(w) / a[0], turbine: None }
}

/// Life at `stress` (Pa) and metal temperature `t`, inside the rupture data only.
pub fn life(stress: f64, t: f64) -> Life {
    let [a, b, c] = CREEP;
    let ln = |p: f64| a + b * p + c * p * p;
    let s = (stress / 1e6).ln();
    if s > ln(CREEP_P.0) { return Life::ShorterThanData }
    if s < ln(CREEP_P.1) { return Life::LongerThanData }
    let p = (-b - (b * b - 4.0 * c * (a - s)).sqrt()) / (2.0 * c);
    Life::Hours(10f64.powf(1000.0 * p / t - 20.0))
}

// =========================================================================================
// THE TWO MACHINES ON A SHAFT
// =========================================================================================

/// Static density at axial speed `v` (perfect gas at the local properties); `None` past what the gas can give.
fn density(st: &FlowState, v: f64, cp: f64, r: f64) -> Option<(f64, f64)> {
    let t = st.tt - v * v / (2.0 * cp);
    if !(t > 0.0) { return None }
    let p = st.pt * (t / st.tt).powf(cp / r);
    Some((p / (r * t), v / (cp / (cp - r) * r * t).sqrt()))
}

/// The compressor between `a` and `b`: rung 85's front row, then every row by continuity at one axial speed.
fn compressor(gas: &Gas, a: &FlowState, b: &FlowState, mdot: f64, kn: &RotorKnobs) -> Result<(Sizing, f64, Vec<RotorRow>), Abort> {
    let (gamma, cp) = face_props(gas, a.tt);
    let dh = gas.h_c(b.tt) - gas.h_c(a.tt);
    // The Engine view's sizing (rung 112's taps sit on the same stages).
    let l = crate::sandbox::MapShape::Flow.map().l;
    let z = size(SpoolDuty { tt: a.tt, dh, l, gamma, cp }, kn.blade).or_else(|e| no(format!("the compressor cannot be sized: {e}.")))?;
    let h = kn.blade.h;
    let front = crate::sandbox_cutaway::tip_radius(mdot, a.tt, a.pt, z.m_abs, gamma, cp * (gamma - 1.0) / gamma, h);
    let omega = z.u_tip / front;
    let exits = CompressorStages::with_count(gas, a, b, z.k)?;
    let vx = kn.blade.phi_d * z.u_m;
    let mat = Material { density: TI64_DENSITY, disc_density: TI64_DENSITY, disc_yield: TI64_YIELD };
    let mut rows = Vec::with_capacity(z.k);
    for i in 0..z.k {
        let (hub, tip) = if i == 0 { (h * front, front) } else {
            let st = FlowState { tt: exits.tt[i - 1], pt: exits.pt[i - 1], ..*a };
            let (g, c) = face_props(gas, st.tt);
            let Some((rho, _)) = density(&st, vx, c, c * (g - 1.0) / g) else { return no("a compressor row cannot pass its air.") };
            let area = mdot / (rho * vx);
            match kn.flowpath {
                Flowpath::Mean => {
                    let m = 0.5 * (1.0 + h) * front;
                    let half = area / (4.0 * PI * m);
                    (m - half, m + half)
                }
                Flowpath::Tip => ((front * front - area / PI).max(0.0).sqrt(), front),
                Flowpath::Hub => (h * front, (h * front * h * front + area / PI).sqrt()),
            }
        };
        if !(hub > 0.0) { return no("a compressor row's blades would reach past the shaft's centre line.") }
        // N·c = solidity·2πr at mid-span, chord = span/aspect; a circular-arc section fills ⅔ of chord × thickness.
        let nc = R37_SOLIDITY * PI * (hub + tip);
        let chord = (tip - hub) / R37_ASPECT;
        rows.push(row(kn, &mat, omega, R37_TC.map(|tc| 2.0 / 3.0 * nc * chord * tc), hub, tip));
    }
    Ok((z, omega, rows))
}

/// The turbine on a shaft turning at `omega`: `u0` its blade speed at the loading limit, `dh` each stage's work.
fn turbine(gas: &Gas, stages: &[StageGas], blades: &[&RowReading], limit: &MetalLimit, omega: f64, u0: f64, dh: f64, kn: &RotorKnobs)
    -> Result<(Vec<RotorRow>, f64, bool), Abort> {
    let mut exits = Vec::with_capacity(stages.len());
    for st in stages {
        let e = &st.after_rotor;
        let (cp, r) = (gas.cp_t_at(e.tt, e.far), gas.r_t_at(e.far));
        // The Mach number rises with the speed, so bisect on it.
        let (mut lo, mut hi) = (0.0, (2.0 * cp * e.tt).sqrt());
        for _ in 0..80 {
            let v = 0.5 * (lo + hi);
            if density(e, v, cp, r).is_some_and(|q| q.1 < kn.exit_mach) { lo = v } else { hi = v }
        }
        let (rho, _) = density(e, lo, cp, r).expect("the bisection's low side is a real state");
        exits.push((lo, e.mdot / (rho * lo)));
    }
    let largest = exits.iter().map(|x| x.1).fold(0.0, f64::max);
    let f = kn.hub_tip;
    let floor = 0.5 * (1.0 + f) * (largest / (PI * (1.0 - f * f))).sqrt();
    let (r_m, floor_binds) = if floor > u0 / omega { (floor, true) } else { (u0 / omega, false) };
    let u = r_m * omega;
    let rows = exits.iter().zip(blades).map(|(&(vx, area), b)| {
        let half = area / (4.0 * PI * r_m);
        let (hub, tip) = (r_m - half, r_m + half);
        // Zweifel, no exit swirl: σ_x = 2cos²β₂·(ΔV_u/V_x)/ψ_z, tan β₂ = U/V_x, ΔV_u = Δh/U.
        let solidity = 2.0 / (1.0 + (u / vx) * (u / vx)) * (dh / u / vx) / ZWEIFEL;
        let chord = (tip - hub) / kn.turbine_aspect;
        let metal = b.metal.min(limit.blade);
        let hollow = b.share > 0.0 || b.metal > limit.blade;
        let mut a = E3_SECTION.map(|g| solidity * 2.0 * PI * r_m * chord * g);
        if hollow { for (a, m) in a.iter_mut().zip(E3_METAL) { *a *= m } }
        let mat = Material { density: B1900_DENSITY, disc_density: IN718_DENSITY, disc_yield: IN718_YIELD };
        let mut out = row(kn, &mat, omega, a, hub, tip);
        out.turbine = Some(TurbineRow { loading: dh / (u * u), metal, hollow, life: life(out.root_stress, metal) });
        out
    }).collect();
    Ok((rows, u, floor_binds))
}

fn blades(rows: &[RowReading]) -> Vec<&RowReading> { rows.iter().skip(1).step_by(2).collect() }

/// A compressor's work per kg of its air.
fn work(gas: &Gas, a: &FlowState, b: &FlowState) -> f64 { gas.h_c(b.tt) - gas.h_c(a.tt) }

/// The one rotor of a one-shaft design. `limit`: the blades' metal limit (a design run with its limits out of reach is weighed
/// as cooled for free: its blades at `limit`, or at their own hot spot below it).
pub fn try_one_shaft(d: &ChargedDesign, limit: &MetalLimit, kn: &RotorKnobs) -> Result<Rotor, Abort> {
    kn.check()?;
    let (s2, s3) = (d.station("2"), d.station("3"));
    let (sizing, omega, comp) = compressor(&d.gas, s2, s3, s2.mdot, kn)?;
    let (turb, u, floor_binds) = turbine(&d.gas, &d.stages, &blades(&d.rows), limit, omega, d.blade_speed, d.dh_stage, kn)?;
    Ok(Rotor { omega, p_ref: s2.mdot * work(&d.gas, s2, s3), sizing, compressor: comp, turbine: turb, turbine_speed: u, floor_binds })
}

/// The two rotors `(LP, HP)` of a two-shaft design. RUNG 114: with bypass air the LP shaft's compressor is the fan, weighed on
/// ALL the air it passes: rung 85 sizes it on the work an average kilogram takes (root and tip share a blade speed), every
/// row lets the whole flow through, and the LP turbine turns at the fan's speed. No splitter, gearbox or hub-to-tip ratio of
/// a real fan's own (rung 85's knob sizes this one as it does a compressor).
pub fn try_two_shaft(d: &TwoShaftDesign, limit: &MetalLimit, kn: &RotorKnobs) -> Result<(Rotor, Rotor), Abort> {
    kn.check()?;
    let (s2, s25, s3) = (d.station("2"), &d.s25, d.station("3"));
    let b = blades(&d.rows);
    let one = |a: &FlowState, z: &FlowState, air: f64, st: &[StageGas], b: &[&RowReading], t: &crate::charged_two_shaft::ShaftTurbine| {
        let (sizing, omega, comp) = compressor(&d.gas, a, z, air, kn)?;
        let (turb, u, floor_binds) = turbine(&d.gas, st, b, limit, omega, t.blade_speed, t.dh_stage, kn)?;
        Ok::<_, Abort>(Rotor { omega, p_ref: air * work(&d.gas, a, z), sizing, compressor: comp, turbine: turb, turbine_speed: u, floor_binds })
    };
    let hp = one(s25, s3, s2.mdot, &d.stages[..1], &b[..1], &d.hp)?;
    let (out, air) = match &d.result.fan {
        // What an average kilogram leaves the fan with.
        Some(fan) => {
            let a = d.result.alpha;
            let h = (d.gas.h_c(s25.tt) + a * d.gas.h_c(fan.s13.tt)) / (1.0 + a);
            (FlowState { tt: d.gas.try_t_from_h_c(h)?, ..*s25 }, (1.0 + a) * s2.mdot)
        }
        None => (*s25, s2.mdot),
    };
    Ok((one(s2, &out, air, &d.stages[1..], &b[1..], &d.lp)?, hp))
}

/// The two rotors `(LP, HP)` of the *Controls* rig (rungs 85 / 93), its turbine given `stages` stages in all: ONE on the HP
/// shaft, the others on the LP one (O28, anchor § 14). The rig marches per 1 kg/s; `mdot` is the size weighed, at the design
/// flight `fl`. `loading` is `Δh/U²`, every stage's.
///
/// A charged engine is weighed on its cooled design; any other on its uncooled run, as cooled for free. Each blade is at the
/// lower of its hot spot and its limit, hollow where the hot spot is above it — which on a charged HP row is the metal the air holds.
#[allow(clippy::too_many_arguments)]
pub fn try_rig(e: &TwoSpoolEngine, fl: &crate::engine::FlightCondition, mdot: f64, stages: usize, loading: f64, limit: &MetalLimit,
               kn: &RotorKnobs) -> Result<(Rotor, Rotor), Abort> {
    kn.check()?;
    let most = crate::charged_cooling::STAGES_MAX;
    if !(2..=most).contains(&stages) {
        return no(format!("the turbine must have 2 to {most} stages, one of them on the high-pressure shaft: got {stages}."));
    }
    let gas = &e.gas;
    let run = match &e.charged {
        Some(c) => {
            assert!(c.mdot == mdot, "rung-113: a charged rig is weighed at the size it was charged at");
            c.run.clone()
        }
        None => e.run(fl, mdot),
    };
    let st = |l: &str| *run.station(l);
    let (s2, s25, s3, s45, s5) = (st("2"), st("25"), st("3"), st("45"), st("5"));
    let (into_hp, out_hp) = if e.charged.is_some() { (st("41"), st("44")) } else { (st("4"), s45) };
    let h = |s: &FlowState| gas.h_t(s.tt, s.far);
    let n = stages - 1;
    let (dh_h, dh_l) = (h(&into_hp) - h(&out_hp), (h(&s45) - h(&s5)) / n as f64);

    // The LP turbine is one block in the march: its stages are readings inside that block, and must end where it does.
    let lpt = e.components.iter().find_map(|(l, c)| match c {
        crate::components::Component::Turbine(t) if *l == "5" => Some(*t),
        _ => None,
    }).expect("a two-shaft engine's LP turbine");
    let none = vec![0.0; 2 * n];
    let (lp_st, end, ..) = try_expand_from(gas, Stream::burnt(gas, s45)?, mdot, &lpt, n, &none, &vec![(s3.tt, s3.pt); 2 * n], dh_l, 0.0)?;
    assert!((end.s.tt / s5.tt - 1.0).abs() < 1e-9 && (end.s.pt / s5.pt - 1.0).abs() < 1e-9,
            "rung-113: the LP stages end at {} K, {} Pa, not at station 5's {} K, {} Pa", end.s.tt, end.s.pt, s5.tt, s5.pt);
    let hp_st = [StageGas { inlet: into_hp, after_vane: into_hp, after_rotor: out_hp, exit: s45 }];

    let one = |a: &FlowState, z: &FlowState, st: &[StageGas], dh: f64| {
        let rows: Vec<RowReading> = st.iter().enumerate().map(|(i, g)| RowReading {
            stage: i + 1, row: Row::Blade, gas_tt: g.after_vane.tt, coolant_tt: s3.tt, coolant_pt: s3.pt, tap: None, share: 0.0,
            metal: hot_spot(Row::Blade, g.after_vane.tt, s3.tt), limit: limit.blade }).collect();
        let (sizing, omega, comp) = compressor(gas, a, z, mdot, kn)?;
        let (turb, u, floor_binds) = turbine(gas, st, &rows.iter().collect::<Vec<_>>(), limit, omega, (dh / loading).sqrt(), dh, kn)?;
        Ok::<_, Abort>(Rotor { omega, p_ref: mdot * work(gas, a, z), sizing, compressor: comp, turbine: turb, turbine_speed: u, floor_binds })
    };
    Ok((one(&s2, &s25, &lp_st, dh_l)?, one(&s25, &s3, &hp_st, dh_h)?))
}
