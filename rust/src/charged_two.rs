//! RUNG 112 — THE COOLING AIR CHARGED (part 3: the TWO-SHAFT and TURBOFAN design point, D42).
//!
//! Anchor: `docs/plans/rung112-anchor-cooling-charged.md` — § 3.3 the split turbine, § 4.2's P7, § 10 what was built.
//!
//! A design with a fan pressure ratio above 1, or a bypass stream, has two shafts. Its turbine is one HP stage, whose work is
//! the HP compressor's, and `n − 1` LP stages that share the LP shaft's work equally: the core air through the fan root
//! and, with a bypass stream, the bypass air through the fan tip. Every row is cooled as needed ([`crate::charged_cooling`]'s
//! rows, shares, mixers and march — one call per turbine), the later vanes tapped on the HP compressor only (D45).
//!
//! ```text
//! HP   Δh_H·R_1        = P_H/η_m + (1−k)·U_H²·ε_b1          P_H = (h3 − h25) − Σ_taps ε·(h3 − h_tap),  U_H² = Δh_H/ψ
//! LP   Δh_L·Σ_{j≥2}R_j = P_L/η_m + (1−k)·U_L²·Σ_{j≥2}ε_bj   P_L = (h25 − h2) + α·(h13 − h2),           U_L² = Δh_L/ψ
//! ```
//!
//! *Why it holds.* Each shaft's turbine pays its own compressor, its own bearing and the spin-up of its own blades' air. The
//! wheels of one shaft share a speed and a loading, so they share a work per kilogram; two shafts share neither.
//!
//! **Efficiencies:** the two-shaft hardware's (`split_rung109`), read off the UNCOOLED lumped design (anchor § 3.3): they are
//! the blading's. The LP turbine converts its own to a polytropic one only where air joins between its rotors.
//!
//! **Reduce, by dispatch:** every share zero ⇒ [`crate::turbofan::Turbofan::try_run`] itself (with no bypass, the turbojet's
//! own run). Nothing on the page calls this module yet.

use crate::blade_speed::{face_props, size, BladeKnobs, SpoolDuty};
use crate::afterburner::try_score_total_or_static;
use crate::charged_cooling::{check_shares, front, kind, row_metal, settled, shares_of, tap_air, try_expand, try_row_need, Charge,
                             CompressorStages, Expansion, Front, Path, Placement, RowReading, StageGas, Stream, TAP_FREE_PASSES,
                             TAP_MARGIN, TOO_DEEP};
use crate::components::{Compressor, Nozzle, Turbine};
use crate::engine::{FlightCondition, Losses, Performance};
use crate::flown_turbofan::{dhs, split_rung109, FanComponents};
use crate::gas::{m_air, powp, Abort, FlowState, Gas};
use crate::metal_temperature::MAX_PASSES;
use crate::turbofan::{build_turbofan, score_turbofan, try_cold_nozzle, Fan, FanStream, NO_CORE_PRESSURE};

/// What each shaft's compressor asks of its turbine, per kg of core face air, before the taps' saving.
struct Duty { h25: f64, s25: FlowState, lp: f64 }

/// Both turbines at given shares.
struct March { gas: Gas, hp: Expansion, lp: Expansion, dh: [f64; 2], u2: [f64; 2], spin: [f64; 2], work: [f64; 2] }

/// Where the later vanes' air comes from.
enum Taps<'a> { None, Rule(CompressorStages), Placed(&'a Placement) }

/// A two-shaft design whose cooling holds every row of both turbines at or below its metal limit.
pub struct TwoShaftDesign {
    /// 0 2 25 3 4 (41) 45 5 9, on the core; with no air anywhere, today's run's own stations.
    pub stations: Vec<(&'static str, FlowState)>,
    /// Per kg of TOTAL air (with no bypass, the core's).
    pub performance: Performance,
    pub alpha: f64,
    pub fan: Option<FanStream>,
    /// N·s per kg of core air.
    pub core_thrust: f64,
    pub v0: f64,
    pub v9: f64,
    pub m9: f64,
    pub t9: f64,
    pub p9: f64,
    /// Which body each turbine ran: `[HP, LP]`. `Uncooled` on both ⇒ today's engine ran.
    pub paths: [Path; 2],
    pub passes: usize,
    /// Rows 1–2 are the HP turbine's, the rest the LP turbine's. A `tap` counts HP-compressor stages.
    pub rows: Vec<RowReading>,
    pub stages: Vec<StageGas>,
    /// The two-shaft hardware the design was split into.
    pub components: FanComponents,
    /// The HP compressor's stage exits (empty: no tap asked for).
    pub compressor: Option<CompressorStages>,
    /// `[HP, LP]`: work per kg of gas in each rotor, J/kg; the blade speed, m/s; the compressors' work and the blade air's
    /// spin-up, J per kg of core face air.
    pub dh_stage: [f64; 2],
    pub blade_speed: [f64; 2],
    pub compressor_work: [f64; 2],
    pub spin_up: [f64; 2],
    /// Turbine air over core face air.
    pub total_share: f64,
    pub gas: Gas,
    front: Front,
    frozen_at: FlowState,
}

impl TwoShaftDesign {
    pub fn station(&self, label: &str) -> &FlowState {
        &self.stations.iter().find(|(l, _)| *l == label).unwrap_or_else(|| panic!("no station {label}")).1
    }
    /// Fuel over core face air.
    pub fn fuel(&self) -> f64 { self.station("5").far }
    pub fn thrust_per_core(&self) -> f64 { self.performance.specific_thrust * (1.0 + self.alpha) }
    /// Where its taps sit, to carry to another gas (D36).
    pub fn placement(&self) -> Placement {
        let (p25, p3) = (self.station("25").pt, self.front.s3.pt);
        Placement {
            compressor: self.compressor.clone(), tap: self.rows.iter().map(|r| r.tap.map(|t| t - 1)).collect(),
            rise: self.rows.iter().map(|r| r.tap.map(|_| (r.coolant_pt - p25) / (p3 - p25))).collect(),
        }
    }
    /// The whole engine's energy, relative residual: core air in + fuel = core jet + the bypass stream's gain + both shafts'
    /// bearings. Independent of the march: it sees neither the stages nor the spin-up.
    pub fn energy_closure(&self) -> f64 {
        let (fr, g, s5) = (&self.front, &self.gas, self.station("5"));
        let out = self.compressor_work.iter().sum::<f64>() * (1.0 / fr.eta_m - 1.0)
            + self.fan.map_or(0.0, |f| self.alpha * (g.h_c(f.s13.tt) - g.h_c(fr.s2.tt)));
        let (burner_air, f, b) = (1.0 - self.total_share, fr.s4.far, fr.burner);
        if g.is_equilibrium() {
            let n_fuel = g.n_fuel_per_air(f) * burner_air;
            let comp5 = g.freeze_equilibrium(self.frozen_at.far, self.frozen_at.tt, self.frozen_at.pt);
            let input = g.h_air_abs_b(fr.s2.tt) + n_fuel * (g.hf_fuel_molar() - (1.0 - b.eta_b) * g.lhv_molar());
            return (input - g.h_products_abs_b(&comp5, s5.tt) - out * m_air() / 1000.0) / (n_fuel * g.lhv_molar());
        }
        let heat = burner_air * f * b.eta_b * g.hpr();
        (g.h_c(fr.s2.tt) + heat - s5.mdot / fr.mdot * g.h_t(s5.tt, s5.far) - out) / heat
    }
}

/// The two-shaft design with its turbines cooled exactly as much as their metal needs. `mdot` is the CORE air.
#[allow(clippy::too_many_arguments)]
pub fn try_two_shaft_design(
    gas: &Gas, pi_c: f64, tt4: f64, losses: Losses, fan: Fan, ch: &Charge, fl: &FlightCondition, mdot: f64,
) -> Result<TwoShaftDesign, Abort> {
    design(gas, pi_c, tt4, losses, fan, ch, fl, mdot, None, None)
}

/// [`try_two_shaft_design`] with its taps already placed on another gas (D36).
#[allow(clippy::too_many_arguments)]
pub fn try_two_shaft_design_placed(
    gas: &Gas, pi_c: f64, tt4: f64, losses: Losses, fan: Fan, ch: &Charge, fl: &FlightCondition, mdot: f64, place: &Placement,
) -> Result<TwoShaftDesign, Abort> {
    design(gas, pi_c, tt4, losses, fan, ch, fl, mdot, Some(place), None)
}

/// The engine at GIVEN shares of core face air, every row on compressor-exit air — the gates' door.
#[allow(clippy::too_many_arguments)]
pub fn try_two_shaft_at_shares(
    gas: &Gas, pi_c: f64, tt4: f64, losses: Losses, fan: Fan, ch: &Charge, fl: &FlightCondition, mdot: f64, eps: &[f64],
) -> Result<TwoShaftDesign, Abort> {
    design(gas, pi_c, tt4, losses, fan, &Charge { taps: false, ..*ch }, fl, mdot, None, Some(eps))
}

pub(crate) fn check_stages(ch: &Charge) -> Result<(), Abort> {
    ch.check()?;
    if ch.stages < 2 {
        return Err(Abort("rung-112: a two-shaft engine has at least one turbine stage on each shaft. Set the turbine stages to 2 or \
                          more, or the fan pressure ratio to 1 and the bypass ratio to 0 for one shaft.".to_string()));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn design(
    gas: &Gas, pi_c: f64, tt4: f64, losses: Losses, fan: Fan, ch: &Charge, fl: &FlightCondition, mdot: f64,
    placed: Option<&Placement>, given: Option<&[f64]>,
) -> Result<TwoShaftDesign, Abort> {
    check_stages(ch)?;
    let rows = 2 * ch.stages;
    if !(pi_c > fan.pi_f) {
        return Err(Abort(format!("rung-112: the fan's pressure ratio ({:.2}) is all of the engine's ({pi_c:.2}): nothing is left \
                                  for the high-pressure compressor.", fan.pi_f)));
    }
    let (fr, base) = front(gas, pi_c, tt4, losses, fl, mdot);
    // The hardware's split is read in rung 110's fixed convergent nozzle; it does not see the nozzle's exit pressure.
    let split = Losses { nozzle_convergent: true, p_exit: None, ..losses };
    let c = split_rung109(&build_turbofan(gas.clone(), pi_c, tt4, fl.p0, split, fan), fl, mdot)?;
    let h2 = base.h_c(fr.s2.tt);
    let h25 = if fan.pi_f == 1.0 { h2 } else { h2 + dhs(&base, fr.s2.tt, fan.pi_f) / c.eta_root };
    let s25 = FlowState { tt: base.try_t_from_h_c(h25)?, pt: fr.s2.pt * fan.pi_f, ..fr.s2 };
    let s13 = (fan.alpha > 0.0).then(|| Compressor::new(fan.pi_f, fan.eta_f, fan.e_f)
        .apply(&FlowState { mdot: fan.alpha * fr.s2.mdot, ..fr.s2 }, &base));
    let duty = Duty { h25, s25, lp: h25 - h2 + s13.map_or(0.0, |s| fan.alpha * (base.h_c(s.tt) - h2)) };

    let taps = match placed {
        Some(p) => { assert!(p.tap.len() == rows, "rung-112: one tap place per row"); Taps::Placed(p) }
        // D45: on the HP compressor's own stage exits, so no LP-compressor stage can be named.
        None if ch.taps => Taps::Rule(CompressorStages::try_new(&base, &s25, &fr.s3)?),
        None => Taps::None,
    };
    let exit = (fr.s3.tt, fr.s3.pt);
    let coolants = |tap: &[Option<usize>]| -> Vec<(f64, f64)> {
        tap.iter().enumerate().map(|(r, t)| match (&taps, t) {
            (Taps::Rule(k), Some(i)) => (k.tt[*i], k.pt[*i]),
            (Taps::Placed(p), Some(_)) => p.rise[r].map_or(exit, |x| tap_air(&base, (s25.tt, s25.pt), exit, x)),
            _ => exit,
        }).collect()
    };
    let mut tap: Vec<Option<usize>> = match &taps { Taps::Placed(p) => p.tap.clone(), _ => vec![None; rows] };
    let mut eps = given.map_or(vec![0.0; rows], |e| e.to_vec());
    assert!(eps.len() == rows, "rung-112: one share per row");
    let go = |eps: &[f64], cool: &[(f64, f64)]| try_march(&base, &fr, &duty, &c, ch, eps, cool)
        .map_err(|e| check_shares(eps, tt4).err().unwrap_or(e));
    for pass in 1..=MAX_PASSES {
        let cool = coolants(&tap);
        let m = go(&eps, &cool)?;
        let mut next = tap.clone();
        if let Taps::Rule(k) = &taps {
            for j in 1..ch.stages {
                let at = k.place(m.p_in(j));
                next[2 * j] = Some(match tap[2 * j] { Some(old) if pass > TAP_FREE_PASSES => at.max(old), _ => at });
            }
        }
        if given.is_none() {
            let cool = coolants(&next);
            let w = (0..rows).map(|r| try_row_need(r, m.entering(r).tt, cool[r].0, &ch.limit)).collect::<Result<Vec<_>, _>>()?;
            let new = shares_of(&w, fr.s4.far).0;
            if next != tap || !settled(&eps, &new, ch.tol) {
                (eps, tap) = (new, next);
                continue;
            }
            if let Taps::Placed(_) = taps {
                if let Some(r) = (0..rows).find(|r| tap[*r].is_some() && cool[*r].1 < (1.0 + TAP_MARGIN) * m.p_in(r / 2)) {
                    tap[r] = None;
                    continue;
                }
            }
        }
        check_shares(&eps, tt4)?;
        let compressor = match taps { Taps::Rule(k) => Some(k), Taps::Placed(p) => p.compressor.clone(), Taps::None => None };
        return finish(gas, pi_c, tt4, losses, fan, ch, fl, fr, duty, c, s13, compressor, m, &eps, &tap, &cool, pass);
    }
    Err(Abort(format!("rung-112: the cooling that holds the turbines' metal at {tt4:.0} K did not settle.")))
}

impl March {
    fn stage(&self, j: usize) -> &StageGas { if j == 0 { &self.hp.stages[0] } else { &self.lp.stages[j - 1] } }
    fn p_in(&self, j: usize) -> f64 { if j == 0 { self.hp.p_in[0] } else { self.lp.p_in[j - 1] } }
    /// The gas entering row `r`.
    fn entering(&self, r: usize) -> &FlowState {
        let s = self.stage(r / 2);
        if r % 2 == 0 { &s.inlet } else { &s.after_vane }
    }
}

/// Both turbines at GIVEN shares and coolant sources.
fn try_march(base: &Gas, fr: &Front, duty: &Duty, c: &FanComponents, ch: &Charge, eps: &[f64], cool: &[(f64, f64)])
    -> Result<March, Abort> {
    let gas = base.clone();
    let burner = 1.0 - eps.iter().sum::<f64>();
    let start = Stream::try_burnt(&gas, FlowState { mdot: fr.mdot * burner * (1.0 + fr.s4.far), ..fr.s4 })?;
    let h3 = gas.h_c(fr.s3.tt);
    let saved: f64 = eps.iter().zip(cool).filter(|(_, k)| k.0 != fr.s3.tt).map(|(e, k)| e * (h3 - gas.h_c(k.0))).sum();
    let work = [h3 - duty.h25 - saved, duty.lp];
    let eta_m = [c.eta_m_hp, c.eta_m_lp];
    // Per kg of core face air: the gas through each shaft's rotors, and its blades' air.
    let (mut flow, mut sum_r, mut sum_b) = (burner * (1.0 + fr.s4.far), [0.0; 2], [0.0; 2]);
    for j in 0..ch.stages {
        let shaft = usize::from(j > 0);
        flow += eps[2 * j];
        sum_r[shaft] += flow;
        flow += eps[2 * j + 1];
        sum_b[shaft] += eps[2 * j + 1];
    }
    let lost = 1.0 - ch.pre_swirl;
    let mut dh = [0.0; 2];
    for i in 0..2 {
        let bracket = sum_r[i] - lost * sum_b[i] / ch.loading;
        if !(bracket > 0.0) {
            return Err(Abort("rung-112: spinning up the blade air would take more than the turbine makes.".to_string()));
        }
        dh[i] = work[i] / eta_m[i] / bracket;
    }
    let u2 = dh.map(|d| d / ch.loading);
    let wall = |e: Abort| if e.0.starts_with(TOO_DEEP) { Abort(NO_CORE_PRESSURE.to_string()) } else { e };
    let hp = try_expand(&gas, &start, fr.mdot, &Turbine::new(c.eta_hpt, None), &eps[..2], &cool[..2], dh[0], lost * u2[0]).map_err(wall)?;
    let lp = try_expand(&gas, &hp.end, fr.mdot, &Turbine::new(c.eta_lpt, None), &eps[2..], &cool[2..], dh[1], lost * u2[1]).map_err(wall)?;
    // EACH SHAFT CLOSES, from its turbine's own outputs.
    let spin = [lost * u2[0] * sum_b[0], lost * u2[1] * sum_b[1]];
    for (i, x) in [&hp, &lp].into_iter().enumerate() {
        let rotor = x.stages.iter().map(|s| s.after_vane.mdot * (gas.h_t(s.after_vane.tt, s.after_vane.far)
            - gas.h_t(s.after_rotor.tt, s.after_rotor.far))).sum::<f64>() / fr.mdot;
        assert!((eta_m[i] * (rotor - spin[i]) - work[i]).abs() < 1e-6 * (work[0] + work[1]),
                "rung-112: shaft {i} does not close: rotors {rotor}, spin-up {}, compressor {}", spin[i], work[i]);
    }
    Ok(March { gas, hp, lp, dh, u2, spin, work })
}

#[allow(clippy::too_many_arguments)]
fn finish(
    gas: &Gas, pi_c: f64, tt4: f64, losses: Losses, fan: Fan, ch: &Charge, fl: &FlightCondition, fr: Front, duty: Duty,
    components: FanComponents, s13: Option<FlowState>, compressor: Option<CompressorStages>, mut m: March, eps: &[f64],
    tap: &[Option<usize>], cool: &[(f64, f64)], passes: usize,
) -> Result<TwoShaftDesign, Abort> {
    for r in (0..eps.len()).filter(|r| eps[*r] != 0.0) {
        assert!(cool[r].1 >= m.entering(r).pt, "rung-112: cooling air at {:.0} Pa cannot flow into gas at {:.0} Pa",
                cool[r].1, m.entering(r).pt);
    }
    let last_tap = compressor.as_ref().map_or(usize::MAX, |c| c.len() - 1);
    let rows = (0..eps.len()).map(|r| {
        let g = m.entering(r);
        RowReading { stage: r / 2 + 1, row: kind(r), gas_tt: g.tt, coolant_tt: cool[r].0, coolant_pt: cool[r].1,
                     tap: tap[r].filter(|t| *t < last_tap).map(|t| t + 1), share: eps[r],
                     metal: row_metal(r, g.tt, cool[r].0, eps[r] * fr.mdot / g.mdot, ch.limit.factor),
                     limit: ch.limit.of(kind(r)) }
    }).collect::<Vec<_>>();
    let stages: Vec<StageGas> = m.hp.stages.iter().chain(&m.lp.stages).copied().collect();
    let (v0, alpha) = (fr.v0, fan.alpha);
    let mut out = TwoShaftDesign {
        stations: Vec::new(), performance: Performance { specific_thrust: 0.0, tsfc: 0.0, eta_brayton: 0.0, eta_thermal: 0.0,
                                                         eta_propulsive: 0.0, eta_overall: 0.0 },
        alpha, fan: None, core_thrust: 0.0, v0, v9: 0.0, m9: 0.0, t9: 0.0, p9: 0.0, paths: [m.hp.path, m.lp.path], passes, rows,
        stages, components, compressor, dh_stage: m.dh, blade_speed: m.u2.map(|u| powp(u, 0.5)), compressor_work: m.work,
        spin_up: m.spin, total_share: eps.iter().sum(), gas: std::mem::take(&mut m.gas), front: fr, frozen_at: m.lp.end.frozen_at,
    };
    let fr = &out.front;
    if eps.iter().all(|e| *e == 0.0) {
        let tf = build_turbofan(gas.clone(), pi_c, tt4, fl.p0, losses, fan);
        let r = tf.try_run(fl, fr.mdot)?;
        out.frozen_at = *r.core.station("4");
        (out.v0, out.v9, out.m9, out.t9, out.p9) = (r.core.v0, r.core.v9, r.core.m9, r.core.t9, r.core.p9);
        (out.performance, out.stations, out.fan, out.core_thrust) = (r.core.performance, r.core.stations, r.fan, r.core_thrust);
        out.stations.insert(2, ("25", duty.s25));
        out.gas = tf.engine.gas;
        return Ok(out);
    }
    let s5 = m.lp.end.s;
    assert!((s5.mdot - fr.mdot * (1.0 + s5.far)).abs() <= 1e-10 * s5.mdot, "rung-112: air lost on the way to the nozzle");
    let no_core = |e: Abort| if e.0.starts_with("nozzle back-pressure") { Abort(NO_CORE_PRESSURE.to_string()) } else { e };
    let exit = fr.nozzle.try_apply(&s5, &out.gas).map_err(no_core)?;
    let tapped: f64 = eps.iter().zip(&out.rows).filter(|(_, r)| r.tap.is_some()).map(|(e, _)| e).sum();
    let s3 = FlowState { mdot: fr.mdot * (1.0 - tapped), ..fr.s3 };
    let mut st = vec![("0", fr.s0), ("2", fr.s2), ("25", duty.s25), ("3", s3), ("4", out.stages[0].inlet)];
    if eps[0] != 0.0 { st.push(("41", out.stages[0].after_vane)) }
    st.extend([("45", out.stages[1].inlet), ("5", s5), ("9", exit.state)]);
    let hpr = out.gas.hpr();
    if let Some(s13) = s13 {
        let fe = try_cold_nozzle(&Nozzle { pi_n: fan.pi_fn, ..fr.nozzle }, &s13, &out.gas).map_err(|e| {
            if e.0.starts_with("nozzle back-pressure") {
                Abort(format!("The fan's pressure rise ({:.3}) does not cover the inlet and duct losses here: the bypass air would \
                               arrive at the nozzle below the outside pressure.", fan.pi_f))
            } else { e }
        })?;
        // Rung 109's score reads the fuel at its station 4: here all the fuel over all the core air, the jet's own ratio.
        let read = [("2", fr.s2), ("3", fr.s3), ("4", s5)];
        let sc = score_turbofan(&out.gas, &read, alpha, v0, &exit, &fe, fl.p0, hpr);
        (out.performance, out.core_thrust, out.fan) = (sc.performance, sc.core_thrust, Some(FanStream { s13, exit: fe }));
    } else {
        out.performance = try_score_total_or_static(&out.gas, &st, s5.far, v0, exit.t9, exit.v9, exit.p9, fl.p0, hpr)?;
        out.core_thrust = out.performance.specific_thrust;
    }
    (out.v9, out.m9, out.t9, out.p9, out.stations) = (exit.v9, exit.m9, exit.t9, exit.p9, st);
    Ok(out)
}

/// The LP compressor's (or fan root's) stage count at design — rung 85's sizing on its own duty, for the drawing (D34).
pub fn lp_compressor_stages(d: &TwoShaftDesign) -> Result<usize, Abort> {
    let (s2, s25) = (d.front.s2, d.station("25"));
    let (gamma, cp) = face_props(&d.gas, s2.tt);
    let l = crate::sandbox::MapShape::Flow.map().l;
    size(SpoolDuty { tt: s2.tt, dh: d.gas.h_c(s25.tt) - d.gas.h_c(s2.tt), l, gamma, cp }, BladeKnobs::default())
        .map(|k| k.k).map_err(|e| Abort(format!("rung-112: the LP compressor cannot be sized: {e}.")))
}
