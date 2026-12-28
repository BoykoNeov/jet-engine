//! RUNG 112, part 8 — THE COOLING AIR CHARGED ON THE STEADY RIG: what *Size the blades* flies, with its stage-by-stage
//! compressors (rungs 55/56) and stator levers (rung 53).
//!
//! Anchor: `docs/plans/rung112-anchor-cooling-charged.md` § 17 (the equations, and each one's reason).
//!
//! Rung 91's steady cascade and rebuild, copied, with three changes: the shares are the metal's need at every pass (or the
//! design's, held); the HP rotor also spins up its own blade air; and the two compressors' speed searches are the CORE'S
//! OWN hooks, so a stacked compressor is searched as rung 55 does it. The compressors see the cooling in one place, the
//! face flow, which every such search reads as one factor on the vane's flow.
//!
//! # Reduce — by dispatch
//!
//! No charge ⇒ never entered ([`crate::two_spool`]'s rung-39 match). No row takes air at the answer, or none is held ⇒ rung 39's own body on
//! these throats, counted ([`crate::charged_rig::counts`]).

use crate::charged_rig::{blade_air, check_root, count, Trial};
use crate::components::{ram_recovery, try_choked_mfp, Burner, Compressor, Inlet, Nozzle, Turbine};
use crate::engine::FlightCondition;
use crate::gas::{powp, Abort, FlowState, Gas};
use crate::turbine_cooling::{mix, try_cooled_pair, try_score_nozzle, Coolant, CooledHpt, TurbineCooling};
use crate::two_spool::{Cascade, CascadeMap, TwoSpoolCore, TwoSpoolMapCore, TwoSpoolMapResult, TwoSpoolResult};

/// The inner loop's stop, relative, on `Tt3` and the HP shaft's speed: the table gas's inversions scatter near 1e-11.
const TOL_PERFECT: f64 = 1e-12;
const TOL_TABLE: f64 = 1e-10;
/// The joint loop's stop on the table gas (rung 110's reason and bar); the perfect gas keeps rung 38's.
const JOINT_TABLE: f64 = 1e-10;

/// A step this small says nothing of the response: it is the gas inversions' last digits.
const STEP_MIN: f64 = 1e-8;

/// What one pass hands the next: `x` = `Tt3` over the design's, the HP shaft's speed, the two turbine efficiencies; and `h`, how
/// far to move them per unit of what the pass left open (see [`try_cascade`]).
#[derive(Clone, Copy)]
struct Seed { x: [f64; 4], h: [[f64; 4]; 4] }

fn times(h: &[[f64; 4]; 4], v: [f64; 4]) -> [f64; 4] { std::array::from_fn(|i| (0..4).map(|j| h[i][j] * v[j]).sum()) }
fn less(a: [f64; 4], b: [f64; 4]) -> [f64; 4] { std::array::from_fn(|i| a[i] - b[i]) }

impl Seed {
    /// At a point, with nothing measured: the plain step.
    fn plain(x: [f64; 4]) -> Seed { Seed { x, h: std::array::from_fn(|i| std::array::from_fn(|j| (i == j) as u8 as f64)) } }

    /// Broyden's update: `h` made to agree with the step `dx` that closed `dy` of what was open.
    fn learn(&mut self, dx: [f64; 4], dy: [f64; 4]) {
        let hy = times(&self.h, dy);
        let dot: f64 = (0..4).map(|i| dx[i] * hy[i]).sum();
        let size: f64 = dx.iter().map(|d| d * d).sum();
        // The formula divides by `dot`: near nothing, or no step worth reading, teaches nothing.
        if size.sqrt() < STEP_MIN || dot.abs() < 0.05 * size { return }
        let row: [f64; 4] = std::array::from_fn(|j| (0..4).map(|i| dx[i] * self.h[i][j]).sum());
        for i in 0..4 { for j in 0..4 { self.h[i][j] += (dx[i] - hy[i]) * row[j] / dot } }
    }
}

struct Pass { map: CascadeMap, hpt: CooledHpt, cool: TurbineCooling, q: f64 }

fn shares(core: &TwoSpoolMapCore, gas: &Gas, tt4: f64, f: f64, tt3: f64) -> Result<TurbineCooling, Abort> {
    let base = &core.base;
    match base.re_set() {
        Some(r) => Trial { gas, limit: r.rule.limit, tt3, customer: 0.0 }.at(tt4, f),
        None => Ok(base.cooling.expect("rung-112: held shares sit in `cooling`")),
    }
}

/// Both turbines and both compressors at one `(Tt4, f)`: a fixed point on `Tt3`, the HP speed and the two turbine efficiencies.
///
/// Re-set, `Tt3` answers AGAINST itself: hotter air means more of it, less gas for the turbines, a cooler `Tt3`. Near the most
/// a row may take that response is stronger than one for one, and plain passes swing for ever; the shaft's speed moves with it
/// (the spin-up). So the step is Broyden's, which learns the four numbers' responses together from the passes themselves. The
/// stop test reads what the pass left open, so the answer is the plain loop's.
/// A trial that cannot be worked out (its hot `Tt3` past the metal's limit, say) says nothing of the engine: the step to it is
/// halved, and it is an error only when no step from the last good pass works.
fn try_cascade(core: &TwoSpoolMapCore, gas: &Gas, tt2: f64, tt4: f64, f: f64, mut s: Seed) -> Result<(Pass, Seed), Abort> {
    let base = &core.base;
    let tol = if gas.hot_is_cpg() { TOL_PERFECT } else { TOL_TABLE };
    let mfp4_pin = try_choked_mfp(gas, tt4, f)?;
    let tt3_d = base.reference.station("3").tt;
    let pass = |x: [f64; 4]| -> Result<(CascadeMap, CooledHpt, TurbineCooling, f64, [f64; 4]), Abort> {
        let [t, nu_h, eta_hpt, eta_lpt] = x;
        let tt3_in = t * tt3_d;
        let cool = shares(core, gas, tt4, f, tt3_in)?;
        let (e1, e2, eps) = (cool.vane, cool.blade, cool.total());
        let burner = 1.0 - eps;
        if !(burner > 0.0) {
            return Err(Abort("rung-112: a trial whose cooling air would leave the burner none.".into()));
        }
        let q = base.blade_spin_up(nu_h);
        let air = Coolant { vane: tt3_in, blade: blade_air(gas, tt3_in, q) };
        let (hpt, (pi_lpt, tau_lpt, tt5)) = try_cooled_pair(base, gas, tt4, f, burner, e1, e2, air, eta_hpt, |tt45, f45, pi| {
            Ok((crate::steady_unchoked::try_lp_steady(base, gas, tt45, f45, eta_lpt, pi)?, eta_lpt))
        })?;
        let g = burner * (1.0 + f);
        let dh_l = base.eta_m * (g + eps) * (gas.h_t(hpt.tt45, hpt.f45) - gas.h_t(tt5, hpt.f45));
        let tt25 = gas.try_t_from_h_c(gas.h_c(tt2) + dh_l)?;
        let dh_h = base.eta_m * ((g + e1) * (gas.h_t(hpt.tt41, hpt.f41) - gas.h_t(hpt.tt44, hpt.f41)) - e2 * q);
        if !(dh_l > 0.0 && dh_h > 0.0) {
            return Err(Abort(format!("rung-112: at Tt4={tt4:.0} the cooled turbines have no work left for the compressors")));
        }
        let tt3 = gas.try_t_from_h_c(gas.h_c(tt25) + dh_h)?;
        // The vane's flow (its law's, rung 105) over the burner's share of the air: the compressors pass that much more.
        let mfp4 = mfp4_pin * (hpt.a4 / base.a4) / burner;
        let hp = (core.hooks.hp_eta_loop)(core, gas, tt4, f, tt25, tt3, mfp4, &core.map_hp())?;
        let lp = (core.hooks.lp_eta_loop)(core, gas, tt2, tt4, f, tt25, mfp4, hp.pi, &core.map_lp())?;
        let nl = lp.n * powp(tt2 / core.tt2_d, 0.5);
        let nh = hp.n * powp(tt25 / core.tt25_d, 0.5);
        let nu_hpt = nh * powp(core.tt4_d / hpt.tt41, 0.5);
        let nu_lpt = nl * powp(core.tt45_d / hpt.tt45, 0.5);
        let next = [tt3 / tt3_d, nh, core.map_hp().eta_t_at(base.eta_hpt, nu_hpt), core.map_lp().eta_t_at(base.eta_lpt, nu_lpt)];
        let map = CascadeMap {
            c: Cascade { pi_hpt: hpt.pi_hpt, tau_hpt: hpt.tau_rotor, tt45: hpt.tt45, pi_lpt, tau_lpt, tt5, pi_lpc: lp.pi, tt25,
                         pi_hpc: hp.pi, tt3, a4: hpt.a4 },
            eta_lpc: lp.eta, eta_hpc: hp.eta, eta_hpt, eta_lpt,
            m_l: lp.m, m_h: hp.m, n_l: lp.n, n_h: hp.n, nl, nh, phi_l: lp.m / lp.n, phi_h: hp.m / hp.n, nu_hpt, nu_lpt,
            slip: nl / nh,
        };
        Ok((map, hpt, cool, q, next))
    };
    // The last good pass: what it was given, and what it left open.
    let mut good = None::<([f64; 4], [f64; 4])>;
    for _ in 0..TwoSpoolCore::MAX {
        let (map, hpt, cool, q, next) = match (pass(s.x), good) {
            (Ok(p), _) => p,
            (Err(_), Some((from, _))) if (s.x[0] - from[0]).abs() > tol * from[0] => {
                s.x = std::array::from_fn(|i| 0.5 * (from[i] + s.x[i]));
                continue;
            }
            (Err(e), _) => return Err(e),
        };
        let open = less(next, s.x);
        if open[2].abs().max(open[3].abs()) <= TwoSpoolMapCore::ETA_TOL.max(tol)
            && open[0].abs() <= tol * next[0] && open[1].abs() <= tol * next[1]
        {
            return Ok((Pass { map, hpt, cool, q }, Seed { x: next, h: s.h }));
        }
        if let Some((from, was)) = good.replace((s.x, open)) { s.learn(less(s.x, from), less(was, open)) }
        let step = times(&s.h, open);
        s.x = std::array::from_fn(|i| s.x[i] + step[i]);
    }
    Err(Abort(format!("rung-112: the charged steady cascade did not settle at Tt4={tt4}")))
}

/// Where the joint `(f, pt4)` loop starts.
struct State { f: f64, pt4: f64, seed: Seed }

fn try_settle(core: &TwoSpoolMapCore, tt2: f64, pt2: f64, tt4: f64, from: State) -> Result<(f64, f64, Pass), Abort> {
    let base = &core.base;
    let tol = if base.gas().hot_is_cpg() { TwoSpoolCore::TOL } else { JOINT_TABLE };
    let State { mut f, mut pt4, mut seed } = from;
    let mut before = f64::INFINITY;
    for _ in 0..TwoSpoolCore::FAN_MAX {
        crate::steady_unchoked::track_pt4(base, pt4);
        let (p, next) = try_cascade(core, base.gas(), tt2, tt4, f, seed)?;
        let pt4_new = base.pi_b * p.map.c.pi_hpc * p.map.c.pi_lpc * pt2;
        let f_new = base.try_solve_f(p.map.c.tt3, pt4_new, tt4)?;
        // Settled at the bar, or at the rounding floor (rung 110's rule): inside the table gas's bar and no longer shrinking.
        // Large re-set shares magnify the inner loop's last digits to just above the perfect gas's bar.
        let moved = ((f_new - f).abs() / f_new).max((pt4_new - pt4).abs() / pt4_new);
        (f, pt4, seed) = (f_new, pt4_new, next);
        if moved <= tol || (moved <= JOINT_TABLE && moved >= before) { return Ok((f, pt4, p)) }
        before = moved;
    }
    Err(Abort(format!("rung-112: the charged steady point did not settle at Tt4={tt4}")))
}

/// The charged engine at `(flight, Tt4)`; `uncooled` is rung 39's body on the same throats.
pub(crate) fn body(
    core: &TwoSpoolMapCore, flight: &FlightCondition, tt4: f64, uncooled: impl Fn() -> Result<TwoSpoolMapResult, Abort>,
) -> Result<TwoSpoolMapResult, Abort> {
    core.base.refuse_customer("rung 112's steady match");
    core.base.refuse_offtake("rung 112's steady match");
    core.base.refuse_fan("rung 112's steady match");
    assert!(core.bleed == 0.0, "rung-112: the steady match takes no interstage bleed");
    let base = &core.base;
    if base.re_set().is_none() && !base.cooling_active() {
        // Held shares of none ([`crate::charged_fixed`]'s bare engine): rung 39's body, on these throats.
        count(false);
        return uncooled();
    }
    let pi_d = base.pi_d_max * ram_recovery(flight.m0);
    let (state0, _) = base.try_freestream_for(flight)?;
    let (tt2, pt2) = (state0.tt, pi_d * state0.pt);

    let design = State { f: base.f_design, pt4: base.pi_b * base.pi_hpc_design * base.pi_lpc_design * pt2,
                         seed: Seed::plain([1.0, 1.0, base.eta_hpt, base.eta_lpt]) };
    let (f, pt4, Pass { map: m, hpt, cool, q }) = try_settle(core, tt2, pt2, tt4, design)?;
    if base.re_set().is_some() {
        count(cool.is_active());
        if !cool.is_active() { return uncooled() }
        check_root(cool, tt4)?;
    }
    if !(m.c.pi_lpc > 1.0 && m.c.pi_hpc > 1.0 && 0.0 < m.c.tau_hpt && m.c.tau_hpt < 1.0 && 0.0 < m.c.tau_lpt && m.c.tau_lpt < 1.0) {
        return Err(Abort(format!("rung-112: the charged steady match is unphysical at Tt4={tt4:.0}")));
    }

    // --- the forward rebuild: both streams leave at station 3 and return at their mixers ------
    let gas = base.gas();
    let mdot_burner = hpt.a4 * pt4 * try_choked_mfp(gas, tt4, f)? / powp(tt4, 0.5) / (1.0 + f);
    let mdot = mdot_burner / (1.0 - cool.total());
    let (state0, v0) = base.try_freestream_at(flight, mdot)?;
    let s2 = Inlet::new(pi_d).apply(&state0, gas);
    let s25 = Compressor::new(m.c.pi_lpc, m.eta_lpc, None).apply(&s2, gas);
    let s3 = Compressor::new(m.c.pi_hpc, m.eta_hpc, None).apply(&s25, gas);
    let (vane, blade) = (cool.vane * mdot, cool.blade * mdot);
    let s4 = Burner::new(tt4, base.eta_b, base.pi_b).apply(&FlowState { mdot: mdot_burner, ..s3 }, gas);
    let s41 = mix(&s4, vane, s3.tt, s3.pt, gas);
    let dh_h = ((gas.h_c(s3.tt) - gas.h_c(s25.tt)) * mdot / base.eta_m + blade * q) / s41.mdot;
    let s44 = Turbine::new(m.eta_hpt, None).apply(&s41, gas, dh_h);
    let s45 = mix(&s44, blade, blade_air(gas, s3.tt, q), s3.pt, gas);
    let dh_l = (gas.h_c(s25.tt) - gas.h_c(s2.tt)) * mdot / (base.eta_m * s45.mdot);
    let s5 = Turbine::new(m.eta_lpt, None).apply(&s45, gas, dh_l);
    let exit = Nozzle::convergent(flight.p0, base.pi_n).try_apply(&s5, gas)?;
    if exit.p9 <= flight.p0 + 1e-6 && crate::steady_unchoked::refuse_unchoked(base, tt4, (1.0 + s45.far) * exit.v9 - v0)? {
        return Err(Abort(format!("rung-112: the charged steady match at Tt4={tt4:.0}, M0={:.2}: nozzle UNCHOKED -- OUT OF SCOPE",
                                 flight.m0)));
    }
    let stations = vec![("0", state0), ("2", s2), ("25", s25), ("3", s3), ("4", s4), ("41", s41), ("44", s44), ("45", s45),
                        ("5", s5), ("9", exit.state)];
    let performance = try_score_nozzle(&stations, s45.far, gas, v0, exit.t9, exit.v9, exit.p9, flight.p0, gas.hpr())?;
    let point = TwoSpoolResult {
        stations, performance, v0, v9: exit.v9, m9: exit.m9, t9: exit.t9, p9: exit.p9, thrust: mdot * performance.specific_thrust,
        tt4, m0: flight.m0, pi_lpc: m.c.pi_lpc, pi_hpc: m.c.pi_hpc, tau_lpc: s25.tt / s2.tt, tau_hpc: s3.tt / s25.tt,
        tau_hpt: m.c.tau_hpt, pi_hpt: m.c.pi_hpt, tau_lpt: m.c.tau_lpt, pi_lpt: m.c.pi_lpt, mdot_air: mdot,
        mdot_ratio: mdot / base.mdot_air_design, fan: None,
    };
    Ok(TwoSpoolMapResult {
        base: point, eta_lpc: m.eta_lpc, eta_hpc: m.eta_hpc, eta_hpt: m.eta_hpt, eta_lpt: m.eta_lpt, n_lp: m.n_l, n_hp: m.n_h,
        n_lp_ratio: m.nl, n_hp_ratio: m.nh, slip: m.slip, phi_lp: m.phi_l, phi_hp: m.phi_h, nu_hpt: m.nu_hpt, nu_lpt: m.nu_lpt,
    })
}

/// The air each row took at a steady point, per kg of HP-compressor air: read off its flows, so it is what the engine passed.
/// A point no row took air at has no cooled stations.
pub fn shares_of(r: &TwoSpoolMapResult) -> TurbineCooling {
    let at = |l: &str| r.base.stations.iter().find(|(x, _)| *x == l).map(|(_, s)| s.mdot);
    match (at("41"), at("44"), at("45")) {
        (Some(m41), Some(m44), Some(m45)) => {
            let m3 = at("3").expect("station 3");
            TurbineCooling { vane: (m41 - at("4").expect("station 4")) / m3, blade: (m45 - m44) / m3 }
        }
        _ => TurbineCooling { vane: 0.0, blade: 0.0 },
    }
}
