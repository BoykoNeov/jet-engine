//! RUNG 112, part 3 — THE COOLING AIR CHARGED ON TWO SHAFTS: the design point.
//!
//! Anchor: `docs/plans/rung112-anchor-cooling-charged.md` § 3.3, decisions D42 (the LP turbine is cooled too), D44, D45.
//! [`crate::charged_cooling`] is the one-shaft engine; this is the same stage, the same mixers and the same fixed point on
//! a design that flies two shafts (a bypass stream, or a fan pressure ratio above 1).
//!
//! # The governing equations, per kg of CORE face air
//!
//! ```text
//! stages    1 = the HP turbine;  2 … n = the LP turbine, equal work per kg among themselves
//! HP shaft  Δh_H·R_1       = [(h3 − h25) − Σ_taps ε(h3 − h_tap)]/η_m + (1−k)·U_H²·ε_b1,        U_H² = Δh_H/ψ
//! LP shaft  Δh_L·Σ_{j≥2}R_j = [(h25 − h2) + α·(h13 − h2)]/η_m         + (1−k)·U_L²·Σ_{j≥2}ε_bj, U_L² = Δh_L/ψ
//! ```
//!
//! *Why they hold.* Each shaft carries its own compressor and its own wheels, so each has its own balance and its own blade
//! speed; the LP shaft also carries the fan's bypass air. Every tap sits on the HP compressor (D45), so all the core air
//! passes the LP one and only the HP bill falls. The vanes, the mixers and the metal rule do not know which shaft they are on.
//!
//! The two turbines' efficiencies are the page's one knob, split between the shafts on the UNCOOLED design
//! ([`split_design`]): they belong to the blading, and the cooled design cannot be run before it has them.
//!
//! # Reduce — by dispatch
//!
//! No row needs air ⇒ rung 109's lumped design itself ([`build_turbofan`]; with no bypass stream, `build_turbojet`'s), bit
//! for bit. Flown in [`crate::flown_two_cooling`].

use crate::afterburner::{try_score_total_or_static, AbMode, Afterburner};
use crate::blade_speed::{face_props, size, BladeKnobs, SpoolDuty};
use crate::charged_cooling::{check_shares, coolants, count, energy_residual, front, read_rows, rotor_power, tapped, try_continue,
                             try_expand_from, try_settle, Charge, CompressorStages, Expansion, Front, LitDesign, Path, RowReading,
                             StageGas, Stream, Taps};
use crate::components::{Compressor, Nozzle, NozzleExit, Turbine};
use crate::engine::{EngineResult, FlightCondition, Losses, Performance};
use crate::flown_turbofan::{split_design, split_stations, FanComponents};
use crate::gas::{powp, Abort, FlowState, Gas};
use crate::mixer::{try_exhaust, try_mixed, LitMixed, MixedRun, Mixer};
use crate::turbofan::{build_turbofan, score_two_jets, try_cold_nozzle, CoreTo4, Fan, FanStream, TurbofanResult, NO_CORE_PRESSURE};

/// One shaft's turbine at the converged point.
#[derive(Clone, Copy, Debug)]
pub struct ShaftTurbine {
    /// Work per kg of gas in each of its rotors, J/kg; their blade speed, m/s.
    pub dh_stage: f64,
    pub blade_speed: f64,
    /// Per kg of core face air, J/kg: the work its shaft delivers, and its blade air's spin-up.
    pub shaft_work: f64,
    pub spin_up: f64,
}

/// A two-shaft design whose cooling holds every row of both turbines at or below its metal limit.
pub struct TwoShaftDesign {
    /// The core's stations 0 2 (25) 3 4 (41 45) 5 9 with its exit, the bypass stream and each jet's thrust, as rung 109
    /// reports them: `performance` is per TOTAL air. 25, 41 and 45 only where air is charged (41: vane 1 takes some).
    pub result: TurbofanResult,
    /// RUNG 115: with one exhaust, the mixer and all behind it. `result` is then its result: station 6A, one jet, no fan jet.
    pub mixed: Option<MixedRun>,
    pub path: Path,
    pub passes: usize,
    /// Vane 1, blade 1 (the HP turbine), vane 2, blade 2, … (the LP turbine).
    pub rows: Vec<RowReading>,
    pub stages: Vec<StageGas>,
    /// The HP compressor's stage exits, when taps were asked for.
    pub compressor: Option<CompressorStages>,
    pub hp: ShaftTurbine,
    pub lp: ShaftTurbine,
    pub total_share: f64,
    /// The gas the run ended on, its mixtures still frozen.
    pub gas: Gas,
    /// Station 25: between the two compressors.
    pub s25: FlowState,
    /// The parts of the two-shaft engine, the turbines' efficiencies split on the uncooled design.
    pub components: FanComponents,
    front: Front,
    frozen_at: FlowState,
    fan_work: f64,
}

struct March { x: Expansion, hp: ShaftTurbine, lp: ShaftTurbine }
impl AsRef<Expansion> for March { fn as_ref(&self) -> &Expansion { &self.x } }

/// What the cooling does not change at a design point: both compressors, the fan, the split turbine.
struct TwoShafts { front: Front, s25: FlowState, s13: FlowState, alpha: f64, fan_work: f64, hpt: Turbine, lpt: Turbine }

/// One shaft's balance in closed form. `delivered` is what its compressors take, over `η_m`; `r` the gas through its
/// rotors and `b` their blade air, per kg of face air.
fn balance(ch: &Charge, work: f64, eta_m: f64, r: f64, b: f64) -> Result<ShaftTurbine, Abort> {
    let lost = 1.0 - ch.pre_swirl;
    let bracket = r - lost * b / ch.loading;
    if !(bracket > 0.0) {
        return Err(Abort("rung-112: spinning up the blade air would take more than the turbine makes.".to_string()));
    }
    let dh = work / eta_m / bracket;
    let u2 = dh / ch.loading;
    Ok(ShaftTurbine { dh_stage: dh, blade_speed: powp(u2, 0.5), shaft_work: work, spin_up: lost * u2 * b })
}

/// The gas must hold more than the work asked of it: `air` joins `s`, then an ideal expansion of `work/η` J/kg. Below the
/// tables there is no jet left either (rung 109's wall, met before a lookup outside them).
fn try_wall(gas: &Gas, s: &FlowState, air: f64, tc: f64, work: f64, eta: f64) -> Result<(), Abort> {
    let h = (s.mdot * gas.h_t(s.tt, s.far) + air * gas.h_c(tc)) / (s.mdot + air) - work / eta;
    match gas.try_t_from_h_t(h, s.far) {
        Ok(t) if t > 0.0 => Ok(()),
        _ => Err(Abort(NO_CORE_PRESSURE.to_string())),
    }
}

fn try_march(base: &Gas, two: &TwoShafts, ch: &Charge, eps: &[f64], cool: &[(f64, f64)]) -> Result<March, Abort> {
    let fr = &two.front;
    let gas = base.clone();                 // fresh: the equilibrium section holds one burn condition per fuel ratio
    let h = |s: &FlowState| gas.h_c(s.tt);
    let burner = 1.0 - eps.iter().sum::<f64>();
    let s4 = FlowState { mdot: fr.mdot * burner * (1.0 + fr.s4.far), ..fr.s4 };

    // THE TWO SHAFTS. Tapped air pays the HP compressor only up to its tap.
    let mut work_h = h(&fr.s3) - h(&two.s25);
    for (e, (tc, _)) in eps.iter().zip(cool) {
        if *tc != fr.s3.tt { work_h -= e * (h(&fr.s3) - gas.h_c(*tc)) }
    }
    let work_l = h(&two.s25) - h(&fr.s2) + two.fan_work;
    let r1 = burner * (1.0 + s4.far) + eps[0];
    let (mut flow, mut sum_r, mut sum_b) = (r1 + eps[1], 0.0, 0.0);
    for row in eps[2..].chunks(2) {
        flow += row[0];
        sum_r += flow;
        flow += row[1];
        sum_b += row[1];
    }
    let hp = balance(ch, work_h, fr.eta_m, r1, eps[1])?;
    let lp = balance(ch, work_l, fr.eta_m, sum_r, sum_b)?;
    let spin = |s: &ShaftTurbine| (1.0 - ch.pre_swirl) * s.blade_speed * s.blade_speed;

    // THE GAS, through one turbine and then the other. Each expands as one block wherever no air joins inside it.
    let start = Stream::burnt(&gas, s4)?;
    try_wall(&gas, &s4, eps[0] * fr.mdot, cool[0].0, hp.dh_stage, two.hpt.eta_t)?;
    let (mut stages, mid, _, mut p_in) =
        try_expand_from(&gas, start, fr.mdot, &two.hpt, 1, &eps[..2], &cool[..2], hp.dh_stage, spin(&hp))?;
    let n_l = ch.stages - 1;
    try_wall(&gas, &mid.s, eps[2] * fr.mdot, cool[2].0, n_l as f64 * lp.dh_stage, two.lpt.eta_t)?;
    let (st, end, lp_path, p) =
        try_expand_from(&gas, mid, fr.mdot, &two.lpt, n_l, &eps[2..], &cool[2..], lp.dh_stage, spin(&lp))?;

    // EACH SHAFT CLOSES, from its own turbine's outputs.
    for (stages, t) in [(&stages, &hp), (&st, &lp)] {
        let made = fr.eta_m * (rotor_power(&gas, stages) / fr.mdot - t.spin_up);
        assert!((made - t.shaft_work).abs() < 1e-6 * t.shaft_work,
                "rung-112: a shaft does not close: its turbine delivers {made}, its compressors take {}", t.shaft_work);
    }
    stages.extend(st);
    p_in.extend(p);
    let path = if eps.iter().all(|e| *e == 0.0) { Path::Uncooled }
               else if eps[1..].iter().all(|e| *e == 0.0) { Path::VaneOnly }
               else if lp_path == Path::Split { Path::Split } else { Path::OneBlock };
    Ok(March { x: Expansion { gas, stages, end, path, p_in }, hp, lp })
}

/// Words for a design this module cannot take, before any model call.
fn check(pi_c: f64, ch: &Charge, fan: &Fan) -> Result<(), Abort> {
    ch.check()?;
    let no = |m: &str| Err(Abort(m.to_string()));
    if ch.stages < 2 {
        return no("A two-shaft engine has one turbine stage on each shaft at least: set the turbine stages to 2 or more, or \
                   the fan pressure ratio to 1 (with no bypass air) for one shaft.");
    }
    if !(fan.pi_f > 1.0) {
        return no("A bypass stream needs a fan pressure rise: with a fan pressure ratio of 1 nothing drives air around the \
                   core. Set the fan pressure ratio above 1, or the bypass ratio to 0.");
    }
    if !(fan.pi_f < pi_c) {
        return no("The fan's pressure ratio must stay below the whole compressor's: the high-pressure compressor would have \
                   nothing left to do, and its turbine no work.");
    }
    Ok(())
}

/// The design `build_turbofan(gas, π_c, Tt4, p_ambient, losses, fan)` on two shafts, both turbines cooled exactly as much
/// as their metal needs and the engine charged for the air. `mdot` is the core's airflow.
#[allow(clippy::too_many_arguments)]
pub fn try_two_shaft_design(
    gas: &Gas, pi_c: f64, tt4: f64, losses: Losses, fan: Fan, ch: &Charge, fl: &FlightCondition, mdot: f64,
) -> Result<TwoShaftDesign, Abort> {
    design(gas, pi_c, tt4, losses, fan, ch, fl, mdot, None, None, None)
}

/// [`try_two_shaft_design`] with its two streams mixed (rung 115) instead of leaving by two nozzles.
#[allow(clippy::too_many_arguments)]
pub fn try_two_shaft_mixed(
    gas: &Gas, pi_c: f64, tt4: f64, losses: Losses, fan: Fan, ch: &Charge, fl: &FlightCondition, mdot: f64, mx: &Mixer,
) -> Result<TwoShaftDesign, Abort> {
    assert!(fan.alpha > 0.0, "rung-115: a bypass ratio of 0 is the turbojet's run");
    design(gas, pi_c, tt4, losses, fan, ch, fl, mdot, None, None, Some(mx))
}

/// [`try_two_shaft_design`] on taps already placed (D36: *Fly it* re-runs the design on its own gas); a tap with less than
/// 2 % to spare on THIS gas feeds from the compressor exit, the rule every flown point follows (D35).
#[allow(clippy::too_many_arguments)]
pub fn try_two_shaft_design_on(
    gas: &Gas, pi_c: f64, tt4: f64, losses: Losses, fan: Fan, ch: &Charge, fl: &FlightCondition, mdot: f64, taps: Option<&Taps>,
) -> Result<TwoShaftDesign, Abort> {
    design(gas, pi_c, tt4, losses, fan, ch, fl, mdot, None, Some(taps), None)
}

/// RUNG 116: [`try_two_shaft_mixed`] on taps already placed, for a flown engine's own gas.
#[allow(clippy::too_many_arguments)]
pub(crate) fn try_two_shaft_mixed_on(
    gas: &Gas, pi_c: f64, tt4: f64, losses: Losses, fan: Fan, ch: &Charge, fl: &FlightCondition, mdot: f64, taps: Option<&Taps>, mx: &Mixer,
) -> Result<TwoShaftDesign, Abort> {
    design(gas, pi_c, tt4, losses, fan, ch, fl, mdot, None, Some(taps), Some(mx))
}

/// The engine at GIVEN shares of core face air (vane 1, blade 1, vane 2, …), every row on compressor-exit air: the gates'
/// door to a state the metal did not choose.
#[allow(clippy::too_many_arguments)]
pub fn try_two_shaft_at_shares(
    gas: &Gas, pi_c: f64, tt4: f64, losses: Losses, fan: Fan, ch: &Charge, fl: &FlightCondition, mdot: f64, eps: &[f64],
) -> Result<TwoShaftDesign, Abort> {
    design(gas, pi_c, tt4, losses, fan, ch, fl, mdot, Some(eps), None, None)
}

#[allow(clippy::too_many_arguments)]
fn design(
    gas: &Gas, pi_c: f64, tt4: f64, losses: Losses, fan: Fan, ch: &Charge, fl: &FlightCondition, mdot: f64, given: Option<&[f64]>,
    held: Option<Option<&Taps>>, mx: Option<&Mixer>,
) -> Result<TwoShaftDesign, Abort> {
    check(pi_c, ch, &fan)?;
    // The uncooled lumped design: the two turbines' efficiencies, and the answer itself where no row needs air.
    let tf = build_turbofan(gas.clone(), pi_c, tt4, fl.p0, losses, fan);
    let (lumped, c) = match mx {
        None => { let r = tf.try_run(fl, mdot)?; let c = split_design(&tf, &r); (Lumped::Jets(r), c) }
        Some(_) => {
            let core = tf.core_to_4(fl, mdot);
            let (s13, s5) = tf.try_turbine(&core, fan)?;
            let at = |l: &str| core.stations.iter().find(|(n, _)| *n == l).expect("the core ran to the burner's exit").1;
            let c = split_stations(&tf, [at("2"), at("3"), at("4"), s5], Some(s13));
            (Lumped::Core(core), c)
        }
    };
    let (front, base) = front(gas, pi_c, tt4, losses, fl, mdot);
    let h2 = base.h_c(front.s2.tt);
    let h25 = h2 + crate::flown_turbofan::dhs(&base, front.s2.tt, fan.pi_f) / c.eta_root;
    let s25 = FlowState { tt: base.try_t_from_h_c(h25)?, pt: front.s2.pt * fan.pi_f, ..front.s2 };
    let s13 = Compressor::new(fan.pi_f, fan.eta_f, fan.e_f).apply(&FlowState { mdot: fan.alpha * mdot, ..front.s2 }, &base);
    let two = TwoShafts { s25, s13, alpha: fan.alpha, fan_work: fan.alpha * (base.h_c(s13.tt) - h2),
                          hpt: Turbine::new(c.eta_hpt, None), lpt: Turbine::new(c.eta_lpt, None), front };

    let (m, eps, tap, cool, passes, comp) = match given {
        Some(eps) => {
            assert!(eps.len() == 2 * ch.stages, "rung-112: one share per row");
            check_shares(eps, tt4)?;
            let tap = vec![None; eps.len()];
            let cool = coolants(&two.front.s3, None, &tap);
            (try_march(&base, &two, ch, eps, &cool)?, eps.to_vec(), tap, cool, 1, None)
        }
        None => {
            // D45: the taps' stages are the HP compressor's alone.
            let (s25, s3) = (&two.s25, &two.front.s3);
            let comp = match held {
                Some(t) => t.map(|t| CompressorStages::with_count(&base, s25, s3, t.count)).transpose()?,
                None if ch.taps => Some(CompressorStages::try_new(&base, s25, s3)?),
                None => None,
            };
            let st = try_settle(ch, tt4, two.front.s4.far, s3, comp.as_ref(), held,
                                |eps, cool| try_march(&base, &two, ch, eps, cool))?;
            (st.m, st.eps, st.tap, st.cool, st.passes, comp)
        }
    };
    let March { x, hp, lp } = m;
    count(x.path);
    let rows = read_rows(ch, &x, mdot, comp.as_ref(), &eps, &tap, &cool);
    let (at_41, exit_air) = (eps[0] != 0.0, (1.0 - tapped(comp.as_ref(), &eps, &tap)) * mdot);
    let (result, mixed, run_gas) = match (lumped, mx) {
        (Lumped::Jets(r), _) if x.path == Path::Uncooled => (r, None, tf.engine.gas),
        (Lumped::Core(core), Some(mx)) => {
            let (m, gas) = if x.path == Path::Uncooled { (try_mixed(&tf, &core, fan, mx)?, tf.engine.gas) } else {
                let stations = core_stations(&two, &x, at_41, exit_air);
                let fr = &two.front;
                (try_exhaust(&x.gas, stations, &x.end.frozen_at, two.s13, fan.alpha, fr.v0, fr.nozzle, mx)?, x.gas)
            };
            (m.result.clone(), Some(m), gas)
        }
        _ => (jets(&two, &x, at_41, exit_air, &fan, fl)?, None, x.gas),
    };
    let frozen_at = if x.path == Path::Uncooled { *result.core.station("4") } else { x.end.frozen_at };
    Ok(TwoShaftDesign { result, mixed, path: x.path, passes, rows, stages: x.stages, compressor: comp, hp, lp,
                        total_share: eps.iter().sum(), gas: run_gas, s25, components: c, front: two.front, frozen_at, fan_work: two.fan_work })
}

fn no_pressure(e: Abort) -> Abort {
    if e.0.starts_with("nozzle back-pressure") { Abort(NO_CORE_PRESSURE.to_string()) } else { e }
}

/// The uncooled lumped run the shaft split is read off: rung 109's whole engine, or (one exhaust) its core to the burner.
enum Lumped { Jets(TurbofanResult), Core(CoreTo4) }

/// Stations 0 to 5 of the converged engine.
fn core_stations(two: &TwoShafts, x: &Expansion, at_41: bool, exit_air: f64) -> Vec<(&'static str, FlowState)> {
    let (fr, s5) = (&two.front, x.end.s);
    assert!((s5.mdot - fr.mdot * (1.0 + s5.far)).abs() <= 1e-10 * s5.mdot, "rung-112: air lost on the way to the nozzle");
    let mut stations = vec![("0", fr.s0), ("2", fr.s2), ("25", two.s25), ("3", FlowState { mdot: exit_air, ..fr.s3 }),
                            ("4", x.stages[0].inlet)];
    if at_41 { stations.push(("41", x.stages[0].after_vane)) }
    stations.extend([("45", x.stages[0].exit), ("5", s5)]);
    stations
}

/// Both nozzles and the score, on the converged turbine.
fn jets(two: &TwoShafts, x: &Expansion, at_41: bool, exit_air: f64, fan: &Fan, fl: &FlightCondition) -> Result<TurbofanResult, Abort> {
    let (fr, gas, s5) = (&two.front, &x.gas, x.end.s);
    let exit = fr.nozzle.try_apply(&s5, gas).map_err(no_pressure)?;
    let mut stations = core_stations(two, x, at_41, exit_air);
    stations.push(("9", exit.state));
    let hpr = gas.hpr();
    let (performance, core_thrust, jet) = if two.alpha > 0.0 {
        let out = try_cold_nozzle(&Nozzle { pi_n: fan.pi_fn, ..fr.nozzle }, &two.s13, gas)?;
        let sc = score_two_jets(gas, &stations, s5.far, two.alpha, fr.v0, &exit, &out, fl.p0, hpr);
        (sc.performance, sc.core_thrust, Some((FanStream { s13: two.s13, exit: out }, sc.fan_thrust)))
    } else {
        let p = try_score_total_or_static(gas, &stations, s5.far, fr.v0, exit.t9, exit.v9, exit.p9, fl.p0, hpr)?;
        (p, p.specific_thrust, None)
    };
    let NozzleExit { v9, m9, t9, p9, .. } = exit;
    Ok(TurbofanResult { alpha: two.alpha, core: EngineResult { stations, performance, v0: fr.v0, v9, m9, t9, p9 }, core_thrust,
                        fan_thrust: jet.as_ref().map_or(0.0, |j| j.1), fan: jet.map(|j| j.0) })
}

impl TwoShaftDesign {
    pub fn station(&self, label: &str) -> &FlowState { self.result.core.station(label) }
    pub fn performance(&self) -> &Performance { &self.result.core.performance }

    /// The condition station 5's mixture was last re-balanced and frozen at (D18): the last mixer's outlet, not the burner's.
    pub fn mixed_at(&self) -> &FlowState { &self.frozen_at }

    /// Where the taps sit, for the same design on another gas (`None`: no taps were asked for).
    pub fn taps(&self) -> Option<Taps> { self.compressor.as_ref().map(|c| Taps::of(c, &self.rows)) }

    /// Continue from station 5 through an afterburner (rung 102's, as on one shaft). Only with no bypass stream: the two
    /// streams would have to be mixed first, which no rung does.
    pub fn try_afterburn(&self, ab: &Afterburner, mode: AbMode) -> Result<LitDesign, Abort> {
        if self.result.alpha > 0.0 {
            return Err(Abort("The afterburner is not modelled on a turbofan.".to_string()));
        }
        try_continue(&self.gas, &self.result.core.stations, &self.frozen_at, &self.front, ab, mode)
    }

    /// The mixed engine through an afterburner on station 6A (rung 115): the two streams ARE mixed first.
    pub fn try_afterburn_mixed(&self, ab: &Afterburner, mode: AbMode) -> Result<LitMixed, Abort> {
        self.mixed.as_ref().expect("a mixed exhaust").try_afterburn(ab, mode)
    }

    /// The two compressors' stage counts, LP then HP: rung 85's sizing, each on its own duty (what the Engine view draws).
    pub fn compressor_stages(&self) -> Result<(usize, usize), Abort> {
        let (g, l) = (&self.gas, crate::sandbox::MapShape::Flow.map().l);
        let count = |a: &FlowState, b: &FlowState, which: &str| {
            let (gamma, cp) = face_props(g, a.tt);
            size(SpoolDuty { tt: a.tt, dh: g.h_c(b.tt) - g.h_c(a.tt), l, gamma, cp }, BladeKnobs::default()).map(|s| s.k)
                .map_err(|e| Abort(format!("rung-112: the {which} compressor cannot be sized: {e}.")))
        };
        Ok((count(&self.front.s2, &self.s25, "low-pressure")?, count(&self.s25, &self.front.s3, "high-pressure")?))
    }

    /// The whole core's energy, relative residual: air in + fuel = the core jet + both shafts' bearings + the work sent out
    /// to the bypass air. It sees neither the stages nor the spin-up, so it checks them.
    pub fn energy_closure(&self) -> f64 {
        let bearings = (self.hp.shaft_work + self.lp.shaft_work) * (1.0 / self.front.eta_m - 1.0);
        energy_residual(&self.gas, &self.front, self.station("5"), &self.frozen_at, self.total_share, bearings + self.fan_work)
    }
}
