//! RUNG 112, part 4 — THE COOLING AIR CHARGED, FLOWN ON TWO SHAFTS: the two-shaft engine and the turbofan off design.
//!
//! Anchor: `docs/plans/rung112-anchor-cooling-charged.md` § 3.3 and § 3.5, decisions D15, D20, D35–D39, D42, D44, D45; what was
//! built and measured, § 13. [`crate::charged_two_shaft`] is the design point; [`crate::flown_cooling`] is one shaft.
//!
//! # The governing equations, per kg of CORE face air (`Σε` the turbines' air, `M_r` the gas after row `r`'s stream)
//!
//! ```text
//! vane 1    ṁ·(1−Σε)(1+f) = A4·pt4·MFP*(Tt4)/√Tt4        the burner's gas alone (rung 105's law when on: D39)
//! LP inlet  ṁ·M_b1·√Tt45  = W45(pt5/pt45)·pt45            rung 104's law on the gas entering the LP turbine (D44)
//! nozzle    ṁ·M_n         = A8·ρ9·V9                      every stream is back; choked or not, one relation
//! HP shaft  η_m·(Δh_H·R_1 − (1−k)U_H²·ε_b1)              = (h3 − h25) − Σ_taps ε(h3 − h_tap)
//! LP shaft  η_m·(Δh_L·Σ_{j≥2}R_j − (1−k)U_L²·Σ_{j≥2}ε_bj) = (h25 − h2) + α·(h13 − h2)
//! ```
//!
//! *Why they hold.* A throat passes only what has reached it, and cooling air joins after the row that meters. The two stage
//! works are the unknowns of the last two throats; each shaft then hands its own compressor what its own wheels made, and
//! the two charts (rungs 39 and 111) turn that into speeds and pressures. The blades are hardware: `U = U_d·ν`.
//!
//! # The order of the solve
//!
//! Rung 39's joint loop, widened: mixture, `pt4`, coolants, speeds and shares settle together. Inside one pass the works are
//! found by Newton on the pair of throats, a nested search deciding wherever Newton does not land. The turbines are marched
//! per kg of face air, so the HP turbine's own expansion gives the vane's flow (hence `ṁ`) with no search of its own.
//!
//! # Reduce — by dispatch
//!
//! Where no row takes air, [`FlownTurbofan::try_match`] itself on these throats; a design that needs none keeps today's.

mod mixed;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::afterburner::{is_refusal, refusal_words, try_score_total_or_static, AbMode, Throat, TwoShaftAb, TwoShaftFit, REFUSED};
use crate::charged_cooling::{check_shares, kind, row_metal, shares_of, try_expand_from, try_row_need, Charge, RowReading, StageGas,
                             Stream, TAP_MARGIN};
use crate::cooled_afterburner::{too_small, way_out, Behind, Burnt, Edge, Fitted, CLOSED, NO_GETTING_OUT};
use crate::charged_two_shaft::{try_two_shaft_design, try_two_shaft_design_on, TwoShaftDesign};
use crate::components::{choked_mfp, ram_recovery, try_choked_mfp, Nozzle, NozzleExit, Turbine};
use crate::engine::FlightCondition;
use crate::flown_cooling::{Hardware, Shares, SlamStop, Throttle, VALVE_CLOSE};
use crate::flown_mixed::{flow_at, Arriving, Backing, MixedPoint, Pipe};
use crate::flown_turbofan::{FlownPoint, FlownTurbofan};
use crate::fuel_transient::FuelTransientCore;
use crate::gas::{powp, Abort, FlowState, Gas};
use crate::hp_vane::{HpCapacity, HpVane};
use crate::map::ComponentMap;
use crate::matcher::Branch;
use crate::mixed_slam::{Against, PipeAt};
use crate::sandbox_two_slam::{ab_point, RHO};
use crate::steady_unchoked::{below_idle, SteadyLp};
use crate::turbine_law::{illinois_from, LpCapacity};
use crate::turbofan::{score_two_jets, Fan};
use crate::two_spool::{Bypass, FanChart, FanOut, IdleRule, TwoSpoolCore, TwoSpoolMapCore, FAN_NOZZLE_DRY};

/// The joint loop's stop, relative, on every quantity but the shares.
const TOL: f64 = 1e-10;
const PASSES: usize = 400;
/// The passes of one marched instant: shares, the LP turbine's efficiency and the vane's area settle together.
const INSTANT_PASSES: usize = 120;
const NEWTON: usize = 12;
/// A compressor asked to turn slower than its chart goes: the search's two readings are not both negative (then: too fast).
fn too_slow(e: &Abort) -> bool {
    e.0.starts_with("speed-line bracket fails") && !too_fast(&e.0)
}
/// A compressor asked to turn faster than its chart goes: both of the search's readings are negative.
pub(crate) fn too_fast(m: &str) -> bool {
    m.starts_with("speed-line bracket fails") && m.rsplit(": ").next().is_some_and(|g| g.split(", ").all(|x| x.starts_with('-')))
}
const NOT_SETTLED: &str = "did not settle";
/// A loop still moving after this many passes is taken to be circling its answer: its shares then go half-way.
const CIRCLING: usize = 100;

/// The coldest gas a trial's ideal turbine exit may reach, K: below it there is no engine, only a search gone too far.
const T_COLDEST: f64 = 200.0;
const TOO_DEEP: &str = "rung-112: the turbine cannot take that much work from its gas";
pub(crate) const NO_WAY_OUT: &str = "rung-112: the nozzle cannot pass the cooled turbines' gas";

/// What one pass hands the next. Pairs are `[HP, LP]`.
#[derive(Clone, Copy, Debug)]
struct State {
    f: f64, pt4: f64,
    /// The compressors' exits: total temperature and pressure.
    s25: (f64, f64), s3: (f64, f64),
    /// Physical shaft speeds over design; turbine efficiencies.
    nu: [f64; 2], eta_t: [f64; 2],
    /// Where the two stage works were found, and the two residuals' slopes there (none yet: measured).
    dh: [f64; 2], slope: Option<[[f64; 2]; 2]>,
}

/// One turbine's inside, per kg of face air.
struct Part { stages: Vec<StageGas>, end: Stream, p_in: Vec<f64> }

/// The HP turbine at a trial work, and the face air its vane then asks for, kg/s. The equilibrium gas holds one mixture per
/// fuel ratio and a mixer's changes with the work, so there each trial has a gas of its own.
struct HpTrial { x: Part, own: Option<Gas>, mdot: f64, a4: f64 }

/// Both turbines and the core nozzle at one state.
struct Turned { hp: HpTrial, lp: Part, exit: NozzleExit, burnt: Option<Burnt>, own: Option<Gas>, dh: [f64; 2], q: [f64; 2],
                slope: Option<[[f64; 2]; 2]> }

struct Pass {
    next: State, t: Turned, cool: Vec<(f64, f64)>, fan: Option<FanChart>,
    /// Corrected flow and speed on each chart, and each pressure ratio, `[HP, LP]`.
    map: [(f64, f64); 2], pi: [f64; 2],
}

/// How far one pass moved the state: every number of it, relative.
fn step_between(a: &State, b: &State) -> [f64; 10] {
    let (a, b) = (numbers(a), numbers(b));
    std::array::from_fn(|k| b[k] / a[k] - 1.0)
}
fn numbers(s: &State) -> [f64; 10] {
    [s.f, s.pt4, s.s25.0, s.s25.1, s.s3.0, s.s3.1, s.nu[0], s.nu[1], s.eta_t[0], s.eta_t[1]]
}
fn dot(a: &[f64; 10], b: &[f64; 10]) -> f64 { a.iter().zip(b).map(|(x, y)| x * y).sum() }
/// The state moved on by `by` times the step `mv`.
fn moved_on(s: &State, mv: &[f64; 10], by: f64) -> State {
    let n = numbers(s);
    let x: [f64; 10] = std::array::from_fn(|k| n[k] * (1.0 + by * mv[k]));
    State { f: x[0], pt4: x[1], s25: (x[2], x[3]), s3: (x[4], x[5]), nu: [x[6], x[7]], eta_t: [x[8], x[9]], ..*s }
}

/// The state with its compressors' pressures carried to a burner exit pressure `pt4`.
fn at_pressure(s: &State, pt4: f64) -> State {
    let k = pt4 / s.pt4;
    State { pt4, s25: (s.s25.0, s.s25.1 * k), s3: (s.s3.0, s.s3.1 * k), ..*s }
}

/// Where a neighbouring point settled: its state and its shares.
type Near = (State, Vec<f64>);

struct Settled { p: Pass, st: State, eps: Vec<f64>, passes: usize }

/// One flown point of the cooled two-shaft engine.
#[derive(Clone, Debug)]
pub struct TwoCooledPoint {
    /// Rung 110/111's point: its stations carry the cooled masses, its performance all the fuel over all the air.
    pub point: FlownPoint,
    /// Vane 1, blade 1 (the HP turbine), vane 2, blade 2, … (the LP turbine).
    pub rows: Vec<RowReading>,
    /// Per row: the tap is short of pressure and the row feeds from the compressor exit.
    pub open: Vec<bool>,
    /// Per row: the tap's spare pressure over the row's inlet; `None` where the row has no tap.
    pub margin: Vec<Option<f64>>,
    /// Each turbine stage's gas, flows in kg/s.
    pub stages: Vec<StageGas>,
    /// `[HP, LP]`: work per kg in each rotor, J/kg.
    pub dh_stage: [f64; 2],
    pub passes: usize,
    /// The gas the point was worked out on, its mixtures frozen; `None`: no row takes air, today's engine's own.
    pub gas: Option<Rc<Gas>>,
    /// Part 10: what the afterburner did, where one is lit (or, unlit, was passed through), and its throat over the dry one.
    pub burnt: Option<Burnt>,
    pub throat: f64,
    /// RUNG 116: the point as the mixed engine's, with what happened in the pipe.
    pub mixed: Option<MixedPoint>,
}

impl TwoCooledPoint {
    pub fn total_share(&self) -> f64 { self.rows.iter().map(|r| r.share).sum() }
    pub fn shares(&self) -> Vec<f64> { self.rows.iter().map(|r| r.share).collect() }
    /// How far the hottest row is past its limit, K (negative: every row inside it).
    pub fn over_limit(&self) -> f64 { self.rows.iter().map(|r| r.metal - r.limit).fold(f64::NEG_INFINITY, f64::max) }
}

/// The cooled two-shaft design as hardware.
pub struct FlownTwoCooling {
    /// Rung 111's engine on the COOLED design's throats (D38).
    pub ft: FlownTurbofan,
    /// The slam's plant: rungs 40 and 43 on the same hardware, with a bypass stream rung 114's fan on its LP shaft, with one exhaust
    /// rung 117's pipe behind it.
    pub plant: FuelTransientCore,
    /// The design on the gas it is flown on.
    pub design: TwoShaftDesign,
    pub charge: Charge,
    pub shares: Shares,
    /// Per row: the tap's share of the HP compressor's pressure RISE, held off design.
    tap: Vec<Option<f64>>,
    eps_d: Vec<f64>,
    /// The nested search alone, Newton off: for the gate that holds the two together.
    pub nested: Cell<bool>,
    /// Part 10: the afterburner fitted behind the LP turbine, and rung 102's own uncooled plant with it, on these throats.
    pub fit: Option<(Fitted, FuelTransientCore)>,
    /// RUNG 116: the one exhaust, and an afterburner behind it.
    pub exhaust: Option<(Pipe, Option<Fitted>)>,
}

/// Each tap's share of the HP compressor's pressure rise on the design.
fn tap_shares(design: &TwoShaftDesign, taps: Option<&crate::charged_cooling::Taps>) -> Vec<Option<f64>> {
    let (p25, p3) = (design.s25.pt, design.station("3").pt);
    match (taps, &design.compressor) {
        (Some(t), Some(c)) => t.at.iter().map(|k| k.map(|k| (c.pt[k] - p25) / (p3 - p25))).collect(),
        _ => vec![None; design.rows.len()],
    }
}

/// The gas must hold more than the work asked of it: `air` joins `s`, then an ideal expansion.
fn try_deep(gas: &Gas, s: &FlowState, air: f64, tc: f64, work: f64, eta: f64) -> Result<(), Abort> {
    let h = (s.mdot * gas.h_t(s.tt, s.far) + air * gas.h_c(tc)) / (s.mdot + air) - work / eta;
    if h < gas.h_t(T_COLDEST, s.far) { Err(Abort(TOO_DEEP.to_string())) } else { Ok(()) }
}

/// A search that has gone past what the gas can do reads "the throat passes nothing".
fn stuck(e: &Abort) -> bool { e.0.starts_with("nozzle back-pressure") || e.0.starts_with(TOO_DEEP) }

/// A steady point whose pressure runs down pass by pass until the gas cannot get out: past the fold where the engine's
/// running line ends.
fn cannot_run(tt4: f64) -> Abort {
    Abort(format!("rung-112: this is below idle: at {tt4:.0} K, with this cooling air taken off, the engine cannot keep itself \
                   running - the turbines leave too little pressure to push the gas out. Raise the throttle."))
}

/// D38: each throat passes what the cooled design sends it — `A4` the burner's gas, `A45` that and the HP rows' air, `A8`
/// everything (rung 110: at its actual exit if unchoked).
fn resize(core: &mut TwoSpoolMapCore, d: &TwoShaftDesign, p0: f64, law: HpVane) {
    if d.total_share > 0.0 {
        let g = &d.gas;
        let (s4, s45, s5) = (*d.station("4"), *d.station("45"), *d.station("5"));
        let throat = |s: &FlowState, pi: f64| s.mdot * powp(s.tt, 0.5) / (pi * s.pt * choked_mfp(g, s.tt, s.far));
        let (b, c) = (&mut core.base, &d.result.core);
        b.a4 = throat(&s4, 1.0);
        b.a45 = throat(&s45, 1.0);
        b.a8 = if c.p9 <= p0 + 1e-6 { s5.mdot / (c.p9 / (g.r_t_at(s5.far) * c.t9) * c.v9) } else { throat(&s5, b.pi_n) };
        b.lp_capacity = LpCapacity::capture(g, s45.far, s4.pt, s45.tt, s45.pt, s5.pt, b.eta_lpt, b.a45);
        b.hp_cap.set(HpCapacity::capture(g, s4.far, s4.tt, s45.pt / s4.pt, b.eta_hpt, b.a4, law));
        // The uncooled engine is not at its design expansions on these throats: rungs 104/105's shortcuts do not hold.
        b.pin_root_is_design = false;
        b.law_shortcut.set(false);
        core.tt45_d = s45.tt;
    } else if law != HpVane::default() {
        core.base.set_hp_vane(law);
    }
}

impl FlownTwoCooling {
    /// Size the engine on `gas`, its taps placed by the design's own gas (D36), and freeze it on the two charts. `hw.mdot` is
    /// the core's air; its losses must be the convergent nozzle's.
    #[allow(clippy::too_many_arguments)]
    pub fn try_new(
        design_gas: &Gas, gas: &Gas, hw: Hardware, fan: Fan, fan_map: ComponentMap, hp_map: ComponentMap, law: HpVane,
        charge: Charge, shares: Shares,
    ) -> Result<Self, Abort> {
        let Hardware { pi_c, tt4, losses, flight, mdot } = hw;
        let taps = try_two_shaft_design(design_gas, pi_c, tt4, losses, fan, &charge, &flight, mdot)?.taps();
        let design = try_two_shaft_design_on(gas, pi_c, tt4, losses, fan, &charge, &flight, mdot, taps.as_ref())?;
        let mut ft = FlownTurbofan::with_charts(gas, design.components, &flight, mdot, fan_map, hp_map);
        let core = ft.map_core_mut().expect("two shafts");
        core.base.fast_joint.set(true);                 // as the page's uncooled engine
        resize(core, &design, flight.p0, law);
        // Rungs 40 and 43 on the same throats, switched as the page's uncooled plant (`sandbox_two_slam::plant`).
        let plant = {
            let mut p = crate::fan_transient::plant(design.components.engine(gas, flight.p0), flight, mdot, fan_map, hp_map, RHO);
            let m = &mut p.inner.inner;
            m.base.below_choke.set(true);
            m.base.standing.set(true);
            m.base.idle_rule.set(IdleRule::Refuse);
            resize(m, &design, flight.p0, law);
            p
        };
        let tap = tap_shares(&design, taps.as_ref());
        let eps_d = design.rows.iter().map(|r| r.share).collect();
        Ok(FlownTwoCooling { ft, plant, design, charge, shares, tap, eps_d, nested: Cell::new(false), fit: None, exhaust: None })
    }

    /// The same engine with an afterburner fitted, its duct and dry throat sized on the cooled design (anchor § 19.1).
    pub fn with_afterburner(mut self, flight: &FlightCondition, fit: TwoShaftFit) -> Self {
        let (own, d) = (self.core(), &self.design);
        let engine = d.components.engine(own.base.gas(), flight.p0).with_afterburner(fit);
        let mut plant = FuelTransientCore::new(engine, *flight, d.station("2").mdot, own.map_lp(), own.map_hp(), RHO);
        let m = &mut plant.inner.inner;
        m.base.below_choke.set(true);
        m.base.standing.set(true);
        m.base.idle_rule.set(IdleRule::Refuse);
        if d.total_share > 0.0 {
            (m.base.a8, m.base.pi_n) = (own.base.a8, own.base.pi_n);      // the core's nozzle, before the flame holders join
            resize(m, d, flight.p0, HpVane::default());
            let ab = TwoShaftAb::capture(&d.gas, d.station("5"), m.base.a8, m.base.pi_n, fit);
            (m.base.a8, m.base.pi_n) = (ab.a8_dry, ab.pi_n * fit.ab.pi_fh);
            m.base.afterburner = Some(ab);
        }
        let ab = m.base.afterburner.expect("fitted");
        self.fit = Some((Fitted { ab: fit.ab, a6: ab.a6, a8_dry: ab.a8_dry, cold_passes: true }, plant));
        self
    }

    fn core(&self) -> &TwoSpoolMapCore { self.ft.map_core().expect("two shafts") }

    /// The two stage works at which the LP turbine's flow law and the nozzle both pass the gas that reaches them.
    ///
    /// Both residuals are "what the throat passes over what arrives, less one". At one HP work the nozzle's falls as the LP
    /// work grows (less pressure left). Along that line the LP inlet's falls as the HP work grows: the gas entering is
    /// thinner and its own drop smaller, and an unchoked vane 1 only lets more in. So each has one root.
    #[allow(clippy::too_many_arguments)]
    fn turn(&self, p0: f64, tt4: f64, st: &State, eps: &[f64], cool: &[(f64, f64)], step: f64, behind: Option<&Behind>)
        -> Result<Turned, Abort> {
        let b = &self.core().base;
        let (eq, n) = (b.gas().is_equilibrium(), self.charge.stages);
        let burner = 1.0 - eps.iter().sum::<f64>();
        let g4 = burner * (1.0 + st.f);
        let gas_out = 1.0 + burner * st.f;
        let s4 = FlowState { tt: tt4, pt: st.pt4, mdot: g4, far: st.f };
        let speeds = [self.design.hp.blade_speed, self.design.lp.blade_speed];
        let q = [0, 1].map(|i| (1.0 - self.charge.pre_swirl) * (speeds[i] * st.nu[i]) * (speeds[i] * st.nu[i]));
        let turbines = st.eta_t.map(|e| Turbine::new(e, None));

        let hp_at = |dh: f64| -> Result<HpTrial, Abort> {
            let own = eq.then(|| b.gas().clone());
            let gas = own.as_ref().unwrap_or(b.gas());
            let start = Stream::burnt(gas, s4)?;
            try_deep(gas, &s4, eps[0], cool[0].0, dh, st.eta_t[0])?;
            let (stages, end, _, p_in) = try_expand_from(gas, start, 1.0, &turbines[0], 1, &eps[..2], &cool[..2], dh, q[0])?;
            let a4 = b.hp_cap.get().a4_at(gas, end.s.pt / st.pt4, tt4, st.f, st.eta_t[0])?;
            let mdot = a4 * st.pt4 * try_choked_mfp(gas, tt4, st.f)? / powp(tt4, 0.5) / g4;
            Ok(HpTrial { x: Part { stages, end, p_in }, own, mdot, a4 })
        };
        let lp_at = |hp: &HpTrial, dh: f64| -> Result<(Part, NozzleExit, Option<Burnt>, f64, Option<Gas>), Abort> {
            let own = eq.then(|| b.gas().clone());
            let gas = own.as_ref().unwrap_or(b.gas());
            if eq {
                let at = hp.x.end.frozen_at;            // a clone carries no mixture: freeze the arriving gas's again
                gas.try_freeze_equilibrium(at.far, at.tt, at.pt)?;
            }
            try_deep(gas, &hp.x.end.s, eps[2], cool[2].0, (n - 1) as f64 * dh, st.eta_t[1])?;
            let (stages, end, _, p_in) =
                try_expand_from(gas, hp.x.end.clone(), 1.0, &turbines[1], n - 1, &eps[2..], &cool[2..], dh, q[1])?;
            if let SteadyLp::Lip { m6 } = b.steady_lp.get() {
                // RUNG 116: the way out is the pipe's entry, `A6` at Mach `m6`; where it goes from there is the outer search's.
                let s5 = &end.s;
                let (t, p, v) = crate::afterburner::static_at_mach(gas, s5.far, s5.tt, s5.pt, m6);
                let flux = b.a8 * flow_at(gas, s5.far, s5.tt, m6) * s5.pt / powp(s5.tt, 0.5);
                let e = NozzleExit { state: *s5, m9: m6, t9: t, v9: v, p9: p };
                return Ok((Part { stages, end, p_in }, e, None, flux / (hp.mdot * gas_out) - 1.0, own));
            }
            if let SteadyLp::Room { p } = b.steady_lp.get() {
                // RUNG 117: into a mixer whose pressure the outer search holds.
                let s5 = &end.s;
                let flux = b.a8 * crate::mixed_slam::core_flux(gas, s5.far, s5.tt, s5.pt, p)?;
                let e = NozzleExit { state: *s5, m9: f64::NAN, t9: f64::NAN, v9: f64::NAN, p9: p };
                return Ok((Part { stages, end, p_in }, e, None, flux / (hp.mdot * gas_out) - 1.0, own));
            }
            if behind.is_some() {
                // The duct and the burner read real flows; the exit goes back to a kg of face air.
                let s5 = FlowState { mdot: end.s.mdot * hp.mdot, ..end.s };
                let o = way_out(behind, b.pi_n, b.a8, gas, &end.frozen_at, &s5, p0, false)?;
                let e = NozzleExit { state: FlowState { mdot: o.exit.state.mdot / hp.mdot, ..o.exit.state }, ..o.exit };
                return Ok((Part { stages, end, p_in }, e, o.burnt, o.passes / o.arrives - 1.0, own));
            }
            let e = Nozzle::convergent(p0, b.pi_n).try_apply(&end.s, gas)?;
            let flux = b.a8 * e.p9 / (gas.r_t_at(end.s.far) * e.t9) * e.v9;
            Ok((Part { stages, end, p_in }, e, None, flux / (hp.mdot * gas_out) - 1.0, own))
        };
        let inlet = |hp: &HpTrial, lp: &Part| -> Result<f64, Abort> {
            let (gas, s45) = (hp.own.as_ref().unwrap_or(b.gas()), hp.x.end.s);
            let arrives = hp.mdot * s45.mdot * powp(s45.tt, 0.5) / s45.pt;
            Ok(b.w45(gas, lp.end.s.pt / s45.pt, s45.tt, s45.far, st.eta_t[1])? / arrives - 1.0)
        };

        // NEWTON on the pair, from where the last pass found it (Broyden's update between steps). Each residual has one root
        // (above), so where it lands is the answer; where it does not land in a few steps the nested search decides.
        let both = |d: [f64; 2]| -> Result<([f64; 2], Turned), Abort> {
            let hp = hp_at(d[0])?;
            let (lp, exit, burnt, r, own) = lp_at(&hp, d[1])?;
            Ok(([inlet(&hp, &lp)?, r], Turned { hp, lp, exit, burnt, own, dh: d, q, slope: None }))
        };
        let newton = || -> Option<Turned> {
            let mut d = st.dh;
            let (mut r, mut t) = both(d).ok()?;
            let mut j = match st.slope {
                Some(j) => j,
                None => {
                    let a = both([d[0] * (1.0 + 1e-5), d[1]]).ok()?.0;
                    let c = both([d[0], d[1] * (1.0 + 1e-5)]).ok()?.0;
                    [0, 1].map(|i| [(a[i] - r[i]) / 1e-5, (c[i] - r[i]) / 1e-5])
                }
            };
            for _ in 0..NEWTON {
                if r[0].abs().max(r[1].abs()) <= 1e-13 { return Some(Turned { slope: Some(j), ..t }) }
                let det = j[0][0] * j[1][1] - j[0][1] * j[1][0];
                let s = [(-r[0] * j[1][1] + r[1] * j[0][1]) / det, (-r[1] * j[0][0] + r[0] * j[1][0]) / det];
                if !(s[0].abs().max(s[1].abs()) < 0.3) { return None }
                let next = [d[0] * (1.0 + s[0]), d[1] * (1.0 + s[1])];
                let (new, at) = both(next).ok()?;
                let ss = s[0] * s[0] + s[1] * s[1];
                if ss > 1e-18 {
                    for i in 0..2 {
                        let miss = new[i] - r[i] - j[i][0] * s[0] - j[i][1] * s[1];
                        for k in 0..2 { j[i][k] += miss * s[k] / ss }
                    }
                } else if new[0].abs().max(new[1].abs()) <= 1e-11 {
                    return Some(Turned { slope: Some(j), ..at });      // a step at the rounding floor: this is the root
                }
                (d, r, t) = (next, new, at);
            }
            None
        };
        if !self.nested.get() {
            if let Some(t) = newton() { return Ok(t) }
        }

        // The LP work at an HP work; `None`: the nozzle cannot pass the gas even with no LP work.
        let edge = Edge::default();
        // Lit, the refusal or the throat; else the engine's own lack of pressure (`settle` words it).
        let lit = behind.filter(|b| b.mode == AbMode::Lit);
        let none = |at: &str| lit.map_or_else(|| Abort(format!("{NO_WAY_OUT}{at}.")), |b| edge.why(b));
        let warm = Cell::new((st.dh[1], step));
        let lp_work = |hp: &HpTrial| -> Result<Option<f64>, Abort> {
            let resid = |dh: f64| match lp_at(hp, dh) {
                Ok((_, _, _, r, _)) => Ok(r),
                Err(e) if stuck(&e) => Ok(-1.0),
                Err(e) => edge.side(e),
            };
            let s45 = hp.x.end.s;
            let top = hp.own.as_ref().unwrap_or(b.gas()).h_t(s45.tt, s45.far) / (n - 1) as f64;
            let least = 1e-4 * top;
            if resid(least)? <= 0.0 { return Ok(None) }
            let (at, by) = warm.get();
            let dh = illinois_from(resid, at, by * at, least, top, 1e-13 * at)?;
            warm.set((dh, 0.01));
            Ok(Some(dh))
        };
        // With an afterburner the LP search can end on the edge of a refusal: no root there, so the HP turbine took too much.
        let let_out = |hp: &HpTrial, dl: f64| -> Result<Option<(Part, NozzleExit, Option<Burnt>, Option<Gas>)>, Abort> {
            match lp_at(hp, dl) {
                Ok((lp, e, burnt, r, own)) if behind.is_none() || r.abs() <= CLOSED => Ok(Some((lp, e, burnt, own))),
                Ok(_) => Ok(None),
                Err(e) if behind.is_some() => edge.side(e).map(|_| None),
                Err(e) => Err(e),
            }
        };
        let outer = |dh: f64| -> Result<f64, Abort> {
            let hp = match hp_at(dh) { Err(e) if stuck(&e) => return Ok(-1.0), x => x? };
            let Some(dl) = lp_work(&hp)? else { return Ok(-1.0) };
            match let_out(&hp, dl)? { Some(x) => inlet(&hp, &x.0), None => Ok(-1.0) }
        };
        let d0 = st.dh[0];
        let dh = illinois_from(outer, d0, step * d0, 1e-3 * d0, 0.9 * tt4 * 1300.0, 1e-13 * d0).map_err(|e| {
            if e.0.starts_with("rung-104: the turbine flow law does not bracket") {
                none(" at any stage work")
            } else { e }
        })?;
        let hp = hp_at(dh)?;
        let dl = lp_work(&hp)?.ok_or_else(|| none(""))?;
        let (lp, exit, burnt, own) = let_out(&hp, dl)?.ok_or_else(|| none(""))?;
        if behind.is_some() && !(inlet(&hp, &lp)?.abs() <= CLOSED) { return Err(none("")) }
        Ok(Turned { hp, lp, exit, burnt, own, dh: [dh, dl], q, slope: None })
    }

    /// Each row's cooling air: compressor-exit air, or its tap's while the valve is shut (D35's held share of the rise).
    fn coolants(&self, gas: &Gas, st: &State, open: &[bool]) -> Vec<(f64, f64)> {
        let ((t25, p25), (t3, p3)) = (st.s25, st.s3);
        self.tap.iter().zip(open).map(|(t, open)| match t {
            Some(share) if !open => {
                let p = p25 + share * (p3 - p25);
                let along = (p / p25).ln() / (p3 / p25).ln();
                let (a, b) = (gas.pr_c(t25), gas.pr_c(t3));
                (gas.t_from_pr_c(a * powp(b / a, along)), p)
            }
            _ => (t3, p3),
        }).collect()
    }

    /// Row `r`'s tap's spare pressure over its row's inlet, whether or not it is the tap that feeds.
    fn margin(&self, t: &Turned, st: &State, r: usize) -> Option<f64> {
        let (p25, p3) = (st.s25.1, st.s3.1);
        let p_in = if r < 2 { t.hp.x.p_in[0] } else { t.lp.p_in[r / 2 - 1] };
        self.tap[r].map(|share| (p25 + share * (p3 - p25)) / p_in - 1.0)
    }

    /// One pass of the joint loop: the turbines at this state, then the compressors that the shafts and the vane's flow give.
    #[allow(clippy::too_many_arguments)]
    fn pass(&self, p0: f64, tt4: f64, (tt2, pt2): (f64, f64), st: &State, eps: &[f64], open: &[bool], step: f64, behind: Option<&Behind>)
        -> Result<Pass, Abort> {
        let core = self.core();
        let b = &core.base;
        let owned = b.try_working_gas(st.f, tt4, st.pt4)?;
        let gas = owned.as_ref().unwrap_or(b.gas());
        let burner = 1.0 - eps.iter().sum::<f64>();
        let cool = self.coolants(gas, st, open);
        let t = self.turn(p0, tt4, st, eps, &cool, step, behind)?;

        let [w_h, w_l] = delivered(b, &t, eps);
        let (h2, pr2) = (gas.h_c(tt2), gas.pr_c(tt2));
        let (tt25, fan) = match &b.fan {
            None => (gas.try_t_from_h_c(h2 + w_l)?, None),
            Some(hw) => {
                // RUNG 116: into a mixer the fan's air leaves against the pressure the core's gas arrives at.
                let p_out = if matches!(b.steady_lp.get(), SteadyLp::Lip { .. }) { t.exit.p9 } else { p0 };
                let sp = core.try_fan_chart_on(hw, gas, tt2, pt2, tt4, t.hp.mdot, w_l, p_out)?;
                (gas.try_t_from_h_c(h2 + (gas.h_c(gas.t_from_pr_c(pr2 * sp.pi_f)) - h2) / sp.eta_root)?, Some(sp))
            }
        };
        // Tapped air leaves the HP compressor early: `w_H = (h3 − h25) − Σ ε(h3 − h_tap)`, solved for `h3`.
        let on_tap = |r: &usize| !open[*r] && self.tap[*r].is_some();
        let tapped: f64 = (0..eps.len()).filter(on_tap).map(|r| eps[r]).sum();
        let early: f64 = (0..eps.len()).filter(on_tap).map(|r| eps[r] * gas.h_c(cool[r].0)).sum();
        let tt3 = gas.try_t_from_h_c((gas.h_c(tt25) + w_h - early) / (1.0 - tapped))?;

        // THE CHARTS: rung 39's two flow lines, the face air `1/(1 − Σε)` of what vane 1 passes.
        let mfp = try_choked_mfp(gas, tt4, st.f)? * (t.hp.a4 / b.a4) / burner;
        let hp = (core.hooks.hp_eta_loop)(core, gas, tt4, st.f, tt25, tt3, mfp, &core.map_hp())?;
        let (pi_l, m_l, n_l) = match &fan {
            Some(sp) => (sp.pi_f, sp.m_fan, sp.n_fan),
            None => {
                let l = (core.hooks.lp_eta_loop)(core, gas, tt2, tt4, st.f, tt25, mfp, hp.pi, &core.map_lp())?;
                (l.pi, l.m, l.n)
            }
        };
        let pt25 = pi_l * pt2;
        let pt4 = b.pi_b * hp.pi * pt25;
        let nu = [hp.n * powp(tt25 / core.tt25_d, 0.5), n_l * powp(tt2 / core.tt2_d, 0.5)];
        let eta_t = [core.map_hp().eta_t_at(b.eta_hpt, nu[0] * powp(core.tt4_d / tt4, 0.5)),
                     core.map_lp().eta_t_at(b.eta_lpt, nu[1] * powp(core.tt45_d / t.hp.x.end.s.tt, 0.5))];
        let next = State { f: b.try_solve_f(tt3, pt4, tt4)?, pt4, s25: (tt25, pt25), s3: (tt3, hp.pi * pt25), nu, eta_t,
                           dh: t.dh, slope: t.slope };
        Ok(Pass { next, t, cool, fan, map: [(hp.m, hp.n), (m_l, n_l)], pi: [hp.pi, pi_l] })
    }

    /// The operating point at a held valve state, its shares started from `eps` (`None`: from none).
    #[allow(clippy::too_many_arguments)]
    fn settle(&self, p0: f64, tt4: f64, face: (f64, f64), open: &[bool], from: State, eps: Option<&[f64]>, behind: Option<&Behind>)
        -> Result<Settled, Abort> {
        let fixed = self.shares == Shares::Fixed;
        let mut st = from;
        let mut eps = if fixed { self.eps_d.clone() } else { eps.map_or_else(|| vec![0.0; self.eps_d.len()], <[f64]>::to_vec) };
        let mut held = fixed;
        let mut step = 0.05;
        let mut before = [0.0; 10];
        let mut dry = matches!(self.core().base.steady_lp.get(), SteadyLp::Lip { .. }).then(Backing::default);
        for passes in 1..=PASSES {
            let p = match (self.pass(p0, tt4, face, &st, &eps, open, step, behind), dry.as_mut()) {
                (Ok(p), None) => p,
                // RUNG 116: the fan's refusal at a pressure on the way, as in the uncooled loop.
                (Ok(p), Some(back)) => match back.short(st.pt4, p.next.pt4)? {
                    None => p,
                    Some(to) => { st = at_pressure(&p.next, to); continue }
                },
                (Err(e), Some(back)) if e.0 == FAN_NOZZLE_DRY => { st = at_pressure(&st, back.off(st.pt4, e)?); continue }
                (Err(e), _) => return Err(
                    check_shares(&eps, tt4).err().unwrap_or(if e.0.starts_with(NO_WAY_OUT) { cannot_run(tt4) } else { e })),
            };
            let moved = |a: f64, b: f64| (a / b - 1.0).abs();
            let x = &p.next;
            let off = [moved(x.f, st.f), moved(x.pt4, st.pt4), moved(x.s25.0, st.s25.0), moved(x.s25.1, st.s25.1),
                       moved(x.s3.0, st.s3.0), moved(x.s3.1, st.s3.1), moved(x.nu[0], st.nu[0]), moved(x.nu[1], st.nu[1]),
                       moved(x.eta_t[0], st.eta_t[0]), moved(x.eta_t[1], st.eta_t[1])].into_iter().fold(0.0, f64::max);
            let new = if fixed { eps.clone() } else {
                let w = (0..eps.len()).map(|r| try_row_need(r, entering(&p.t, r).tt, p.cool[r].0, &self.charge.limit))
                    .collect::<Result<Vec<_>, _>>()?;
                shares_of(&w, st.f).0
            };
            let still = eps.iter().zip(&new).all(|(a, b)| (a - b).abs() <= self.charge.tol && (*a == 0.0) == (*b == 0.0));
            if off <= TOL && still { return Ok(Settled { p, st, eps, passes }) }
            // The shares follow until they stand still, then are held while the rest converges at them.
            held = still && (held || off < 1e-3);
            if !held {
                // Near the end of what a throat lets run, the shares and the speeds chase each other round the answer.
                let part = if passes > CIRCLING { 0.5 } else { 1.0 };
                eps = if part == 1.0 { new } else { eps.iter().zip(&new).map(|(a, b)| if *b == 0.0 { 0.0 } else { a + part * (b - a) }).collect() };
            }
            step = (3.0 * off).clamp(1e-6, 0.05);
            let was = st;
            st = p.next;
            // Close to an edge the passes creep to the answer in ever shorter steps of one ratio: go where they add up to.
            let mv = step_between(&was, &st);
            if passes > CIRCLING && held && passes % 10 == 0 {
                let (oo, on) = (dot(&before, &before), dot(&before, &mv));
                let ratio = on / oo;
                let off_line: f64 = mv.iter().zip(&before).map(|(a, b)| (a - ratio * b).powi(2)).sum();
                if ratio > 0.5 && ratio < 0.9999 && off_line < 1e-4 * dot(&mv, &mv) { st = moved_on(&st, &mv, ratio / (1.0 - ratio)) }
            }
            before = mv;
        }
        Err(Abort(format!("rung-112: the cooled two-shaft engine {NOT_SETTLED} at {tt4:.0} K, at the edge of running.")))
    }

    /// The steady point at a flight and a turbine-inlet temperature. The exit-air valves (D35) start shut, as if arriving
    /// from design; each opens where its tap has under 2 % to spare.
    pub fn try_point(&self, fl: &FlightCondition, tt4: f64) -> Result<TwoCooledPoint, Abort> {
        self.point(fl, tt4, None, None).map(|x| x.0)
    }

    /// Part 10: the point with the afterburner lit or not, at its own throat setting, and the DRY engine beside it (fitted,
    /// unlit, its throat at the dry size).
    pub fn try_fitted(&self, fl: &FlightCondition, tt4: f64, mode: AbMode) -> Result<(TwoCooledPoint, TwoCooledPoint), Abort> {
        let (fit, plant) = self.fit.as_ref().expect("an afterburner is fitted");
        let (dry, on) = self.point(fl, tt4, Some(&fit.dry()), None)?;
        let point = match (mode, plant.inner.inner.base.afterburner.expect("fitted").fit.throat) {
            (AbMode::Unlit, _) => dry.clone(),
            (AbMode::Lit, Throat::Match) if dry.gas.is_none() => self.today(fl, tt4, Some(&fit.at(mode, 1.0)))
                .map(|(point, burnt, throat)| TwoCooledPoint { point, burnt, throat, ..dry.clone() })?,
            (AbMode::Lit, Throat::Match) => self.relight(&dry, fl)?,
            (AbMode::Lit, Throat::Held(s)) => match self.point(fl, tt4, Some(&fit.at(mode, s)), Some(&on)) {
                Ok(p) => p.0,
                Err(e) => self.walk(&dry, on, fl, tt4, s, e).map_err(|e| self.name(e, &dry, fl, tt4))?,
            },
        };
        Ok((point, dry))
    }

    /// A throat far from the matched one moves both shafts far from the dry point, and the joint loop may not follow in one go.
    /// At the MATCHED throat the dry point is the lit one: from there the throat walks to `s`, each point starting the next; `why` is the last reason met.
    fn walk(&self, dry: &TwoCooledPoint, mut near: Near, fl: &FlightCondition, tt4: f64, s: f64, mut why: Abort)
        -> Result<TwoCooledPoint, Abort> {
        let fit = &self.fit.as_ref().expect("fitted").0;
        if dry.gas.is_none() { return Err(why) }
        let Ok(lit) = self.relight(dry, fl) else { return Err(why) };
        let mut at = lit.throat;
        let mut step = 0.5 * (s - at);
        let least = step.abs() / 32.0;
        while step.abs() >= least {
            let to = if (s - at).abs() <= step.abs() { s } else { at + step };
            match self.point(fl, tt4, Some(&fit.at(AbMode::Lit, to)), Some(&near)) {
                Ok((p, _)) if to == s => return Ok(p),
                Ok((_, on)) => (at, near) = (to, on),
                Err(e) => (why, step) = (e, 0.5 * step),
            }
        }
        // Narrowed until no balance is left: at such an edge the loop slows down as often as it stops, for the one reason.
        let backed_up = s < lit.throat && ([NO_GETTING_OUT, NOT_SETTLED].iter().any(|w| why.0.contains(w)) || too_slow(&why));
        Err(if backed_up { too_small(&fit.at(AbMode::Lit, s)) } else { why })
    }

    /// A bare refusal of the lit engine in words, read at this throttle's dry engine.
    fn name(&self, e: Abort, dry: &TwoCooledPoint, fl: &FlightCondition, tt4: f64) -> Abort {
        if !e.0.starts_with(REFUSED) { return e }
        let fit = &self.fit.as_ref().expect("fitted").0;
        match (&dry.gas, &dry.burnt) {
            (Some(g), Some(b)) => fit.name(e, g, b),
            _ => match self.today(fl, tt4, Some(&fit.at(AbMode::Lit, 1.0))) {
                Err(w) if is_refusal(&w) && !w.0.starts_with(REFUSED) => w,
                _ => refusal_words(&e, fit.ab.tt7),
            },
        }
    }

    /// *Match*: the dry point's own turbine exit, lit, through the throat that needs. Nothing ahead of the duct can move.
    fn relight(&self, dry: &TwoCooledPoint, fl: &FlightCondition) -> Result<TwoCooledPoint, Abort> {
        let (fit, gas) = (&self.fit.as_ref().expect("fitted").0, dry.gas.as_ref().expect("a cooled point"));
        let (b, o) = fit.matched(self.core().base.pi_n, gas, &dry.burnt.expect("fitted"), fl.p0)?;
        let (e, d) = (o.exit, &dry.point);
        let mut stations: Vec<_> = d.stations.iter().filter(|(l, _)| *l != "9").copied().collect();
        stations.push(("7", o.burnt.expect("lit").s7));
        stations.push(("9", e.state));
        let performance = try_score_total_or_static(gas, &stations, e.state.far, d.v0, e.t9, e.v9, e.p9, fl.p0, gas.hpr())?;
        let point = FlownPoint { stations, performance, thrust: d.mdot_core * performance.specific_thrust,
                                 core_thrust: performance.specific_thrust, core_exit: e, ..d.clone() };
        Ok(TwoCooledPoint { point, burnt: o.burnt, throat: b.a8 / fit.a8_dry, ..dry.clone() })
    }

    /// The engine that takes no cooling air: rung 111's, or rung 102's with the afterburner fitted.
    fn today(&self, fl: &FlightCondition, tt4: f64, behind: Option<&Behind>) -> Result<(FlownPoint, Option<Burnt>, f64), Abort> {
        let Some(b) = behind else { return Ok((self.ft.try_match(fl, tt4)?, None, 1.0)) };
        let plant = &self.fit.as_ref().expect("fitted").1;
        let p = ab_point(plant, &self.ft, fl, tt4, if b.mode == AbMode::Lit { 1.0 } else { 0.0 })?;
        let (s4, s5) = (*p.point.station("4"), *p.point.station("5"));
        let s5 = FlowState { mdot: p.point.mdot_core * (1.0 + s5.far), ..s5 };
        Ok((p.point, p.at.map(|a| Burnt { s5, s7: a.s7, detail: a.detail, frozen_at: s4 }), p.a8_ratio))
    }

    /// `near`: a state of the same engine to start from; the answer does not hang on it.
    fn point(&self, fl: &FlightCondition, tt4: f64, behind: Option<&Behind>, near: Option<&Near>)
        -> Result<(TwoCooledPoint, Near), Abort> {
        let b = &self.core().base;
        let (s0, v0) = b.try_freestream_for(fl)?;
        let face = (s0.tt, b.pi_d_max * ram_recovery(fl.m0) * s0.pt);
        let mut open = vec![false; self.eps_d.len()];
        // From `near` (alone), or the design's own state; where that does not settle, from the uncooled engine's point.
        let alone = near.is_some();
        let from = near.map_or_else(|| self.design_state(face, tt4), |n| n.0);
        let mut at = match self.settle(fl.p0, tt4, face, &open, from, near.map(|n| &n.1[..]), behind) {
            Ok(x) => x,
            Err(e) if alone => return Err(e),
            Err(e) => match self.today(fl, tt4, behind) {
                Ok((p, ..)) => self.settle(fl.p0, tt4, face, &open, self.state_of(&p), None, behind)?,
                Err(_) => return Err(e),
            },
        };
        if at.eps.iter().all(|e| *e == 0.0) {
            let (rows, margin) = self.read(&at, &open);
            let (point, burnt, throat) = match (self.today(fl, tt4, behind), behind) {
                (Ok(x), _) => x,
                // Rung 102's plant searches the two speeds from the design's and can miss a far-off point this loop has found.
                (Err(_), Some(_)) => {
                    let on = (at.st, at.eps.clone());
                    return Ok((self.out(fl, tt4, face, (s0, v0), at, open, behind)?, on));
                }
                (Err(e), None) => return Err(e),
            };
            let stages = stages(&at.p.t, point.mdot_core);
            return Ok((TwoCooledPoint { point, rows, open, margin, stages, dh_stage: at.p.t.dh, passes: at.passes, gas: None,
                                        burnt, throat, mixed: None }, (at.st, at.eps)));
        }
        while let Some(r) = self.next_valve(fl.p0, tt4, face, &at, &open, behind)? {
            open[r] = true;
            at = self.settle(fl.p0, tt4, face, &open, at.st, None, behind)?;
        }
        check_shares(&at.eps, tt4)?;
        let on = (at.st, at.eps.clone());
        Ok((self.out(fl, tt4, face, (s0, v0), at, open, behind)?, on))
    }

    /// The exit-air valve that must open at this settled state (D35), if any; an open one that would shut again has no steady state.
    fn next_valve(&self, p0: f64, tt4: f64, face: (f64, f64), at: &Settled, open: &[bool], behind: Option<&Behind>)
        -> Result<Option<usize>, Abort> {
            for r in (0..open.len()).filter(|r| open[*r]) {
                // Were the tap feeding, at the speeds and the air the engine settled at, would it still be short?
                let mut shut = open.to_vec();
                shut[r] = false;
                let read = self.pass(p0, tt4, face, &at.st, &at.eps, &shut, 1e-3, behind)?;
                if !(self.margin(&read.t, &at.st, r).expect("a valve has a tap") < TAP_MARGIN) {
                    return Err(Abort(format!(
                        "rung-112: at {tt4:.2} K the exit-air valve of stage {}'s vanes sits at its switch point: with the tap \
                         feeding, the tap is short of pressure, and with exit air the shaft slows until the tap has enough - no \
                         steady state exists here.", r / 2 + 1)));
                }
            }
            let short = |r: &usize| !open[*r] && at.eps[*r] > 0.0
                && self.margin(&at.p.t, &at.st, *r).is_some_and(|m| m < TAP_MARGIN);
            Ok((0..open.len()).filter(short).min_by(|a, b| {
                let m = |r: &usize| self.margin(&at.p.t, &at.st, *r).expect("a tap");
                m(a).total_cmp(&m(b))
            }))
    }

    fn read(&self, at: &Settled, open: &[bool]) -> (Vec<RowReading>, Vec<Option<f64>>) {
        self.readings(&at.p.t, &at.p.cool, &at.st, &at.eps, open)
    }

    fn readings(&self, t: &Turned, cool: &[(f64, f64)], st: &State, eps: &[f64], open: &[bool])
        -> (Vec<RowReading>, Vec<Option<f64>>) {
        let factor = self.charge.limit.factor;
        ((0..open.len()).map(|r| {
            let g = entering(t, r);
            RowReading { stage: r / 2 + 1, row: kind(r), gas_tt: g.tt, coolant_tt: cool[r].0, coolant_pt: cool[r].1,
                         tap: self.design_tap(r).filter(|_| !open[r]), share: eps[r],
                         metal: row_metal(r, g.tt, cool[r].0, eps[r] / g.mdot, factor), limit: self.charge.limit.of(kind(r)) }
        }).collect(),
         (0..open.len()).map(|r| self.margin(t, st, r)).collect())
    }

    /// The HP-compressor stage (1-based) row `r` is tapped from.
    fn design_tap(&self, r: usize) -> Option<usize> {
        let share = self.tap[r]?;
        let c = self.design.compressor.as_ref()?;
        let (p25, p3) = (self.design.s25.pt, self.design.station("3").pt);
        c.pt.iter().position(|p| ((p - p25) / (p3 - p25) - share).abs() < 1e-12).map(|k| k + 1)
    }

    /// The uncooled point as a state.
    fn state_of(&self, p: &FlownPoint) -> State {
        let (s25, s3, s4) = (p.station("25"), p.station("3"), p.station("4"));
        let b = &self.core().base;
        State { f: s4.far, pt4: s4.pt, s25: (s25.tt, s25.pt), s3: (s3.tt, s3.pt), nu: [p.n_hp_map, p.n_fan_map],
                eta_t: [b.eta_hpt, b.eta_lpt], dh: self.works(p.tt4), slope: None }
    }

    /// The design's state carried to this face and throttle.
    fn design_state(&self, (tt2, pt2): (f64, f64), tt4: f64) -> State {
        let (d, b) = (&self.design, &self.core().base);
        let (s2, s3, s4) = (d.station("2"), d.station("3"), d.station("4"));
        let (t, p) = (tt2 / s2.tt, pt2 / s2.pt);
        State { f: s4.far * tt4 / s4.tt, pt4: s4.pt * p, s25: (d.s25.tt * t, d.s25.pt * p), s3: (s3.tt * t, s3.pt * p),
                nu: [1.0; 2], eta_t: [b.eta_hpt, b.eta_lpt], dh: self.works(tt4), slope: None }
    }

    fn works(&self, tt4: f64) -> [f64; 2] {
        [self.design.hp.dh_stage, self.design.lp.dh_stage].map(|x| x * tt4 / self.design.station("4").tt)
    }

    /// Stations 0 to 5 of a settled state, kg/s (the turbines were marched per kg of air), and station 5.
    fn to_station_5(&self, p: &Pass, st: &State, eps: &[f64], rows: &[RowReading], (tt2, pt2): (f64, f64), s0: FlowState)
        -> (Vec<(&'static str, FlowState)>, FlowState) {
        let mdot = p.t.hp.mdot;
        let far = (1.0 - eps.iter().sum::<f64>()) * st.f;
        let real = |s: &FlowState| FlowState { mdot: s.mdot * mdot, ..*s };
        let air = |(tt, pt): (f64, f64), m: f64| FlowState { tt, pt, mdot: m, far: 0.0 };
        let s5 = real(&p.t.lp.end.s);
        assert!((s5.mdot - mdot * (1.0 + far)).abs() <= 1e-10 * s5.mdot && (s5.far - far).abs() <= 1e-12,
                "rung-112: air or fuel lost on the way to the nozzle");
        let tapped: f64 = rows.iter().filter(|r| r.coolant_tt != st.s3.0).map(|r| r.share).sum();
        (vec![("0", FlowState { mdot, ..s0 }), ("2", air((tt2, pt2), mdot)), ("25", air(st.s25, mdot)),
              ("3", air(st.s3, mdot * (1.0 - tapped))), ("4", real(&p.t.hp.x.stages[0].inlet)), ("45", real(&p.t.hp.x.end.s)), ("5", s5)], s5)
    }

    /// The whole engine's energy to station 5, `bypass` the fan's work on the bypass air per kg of core air.
    #[allow(clippy::too_many_arguments)]
    fn books(&self, gas: &Gas, st: &State, rows: &[RowReading], tt2: f64, far: f64, s5: &FlowState, bypass: f64) {
        let b = &self.core().base;
        let lp = gas.h_c(st.s25.0) - gas.h_c(tt2) + bypass;
        let h3 = gas.h_c(st.s3.0);
        let hp = h3 - gas.h_c(st.s25.0) - rows.iter().map(|r| r.share * (h3 - gas.h_c(r.coolant_tt))).sum::<f64>();
        let bearings = hp * (1.0 / b.eta_m - 1.0) + lp * (1.0 / b.fan.map_or(b.eta_m, |x| x.bypass.eta_m_lp) - 1.0);
        let heat = far * b.eta_b * gas.hpr();
        let off = (gas.h_c(tt2) + heat - (1.0 + far) * gas.h_t(s5.tt, s5.far) - bypass - bearings) / heat;
        assert!(off.abs() < 1e-6, "rung-112: the flown engine's energy does not close: {off:.1e} of the fuel's heat");
    }

    /// The settled state as a flown point, its books checked.
    #[allow(clippy::too_many_arguments)]
    fn out(&self, fl: &FlightCondition, tt4: f64, (tt2, pt2): (f64, f64), (s0, v0): (FlowState, f64), at: Settled, open: Vec<bool>,
           behind: Option<&Behind>)
        -> Result<TwoCooledPoint, Abort> {
        let b: &TwoSpoolCore = &self.core().base;
        let (rows, margin) = self.read(&at, &open);
        let Settled { p, st, eps, passes } = at;
        let mdot = p.t.hp.mdot;
        let far = (1.0 - eps.iter().sum::<f64>()) * st.f;
        let (stations, s5) = self.to_station_5(&p, &st, &eps, &rows, (tt2, pt2), s0);
        let real = |s: &FlowState| FlowState { mdot: s.mdot * mdot, ..*s };       // the turbines were marched per kg of air
        let mut stations = stations;
        let (e, s2, s4) = (p.t.exit, stations[1].1, stations[4].1);
        let stages = stages(&p.t, mdot);
        let own = p.t.own;
        let gas = own.as_ref().unwrap_or(b.gas());
        if gas.is_equilibrium() {
            gas.try_freeze_equilibrium(s4.far, s4.tt, s4.pt)?;                  // for the readers of station 4
        }
        // THE JET: station 5's gas, or station 7's with both fuels.
        let burnt = p.t.burnt;
        let jet_far = burnt.map_or(far, |b| b.s7.far);
        if let (Some(b), Some(Behind { mode: AbMode::Lit, .. })) = (&burnt, behind) { stations.push(("7", b.s7)) }
        stations.push(("9", real(&e.state)));
        let alpha = p.fan.map_or(0.0, |f| f.alpha);

        // Below idle first: the shared scores cannot take a negative thrust.
        let core_push = (1.0 + jet_far) * (e.v9 + gas.r_t_at(e.state.far) * e.t9 * (1.0 - fl.p0 / e.p9) / e.v9) - v0;
        let (performance, fan) = match (&b.fan, &p.fan) {
            (Some(hw), Some(sp)) => {
                let by = Bypass { eta_f: sp.eta_f, ..hw.bypass };
                let s13 = by.s13(&s2, sp.pi_f, alpha, gas);
                let out = by.try_exit(&s13, fl.p0, gas)?;
                let sc = score_two_jets(gas, &stations, s5.far, alpha, v0, &e, &out, fl.p0, gas.hpr());
                let push = (sc.core_thrust + alpha * sc.fan_thrust) / (1.0 + alpha);
                if !(push > 0.0) { return Err(below_idle(tt4, push)) }
                (sc.performance, Some(FanOut { alpha, s13, exit: out, core_thrust: sc.core_thrust, fan_thrust: sc.fan_thrust }))
            }
            _ => {
                if !(core_push > 0.0) { return Err(below_idle(tt4, core_push)) }
                (try_score_total_or_static(gas, &stations, e.state.far, v0, e.t9, e.v9, e.p9, fl.p0, gas.hpr())?, None)
            }
        };
        if !gas.is_equilibrium() {
            // The whole engine's energy: neither the stages, the spin-up nor the taps appear in it.
            let bypass = fan.as_ref().map_or(0.0, |f| alpha * (gas.h_c(f.s13.tt) - gas.h_c(tt2)));
            self.books(gas, &st, &rows, tt2, far, &s5, bypass);
        }
        let (n_fan, n_hp) = self.ft.d8_speeds(tt2, st.s25.0, p.pi[1], p.pi[0]);
        let point = FlownPoint {
            tt4, m0: fl.m0, alpha, pi_f: p.pi[1], pi_hpc: p.pi[0], performance,
            thrust: mdot * (1.0 + alpha) * performance.specific_thrust, mdot_core: mdot, v0,
            core_thrust: fan.as_ref().map_or(performance.specific_thrust, |f| f.core_thrust),
            core_exit: NozzleExit { state: real(&e.state), ..e }, fan, n_fan, n_hp, n_fan_map: st.nu[1], n_hp_map: st.nu[0],
            n_fan_corr: p.map[1].1, phi_fan: p.map[1].0 / p.map[1].1, n_hp_corr: p.map[0].1, phi_hp: p.map[0].0 / p.map[0].1,
            stations,
        };
        let point = self.ft.on_charts(point)?;
        let dh_stage = p.t.dh;
        let gas = Some(Rc::new(own.unwrap_or_else(|| b.gas().clone())));
        Ok(TwoCooledPoint { point, rows, open, margin, stages, dh_stage, passes, gas, burnt,
                            throat: behind.map_or(1.0, |b| b.a8 / b.fit.a8_dry), mixed: None })
    }
}

/// THE SHAFTS: what each turbine hands its own, `[HP, LP]`, J per kg of core face air: its rotors, less its blades' spin-up,
/// through the bearings.
fn delivered(b: &TwoSpoolCore, t: &Turned, eps: &[f64]) -> [f64; 2] {
    let rotors = |s: &[StageGas]| s.iter().map(|s| s.after_vane.mdot).sum::<f64>();
    [b.eta_m * (t.dh[0] * rotors(&t.hp.x.stages) - t.q[0] * eps[1]),
     b.fan.map_or(b.eta_m, |x| x.bypass.eta_m_lp)
         * (t.dh[1] * rotors(&t.lp.stages) - t.q[1] * eps[3..].iter().step_by(2).sum::<f64>())]
}

/// The turbines' stages, HP then LP, their flows in kg/s at `mdot` of face air.
fn stages(t: &Turned, mdot: f64) -> Vec<StageGas> {
    let real = |s: &FlowState| FlowState { mdot: s.mdot * mdot, ..*s };
    t.hp.x.stages.iter().chain(&t.lp.stages)
        .map(|s| StageGas { inlet: real(&s.inlet), after_vane: real(&s.after_vane), after_rotor: real(&s.after_rotor),
                            exit: real(&s.exit) }).collect()
}

/// The gas entering row `r`, per kg of face air.
fn entering(t: &Turned, r: usize) -> FlowState {
    let s = if r < 2 { &t.hp.x.stages[0] } else { &t.lp.stages[r / 2 - 1] };
    if r % 2 == 0 { s.inlet } else { s.after_vane }
}

// =====================================================================================================================
// THE THROTTLE SLAM (anchor § 15): both shafts free; a bypass stream rung 114's
// =====================================================================================================================

/// One quasi-steady instant, both shafts free. Pairs are `[HP, LP]`.
#[derive(Clone, Debug)]
pub struct TwoCooledInstant {
    pub nu: [f64; 2],
    pub tt4: f64,
    /// Core face air, kg/s; the BURNER's fuel-air ratio; the fuel, kg/s (`f` is over the burner's air, not the face's).
    pub mdot: f64, pub f: f64, pub fuel: f64,
    /// The HP compressor's exit temperature, K.
    pub tt3: f64,
    /// Per kg of core face air, both jets.
    pub sp_thrust: f64,
    /// Bypass air per kg of core air (rung 114; 0 with no fan).
    pub alpha: f64,
    /// `dν/ds`.
    pub rate: [f64; 2],
    pub pi: [f64; 2],
    /// Each compressor's corrected speed and flow coefficient on its chart.
    pub n: [f64; 2], pub phi: [f64; 2],
    pub choked: bool,
    pub rows: Vec<RowReading>,
    pub open: Vec<bool>,
    pub margin: Vec<Option<f64>>,
    pub passes: usize,
    /// RUNG 117: what happened where the two streams met; `None` with two nozzles.
    pub pipe: Option<PipeAt>,
    /// RUNG 118: the edge of a measured chart a compressor is beyond: no answer, and the slam ends before it.
    pub off: Option<Abort>,
}

impl TwoCooledInstant {
    pub fn total_share(&self) -> f64 { self.rows.iter().map(|r| r.share).sum() }
    pub fn shares(&self) -> Vec<f64> { self.rows.iter().map(|r| r.share).collect() }
    pub fn over_limit(&self) -> f64 { self.rows.iter().map(|r| r.metal - r.limit).fold(f64::NEG_INFINITY, f64::max) }
}

pub struct TwoSlam { pub points: Vec<(f64, TwoCooledInstant)>, pub stop: Option<SlamStop<[f64; 2]>> }

pub const NO_EQUILIBRIUM_SLAM: &str = "rung-112: the throttle slam does not run on the equilibrium gas.";

/// Where a neighbour's turbine search ended: both works, the residuals' slopes, the LP turbine's inlet temperature. Only a
/// start: what is found does not depend on it (a gate).
#[derive(Clone, Copy, Debug)]
struct Warm { dh: [f64; 2], slope: Option<[[f64; 2]; 2]>, tt45: f64, a4: f64 }

/// The held vane area, cleared on every exit.
struct Held<'a>(&'a TwoSpoolCore);
impl<'a> Held<'a> {
    fn set(b: &'a TwoSpoolCore, a4: f64) -> Self { b.a4_held.set(Some(a4)); Held(b) }
}
impl Drop for Held<'_> { fn drop(&mut self) { self.0.a4_held.set(None) } }

impl FlownTwoCooling {
    /// The engine at two shaft speeds `[HP, LP]`, a throttle and a valve state, its shares started from `guess`.
    pub fn try_instant(&self, fl: &FlightCondition, nu: [f64; 2], thr: Throttle, open: &[bool], guess: &[f64])
        -> Result<TwoCooledInstant, Abort> {
        self.instant(fl, nu, thr, open, guess, &mut None)
    }

    fn instant(&self, fl: &FlightCondition, nu: [f64; 2], thr: Throttle, open: &[bool], guess: &[f64], from: &mut Option<Warm>)
        -> Result<TwoCooledInstant, Abort> {
        let (tr, b) = (&self.plant.inner, &self.plant.inner.inner.base);
        let Some(ex) = &b.exhaust else { return self.instant_open(fl, nu, thr, open, guess, from).map(|x| x.0) };
        // RUNG 117: the pressure the streams meet at, around the whole instant. Its closure reads the plant's core, its turbines the
        // steady engine's: both are held.
        let (_, pt2, v0) = tr.inlet(fl);
        let mut guess = guess.to_vec();             // each trial's shares start from the last one's
        let (mut i, at) = ex.meet(fl.p0, v0, ex.cold(b, pt2), |p| {
            let _held = (Against::at(b, p), Against::at(&self.core().base, p));
            let (i, a) = self.instant_open(fl, nu, thr, open, &guess, from)?;
            guess = i.shares();
            Ok((i, a.expect("a mixed exhaust's two streams")))
        })?;
        (i.sp_thrust, i.choked, i.pipe) = (at.push, at.choked, Some(at));
        Ok(i)
    }

    /// Rung 40's closure (43's on metered fuel) with vane 1 passing the burner's share of the face air, the turbines on what
    /// the burner sends, and the shares wrapped around both. No shaft is balanced here: what is left over drives it.
    /// With one exhaust: the engine ahead of the pipe, against the pressure held there, and the two streams it sends.
    fn instant_open(&self, fl: &FlightCondition, nu: [f64; 2], thr: Throttle, open: &[bool], guess: &[f64], from: &mut Option<Warm>)
        -> Result<(TwoCooledInstant, Option<Arriving>), Abort> {
        let plant = &self.plant;
        let (tr, core) = (&plant.inner, &plant.inner.inner);
        let b = &core.base;
        if b.gas().is_equilibrium() { return Err(Abort(NO_EQUILIBRIUM_SLAM.to_string())) }
        let (tt2, pt2, v0) = tr.inlet(fl);
        let mixed = b.exhaust.is_some();
        // What a pass may leave the LP turbine's efficiency off by: inside one more search it would be scatter in the residual.
        let loose = if mixed { 1e-12 } else { 1e-9 };
        let fixed = self.shares == Shares::Fixed;
        let mut eps = if fixed { self.eps_d.clone() } else { guess.to_vec() };
        // D39: the vane's law reads the HP turbine's expansion, which hangs on the flow the vane lets in: a secant search on
        // the vane's area, restarted when the shares move (`flown_cooling::try_at`). On the pin it is met at once.
        let mut a4 = match from { Some(w) if mixed => w.a4, _ => b.a4 };
        let mut before: Option<(f64, f64)> = None;
        for passes in 1..=INSTANT_PASSES {
            let burner = 1.0 - eps.iter().sum::<f64>();
            if !(burner > 0.05) { check_shares(&eps, self.design.station("4").tt)?; }
            let (c, tt4) = {
                let _held = Held::set(b, a4 / burner);
                match thr {
                    Throttle::Tt4(t) => (tr.try_close(nu[1], nu[0], t, tt2, pt2)?, t),
                    Throttle::Fuel(w) => {
                        let c = plant.try_close_fuel(nu[1], nu[0], w / burner, tt2, pt2)?;
                        (c.base, c.tt4)
                    }
                }
            };
            let (gas, pt25) = (c.gas(core), c.pi_lpc * pt2);
            let warm = from.unwrap_or(Warm { dh: self.works(tt4), slope: None, tt45: core.tt45_d * tt4 / core.tt4_d, a4 });
            let eta_l = |tt45: f64| core.map_lp().eta_t_at(b.eta_lpt, nu[1] * powp(core.tt45_d / tt45, 0.5));
            let st = State {
                f: c.f, pt4: c.pt4, s25: (c.tt25, pt25), s3: (c.tt3, c.pi_hpc * pt25), nu,
                eta_t: [core.map_hp().eta_t_at(b.eta_hpt, nu[0] * powp(core.tt4_d / tt4, 0.5)), eta_l(warm.tt45)],
                dh: warm.dh, slope: warm.slope,
            };
            let cool = self.coolants(gas, &st, open);
            let t = self.turn(fl.p0, tt4, &st, &eps, &cool, if from.is_some() { 0.002 } else { 0.05 }, None)
                .map_err(|e| check_shares(&eps, tt4).err().unwrap_or(e))?;
            let tt45 = t.hp.x.end.s.tt;
            *from = Some(Warm { dh: t.dh, slope: t.slope, tt45, a4: t.hp.a4 });
            let mut still = (eta_l(tt45) - st.eta_t[1]).abs() <= loose;
            let off = t.hp.a4 - a4;
            if off.abs() > 1e-11 * a4 {
                still = false;
                let next = match before {
                    Some((a, o)) if o != off => a4 - off * (a4 - a) / (off - o),
                    _ => a4 + 0.5 * off,
                };
                before = Some((a4, off));
                a4 = next.clamp(0.8 * a4, 1.25 * a4);
            }
            // The shares follow once the vane is near its area, so its search never runs on a moving target.
            if !fixed && off.abs() <= 1e-4 * a4 {
                let w = (0..eps.len()).map(|r| try_row_need(r, entering(&t, r).tt, cool[r].0, &self.charge.limit))
                    .collect::<Result<Vec<_>, _>>()?;
                let new = shares_of(&w, c.f).0;
                if !eps.iter().zip(&new).all(|(a, b)| (a - b).abs() <= self.charge.tol && (*a == 0.0) == (*b == 0.0)) {
                    (eps, still, before) = (new, false, None);
                }
            }
            if !still { continue }
            let (rows, margin) = self.readings(&t, &cool, &st, &eps, open);
            let open = open.to_vec();
            if eps.iter().all(|e| *e == 0.0) {
                // THE REDUCE: today's own instant, on these throats.
                let i = match thr {
                    Throttle::Tt4(x) => tr.try_instant_open(fl, nu[1], nu[0], x)?,
                    Throttle::Fuel(w) => plant.try_instant_fuel_open(fl, nu[1], nu[0], w)?.base,
                };
                let streams = mixed.then(|| crate::mixed_slam::arriving(tr, &i));
                let c = &i.close;
                return Ok((TwoCooledInstant {
                    nu, tt4: i.tt4, mdot: c.mdot_air, f: c.f, fuel: c.f * c.mdot_air, tt3: c.tt3, sp_thrust: i.sp_thrust,
                    alpha: c.fan.map_or(0.0, |x| x.alpha),
                    rate: [i.phi_hp_dot, i.phi_lp_dot / plant.rho()], pi: [c.pi_hpc, c.pi_lpc], n: [c.n_hp, c.n_lp],
                    phi: [c.phi_hp, c.phi_lp], choked: i.branch == Branch::Choked, rows, open, margin, passes, pipe: None,
                    off: crate::chart_forward::off_chart(core, c.gas(core), c),
                }, streams));
            }
            // The closure and the turbines each say what the vane passes.
            let mdot = c.mdot_air;
            assert!((t.hp.mdot / mdot - 1.0).abs() <= 1e-9, "rung-112: the closure and the vane pass different air");
            let (far, s5, e) = (burner * c.f, t.lp.end.s, &t.exit);
            assert!((s5.mdot - (1.0 + far)).abs() <= 1e-10 * s5.mdot && (s5.far - far).abs() <= 1e-12,
                    "rung-112: air or fuel lost on the way to the nozzle");
            let [w_h, w_l] = delivered(b, &t, &eps);
            let h3 = gas.h_c(c.tt3);
            let early: f64 = eps.iter().zip(&cool).filter(|(_, k)| k.0 != c.tt3).map(|(e, k)| e * (h3 - gas.h_c(k.0))).sum();
            let p_h = w_h - (h3 - gas.h_c(c.tt25) - early);
            let p_l = w_l - (gas.h_c(c.tt25) - gas.h_c(tt2));
            let turned = |p_l: f64| [mdot * p_h / (tr.p_ref_hp * nu[0]), mdot * p_l / (tr.p_ref_lp * nu[1]) / plant.rho()];
            let done = |p_l: f64, sp_thrust: f64, choked: bool| TwoCooledInstant {
                nu, tt4, mdot, f: c.f, fuel: far * mdot, tt3: c.tt3, sp_thrust, alpha: c.fan.map_or(0.0, |x| x.alpha), rate: turned(p_l),
                pi: [c.pi_hpc, c.pi_lpc], n: [c.n_hp, c.n_lp], phi: [c.phi_hp, c.phi_lp], choked, rows, open, margin, passes, pipe: None,
                off: crate::chart_forward::off_chart(core, gas, &c),
            };
            if mixed {
                // RUNG 117: no jet yet; the pipe reads the two streams.
                let x = c.fan.as_ref().expect("a mixed exhaust has a fan");
                let streams = Arriving { gas: gas.clone(), frozen_at: t.lp.end.frozen_at, s5: FlowState { mdot: s5.mdot * mdot, ..s5 },
                                         s13: FlowState { mdot: x.alpha * mdot, ..x.s13() } };
                return Ok((done(p_l - x.bypass_work(gas), f64::NAN, false), Some(streams)));
            }
            let sp_thrust = (1.0 + far) * (e.v9 + gas.r_t_at(s5.far) * e.t9 * (1.0 - fl.p0 / e.p9) / e.v9) - v0;
            // RUNG 114: the bypass stream's work and its jet. None of the cooling air passes through it.
            let (p_l, sp_thrust) = match (&c.fan, &b.fan) {
                (Some(x), Some(fh)) => (p_l - x.bypass_work(gas), sp_thrust + x.try_thrust(fh, fl.p0, v0, gas)?),
                _ => (p_l, sp_thrust),
            };
            return Ok((done(p_l, sp_thrust, e.p9 > fl.p0 + 1e-6), None));
        }
        Err(Abort("rung-112: the cooling that holds the turbines' metal at these shaft speeds did not settle.".to_string()))
    }

    /// March both shafts from a steady point — rung 40's RK4 (rung 43's on metered fuel), step for step. The exit-air valves
    /// are STATES (D37): read at the start of each step in that instant's own state, held through it.
    pub fn slam(&self, fl: &FlightCondition, throttle: impl Fn(f64) -> Throttle, start: &TwoCooledPoint, s_end: f64, ds: f64)
        -> TwoSlam {
        let mut points: Vec<(f64, TwoCooledInstant)> = Vec::new();
        let mut open = start.open.clone();
        let last = RefCell::new((start.shares(), None::<Warm>));
        let eval = |nu: [f64; 2], s: f64, open: &[bool]| -> Result<TwoCooledInstant, SlamStop<[f64; 2]>> {
            let (guess, mut warm) = last.borrow().clone();
            let i = self.instant(fl, nu, throttle(s), open, &guess, &mut warm).map_err(|why| SlamStop { s, nu, why })?;
            check_shares(&i.shares(), i.tt4).map_err(|why| SlamStop { s, nu, why })?;
            *last.borrow_mut() = (i.shares(), warm);
            Ok(i)
        };
        let (mut nu, mut s) = ([start.point.n_hp_map, start.point.n_fan_map], 0.0);
        let steps = (s_end / ds).round_ties_even() as i64;
        for k in 0..=steps {
            let mut step = || -> Result<(), SlamStop<[f64; 2]>> {
                let mut i = eval(nu, s, &open)?;
                // A row that takes no air has no use for its valve (as `try_point`): it stays as it is.
                let next: Vec<bool> = (0..open.len()).map(|r| match i.margin[r] {
                    Some(m) if i.rows[r].share > 0.0 => if open[r] { m <= VALVE_CLOSE } else { m < TAP_MARGIN },
                    _ => open[r],
                }).collect();
                if next != open {
                    open = next;
                    i = eval(nu, s, &open)?;
                }
                if let Some(why) = i.off { return Err(SlamStop { s, nu, why }) }
                let k1 = i.rate;
                points.push((s, i));
                if k == steps { return Ok(()) }
                let go = |k: [f64; 2], h: f64| [nu[0] + h * k[0], nu[1] + h * k[1]];
                let k2 = eval(go(k1, 0.5 * ds), s + 0.5 * ds, &open)?.rate;
                let k3 = eval(go(k2, 0.5 * ds), s + 0.5 * ds, &open)?.rate;
                let k4 = eval(go(k3, ds), s + ds, &open)?.rate;
                let on = [0, 1].map(|j| nu[j] + ds / 6.0 * (k1[j] + 2.0 * k2[j] + 2.0 * k3[j] + k4[j]));
                // Rung 40 floors both speeds; rung 43 does not.
                nu = if matches!(throttle(s), Throttle::Fuel(_)) { on } else { on.map(|x| 0.2f64.max(x)) };
                Ok(())
            };
            if let Err(stop) = step() { return TwoSlam { points, stop: Some(stop) } }
            s += ds;
        }
        TwoSlam { points, stop: None }
    }
}
