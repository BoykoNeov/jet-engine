//! RUNG 112 — THE COOLING AIR CHARGED (part 1: the ONE-SHAFT DESIGN POINT; two shafts: `charged_two_shaft`).
//!
//! Anchor (every decision D7–D45, the derivation and the pre-registered bars, committed before any of this code
//! existed): `docs/plans/rung112-anchor-cooling-charged.md` — § 3.1 the mixers, § 3.4 the stages, § 4 the bars.
//!
//! Rungs 91/93 cool a two-shaft, perfect-gas engine. Here the one-shaft turbojet pays for the air its turbine metal
//! needs, on every gas model: `n` equal-work stages, every row cooled as needed (D27), each stream rejoining after its
//! own row, each rotor paying to spin up its own blade air (D22), the later vanes fed from a tap partway along the
//! compressor (D30).
//!
//! # The governing equations (anchor § 3.4), per kg of compressor FACE air
//!
//! ```text
//! needs    w_r  = Gauntner inverted at row r, over the gas ENTERING the row
//! flows    G = A/(1 + A(P−1)),  A = 1+f,  P = Π(1+w_r)          burner gas; Σε = 1 − G/A
//! shaft    Δh_s·Σ R_j = P_c/η_m + (1−k)·U²·Σ ε_bj,   U² = Δh_s/ψ      every stage the same work per kg
//! vane j   M_{j−1}·h(T_{j−1}) + ε_vj·h_c(T_cool)        = R_j·h(T'_j)
//! rotor j  h(T''_j) = h(T'_j) − Δh_s
//! blade j  R_j·h(T''_j) + ε_bj·[h_c(Tt3) + (1−k)U²]     = M_j·h(T_j)
//! ```
//!
//! *Why they hold.* A stream joins after its row's throat, so it can do no work there but works in every row after.
//! One shaft and one mean radius give every wheel the same blade speed, and one loading then gives every wheel the same
//! work per kilogram. The spin-up power leaves the shaft and enters the blade air: both halves are charged, or the
//! engine's energy balance would not close ([`energy_closure`](ChargedDesign::energy_closure) checks that it does).
//!
//! # Reduce — by DISPATCH ([`counts`])
//!
//! Every share zero ⇒ [`crate::engine::Engine::run`] itself, bit for bit. A mixer at zero share is skipped, and rotors
//! with no active mixer between them expand as ONE block; only when the turbine really splits is the isentropic
//! `η_t` turned into the polytropic `e_t` that composes. Only vane 1 active ⇒ rung 91's one block from station 41.
//! `build_turbojet(…).run` is never touched (D12). The page reaches it through
//! `sandbox_cooled_design` (the Design and Engine views) and `flown_cooling` (*Fly it*).

use std::cell::Cell;

use crate::afterburner::{try_afterburn, try_score_total_or_static, AbDetail, AbMode, Afterburner};
use crate::blade_speed::{face_props, size, BladeKnobs, SpoolDuty};
use crate::components::{Burner, Component, Nozzle, NozzleExit, Turbine};
use crate::engine::{build_turbojet, FlightCondition, Losses, Performance};
use crate::gas::{m_air, powp, Abort, FlowState, Gas};
use crate::metal_temperature::{effectiveness, MetalLimit, Row, COEFF, ENDWALL, EXPONENT, MAX_PASSES,
                               PATTERN_BLADE, PATTERN_VANE, ROTOR_RELATIVE, SAFETY};
use crate::turbine_cooling::{mix, TurbineCooling};

/// D43: every re-set path this rung adds stops when no share moves by more than a ten-thousandth of a percent.
pub const SHARE_TOL: f64 = 1e-6;
/// D32: a tap's pressure is at least 2 % above its row's inlet pressure at design.
pub const TAP_MARGIN: f64 = 0.02;
/// The turbine-stage knob's range.
pub const STAGES_MAX: usize = 6;
/// Passes after which a tap may only move UP the compressor. Placing a tap on a whole stage is a step, and a step
/// inside a fixed point can alternate for ever at its edge; moving up only always keeps the 2 % margin.
const TAP_FREE_PASSES: usize = 12;

/// The rung's knobs: what the metal allows, and the turbine it is cooling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Charge {
    pub limit: MetalLimit,
    /// `n` — turbine stages on the one shaft (D21; default 3).
    pub stages: usize,
    /// `ψ = Δh_stage/U²` (D23; default 2) — sets the blade speed from the turbine's own work.
    pub loading: f64,
    /// `k` — the share of the spin-up a pre-swirl nozzle saves (D25; default 0.5, a chosen middle). 1: no spin-up.
    pub pre_swirl: f64,
    /// D29/D30: later VANES fed from a compressor tap. `false`: every row on compressor-exit air.
    pub taps: bool,
    /// The fixed point's tolerance on a share ([`SHARE_TOL`]).
    pub tol: f64,
}

impl Default for Charge {
    fn default() -> Self {
        Charge { limit: MetalLimit::gauntner_1985(1.0), stages: 3, loading: 2.0, pre_swirl: 0.5, taps: true,
                 tol: SHARE_TOL }
    }
}

impl Charge {
    pub(crate) fn check(&self) -> Result<(), Abort> {
        let no = |m: String| Err(Abort(format!("rung-112: {m}")));
        if !(1..=STAGES_MAX).contains(&self.stages) {
            return no(format!("the turbine must have 1 to {STAGES_MAX} stages: got {}.", self.stages));
        }
        if !(self.loading >= 1.0 && self.loading.is_finite()) {
            return no(format!("the stage loading must be at least 1: got {}.", self.loading));
        }
        if !(0.0..=1.0).contains(&self.pre_swirl) {
            return no(format!("the pre-swirl share must be between 0 and 1: got {}.", self.pre_swirl));
        }
        Ok(())
    }
}

/// Which body ran ([`counts`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Path {
    /// Every share zero: `Engine::run` itself.
    Uncooled,
    /// Only vane 1 takes air: rung 91's vane-only turbine, one block from station 41.
    VaneOnly,
    /// Air joins, but nowhere between two rotors: one block.
    OneBlock,
    /// Air joins between rotors: the split turbine, on the polytropic efficiency.
    Split,
}

thread_local! {
    static PATHS: Cell<[u64; 4]> = const { Cell::new([0; 4]) };
}

/// How many converged designs took each [`Path`] on this thread, in its order.
pub fn counts() -> [u64; 4] { PATHS.with(|c| c.get()) }
pub fn reset_counts() { PATHS.with(|c| c.set([0; 4])) }

// =========================================================================================
// THE ROWS — Gauntner's rule for every row (rung 93's correlation; its later-row pattern factor)
// =========================================================================================

/// `(gas the row sees, pattern factor)`. Row 0 is vane 1, row 1 blade 1, row 2 vane 2, … `t_row` is the gas entering
/// the row (absolute frame); a rotor sees 0.92 of it. Only the first vane faces the burner's hot streaks at 0.30.
fn row_gas(r: usize, t_row: f64) -> (f64, f64) {
    if r % 2 == 1 {
        (ROTOR_RELATIVE * t_row + SAFETY, PATTERN_BLADE)
    } else {
        (t_row + SAFETY, if r == 0 { PATTERN_VANE } else { PATTERN_BLADE })
    }
}

pub(crate) fn kind(r: usize) -> Row { if r % 2 == 0 { Row::Vane } else { Row::Blade } }

fn hot_spot(r: usize, t_row: f64, tc: f64) -> f64 {
    let (t, p) = row_gas(r, t_row);
    t + p * (t - tc)
}

/// The stream, over the gas entering the row, that puts row `r`'s metal at its limit (0 when it needs none). Rows 0
/// and 1 are rung 93's `try_need` (a gate).
pub fn try_row_need(r: usize, t_row: f64, tc: f64, lim: &MetalLimit) -> Result<f64, Abort> {
    let allowed = lim.of(kind(r));
    if !(allowed > tc) {
        return Err(Abort(format!(
            "rung-112: turbine stage {}'s {} metal limit ({allowed:.0} K) is at or below its cooling air's temperature \
             ({tc:.0} K) - no amount of that air can hold the metal there.", r / 2 + 1, kind(r).name())));
    }
    let y = (hot_spot(r, t_row, tc) - tc) / (allowed - tc) - 1.0;
    Ok(if y <= 0.0 { 0.0 } else { ENDWALL * COEFF * lim.factor * y.powf(EXPONENT) })
}

pub(crate) fn row_metal(r: usize, t_row: f64, tc: f64, w: f64, factor: f64) -> f64 {
    let hot = hot_spot(r, t_row, tc);
    hot - effectiveness(factor, w / ENDWALL) * (hot - tc)
}

/// Every row's share of the FACE air from the rows' needs, and the burner's gas `G` — exact (anchor § 3.4). At two
/// rows it is rung 93's `shares_for` (a gate).
pub fn shares_of(w: &[f64], f: f64) -> (Vec<f64>, f64) {
    let a = 1.0 + f;
    let p: f64 = w.iter().map(|x| 1.0 + x).product();
    let g = a / (1.0 + a * (p - 1.0));
    let mut entering = g;
    let eps = w.iter().map(|x| { let e = x * entering; entering *= 1.0 + x; e }).collect();
    (eps, g)
}

pub(crate) fn check_shares(eps: &[f64], tt4: f64) -> Result<(), Abort> {
    if let Some((r, e)) = eps.iter().enumerate().find(|(_, e)| !(**e < TurbineCooling::SHARE_MAX)) {
        return Err(Abort(format!(
            "rung-112: at {tt4:.0} K turbine stage {}'s {}s need {:.1} % of the compressor's air - past the {:.0} % one \
             row may take: this technology cannot hold the metal there.", r / 2 + 1, kind(r).name(), 100.0 * e,
            100.0 * TurbineCooling::SHARE_MAX)));
    }
    let total: f64 = eps.iter().sum();
    if !(total < TurbineCooling::TOTAL_MAX) {
        return Err(Abort(format!(
            "rung-112: at {tt4:.0} K the turbine needs {:.1} % of the compressor's air to stay within its metal limits - \
             more than half, so the burner is starved.", 100.0 * total)));
    }
    Ok(())
}

// =========================================================================================
// THE COMPRESSOR'S STAGES AND THE TAPS (D29–D34)
// =========================================================================================

/// The compressor's stage exits at design: rung 85's own stage count, each stage an equal share of the work, the
/// pressures by the compressor's polytropic efficiency. The last IS station 3.
#[derive(Clone, Debug)]
pub struct CompressorStages { pub tt: Vec<f64>, pub pt: Vec<f64> }

impl CompressorStages {
    pub fn try_new(gas: &Gas, s2: &FlowState, s3: &FlowState) -> Result<Self, Abort> {
        let (h2, h3) = (gas.h_c(s2.tt), gas.h_c(s3.tt));
        let (gamma, cp) = face_props(gas, s2.tt);
        // The Engine view's own sizing (`sandbox_cutaway::duty`), so the taps sit on the stages it draws (D34).
        let l = crate::sandbox::MapShape::Flow.map().l;
        let k = size(SpoolDuty { tt: s2.tt, dh: h3 - h2, l, gamma, cp }, BladeKnobs::default())
            .map_err(|e| Abort(format!("rung-112: the compressor cannot be sized for its taps: {e}.")))?.k;
        Self::with_count(gas, s2, s3, k)
    }

    /// The same, on a compressor whose stage count is already chosen (D36: by the design's own gas).
    pub(crate) fn with_count(gas: &Gas, s2: &FlowState, s3: &FlowState, k: usize) -> Result<Self, Abort> {
        let (h2, h3) = (gas.h_c(s2.tt), gas.h_c(s3.tt));
        let rise = |t: f64| (gas.pr_c(t) / gas.pr_c(s2.tt)).ln();
        let e_c = (s3.pt / s2.pt).ln() / rise(s3.tt);
        let (mut tt, mut pt) = (Vec::with_capacity(k), Vec::with_capacity(k));
        for i in 1..k {
            let t = gas.try_t_from_h_c(h2 + (h3 - h2) * i as f64 / k as f64)?;
            tt.push(t);
            pt.push(s2.pt * (e_c * rise(t)).exp());
        }
        tt.push(s3.tt);
        pt.push(s3.pt);
        Ok(CompressorStages { tt, pt })
    }

    pub fn len(&self) -> usize { self.tt.len() }
    pub fn is_empty(&self) -> bool { self.tt.is_empty() }

    /// D31: the lowest stage exit at least 2 % above `p_row` (0-based); the exit itself where none is.
    pub fn place(&self, p_row: f64) -> usize {
        self.pt.iter().position(|p| *p >= (1.0 + TAP_MARGIN) * p_row).unwrap_or(self.len() - 1)
    }
}

// =========================================================================================
// THE MIXERS ON EVERY GAS (anchor § 3.1)
// =========================================================================================

/// The gas path between components: the state, and on the equilibrium gas the mixture it is frozen at with the
/// condition it was frozen at (what [`try_afterburn`] needs to start from).
#[derive(Clone)]
pub(crate) struct Stream { pub s: FlowState, comp: Option<Vec<(&'static str, f64)>>, pub frozen_at: FlowState }

impl Stream {
    /// The burner's gas, its mixture frozen at station 4 on `gas`.
    pub(crate) fn burnt(gas: &Gas, s4: FlowState) -> Result<Stream, Abort> {
        let comp = if gas.is_equilibrium() { Some(gas.try_freeze_equilibrium(s4.far, s4.tt, s4.pt)?) } else { None };
        Ok(Stream { s: s4, comp, frozen_at: s4 })
    }
}

/// `air` kg/s at `(tc, pc)` joins, carrying `q` J/kg of spin-up energy.
///
/// The perfect, thermally perfect and reacting gases use one sensible balance — rung 91's [`mix`] itself at `q = 0`.
/// It is exact on the reacting gas: lean complete products plus air ARE the products at the diluted `f`. The
/// equilibrium gas RE-BALANCES its chemistry at the outlet (D18), so there the balance carries formation enthalpies.
fn try_join(gas: &Gas, m: &Stream, air: f64, tc: f64, pc: f64, q: f64) -> Result<Stream, Abort> {
    if air == 0.0 {
        return Ok(m.clone());
    }
    let air_main = m.s.mdot / (1.0 + m.s.far);
    let fuel = m.s.mdot - air_main;
    let far = fuel / (air_main + air);
    // A TRIAL's tap may sit below its row for a pass (the shares moved after it was placed); only the converged point
    // must be able to flow, and `finish` asserts it there.
    let pc = pc.max(m.s.pt);
    if let Some(comp) = &m.comp {
        if far.to_bits() == m.s.far.to_bits() {
            return Ok(m.clone());                   // a stream below round-off: the frozen mixture is unchanged
        }
        return equilibrium_join(gas, m, comp, air_main, air, tc, q, far);
    }
    let s = if q == 0.0 {
        mix(&m.s, air, tc, pc, gas)
    } else {
        let e_in = m.s.mdot * gas.h_t(m.s.tt, m.s.far) + air * (gas.h_c(tc) + q);
        let mdot = m.s.mdot + air;
        let tt = gas.try_t_from_h_t(e_in / mdot, far)?;
        assert!((mdot * gas.h_t(tt, far) - e_in).abs() <= 1e-9 * e_in.abs(), "rung-112 mixer: energy not conserved");
        assert!((mdot - (air_main + air) * (1.0 + far)).abs() <= 1e-12 * mdot, "rung-112 mixer: mass not conserved");
        FlowState { tt, pt: m.s.pt, mdot, far }
    };
    Ok(Stream { s, comp: None, frozen_at: s })
}

/// D18's mixer: `[A_g·H(comp_in, T_in) + A_c·(H_air(Tc) + q)]/(A_g + A_c) = H(comp_eq(far, T, p), T)` per mole of air on
/// the burner's own absolute scale, solved for `T`.
#[allow(clippy::too_many_arguments)]
fn equilibrium_join(
    gas: &Gas, m: &Stream, comp: &[(&'static str, f64)], air_main: f64, air: f64, tc: f64, q: f64, far: f64,
) -> Result<Stream, Abort> {
    let kg_per_mol = m_air() / 1000.0;
    let h_in = (air_main * gas.h_products_abs_b(comp, m.s.tt) + air * (gas.h_air_abs_b(tc) + q * kg_per_mol))
        / (air_main + air);
    let resid = |t: f64| -> Result<f64, Abort> {
        Ok(h_in - gas.h_products_abs_b(&gas.try_equilibrium_composition(far, t, m.s.pt)?, t))
    };
    // Start from the frozen blend read on the INLET mixture, and walk out to a sign change (falling in T).
    let h = (m.s.mdot * gas.h_t(m.s.tt, m.s.far) + air * (gas.h_c(tc) + q)) / (m.s.mdot + air);
    let t0 = gas.try_t_from_h_t(h, m.s.far)?;
    let (mut a, mut fa) = (t0, resid(t0)?);
    let dir = if fa > 0.0 { 1.0 } else { -1.0 };
    let mut step = 2.0;
    let (mut b, mut fb) = (a + dir * step, resid(a + dir * step)?);
    while fa * fb > 0.0 {
        step *= 2.0;
        if step > 2000.0 {
            return Err(Abort("rung-112 equilibrium mixer: no outlet temperature balances the energy.".to_string()));
        }
        (a, fa) = (b, fb);
        b += dir * step;
        fb = resid(b)?;
    }
    for _ in 0..100 {
        if fb == 0.0 || (b - a).abs() <= 1e-13 * b { break; }
        let c = (a * fb - b * fa) / (fb - fa);
        let fc = resid(c)?;
        if fc * fb < 0.0 { (a, fa) = (b, fb) } else { fa *= 0.5 }
        (b, fb) = (c, fc);
        if fb.abs() <= 1e-9 { break; }              // J per mole of air, on a scale of 1e4
    }
    let s = FlowState { tt: b, pt: m.s.pt, mdot: m.s.mdot + air, far };
    let out = gas.try_freeze_equilibrium(far, s.tt, s.pt)?;
    let close = (gas.h_products_abs_b(&out, s.tt) - h_in).abs();
    assert!(close <= 1e-5, "rung-112 equilibrium mixer: energy not conserved ({close:.2e} J/mol)");
    Ok(Stream { s, comp: Some(out), frozen_at: s })
}

// =========================================================================================
// THE MARCH
// =========================================================================================

/// One turbine stage's gas, on totals: entering, after the vane's air, after the rotor, leaving.
#[derive(Clone, Copy, Debug)]
pub struct StageGas { pub inlet: FlowState, pub after_vane: FlowState, pub after_rotor: FlowState, pub exit: FlowState }

/// Stations 0–4 of the uncooled engine — fixed at a design point, whatever the turbine is cooled with.
pub(crate) struct Front { pub s0: FlowState, pub v0: f64, pub s2: FlowState, pub s3: FlowState, pub s4: FlowState,
                          pub mdot: f64, burner: Burner, turbine: Turbine, pub nozzle: Nozzle, pub eta_m: f64 }

struct March { x: Expansion, dh: f64, u2: f64, spin: f64, work_c: f64 }

impl AsRef<Expansion> for March { fn as_ref(&self) -> &Expansion { &self.x } }

/// The isentropic `η_t` as the polytropic exponent that gives ONE block the same pressure ratio over the same work.
fn polytropic(gas: &Gas, inlet: &FlowState, turbine: &Turbine, dh: f64) -> f64 {
    match turbine.e_t {
        Some(e) => e,
        None if turbine.eta_t == 1.0 => 1.0,
        None => {
            let out = turbine.apply(inlet, gas, dh);
            (gas.pr_t(out.tt, out.far) / gas.pr_t(inlet.tt, inlet.far)).ln() / (out.pt / inlet.pt).ln()
        }
    }
}

pub(crate) fn front(gas: &Gas, pi_c: f64, tt4: f64, losses: Losses, fl: &FlightCondition, mdot: f64) -> (Front, Gas) {
    let eng = build_turbojet(gas.clone(), pi_c, tt4, fl.p0, losses);
    let (s0, v0) = eng.freestream_or_static(fl, mdot);
    let (mut s, mut s2, mut s3) = (s0, s0, s0);
    let (mut burner, mut turbine, mut nozzle) = (None, None, None);
    for &(label, c) in &eng.components {
        match c {
            Component::Turbine(t) => turbine = Some(t),
            Component::Nozzle(n) => nozzle = Some(n),
            c => {
                s = c.apply(&s, &eng.gas);
                if let Component::Burner(b) = c { burner = Some(b) }
                if label == "2" { s2 = s }
                if label == "3" { s3 = s }
            }
        }
    }
    let fr = Front { s0, v0, s2, s3, s4: s, mdot, burner: burner.expect("burner"),
                     turbine: turbine.expect("turbine"), nozzle: nozzle.expect("nozzle"),
                     eta_m: losses.eta_m };
    (fr, eng.gas)
}

/// The turbine at GIVEN shares and coolant sources. Fresh gas each time: the equilibrium section holds one burn
/// condition per fuel ratio (anchor § 3.1's hazard).
fn try_march(base: &Gas, fr: &Front, ch: &Charge, eps: &[f64], cool: &[(f64, f64)]) -> Result<March, Abort> {
    let gas = base;
    let n = ch.stages;
    let total: f64 = eps.iter().sum();
    let burner = 1.0 - total;
    let s4 = FlowState { mdot: fr.mdot * burner * (1.0 + fr.s4.far), ..fr.s4 };

    // THE SHAFT, per kg of face air. Tapped air pays only for the work up to its tap.
    let h3 = gas.h_c(fr.s3.tt);
    let mut work_c = h3 - gas.h_c(fr.s2.tt);
    for (e, (tc, _)) in eps.iter().zip(cool) {
        if *tc != fr.s3.tt { work_c -= e * (h3 - gas.h_c(*tc)) }
    }
    let (mut flow, mut sum_r, mut sum_b) = (burner * (1.0 + s4.far), 0.0, 0.0);
    for j in 0..n {
        flow += eps[2 * j];
        sum_r += flow;
        flow += eps[2 * j + 1];
        sum_b += eps[2 * j + 1];
    }
    let lost = 1.0 - ch.pre_swirl;
    let bracket = sum_r - lost * sum_b / ch.loading;
    if !(bracket > 0.0) {
        return Err(Abort("rung-112: spinning up the blade air would take more than the turbine makes.".to_string()));
    }
    let dh = work_c / fr.eta_m / bracket;
    let u2 = dh / ch.loading;
    let q = lost * u2;

    let x = try_expand(base, s4, fr.mdot, &fr.turbine, n, eps, cool, dh, q)?;

    // THE SHAFT CLOSES, from the turbine's own outputs: rotor power less the spin-up, against the compressor's.
    let rotor = rotor_power(&x.gas, &x.stages) / fr.mdot;
    let spin = q * sum_b;
    assert!((fr.eta_m * (rotor - spin) - work_c).abs() < 1e-6 * work_c,
            "rung-112: shaft does not close: rotors {rotor}, spin-up {spin}, compressor {work_c}");
    Ok(March { x, dh, u2, spin, work_c })
}

/// What the rotors of `stages` take out of the gas, W, from the turbine's own outputs.
pub(crate) fn rotor_power(gas: &Gas, stages: &[StageGas]) -> f64 {
    stages.iter()
        .map(|s| s.after_vane.mdot * (gas.h_t(s.after_vane.tt, s.after_vane.far) - gas.h_t(s.after_rotor.tt, s.after_rotor.far)))
        .sum::<f64>()
}

/// The turbine's inside at a given work per stage — all a shaft balance (the design) or the throats (flown) must supply.
pub(crate) struct Expansion {
    pub gas: Gas, pub stages: Vec<StageGas>, pub end: Stream, pub path: Path,
    /// Total pressure entering each stage, from the split at `e_t` (what a tap must beat).
    pub p_in: Vec<f64>,
}

/// `n` stages of `dh` J/kg each from the burner gas `s4`, the streams `eps` (shares of `mdot` face air) joining from
/// `cool`, each rotor's blade air arriving with `q` J/kg of spin-up. A fresh gas each time: the equilibrium section holds
/// one burn condition per fuel ratio (anchor § 3.1's hazard).
#[allow(clippy::too_many_arguments)]
pub(crate) fn try_expand(
    base: &Gas, s4: FlowState, mdot: f64, turbine: &Turbine, n: usize, eps: &[f64], cool: &[(f64, f64)], dh: f64, q: f64,
) -> Result<Expansion, Abort> {
    let gas = base.clone();
    let start = Stream::burnt(&gas, s4)?;
    let (stages, end, path, p_in) = try_expand_from(&gas, start, mdot, turbine, n, eps, cool, dh, q)?;
    Ok(Expansion { gas, stages, end, path, p_in })
}

/// [`try_expand`]'s march from any stream already in the gas path, on the gas that carries its mixture: the whole turbine
/// on one shaft, each shaft's own turbine on two.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn try_expand_from(
    gas: &Gas, start: Stream, mdot: f64, turbine: &Turbine, n: usize, eps: &[f64], cool: &[(f64, f64)], dh: f64, q: f64,
) -> Result<(Vec<StageGas>, Stream, Path, Vec<f64>), Abort> {
    // Where does the turbine really split? At an active mixer BETWEEN two rotors (blade 1 … vane n).
    let splits = |j: usize| j + 1 < n && (eps[2 * j + 1] != 0.0 || eps[2 * j + 2] != 0.0);
    let blocks = 1 + (0..n).filter(|&j| splits(j)).count();
    let path = if eps.iter().all(|e| *e == 0.0) { Path::Uncooled }
               else if eps[1..].iter().all(|e| *e == 0.0) { Path::VaneOnly }
               else if blocks == 1 { Path::OneBlock } else { Path::Split };

    let first = try_join(gas, &start, eps[0] * mdot, cool[0].0, cool[0].1, 0.0)?;
    // The gas must hold the work asked of it. Close to its metal's limit the cooling air asked for grows without bound, and the
    // little burnt gas left cannot drive the compressor: said in words, before a lookup outside the gas's tables.
    let ideal = n as f64 * dh / if turbine.e_t.is_some() { 1.0 } else { turbine.eta_t };
    if !gas.try_t_from_h_t(gas.h_t(first.s.tt, first.s.far) - ideal, first.s.far).is_ok_and(|t| t > 0.0) {
        return Err(Abort("The turbine's metal needs so much cooling air here that the burnt gas left cannot drive the compressor. \
                          Cool the air the compressor delivers (a lower pressure ratio or flight speed), or the burner.".to_string()));
    }
    let e_t = if n > 1 { polytropic(gas, &first.s, turbine, n as f64 * dh) } else { 1.0 };
    let part = Turbine::new(1.0, Some(e_t));

    let mut stages: Vec<StageGas> = Vec::with_capacity(n);
    let mut p_in = Vec::with_capacity(n);
    let mut now = start;
    let mut j = 0;
    while j < n {
        // One block: rotors j ..= last, with no active mixer between them.
        let last = (j..n).find(|&i| splits(i) || i + 1 == n).expect("the last rotor ends a block");
        let inlet = now.s;
        let v = if j == 0 { first.clone() } else {
            try_join(gas, &now, eps[2 * j] * mdot, cool[2 * j].0, cool[2 * j].1, 0.0)? };
        let whole = (last - j + 1) as f64 * dh;
        let out = if blocks == 1 { turbine.apply(&v.s, gas, whole) } else { part.apply(&v.s, gas, whole) };
        // The rows inside a block see the gas partway down it: a reading, so the block's own end stays exact.
        let mut a = v.s;
        for i in j..=last {
            let done = if i == last { out } else { part.apply(&v.s, gas, (i - j + 1) as f64 * dh) };
            p_in.push(if i == j { inlet.pt } else { a.pt });
            stages.push(StageGas { inlet: if i == j { inlet } else { a }, after_vane: a, after_rotor: done, exit: done });
            a = done;
        }
        now = try_join(gas, &Stream { s: out, ..v }, eps[2 * last + 1] * mdot, cool[2 * last + 1].0,
                       cool[2 * last + 1].1, q)?;
        stages[last].exit = now.s;
        j = last + 1;
    }

    Ok((stages, now, path, p_in))
}

// =========================================================================================
// THE DESIGN POINT
// =========================================================================================

/// One row of airfoils at the converged point.
#[derive(Clone, Copy, Debug)]
pub struct RowReading {
    /// 1-based turbine stage, and which row of it.
    pub stage: usize,
    pub row: Row,
    /// The gas entering the row (absolute total), its cooling air's temperature and pressure.
    pub gas_tt: f64,
    pub coolant_tt: f64,
    pub coolant_pt: f64,
    /// The compressor stage (1-based) its air is tapped from; `None`: compressor-exit air.
    pub tap: Option<usize>,
    /// Share of the compressor's face air.
    pub share: f64,
    pub metal: f64,
    pub limit: f64,
}

/// A design whose cooling holds every row of its turbine at or below its metal limit.
pub struct ChargedDesign {
    /// 0 2 3 4 (41) 5 9 — 41 only when vane 1 takes air. The turbine's inside is [`stages`](Self::stages).
    pub stations: Vec<(&'static str, FlowState)>,
    /// Per kg of FACE air, on the engine's own fuel (all the face air is back in the nozzle).
    pub performance: Performance,
    pub v0: f64,
    pub v9: f64,
    pub m9: f64,
    pub t9: f64,
    pub p9: f64,
    pub path: Path,
    pub passes: usize,
    pub rows: Vec<RowReading>,
    pub stages: Vec<StageGas>,
    /// Compressor stage exits the taps were placed on (empty: no tap asked for).
    pub compressor: Option<CompressorStages>,
    /// Work per kg of gas in every rotor, J/kg; the blade speed, m/s.
    pub dh_stage: f64,
    pub blade_speed: f64,
    /// Per kg of face air, J/kg: the compressor's work and the blade air's spin-up power.
    pub compressor_work: f64,
    pub spin_up: f64,
    /// Turbine air over face air.
    pub total_share: f64,
    /// The gas the run ended on: on the equilibrium gas it carries every mixture frozen along the way.
    pub gas: Gas,
    front: Front,
    /// The condition station 5's mixture was frozen at.
    frozen_at: FlowState,
}

impl ChargedDesign {
    pub fn station(&self, label: &str) -> &FlowState {
        &self.stations.iter().find(|(l, _)| *l == label).unwrap_or_else(|| panic!("no station {label}")).1
    }

    /// The condition station 5's mixture was last re-balanced and frozen at (D18): the last mixer's outlet, not the burner's.
    pub fn mixed_at(&self) -> &FlowState { &self.frozen_at }

    /// Fuel over FACE air — `f·(1 − Σε)`, station 5's own ratio.
    pub fn fuel(&self) -> f64 { self.station("5").far }

    /// The whole engine's energy, relative residual: air in + fuel = jet's total enthalpy + the shaft bearings' loss.
    /// Independent of the march's own checks: it sees neither the stages nor the spin-up, which is internal — charging
    /// one half of it alone would open this balance.
    pub fn energy_closure(&self) -> f64 {
        let bearings = self.compressor_work * (1.0 / self.front.eta_m - 1.0);
        energy_residual(&self.gas, &self.front, self.station("5"), &self.frozen_at, self.total_share, bearings)
    }

    /// Continue from station 5 through an afterburner (rung 102's own duct and burner), on the total fuel.
    pub fn try_afterburn(&self, ab: &Afterburner, mode: AbMode) -> Result<LitDesign, Abort> {
        try_continue(&self.gas, &self.stations, &self.frozen_at, &self.front, ab, mode)
    }
}

/// The cooled core `stations`, whose turbine-exit mixture was frozen at `frozen_at`, on through an afterburner and the
/// core's own nozzle. One shaft or two: behind the turbine they are the same pipe.
pub(crate) fn try_continue(
    gas: &Gas, stations: &[(&'static str, FlowState)], frozen_at: &FlowState, fr: &Front, ab: &Afterburner, mode: AbMode,
) -> Result<LitDesign, Abort> {
    let s5 = stations.iter().find(|(l, _)| *l == "5").expect("a cooled core ends at its turbine's exit").1;
    // `try_afterburn` reads station "4" only to know the arriving mixture: here the last mixer's.
    let (s7, detail) = try_afterburn(gas, frozen_at, &s5, fr.mdot, ab, mode)?;
    let exit = fr.nozzle.try_apply(&s7, gas)?;
    let performance = try_score_total_or_static(gas, stations, s7.far, fr.v0, exit.t9, exit.v9, exit.p9, fr.nozzle.p_ambient,
                                                gas.hpr())?;
    Ok(LitDesign { s7, performance, v9: exit.v9, detail, exit })
}

/// Air in + fuel − what leaves in station 5's gas − `taken` (J per kg of face air that leaves by the shafts), over the
/// fuel's heat.
pub(crate) fn energy_residual(
    g: &Gas, fr: &Front, s5: &FlowState, frozen_at: &FlowState, total_share: f64, taken: f64,
) -> f64 {
    let burner_air = 1.0 - total_share;
    let f = fr.s4.far;
    let b = fr.burner;
    if g.is_equilibrium() {
        let kg = m_air() / 1000.0;
        let comp5 = g.freeze_equilibrium(frozen_at.far, frozen_at.tt, frozen_at.pt);
        let n_fuel = g.n_fuel_per_air(f) * burner_air;
        let input = g.h_air_abs_b(fr.s2.tt) + n_fuel * (g.hf_fuel_molar() - (1.0 - b.eta_b) * g.lhv_molar());
        let out = g.h_products_abs_b(&comp5, s5.tt) + taken * kg;
        return (input - out) / (n_fuel * g.lhv_molar());
    }
    let heat = burner_air * f * b.eta_b * g.hpr();
    (g.h_c(fr.s2.tt) + heat - s5.mdot / fr.mdot * g.h_t(s5.tt, s5.far) - taken) / heat
}

/// The design continued through a lit (or fitted and unlit) afterburner.
#[derive(Clone, Copy, Debug)]
pub struct LitDesign { pub s7: FlowState, pub performance: Performance, pub v9: f64, pub detail: AbDetail, pub exit: NozzleExit }

/// The one-shaft turbojet `build_turbojet(gas, π_c, Tt4, p_ambient, losses)` with its turbine cooled exactly as much as
/// its metal needs, and the engine charged for the air.
///
/// Only the NEEDS are iterated (rung 93's fixed point, widened to `2n` rows): they hang on the gas temperatures, which
/// hang weakly on the shares. The shares themselves are closed form ([`shares_of`]).
pub fn try_charged_design(
    gas: &Gas, pi_c: f64, tt4: f64, losses: Losses, ch: &Charge, fl: &FlightCondition, mdot: f64,
) -> Result<ChargedDesign, Abort> {
    design_with(gas, pi_c, tt4, losses, ch, fl, mdot, None)
}

/// D36: where the design's own gas put the taps — the compressor's stage count and, per row, a 0-based stage exit
/// (`None`: compressor-exit air).
#[derive(Clone, Debug, PartialEq)]
pub struct Taps { pub count: usize, pub at: Vec<Option<usize>> }

impl Taps {
    pub(crate) fn of(c: &CompressorStages, rows: &[RowReading]) -> Taps {
        Taps { count: c.len(), at: rows.iter().map(|r| r.tap.map(|t| t - 1)).collect() }
    }
}

impl ChargedDesign {
    pub fn taps(&self) -> Option<Taps> {
        self.compressor.as_ref().map(|c| Taps::of(c, &self.rows))
    }
}

/// [`try_charged_design`] on taps already placed (D36: *Fly it* re-runs the design on its own gas). A tap that has less
/// than 2 % to spare on THIS gas feeds from the compressor exit, the rule every flown point follows (D35).
#[allow(clippy::too_many_arguments)]
pub fn try_charged_design_on(
    gas: &Gas, pi_c: f64, tt4: f64, losses: Losses, ch: &Charge, fl: &FlightCondition, mdot: f64, taps: Option<&Taps>,
) -> Result<ChargedDesign, Abort> {
    design_with(gas, pi_c, tt4, losses, ch, fl, mdot, Some(taps))
}

#[allow(clippy::too_many_arguments)]
fn design_with(
    gas: &Gas, pi_c: f64, tt4: f64, losses: Losses, ch: &Charge, fl: &FlightCondition, mdot: f64, held: Option<Option<&Taps>>,
) -> Result<ChargedDesign, Abort> {
    ch.check()?;
    let (fr, base) = front(gas, pi_c, tt4, losses, fl, mdot);
    let comp = match held {
        Some(None) => None,
        Some(Some(t)) => Some(CompressorStages::with_count(&base, &fr.s2, &fr.s3, t.count)?),
        None if ch.taps && ch.stages > 1 => Some(CompressorStages::try_new(&base, &fr.s2, &fr.s3)?),
        None => None,
    };
    let st = try_settle(ch, tt4, fr.s4.far, &fr.s3, comp.as_ref(), held, |eps, cool| try_march(&base, &fr, ch, eps, cool))?;
    finish(gas, pi_c, tt4, losses, ch, fl, fr, comp, st.m, &st.eps, &st.tap, &st.cool, st.passes)
}

/// The fixed point's end: the march, and what it was marched on.
pub(crate) struct Settled<M> { pub m: M, pub eps: Vec<f64>, pub tap: Vec<Option<usize>>, pub cool: Vec<(f64, f64)>,
                               pub passes: usize }

/// The shares and taps that hold every row, around any turbine march (one shaft's or two). `s3` is the compressor's exit,
/// `comp` the stage exits a later vane may tap, `f` the burner's fuel-air ratio.
pub(crate) fn try_settle<M: AsRef<Expansion>>(
    ch: &Charge, tt4: f64, f: f64, s3: &FlowState, comp: Option<&CompressorStages>, held: Option<Option<&Taps>>,
    march: impl Fn(&[f64], &[(f64, f64)]) -> Result<M, Abort>,
) -> Result<Settled<M>, Abort> {
    let rows = 2 * ch.stages;
    let mut eps = vec![0.0_f64; rows];
    let mut tap: Vec<Option<usize>> = match held { Some(Some(t)) => t.at.clone(), _ => vec![None; rows] };
    assert!(tap.len() == rows, "rung-112: the taps were placed on another turbine");
    for pass in 1..=MAX_PASSES {
        let cool = coolants(s3, comp, &tap);
        let m = march(&eps, &cool)?;
        let x = m.as_ref();
        let mut next = tap.clone();
        if let (Some(c), None) = (comp, held) {
            for j in 1..ch.stages {
                let at = c.place(x.p_in[j]);
                next[2 * j] = Some(match tap[2 * j] { Some(old) if pass > TAP_FREE_PASSES => at.max(old), _ => at });
            }
        }
        let cool_next = coolants(s3, comp, &next);
        let w = (0..rows).map(|r| try_row_need(r, entering(x, r).tt, cool_next[r].0, &ch.limit))
            .collect::<Result<Vec<_>, _>>()?;
        let (new, _) = shares_of(&w, f);
        // The same rows must be active too: a row appearing inside the tolerance would change the turbine's split.
        let settled = next == tap && eps.iter().zip(&new).all(|(a, b)| (a - b).abs() <= ch.tol && (*a == 0.0) == (*b == 0.0));
        if settled {
            if let (Some(c), Some(_)) = (comp, held) {
                let short = |r: usize| tap[r].is_some_and(|t| c.pt[t] < (1.0 + TAP_MARGIN) * x.p_in[r / 2]);
                if let Some(r) = (0..rows).find(|r| short(*r)) {
                    tap[r] = None;
                    continue;
                }
            }
            check_shares(&eps, tt4)?;
            return Ok(Settled { m, eps, tap, cool, passes: pass });
        }
        eps = new;
        tap = next;
    }
    Err(Abort(format!("rung-112: the cooling that holds the turbine's metal at {tt4:.0} K did not settle.")))
}

/// The engine at GIVEN shares of face air (vane 1, blade 1, vane 2, …), every row on compressor-exit air — the gates'
/// door to a state the metal did not choose (the onsets, the hand checks).
pub fn try_design_at_shares(
    gas: &Gas, pi_c: f64, tt4: f64, losses: Losses, ch: &Charge, fl: &FlightCondition, mdot: f64, eps: &[f64],
) -> Result<ChargedDesign, Abort> {
    ch.check()?;
    assert!(eps.len() == 2 * ch.stages, "rung-112: one share per row");
    check_shares(eps, tt4)?;
    let (fr, base) = front(gas, pi_c, tt4, losses, fl, mdot);
    let tap = vec![None; eps.len()];
    let cool = coolants(&fr.s3, None, &tap);
    let m = try_march(&base, &fr, ch, eps, &cool)?;
    finish(gas, pi_c, tt4, losses, ch, fl, fr, None, m, eps, &tap, &cool, 1)
}

/// The gas entering row `r`: the stage's inlet for its vane, the gas after the vane's air for its blade.
fn entering(x: &Expansion, r: usize) -> &FlowState {
    let s = &x.stages[r / 2];
    if r % 2 == 0 { &s.inlet } else { &s.after_vane }
}

pub(crate) fn coolants(s3: &FlowState, comp: Option<&CompressorStages>, tap: &[Option<usize>]) -> Vec<(f64, f64)> {
    tap.iter().map(|t| match (t, comp) {
        (Some(i), Some(c)) => (c.tt[*i], c.pt[*i]),
        _ => (s3.tt, s3.pt),
    }).collect()
}

pub(crate) fn count(path: Path) { PATHS.with(|c| { let mut x = c.get(); x[path as usize] += 1; c.set(x) }) }

/// The share of the face air that leaves the compressor before its exit.
pub(crate) fn tapped(comp: Option<&CompressorStages>, eps: &[f64], tap: &[Option<usize>]) -> f64 {
    let last = comp.map_or(usize::MAX, |c| c.len() - 1);
    eps.iter().zip(tap).filter(|(_, t)| t.is_some_and(|t| t < last)).map(|(e, _)| e).sum()
}

/// Every row at the converged point; its air must be able to flow into it (asserted).
pub(crate) fn read_rows(
    ch: &Charge, x: &Expansion, mdot: f64, comp: Option<&CompressorStages>, eps: &[f64], tap: &[Option<usize>],
    cool: &[(f64, f64)],
) -> Vec<RowReading> {
    for r in (0..eps.len()).filter(|r| eps[*r] != 0.0) {
        assert!(cool[r].1 >= entering(x, r).pt, "rung-112: cooling air at {:.0} Pa cannot flow into gas at {:.0} Pa",
                cool[r].1, entering(x, r).pt);
    }
    let last_tap = comp.map_or(usize::MAX, |c| c.len() - 1);
    (0..eps.len()).map(|r| {
        let g = entering(x, r);
        RowReading { stage: r / 2 + 1, row: kind(r), gas_tt: g.tt, coolant_tt: cool[r].0, coolant_pt: cool[r].1,
                     tap: tap[r].filter(|t| *t < last_tap).map(|t| t + 1), share: eps[r],
                     metal: row_metal(r, g.tt, cool[r].0, eps[r] * mdot / g.mdot, ch.limit.factor),
                     limit: ch.limit.of(kind(r)) }
    }).collect()
}

#[allow(clippy::too_many_arguments)]
fn finish(
    gas: &Gas, pi_c: f64, tt4: f64, losses: Losses, ch: &Charge, fl: &FlightCondition, fr: Front,
    compressor: Option<CompressorStages>, mut m: March, eps: &[f64], tap: &[Option<usize>], cool: &[(f64, f64)], passes: usize,
) -> Result<ChargedDesign, Abort> {
    count(m.x.path);
    let rows = read_rows(ch, &m.x, fr.mdot, compressor.as_ref(), eps, tap, cool);
    let tapped = tapped(compressor.as_ref(), eps, tap);
    // Moved, never cloned: a clone of the equilibrium gas starts with no mixture frozen.
    let run_gas = std::mem::take(&mut m.x.gas);
    let common = |stations, performance, exit: (f64, f64, f64, f64), v0, gas, frozen_at, fr| ChargedDesign {
        stations, performance, v0, v9: exit.0, m9: exit.1, t9: exit.2, p9: exit.3, path: m.x.path, passes, rows,
        stages: m.x.stages.clone(), compressor, dh_stage: m.dh, blade_speed: powp(m.u2, 0.5), compressor_work: m.work_c,
        spin_up: m.spin, total_share: eps.iter().sum(), gas, front: fr, frozen_at,
    };
    if m.x.path == Path::Uncooled {
        let eng = build_turbojet(gas.clone(), pi_c, tt4, fl.p0, losses);
        let r = eng.try_run(fl, fr.mdot)?;
        let s4 = *r.station("4");
        return Ok(common(r.stations, r.performance, (r.v9, r.m9, r.t9, r.p9), r.v0, eng.gas, s4, fr));
    }
    let s5 = m.x.end.s;
    // Every stream is back: the nozzle passes the whole face air and the fuel.
    assert!((s5.mdot - fr.mdot * (1.0 + s5.far)).abs() <= 1e-10 * s5.mdot, "rung-112: air lost on the way to the nozzle");
    let exit = fr.nozzle.try_apply(&s5, &run_gas)?;
    let s3 = FlowState { mdot: fr.mdot * (1.0 - tapped), ..fr.s3 };
    let mut stations = vec![("0", fr.s0), ("2", fr.s2), ("3", s3), ("4", m.x.stages[0].inlet)];
    if eps[0] != 0.0 { stations.push(("41", m.x.stages[0].after_vane)) }
    stations.push(("5", s5));
    stations.push(("9", exit.state));
    let performance = try_score_total_or_static(&run_gas, &stations, s5.far, fr.v0, exit.t9, exit.v9, exit.p9, fl.p0,
                                                run_gas.hpr())?;
    let v0 = fr.v0;
    Ok(common(stations, performance, (exit.v9, exit.m9, exit.t9, exit.p9), v0, run_gas, m.x.end.frozen_at, fr))
}
