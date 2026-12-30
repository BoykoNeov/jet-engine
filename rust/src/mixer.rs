//! RUNG 115 — THE MIXED EXHAUST: the fan's air and the core's gas meet in one pipe and leave through one nozzle.
//!
//! **The rung** (`docs/rung115-spec.md`, anchor `docs/plans/rung115-anchor-mixed-exhaust.md`). Rung 109's two jets leave at
//! two temperatures. Warming a lot of cool air a little and cooling a little hot gas a lot, at the same total energy, gives
//! more push than leaving them apart, because a jet's speed goes as the square root of its temperature. The bill is
//! pressure: the streams rub, and one that arrives at a higher total pressure throws the difference away.
//!
//! Stations: 13 → **16** (the bypass duct's end) and 5 (the turbine's exit) meet; **6A** is the mixed gas; then 7 (an
//! afterburner, if lit) and 9.
//!
//! ```text
//! duct       pt16 = π_bd·pt13,  Tt16 = Tt13                                the bypass air meets walls only
//! core in    M6 given:  h(Tt5) − h(T6) = ½M6²γRT6,  p6 from the isentrope   the designer chooses the core's pipe area
//! meeting    p16 = p6                                                      at the lip nothing holds a pressure step
//! bypass in  T16 from the isentrope down to p6,  V16² = 2(h(Tt16) − h(T16))  so M16 and the area ratio are OUTPUTS
//! mass       ρ·V·A = ṁ5 + ṁ16,   A = A6 + A16                              a pipe of constant area
//! momentum   p·A + (ṁ5+ṁ16)·V = p6·A + ṁ5·V6 + ṁ16·V16                    no wall friction; no wall faces the flow
//! energy     (ṁ5+ṁ16)·h(Tt6A) = ṁ5·h(Tt5) + ṁ16·h(Tt16)                    no heat, no work
//! friction   pt6A = π_mf·pt(mixed)                                         the mixer lobes' own loss
//! ```
//!
//! The last pipe solve is the afterburner's ([`constant_area_exit`]): heat added to one stream and a cold stream added to a
//! hot one obey the same three laws. Mixing is COMPLETE; real mixers reach 60 to 85 % (the anchor's S2, S3).
//!
//! **The mixed gas** carries the core's fuel over ALL the air. On the reacting gas that is exact. The two gases of fixed
//! properties get the mass average of their two sections ([`blended`]) — most of this stream is air, so the hot section's
//! own numbers would be wrong. The equilibrium gas re-balances its chemistry at `(f6A, Tt6A, pt5)` and freezes (rung 112).
//!
//! Reduces: separate exhausts are rung 109's own run (this module is never entered), and a bypass ratio of 0 is the turbojet
//! (there is nothing to mix; the page never comes here).

use crate::afterburner::{constant_area_exit, static_at_mach, try_afterburn, try_score_total_or_static, AbDetail, AbMode, Afterburner};
use crate::components::{Nozzle, NozzleExit};
use crate::engine::{EngineResult, Performance};
use crate::gas::{powp, Abort, FlowState, Gas, GasSpec};
use crate::turbofan::{CoreTo4, Fan, Turbofan, TurbofanResult, PI_F_RANGE};

/// The mixer's knobs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mixer {
    /// Mach number of the core's gas where the streams meet: the pipe's size.
    pub m_core: f64,
    /// Bypass duct total-pressure ratio (13 → 16).
    pub pi_bd: f64,
    /// The mixer's own friction, on top of the loss the mixing makes.
    pub pi_mf: f64,
}

impl Default for Mixer {
    fn default() -> Self { Mixer { m_core: 0.40, pi_bd: 0.99, pi_mf: 0.99 } }
}

/// What happened where the streams met.
#[derive(Clone, Copy, Debug)]
pub struct MixDetail {
    pub s16: FlowState,
    pub s6a: FlowState,
    /// Mach numbers: the core's (the knob), the bypass air's, the mixed gas's before the friction.
    pub m_core: f64,
    pub m_bypass: f64,
    pub m_mixed: f64,
    /// The static pressure both streams meet at, Pa.
    pub p_meet: f64,
    /// `A16/A6`.
    pub area_ratio: f64,
    /// Total pressure after mixing, before friction, over the core's — above 1 where the bypass air pushes harder.
    pub pi_mix: f64,
}

/// The mixed gas and the property set it runs on.
pub struct Mixed {
    pub detail: MixDetail,
    /// Carries the mixed stream on its hot section, and on the equilibrium gas its frozen mixture.
    pub gas: Gas,
    /// The condition that mixture was frozen at (station 6A's fuel and temperature, the core's total pressure).
    pub frozen_at: FlowState,
}

fn no(m: &str) -> Abort { Abort(m.to_string()) }

/// The refusals of this module start with one of these (plain words for the page).
pub const PUSHED_BACK: &str = "The two streams cannot meet: the bypass air arrives with less pressure than the core's gas \
    pushes with where they meet, so the gas would drive it back up the duct. Raise the fan pressure ratio or the bypass ratio.";
pub const TOO_FAST: &str = "The two streams cannot meet: the bypass air arrives with so much more pressure than the core's gas \
    that it would enter the mixer faster than sound. Lower the fan pressure ratio or the bypass ratio.";
pub const MIXER_CHOKES: &str = "The mixer pipe is too small: the mixed gas would reach the speed of sound inside it. Lower the \
    core's Mach number at the mixer.";
pub const NO_MIXED_PRESSURE: &str = "The mixed gas has less pressure than the outside air, so the nozzle cannot expel it. The \
    turbine has used up too much, or the losses are too high for this fan.";

/// Is this one of the rung's own refusals, or rung 109's?
pub fn is_refusal(e: &Abort) -> bool {
    [PUSHED_BACK, TOO_FAST, MIXER_CHOKES, NO_MIXED_PRESSURE].contains(&e.0.as_str()) || crate::turbofan::is_refusal(e)
}

/// The gas with its hot section the mass average of `hot` kg/s of its hot section and `cold` kg/s of its cold one.
///
/// Per kilogram, enthalpy and entropy are linear in the parts, so `cp` and `R` average by mass and a tabulated `cp(T)/R`
/// averages weighted by each part's `R`. On the perfect gas the exponent `(γ−1)/γ` averages weighted by `cp`: a gas whose three
/// constants agree stays so, and one whose do not (rung 1's rounded air) mixes with itself to itself. A reacting gas keeps its own
/// section: air is its products at no fuel.
pub fn blended(gas: &Gas, hot: f64, cold: f64) -> Gas {
    let s = &gas.spec;
    if s.reacting_hot || s.equilibrium {
        return gas.clone();
    }
    let (yh, yc) = (hot / (hot + cold), cold / (hot + cold));
    let r_t = yh * s.r_t + yc * s.r_c;
    match (&s.cp_t_coeffs, &s.cp_c_coeffs) {
        (Some(t), Some(c)) => {
            let avg = |t: &[f64; 5], c: &[f64; 5]| std::array::from_fn(|i| (yh * s.r_t * t[i] + yc * s.r_c * c[i]) / r_t);
            Gas::new(GasSpec { r_t, cp_t_coeffs: Some((avg(&t.0, &c.0), avg(&t.1, &c.1))), ..s.clone() })
        }
        (None, None) => {
            let cp_t = yh * s.cp_t + yc * s.cp_c;
            let g = (yh * s.cp_t * gas.g_t() + yc * s.cp_c * gas.g_c()) / cp_t;
            Gas::new(GasSpec { r_t, cp_t, gamma_t: 1.0 / (1.0 - g), ..s.clone() })
        }
        _ => panic!("rung-115: a gas perfect in one section and tabulated in the other is not mixed"),
    }
}

/// The bypass air expanded from its totals to static pressure `p`: `(T, V, M)`.
fn try_bypass_entry(gas: &Gas, s16: &FlowState, p: f64) -> Result<(f64, f64, f64), Abort> {
    if s16.pt <= p {
        return Err(no(PUSHED_BACK));
    }
    // Sound speed needs p/pt near 0.53 on air: below a half it is certainly passed, and the tables are not asked how far.
    if p < 0.5 * s16.pt {
        return Err(no(TOO_FAST));
    }
    let t = gas.t_from_pr_c(gas.pr_c(s16.tt) * (p / s16.pt));
    let v = powp(2.0 * (gas.h_c(s16.tt) - gas.h_c(t)), 0.5);
    let m = v / powp(gas.gamma_c_at(t) * gas.r_c() * t, 0.5);
    if m >= 1.0 { Err(no(TOO_FAST)) } else { Ok((t, v, m)) }
}

/// RUNG 116: the bypass air's flow per area into a pipe at static pressure `p`, by [`try_bypass_entry`]'s own law, held at its sonic value
/// below the sonic pressure: a search passes through there smoothly, and only its answer is asked whether the air is too fast.
pub(crate) fn bypass_flux(gas: &Gas, s16: &FlowState, p: f64) -> f64 {
    if !(s16.pt > p) { return 0.0 }
    // The sonic pressure is near 0.53 of the total on air: above 0.6 it need not be asked for.
    let p = if p > 0.6 * s16.pt { p } else {
        match crate::turbofan::try_cold_sonic_throat(gas, s16.tt, s16.pt) { Ok((_, sonic, _)) => p.max(sonic), Err(_) => return 0.0 }
    };
    let t = gas.t_from_pr_c(gas.pr_c(s16.tt) * (p / s16.pt));
    // At a pressure a rounding below the total the inverse can land a rounding above `Tt16`: no flow, not the root of a negative.
    p * powp(2.0 * (gas.h_c(s16.tt) - gas.h_c(t)).max(0.0), 0.5) / (gas.r_c() * t)
}

/// Station 5's gas and station 13's air to station 6A. `frozen_at` is the condition station 5's mixture was frozen at (the
/// burner's exit, or a cooled engine's last mixer).
pub fn try_mix(gas: &Gas, frozen_at: &FlowState, s5: &FlowState, s13: &FlowState, mx: &Mixer) -> Result<Mixed, Abort> {
    assert!(s13.mdot > 0.0, "rung-115: no bypass air to mix; a bypass ratio of 0 is the turbojet");
    let f5 = s5.far;
    let s16 = FlowState { pt: mx.pi_bd * s13.pt, ..*s13 };
    // THE MEETING. A clone of the equilibrium gas starts with no mixture frozen: this pipe freezes its own two.
    let gas_in = gas.clone();
    let comp5 = if gas.is_equilibrium() {
        Some(gas_in.try_freeze_equilibrium(frozen_at.far, frozen_at.tt, frozen_at.pt)?)
    } else { None };
    let (t6, p6, v6) = static_at_mach(&gas_in, f5, s5.tt, s5.pt, mx.m_core);
    let (t16, v16, m_bypass) = try_bypass_entry(gas, &s16, p6)?;
    let a6 = s5.mdot * gas_in.r_t_at(f5) * t6 / (p6 * v6);
    let a16 = s16.mdot * gas.r_c() * t16 / (p6 * v16);
    let area = a6 + a16;

    // THE MIXED GAS: mass, fuel, energy.
    let mdot = s5.mdot + s16.mdot;
    let air5 = s5.mdot / (1.0 + f5);
    let far = (s5.mdot - air5) / (air5 + s16.mdot);
    let e_in = s5.mdot * gas_in.h_t(s5.tt, f5) + s16.mdot * gas.h_c(s16.tt);
    let (tt, gas_out) = match &comp5 {
        None => {
            let g = blended(gas, s5.mdot, s16.mdot);
            let tt = g.try_t_from_h_t(e_in / mdot, far)?;
            assert!((mdot * g.h_t(tt, far) - e_in).abs() <= 1e-9 * e_in.abs(), "rung-115 mixer: energy not conserved");
            (tt, g)
        }
        Some(c) => (try_equilibrium_tt(&gas_in, c, air5, s5, &s16, far, e_in / mdot)?, gas_in.clone()),
    };
    let frozen_out = FlowState { tt, pt: s5.pt, mdot, far };
    if comp5.is_some() {
        gas_out.try_freeze_equilibrium(frozen_at.far, frozen_at.tt, frozen_at.pt)?;
        gas_out.try_freeze_equilibrium(far, tt, s5.pt)?;
    }

    // THE PIPE: mass and momentum, the subsonic state.
    let impulse = p6 + (s5.mdot * v6 + s16.mdot * v16) / area;
    let (pt, m_mixed) = constant_area_exit(&gas_out, far, tt, mdot / area, impulse)?.ok_or_else(|| no(MIXER_CHOKES))?;
    let s6a = FlowState { tt, pt: mx.pi_mf * pt, mdot, far };

    // Conservation, every run (contract #4); momentum is asserted inside the pipe solve.
    assert!((mdot - (air5 + s16.mdot) * (1.0 + far)).abs() <= 1e-12 * mdot, "rung-115 mixer: mass not conserved");
    if comp5.is_none() {
        let ds = entropy_made(&gas_in, s5, &s16, &gas_out, &FlowState { pt, ..s6a });
        assert!(ds >= -1e-9 * gas.r_c(), "rung-115 mixer: entropy falls by {ds:.3e} J/(kg K)");
    }
    let detail = MixDetail { s16, s6a, m_core: mx.m_core, m_bypass, m_mixed, p_meet: p6, area_ratio: a16 / a6, pi_mix: pt / s5.pt };
    Ok(Mixed { detail, gas: gas_out, frozen_at: frozen_out })
}

/// Entropy made per kg of mixed gas, J/(kg·K), each part keeping its composition and spreading to its partial pressure: the
/// second law's whole statement for two different gases. Two streams of the SAME gas would be charged for a mixing that is
/// not one, so this may only overstate, by at most `R·ln 2`; it is a floor check, not a reading.
fn entropy_made(gas_in: &Gas, s5: &FlowState, s16: &FlowState, gas_out: &Gas, out: &FlowState) -> f64 {
    let (y5, y16) = (s5.mdot / out.mdot, s16.mdot / out.mdot);
    let (r5, r16, r) = (gas_in.r_t_at(s5.far), gas_in.r_c(), gas_out.r_t_at(out.far));
    // Moles of each part over the mixture's.
    let (x5, x16) = (y5 * r5 / r, y16 * r16 / r);
    let part = |r: f64, pr_out: f64, pr_in: f64, p_in: f64, x: f64| r * ((pr_out / pr_in).ln() - (x * out.pt / p_in).ln());
    y5 * part(r5, gas_in.pr_t(out.tt, s5.far), gas_in.pr_t(s5.tt, s5.far), s5.pt, x5)
        + y16 * part(r16, gas_in.pr_c(out.tt), gas_in.pr_c(s16.tt), s16.pt, x16)
}

/// The equilibrium gas's mixed temperature: the absolute balance per mole of air, products re-balanced at the outlet (rung
/// 112's mixer, there for a few percent of cooling air). Seeded from the unreacted blend; the re-balancing only warms it by the
/// little CO and H₂ the core still carried.
fn try_equilibrium_tt(
    gas: &Gas, comp5: &[(&'static str, f64)], air5: f64, s5: &FlowState, s16: &FlowState, far: f64, h: f64,
) -> Result<f64, Abort> {
    let air = air5 + s16.mdot;
    let h_in = (air5 * gas.h_products_abs_b(comp5, s5.tt) + s16.mdot * gas.h_air_abs_b(s16.tt)) / air;
    let resid = |t: f64| -> Result<f64, Abort> {
        Ok(h_in - gas.h_products_abs_b(&gas.try_equilibrium_composition(far, t, s5.pt)?, t))
    };
    let (mut a, mut b) = { let t = gas.try_t_from_h_t(h, s5.far)?; (t, t + 5.0) };
    let (mut fa, mut fb) = (resid(a)?, resid(b)?);
    // Falling in T: walk out until the root is between.
    let mut step = 5.0;
    while fa * fb > 0.0 {
        step *= 2.0;
        if step > 2000.0 {
            return Err(no("rung-115 equilibrium mixer: no outlet temperature balances the energy."));
        }
        if fb > 0.0 { (a, fa) = (b, fb); b += step; fb = resid(b)?; } else { (b, fb) = (a, fa); a -= step; fa = resid(a)?; }
    }
    for _ in 0..100 {
        if fb == 0.0 || (b - a).abs() <= 1e-13 * b { break; }
        let c = (a * fb - b * fa) / (fb - fa);
        let fc = resid(c)?;
        if fc * fb < 0.0 { (a, fa) = (b, fb) } else { fa *= 0.5 }
        (b, fb) = (c, fc);
        if fb.abs() <= 1e-9 { break; }              // J per mole of air, on a scale of 1e4
    }
    assert!(fb.abs() <= 1e-5, "rung-115 equilibrium mixer: energy not conserved ({fb:.2e} J/mol)");
    Ok(b)
}

/// A turbofan with one exhaust.
pub struct MixedRun {
    /// Stations 0 2 (25) 3 4 (41 45) 5 6A 9 and the one jet; `performance` is per TOTAL air. No fan jet: `fan` is `None`, and the
    /// whole push, per kg of core air, stands in `core_thrust`.
    pub result: TurbofanResult,
    pub s13: FlowState,
    pub detail: MixDetail,
    pub nozzle: Nozzle,
    /// The mixed stream's gas ([`Mixed::gas`]) and where its mixture was frozen.
    pub gas: Gas,
    pub frozen_at: FlowState,
}

/// The mixed engine continued through an afterburner.
#[derive(Clone, Copy, Debug)]
pub struct LitMixed { pub s7: FlowState, pub performance: Performance, pub detail: AbDetail, pub exit: NozzleExit }

/// Mix, expand and score, from a turbine exit `stations` ends at. `mdot` is the core's air.
#[allow(clippy::too_many_arguments)]
pub(crate) fn try_exhaust(
    gas: &Gas, mut stations: Vec<(&'static str, FlowState)>, frozen_at: &FlowState, s13: FlowState, alpha: f64, v0: f64,
    nozzle: Nozzle, mx: &Mixer,
) -> Result<MixedRun, Abort> {
    let s5 = stations.iter().find(|(l, _)| *l == "5").expect("a core ends at its turbine's exit").1;
    let m = try_mix(gas, frozen_at, &s5, &s13, mx)?;
    let s6a = m.detail.s6a;
    let exit = nozzle.try_apply(&s6a, &m.gas).map_err(|e| if e.0.starts_with("nozzle back-pressure") { no(NO_MIXED_PRESSURE) } else { e })?;
    let performance = try_score_total_or_static(&m.gas, &stations, s6a.far, v0, exit.t9, exit.v9, exit.p9, nozzle.p_ambient, gas.hpr())?;
    stations.extend([("6A", s6a), ("9", exit.state)]);
    let core = EngineResult { stations, performance, v0, v9: exit.v9, m9: exit.m9, t9: exit.t9, p9: exit.p9 };
    let result = TurbofanResult { alpha, core, fan: None, core_thrust: performance.specific_thrust * (1.0 + alpha), fan_thrust: 0.0 };
    Ok(MixedRun { result, s13, detail: m.detail, nozzle, gas: m.gas, frozen_at: m.frozen_at })
}

/// Rung 109's engine with its two streams mixed. `fan.pi_fn` (the fan nozzle and its duct) is not read: there is no fan nozzle.
pub fn try_mixed(tf: &Turbofan, c: &CoreTo4, fan: Fan, mx: &Mixer) -> Result<MixedRun, Abort> {
    assert!(fan.alpha > 0.0, "rung-115: a bypass ratio of 0 is the turbojet's run");
    let (s13, s5) = tf.try_turbine(c, fan)?;
    let s4 = c.stations.iter().find(|(l, _)| *l == "4").expect("the core ran to the burner's exit").1;
    let mut stations = c.stations.clone();
    stations.push(("5", s5));
    try_exhaust(&tf.engine.gas, stations, &s4, s13, fan.alpha, c.v0, tf.core_nozzle(), mx)
}

impl MixedRun {
    pub fn performance(&self) -> &Performance { &self.result.core.performance }
    /// `pt16/pt5`.
    pub fn pressure_ratio(&self) -> f64 { self.detail.s16.pt / self.result.core.station("5").pt }
    /// Air through the whole engine, kg/s.
    pub fn air(&self) -> f64 { self.detail.s6a.mdot / (1.0 + self.detail.s6a.far) }

    /// Rung 102's afterburner on station 6A: every kilogram of air is in it, so the bypass air's oxygen burns too.
    pub fn try_afterburn(&self, ab: &Afterburner, mode: AbMode) -> Result<LitMixed, Abort> {
        let (s7, detail) = try_afterburn(&self.gas, &self.frozen_at, &self.detail.s6a, self.air(), ab, mode)?;
        let exit = self.nozzle.try_apply(&s7, &self.gas)?;
        let r = &self.result.core;
        let performance = try_score_total_or_static(&self.gas, &r.stations, s7.far, r.v0, exit.t9, exit.v9, exit.p9,
                                                    self.nozzle.p_ambient, self.gas.hpr())?;
        Ok(LitMixed { s7, performance, detail, exit })
    }
}

/// `pt16/pt5` before anything mixes, for [`matched_pi_f`]; `None` past the turbine's wall.
pub fn pressure_match(tf: &Turbofan, c: &CoreTo4, fan: Fan, mx: &Mixer) -> Option<f64> {
    tf.try_turbine(c, fan).ok().map(|(s13, s5)| mx.pi_bd * s13.pt / s5.pt)
}

/// The fan pressure ratio that brings both streams to the mixer at one total pressure, in [`PI_F_RANGE`]. `ratio` is
/// `pt16/pt5` at a fan pressure ratio (`None`: the turbine cannot pay for it, so the match lies below). It rises with `π_f`: a stronger fan
/// pushes harder and leaves the turbine's gas with less. `None`: no match inside the range.
pub fn matched_pi_f(ratio: impl Fn(f64) -> Option<f64>) -> Option<f64> {
    let g = |x: f64| ratio(x).map_or(f64::INFINITY, f64::ln);
    let (mut a, mut b) = PI_F_RANGE;
    a += 1e-3;
    let (mut fa, mut fb) = (g(a), g(b));
    if !(fa <= 0.0 && fb >= 0.0) { return None; }
    for i in 0..200 {
        if fa == 0.0 { return Some(a); }
        if fb == 0.0 || b - a <= 1e-13 * b { return Some(b); }
        // False position, a halving every third step and wherever the far end is past the turbine's wall.
        let x = if fb.is_finite() && i % 3 != 2 { (a * fb - b * fa) / (fb - fa) } else { 0.5 * (a + b) };
        let x = if x > a && x < b { x } else { 0.5 * (a + b) };
        let fx = g(x);
        if fx.abs() <= 1e-13 { return Some(x); }
        if fx < 0.0 { (a, fa) = (x, fx) } else { (b, fb) = (x, fx) }
    }
    Some(0.5 * (a + b))
}

/// The mixed engine's best fan.
#[derive(Clone, Copy, Debug)]
pub struct BestMixed {
    pub pi_f: f64,
    pub tsfc: f64,
    /// The fan pressure ratios between which the engine runs, inside [`PI_F_RANGE`].
    pub window: (f64, f64),
    /// The best sits at the range's top.
    pub at_top: bool,
}

/// The fan pressure ratio with the lowest fuel per thrust. The ratios that run are a window with a wall on each side, often
/// narrower than a coarse scan's step, so the search starts INSIDE it, at the matched ratio (or the range's top, where the match
/// lies above it), finds both walls by bisection, scans nine points between and refines by golden section to 1e−4.
pub fn best_mixed_pi_f(tsfc: impl Fn(f64) -> Result<f64, Abort>, matched: Option<f64>) -> Option<BestMixed> {
    let eval = |x: f64| tsfc(x).ok().filter(|t| t.is_finite() && *t > 0.0);
    let (lo, hi) = (PI_F_RANGE.0 + 1e-3, PI_F_RANGE.1);
    let seed = matched.or(Some(hi)).filter(|x| eval(*x).is_some())?;
    let wall = |end: f64| -> f64 {
        if eval(end).is_some() { return end; }
        let (mut inside, mut outside) = (seed, end);
        while (outside - inside).abs() > 1e-4 {
            let mid = 0.5 * (inside + outside);
            if eval(mid).is_some() { inside = mid } else { outside = mid }
        }
        inside
    };
    let window = (wall(lo), wall(hi));
    let at = |i: usize| window.0 + (window.1 - window.0) * i as f64 / 8.0;
    let all: Vec<(f64, f64)> = (0..9).map(at).chain([seed]).filter_map(|x| eval(x).map(|y| (x, y))).collect();
    let mut best = *all.iter().min_by(|a, b| a.1.total_cmp(&b.1))?;
    let step = (window.1 - window.0) / 8.0;
    let (mut a, mut b) = ((best.0 - step).max(window.0), (best.0 + step).min(window.1));
    let g = 0.5 * (5f64.sqrt() - 1.0);
    let cost = |x: f64| eval(x).unwrap_or(f64::INFINITY);
    let (mut x1, mut x2) = (b - g * (b - a), a + g * (b - a));
    let (mut f1, mut f2) = (cost(x1), cost(x2));
    while b - a > 1e-4 {
        if f1 <= f2 { b = x2; x2 = x1; f2 = f1; x1 = b - g * (b - a); f1 = cost(x1); }
        else { a = x1; x1 = x2; f1 = f2; x2 = a + g * (b - a); f2 = cost(x2); }
    }
    for p in [(x1, f1), (x2, f2)] { if p.1 < best.1 { best = p } }
    Some(BestMixed { pi_f: best.0, tsfc: best.1, window, at_top: hi - best.0 <= 1e-4 })
}

/// [`best_mixed_pi_f`] on the uncooled engine, with the matched ratio it started from.
pub fn best_mixed(tf: &Turbofan, c: &CoreTo4, fan: Fan, mx: &Mixer) -> (Option<f64>, Option<BestMixed>) {
    let matched = matched_pi_f(|pi_f| pressure_match(tf, c, Fan { pi_f, ..fan }, mx));
    (matched, best_mixed_pi_f(|pi_f| try_mixed(tf, c, Fan { pi_f, ..fan }, mx).map(|r| r.performance().tsfc), matched))
}
