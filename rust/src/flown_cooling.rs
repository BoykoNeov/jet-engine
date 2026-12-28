//! RUNG 112, part 2 — THE COOLING AIR CHARGED, FLOWN: the one-shaft engine off design and in a slam.
//!
//! Anchor: `docs/plans/rung112-anchor-cooling-charged.md` § 3.5 (the off-design pins), decisions D15, D20, D35–D39.
//! Part 1 ([`crate::charged_cooling`]) is the design point; here that engine is hardware and the throttle moves.
//!
//! # The governing equations, per kg of compressor FACE air (`Σε` the turbine's air, `P = Π(1+w)`)
//!
//! ```text
//! throats   A4, A8 sized on the COOLED design (D38)
//! vane 1    ṁ·(1−Σε)(1+f) = A4·pt4·MFP*(Tt4)/√Tt4          the vane chokes on the BURNER gas alone
//! nozzle    ṁ·(1−Σε)(1+f)·P = A8·ρ9·V9                      every stream is back; choked or not, one relation
//! shaft     dν/ds ∝ η_m·(Δh_s·Σ R_j − (1−k)U²·Σ ε_bj) − [Δh_c − Σ_taps ε(h3 − h_tap)],   U = U_d·ν
//! ```
//!
//! *Why they hold.* Cooling air joins after the first vane's throat, so that throat sees only what the burner sends; it
//! has all rejoined by the nozzle. The blades are hardware, so their speed is the shaft's. The compressor's closure at a
//! speed is rung 34's own (`SpoolTransient`), on `A4/(1−Σε)`: written per kg of face air the two are one equation.
//!
//! # The order of the solve (anchor § 3.5 (e))
//!
//! Hold the shares → close the compressor → find the stage work the nozzle needs → read every row → new shares, until
//! they settle. The shares are wrapped AROUND the closure, never inside its root. A steady search's first trial starts
//! from zero and a slam's from the instant before; where they start moves a point by less than their own tolerance. The turbine is searched on `Δh_s` directly: at a known work the `η_t → e_t`
//! conversion is closed form, so the anchor's nested search on `pt5/pt4` is one search, with the same root.
//!
//! # Reduce — by dispatch
//!
//! A state no row needs air at is rung 34's (or 35's) own instant, returned untouched. A design that needs no air leaves
//! the throats untouched, so there a cold point is today's point bit for bit. The page's *Fly it* calls this through `sandbox_cooled_fly`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::afterburner::{try_score_total_or_static, AbMode, Afterburner, FlyAfterburner, FlyPoint, Throat, NU_DESIGN};
use crate::charged_cooling::{check_shares, kind, row_metal, shares_of, try_charged_design, try_charged_design_on, try_expand,
                             try_row_need, Charge, ChargedDesign, Expansion, RowReading, Taps, TAP_MARGIN};
use crate::components::{choked_mfp, ram_recovery, NozzleExit, Turbine};
use crate::cooled_afterburner::{too_small, way_out, Behind, Burnt, Edge, Fitted, Out, CLOSED};
use crate::engine::{build_turbojet, EngineResult, FlightCondition, Losses, Performance};
use crate::gas::{powp, Abort, FlowState, Gas};
use crate::hp_vane::{HpCapacity, HpVane};
use crate::map::ComponentMap;
use crate::matcher::Branch;
use crate::metal_temperature::MAX_PASSES;
use crate::spool::{CompState, Instant, SpoolTransient};
use crate::turbine_law::illinois_from;

/// D37: in a slam a valve that has opened closes again only above this margin (a chosen gap, unsourced).
pub const VALVE_CLOSE: f64 = 0.025;
/// How far `dν/ds` may sit from zero at a steady point. Shares settled to 1e−6 leave up to a few 1e−6 where the pass
/// count changes at the root; a jump across zero where a valve switches is about 1e−3 tall.
const BALANCED: f64 = 2e-5;

/// D20: what the cooling air does when the throttle moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shares {
    /// Every row takes what holds its metal at its limit, at every point (D15, the default).
    ReSet,
    /// The design's shares are held; the metal temperature is then a reading that can pass its limit.
    Fixed,
}

/// The throttle at an instant: the turbine-inlet temperature commanded, or the fuel flow (kg/s).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Throttle { Tt4(f64), Fuel(f64) }

/// How the exit-air valves are decided (D35, D37).
#[derive(Clone, Copy, Debug)]
enum Valves<'a> {
    /// No history: as if arriving from design, closed. Open where the tap, feeding, has under 2 % to spare.
    Steady,
    /// Held as given (a slam: the state between two steps).
    Held(&'a [bool]),
}

/// One quasi-steady state of the cooled engine.
#[derive(Clone, Debug)]
pub struct CooledInstant {
    /// Rung 34's instant. `f` is the BURNER's fuel-air ratio, `mdot_air` the FACE air: the fuel is [`fuel`](Self::fuel).
    pub inst: Instant,
    /// kg/s.
    pub fuel: f64,
    /// Vane 1, blade 1, vane 2, …: each row's share of the face air, its gas, its metal.
    pub rows: Vec<RowReading>,
    /// Per row: the tap is short of pressure and the row feeds from the compressor exit.
    pub open: Vec<bool>,
    /// Per row: the tap's spare pressure over the row's inlet; `None` where the row has no tap.
    pub margin: Vec<Option<f64>>,
    pub passes: usize,
    /// Work per kg in every rotor, J/kg.
    pub dh_stage: f64,
    /// `true`: no row needs air here — today's instant, untouched.
    pub uncooled: bool,
    /// Part 10: with an afterburner fitted, its two stations, and the throat over the dry one. `inst`'s thrust and nozzle
    /// readings are then station 7's, on both fuels.
    pub burnt: Option<Burnt>,
    pub throat: f64,
    s4: FlowState,
    exit: NozzleExit,
    /// The gas the state was worked out on, its mixtures still frozen (a `clone` of a [`Gas`] forgets them).
    gas: Rc<Gas>,
}

impl CooledInstant {
    pub fn total_share(&self) -> f64 { self.rows.iter().map(|r| r.share).sum() }
    /// The gas the state was worked out on, for any later property read of its stations.
    pub fn gas(&self) -> &Gas { &self.gas }
    /// How far the hottest row is past its limit, K (negative: every row inside it).
    pub fn over_limit(&self) -> f64 { self.rows.iter().map(|r| r.metal - r.limit).fold(f64::NEG_INFINITY, f64::max) }
}

/// A steady point with its station table: 0 2 3 4 5 (7) 9.
#[derive(Clone, Debug)]
pub struct CooledPoint {
    pub at: CooledInstant,
    pub stations: Vec<(&'static str, FlowState)>,
    pub performance: Performance,
}

impl CooledPoint {
    /// The point in the shipped engine's own shape.
    pub fn result(&self) -> EngineResult {
        let e = &self.at.exit;
        EngineResult { stations: self.stations.clone(), performance: self.performance, v0: self.at.inst.v0, v9: e.v9, m9: e.m9,
                       t9: e.t9, p9: e.p9 }
    }
}

/// One recorded instant of a slam.
#[derive(Clone, Debug)]
pub struct SlamPoint { pub s: f64, pub at: CooledInstant }

pub struct Slam {
    pub points: Vec<SlamPoint>,
    pub stop: Option<SlamStop<f64>>,
}

/// Why a march ended early, in the model's words, and the evaluation that failed: `nu` is the shaft speed (one shaft) or
/// the pair `[HP, LP]`.
#[derive(Clone, Debug)]
pub struct SlamStop<N> { pub s: f64, pub nu: N, pub why: Abort }

/// Where a point's fixed point starts from: a neighbour's shares and stage work. Only an optimisation — every converged
/// point is the same to the share tolerance from any start (a gate) — and one a point falls back from when it turns out
/// to need no air, so the reduce to today's engine stays exact.
#[derive(Clone, Debug)]
pub struct Start { pub shares: Vec<f64>, pub dh: f64 }

impl From<&CooledInstant> for Start {
    fn from(c: &CooledInstant) -> Self { Start { shares: c.rows.iter().map(|r| r.share).collect(), dh: c.dh_stage } }
}

/// The turbine at converged work, with the nozzle behind it.
struct Turbined { x: Expansion, dh: f64, out: Out }

/// The cooled one-shaft design as hardware: rung 34's spool on the cooled design's throats, plus the turbine's rows.
pub struct FlownCooling {
    pub st: SpoolTransient,
    pub charge: Charge,
    pub shares: Shares,
    /// The design on the gas it is flown on (what *Fly it* returns to at its design flight and throttle).
    pub design: ChargedDesign,
    /// Per row: the tap's share of the compressor's pressure RISE — held off design (NPSS's convention, anchor O15).
    tap: Vec<Option<f64>>,
    eps_d: Vec<f64>,
    u2_d: f64,
    hp: HpCapacity,
    /// Part 10: the afterburner fitted behind it.
    pub fit: Option<Fitted>,
}

/// What a design is, for this module: the page's knobs.
#[derive(Clone, Copy, Debug)]
pub struct Hardware { pub pi_c: f64, pub tt4: f64, pub losses: Losses, pub flight: FlightCondition, pub mdot: f64 }

impl FlownCooling {
    /// Size the engine on `gas`, the taps placed by the design's own gas `design_gas` (D36).
    pub fn try_new(
        design_gas: &Gas, gas: &Gas, hw: Hardware, map: ComponentMap, law: HpVane, charge: Charge, shares: Shares,
    ) -> Result<Self, Abort> {
        let Hardware { pi_c, tt4, losses, flight, mdot } = hw;
        let taps: Option<Taps> = try_charged_design(design_gas, pi_c, tt4, losses, &charge, &flight, mdot)?.taps();
        let design = try_charged_design_on(gas, pi_c, tt4, losses, &charge, &flight, mdot, taps.as_ref())?;
        let engine = build_turbojet(gas.clone(), pi_c, tt4, flight.p0, losses);
        let mut st = SpoolTransient::new(engine, flight, mdot, map);
        st.march_below_choke.set(true);
        let mm = &mut st.inner.inner;
        mm.standing.set(true);
        let eps_d: Vec<f64> = design.rows.iter().map(|r| r.share).collect();
        let (s4, s5) = (*design.station("4"), *design.station("5"));
        if eps_d.iter().any(|e| *e != 0.0) {
            // D38: the burner's gas through A4, the whole diluted gas through A8 (rung 110: at its actual exit if unchoked).
            let g = &design.gas;
            mm.a4 = s4.mdot * powp(s4.tt, 0.5) / (s4.pt * choked_mfp(g, s4.tt, s4.far));
            mm.a8 = if design.p9 <= flight.p0 + 1e-6 {
                s5.mdot / (design.p9 / (g.r_t_at(s5.far) * design.t9) * design.v9)
            } else {
                s5.mdot * powp(s5.tt, 0.5) / (mm.pi_n * s5.pt * choked_mfp(g, s5.tt, s5.far))
            };
            // The uncooled turbine no longer sits at its design expansion on these throats, so rung 105's shortcut
            // ("the law is the pin there") does not hold.
            mm.hp_shortcut.set(false);
        }
        let hp = HpCapacity::capture(&design.gas, s4.far, s4.tt, s5.pt / s4.pt, mm.eta_t, mm.a4, law);
        mm.hp_cap.set(hp);
        let (p2, p3) = (design.station("2").pt, design.station("3").pt);
        let tap = match (&taps, &design.compressor) {
            (Some(t), Some(c)) => t.at.iter().map(|k| k.map(|k| (c.pt[k] - p2) / (p3 - p2))).collect(),
            _ => vec![None; eps_d.len()],
        };
        let u2_d = design.blade_speed * design.blade_speed;
        Ok(FlownCooling { st, charge, shares, design, tap, eps_d, u2_d, hp, fit: None })
    }

    /// The same engine with an afterburner fitted, its duct and dry throat sized on the cooled design (anchor § 19.1).
    pub fn with_afterburner(mut self, ab: Afterburner) -> Self {
        self.fit = Some(if self.design.total_share > 0.0 {
            Fitted::capture(&self.design.gas, self.design.station("5"), self.st.inner.inner.a8, ab)
        } else {
            let FlyAfterburner { a6, a8_dry, .. } = FlyAfterburner::capture(&self.st, ab);      // rung 102's own
            Fitted { ab, a6, a8_dry, cold_passes: false }
        });
        self
    }

    fn cmap(&self, cmap: Option<&ComponentMap>) -> ComponentMap { *cmap.unwrap_or(&self.st.inner.comp_map) }

    /// Each row's cooling air: compressor-exit air, or its tap's while the valve is shut.
    fn coolants(&self, gas: &Gas, tt2: f64, pt2: f64, tt3: f64, pt3: f64, open: &[bool]) -> Vec<(f64, f64)> {
        self.tap.iter().zip(open).map(|(t, open)| match t {
            Some(share) if !open => {
                let p = pt2 + share * (pt3 - pt2);
                let along = (p / pt2).ln() / (pt3 / pt2).ln();
                let (a, b) = (gas.pr_c(tt2), gas.pr_c(tt3));
                (gas.t_from_pr_c(a * powp(b / a, along)), p)
            }
            _ => (tt3, pt3),
        }).collect()
    }

    /// The stage work at which what stands behind the turbine passes its gas, searched from `dh0`.
    #[allow(clippy::too_many_arguments)]
    fn try_turbine(
        &self, s4: FlowState, mdot: f64, eta_t: f64, eps: &[f64], cool: &[(f64, f64)], q: f64, p0: f64, dh0: f64, step: f64,
        behind: Option<&Behind>,
    ) -> Result<Turbined, Abort> {
        let mm = &self.st.inner.inner;
        let (gas, n) = (mm.gas(), self.charge.stages);
        let turbine = Turbine::new(eta_t, None);
        let edge = Edge::default();
        let at = |dh: f64| -> Result<(Expansion, Result<Out, Abort>), Abort> {
            let x = try_expand(gas, s4, mdot, &turbine, n, eps, cool, dh, q)?;
            let out = way_out(behind, mm.pi_n, mm.a8, &x.gas, &x.end.frozen_at, &x.end.s, p0, false);
            Ok((x, out))
        };
        let resid = |dh: f64| -> Result<f64, Abort> {
            match at(dh)? {
                (_, Ok(o)) => Ok(o.passes - o.arrives),
                // Expanded past the outside pressure: nothing gets out. With an afterburner, a refused trial (§ 19.1).
                (x, Err(e)) => Ok(edge.side(e)? * x.end.s.mdot),
            }
        };
        // Enthalpy is counted from 0 K, so 0.6 of the inlet's leaves even the ideal exit of a cold turbine on the tables.
        let whole = {
            let g = gas.clone();
            if g.is_equilibrium() { g.try_freeze_equilibrium(s4.far, s4.tt, s4.pt)?; }
            g.h_t(s4.tt, s4.far) / n as f64
        };
        let (lo, hi) = (1e-4 * whole, 0.6 * eta_t * whole);
        let dh = illinois_from(resid, dh0, step * dh0, lo, hi, 1e-13 * whole)
            .map_err(|e| if e.0.contains("does not bracket") {
                behind.map_or_else(|| Abort("rung-112: no turbine expansion lets the nozzle pass the engine's gas here.".into()),
                                   |b| edge.why(b)) } else { e })?;
        let (x, out) = at(dh)?;
        let out = match (out, behind) {
            (Ok(o), Some(b)) if !((o.passes - o.arrives).abs() <= CLOSED * o.arrives) => return Err(edge.why(b)),
            (Ok(o), _) => o,
            (Err(e), Some(b)) => return Err(if crate::afterburner::is_refusal(&e) { e } else { too_small(b) }),
            (Err(_), None) => return Err(Abort("rung-112: the gas behind the turbine cannot get out of the nozzle.".into())),
        };
        Ok(Turbined { x, dh, out })
    }

    /// Rung 34's (or 35's) compressor closure with the vane throat passing only the burner's share of the face air.
    #[allow(clippy::too_many_arguments)]
    fn try_close(
        &self, throttle: Throttle, tt2: f64, pt2: f64, cmap: &ComponentMap, n: f64, burner: f64, a4: f64,
    ) -> Result<CompState, Abort> {
        struct Unset<'a>(&'a Cell<Option<f64>>);
        impl Drop for Unset<'_> { fn drop(&mut self) { self.0.set(None) } }
        self.st.a4_held.set(Some(a4 / burner));
        let _unset = Unset(&self.st.a4_held);
        match throttle {
            Throttle::Tt4(t) => {
                let c = self.st.try_close_compressor_marched(t, tt2, pt2, cmap, n)?;
                Ok(CompState { tt4: t, ..c })
            }
            Throttle::Fuel(w) => self.st.try_close_compressor_fuel(tt2, pt2, cmap, n, w / burner),
        }
    }

    fn try_at(
        &self, fl: &FlightCondition, nu: f64, throttle: Throttle, cmap: &ComponentMap, valves: Valves, start: Option<&Start>,
        behind: Option<&Behind>,
    ) -> Result<CooledInstant, Abort> {
        let mm = &self.st.inner.inner;
        let gas = mm.gas();
        let (state0, v0) = mm.freestream_for(fl);
        let (tt2, pt2) = (state0.tt, mm.pi_d_max * ram_recovery(fl.m0) * state0.pt);
        let n = nu * powp(self.st.inner.tt2_d / tt2, 0.5);
        let q = (1.0 - self.charge.pre_swirl) * self.u2_d * nu * nu;
        let rows = self.eps_d.len();
        let mut open = match valves { Valves::Steady => vec![false; rows], Valves::Held(o) => o.to_vec() };
        let mut eps = match self.shares {
            Shares::Fixed => self.eps_d.clone(),
            Shares::ReSet => start.map_or_else(|| vec![0.0; rows], |s| s.shares.clone()),
        };
        let (mut a4, mut dh0) = (mm.a4, start.map_or(self.design.dh_stage, |s| s.dh));
        let mut near = start.is_some();
        let warm = eps.iter().any(|e| *e != 0.0) && self.shares == Shares::ReSet;
        let mut today_failed = None;

        // TODAY'S ENGINE first: where no row needs air this is the answer, untouched.
        if eps.iter().all(|e| *e == 0.0) {
            let today = match throttle {
                Throttle::Tt4(t) => match behind {
                    None => self.st.try_instant_marched(fl, nu, t, Some(cmap)),
                    Some(b) => b.fit.uncooled(&self.st).try_instant_below_choke(fl, nu, t, cmap, b.mode, b.a8).map(|p| p.eq),
                },
                Throttle::Fuel(w) => self.st.try_instant_fuel_marched(fl, nu, w, Some(cmap)),
            };
            match today {
                Ok(i) => {
                    let read = self.read_uncooled(i, fl, &open, matches!(valves, Valves::Steady), behind)?;
                    if self.shares == Shares::Fixed { return Ok(read.0) }
                    if read.1.iter().all(|w| *w == 0.0) { return Ok(read.0) }
                    dh0 = read.0.dh_stage;
                    eps = shares_of(&read.1, i.f).0;
                }
                Err(e) => today_failed = Some(e),
            }
        }

        for pass in 1..=MAX_PASSES {
            let total: f64 = eps.iter().sum();
            let burner = 1.0 - total;
            if !(burner > 0.05) { check_shares(&eps, self.design.station("4").tt)?; }
            // D39: the vane's law reads the whole turbine's expansion on the burner's gas, and the expansion hangs on the
            // flow the vane lets in. Below choke that loop overshoots by more than its own error (feeding the law its
            // last answer diverges there), so it is a secant search on the vane's effective area. On the pin: one pass.
            let mut before: Option<(f64, f64)> = None;
            let mut tries = 0;
            let (c, eta_t, nu_t, s4, cool, t) = loop {
                let c = self.try_close(throttle, tt2, pt2, cmap, n, burner, a4)?;
                let (f, tt4) = (c.f, c.tt4);
                let nu_t = nu * powp(self.st.inner.tt4_d / tt4, 0.5);
                let eta_t = cmap.eta_t_at(mm.eta_t, nu_t);
                let s4 = FlowState { tt: tt4, pt: c.pt4, mdot: c.mdot_air * burner * (1.0 + f), far: f };
                let cool = self.coolants(gas, tt2, pt2, c.tt3, c.pi_c * pt2, &open);
                let t = self.try_turbine(s4, c.mdot_air, eta_t, &eps, &cool, q, fl.p0, dh0, if near { 1e-3 } else { 1e-2 },
                                         behind)?;
                dh0 = t.dh;
                near = true;
                let off = self.hp.a4_at(c.gas(mm), t.x.end.s.pt / s4.pt, tt4, f, eta_t)? - a4;
                if off.abs() <= 1e-11 * a4 { break (c, eta_t, nu_t, s4, cool, t) }
                tries += 1;
                if tries > 60 {
                    return Err(Abort("rung-112: the turbine vane's flow law did not settle with its cooling.".into()));
                }
                let next = match before {
                    Some((a, o)) if o != off => a4 - off * (a4 - a) / (off - o),
                    _ => a4 + 0.5 * off,
                };
                before = Some((a4, off));
                a4 = next.clamp(0.8 * a4, 1.25 * a4);
            };
            let (f, tt4, pt3, s5) = (c.f, c.tt4, c.pi_c * pt2, t.x.end.s);
            let entering = |r: usize| if r % 2 == 0 { &t.x.stages[r / 2].inlet } else { &t.x.stages[r / 2].after_vane };
            let new = match self.shares {
                Shares::Fixed => eps.clone(),
                Shares::ReSet => {
                    let w = (0..rows).map(|r| try_row_need(r, entering(r).tt, cool[r].0, &self.charge.limit))
                        .collect::<Result<Vec<_>, _>>()?;
                    shares_of(&w, f).0
                }
            };
            let settled = eps.iter().zip(&new).all(|(a, b)| (a - b).abs() <= self.charge.tol && (*a == 0.0) == (*b == 0.0));
            if !settled {
                eps = new;
                continue;
            }
            let margin = self.margins(pt2, pt3, &t.x.p_in);
            if let Valves::Steady = valves {
                if let Some(r) = (0..rows).find(|r| !open[*r] && margin[*r].is_some_and(|m| m < TAP_MARGIN)) {
                    open[r] = true;
                    continue;
                }
            }
            check_shares(&eps, tt4)?;
            if total == 0.0 {
                if warm { return self.try_at(fl, nu, throttle, cmap, valves, None, behind) }
                if let Some(e) = today_failed { return Err(e) }
            }

            // THE SHAFT, per kg of face air: tapped air pays only for the work up to its tap.
            let h3 = gas.h_c(c.tt3);
            let mut work_c = h3 - gas.h_c(tt2);
            for (e, (tc, _)) in eps.iter().zip(&cool) {
                if *tc != c.tt3 { work_c -= e * (h3 - gas.h_c(*tc)) }
            }
            let sum_r: f64 = t.x.stages.iter().map(|s| s.after_vane.mdot).sum::<f64>() / c.mdot_air;
            let sum_b: f64 = eps.iter().skip(1).step_by(2).sum();
            let p_net = mm.eta_m * (t.dh * sum_r - q * sum_b) - work_c;

            let m5 = s5.mdot / c.mdot_air;
            assert!((m5 - (burner * (1.0 + f) + total)).abs() <= 1e-10 * m5, "rung-112: air lost on the way to the nozzle");
            // THE JET: station 5's gas, or station 7's with both fuels.
            let (e, burnt) = (t.out.exit, self.reading_mach(&t.x.gas, t.out.burnt, behind)?);
            let jet = burnt.map_or(s5, |b| b.s7);
            let m9 = jet.mdot / c.mdot_air;
            let push = m9 * t.x.gas.r_t_at(jet.far) * e.t9 * (1.0 - fl.p0 / e.p9) / e.v9;
            let sp_thrust = m9 * e.v9 - v0 + push;
            let pi_t = s5.pt / s4.pt;
            let inst = Instant {
                nu, tt4, branch: if e.p9 > fl.p0 + 1e-6 { Branch::Choked } else { Branch::Subsonic }, pi_c: c.pi_c,
                tau_c: c.tau_c, eta_c: c.eta_c, eta_t, m: c.m, n, flowcoef: c.phi, mdot_air: c.mdot_air, f, pi_t,
                tau_t: s5.tt / tt4, tt3: c.tt3, tt5: s5.tt, nu_t, p_net_spec: p_net,
                phi: c.mdot_air * p_net / (self.st.p_ref * nu), sp_thrust, thrust: c.mdot_air * sp_thrust, m9: e.m9,
                pt9_over_p0: mm.pi_n * jet.pt / fl.p0, tt2, pt2, v0,
            };
            let readings = (0..rows).map(|r| self.reading(r, entering(r), cool[r], eps[r], c.mdot_air, open[r])).collect();
            return Ok(CooledInstant { inst, fuel: s4.mdot * f / (1.0 + f), rows: readings, open, margin, passes: pass,
                                      dh_stage: t.dh, uncooled: false, burnt, throat: throat(behind), s4,
                                      exit: e, gas: Rc::new(t.x.gas) });
        }
        Err(Abort("rung-112: the cooling that holds the turbine's metal did not settle at this point.".into()))
    }

    fn reading(&self, r: usize, g: &FlowState, cool: (f64, f64), share: f64, mdot: f64, open: bool) -> RowReading {
        RowReading { stage: r / 2 + 1, row: kind(r), gas_tt: g.tt, coolant_tt: cool.0, coolant_pt: cool.1,
                     tap: self.design_tap(r).filter(|_| !open), share,
                     metal: row_metal(r, g.tt, cool.0, share * mdot / g.mdot, self.charge.limit.factor),
                     limit: self.charge.limit.of(kind(r)) }
    }

    /// The compressor stage (1-based) row `r` is tapped from.
    fn design_tap(&self, r: usize) -> Option<usize> {
        let share = self.tap[r]?;
        let c = self.design.compressor.as_ref()?;
        let (p2, p3) = (self.design.station("2").pt, self.design.station("3").pt);
        c.pt.iter().position(|p| ((p - p2) / (p3 - p2) - share).abs() < 1e-12).map(|k| k + 1)
    }

    fn margins(&self, pt2: f64, pt3: f64, p_in: &[f64]) -> Vec<Option<f64>> {
        self.tap.iter().enumerate()
            .map(|(r, t)| t.map(|share| (pt2 + share * (pt3 - pt2)) / p_in[r / 2] - 1.0)).collect()
    }

    /// Today's instant with its turbine's rows read, and what each would need: `(reading, needs)`.
    fn read_uncooled(
        &self, i: Instant, fl: &FlightCondition, open: &[bool], steady: bool, behind: Option<&Behind>,
    ) -> Result<(CooledInstant, Vec<f64>), Abort> {
        let mm = &self.st.inner.inner;
        let (gas, n, rows) = (mm.gas(), self.charge.stages, open.len());
        let pt3 = i.pi_c * i.pt2;
        let s4 = FlowState { tt: i.tt4, pt: mm.pi_b * pt3, mdot: i.mdot_air * (1.0 + i.f), far: i.f };
        let w = mm.try_working_gas(i.f, i.tt4, s4.pt)?;
        let g = w.as_ref().unwrap_or(gas);
        let dh = (g.h_t(i.tt4, i.f) - g.h_t(i.tt5, i.f)) / n as f64;
        let zero = vec![0.0; rows];
        let mut open = open.to_vec();
        let mut cool = self.coolants(gas, i.tt2, i.pt2, i.tt3, pt3, &open);
        let x = try_expand(gas, s4, i.mdot_air, &Turbine::new(i.eta_t, None), n, &zero, &cool, dh, 0.0)?;
        let margin = self.margins(i.pt2, pt3, &x.p_in);
        if steady {
            for r in 0..rows { open[r] |= margin[r].is_some_and(|m| m < TAP_MARGIN) }
            cool = self.coolants(gas, i.tt2, i.pt2, i.tt3, pt3, &open);
        }
        let entering = |r: usize| if r % 2 == 0 { &x.stages[r / 2].inlet } else { &x.stages[r / 2].after_vane };
        let needs = (0..rows).map(|r| try_row_need(r, entering(r).tt, cool[r].0, &self.charge.limit))
            .collect::<Result<Vec<_>, _>>();
        // Only a re-set engine asks: an uncooled FIXED one just reads its metal.
        let needs = if self.shares == Shares::Fixed { needs.unwrap_or(zero) } else { needs? };
        let s5 = FlowState { tt: i.tt5, pt: i.pi_t * s4.pt, ..s4 };
        let out = way_out(behind, mm.pi_n, mm.a8, g, &s4, &s5, fl.p0, true)?;
        let burnt = self.reading_mach(g, out.burnt, behind)?;
        let readings = (0..rows).map(|r| self.reading(r, entering(r), cool[r], 0.0, i.mdot_air, open[r])).collect();
        Ok((CooledInstant { fuel: i.f * i.mdot_air, inst: i, rows: readings, open, margin, passes: 0, dh_stage: dh,
                            uncooled: true, burnt, throat: throat(behind), s4, exit: out.exit, gas: Rc::new(w.unwrap_or_else(|| gas.clone())) }, needs))
    }

    /// Unlit, the duct's Mach number is only a reading: worked out once, here.
    fn reading_mach(&self, gas: &Gas, burnt: Option<Burnt>, behind: Option<&Behind>) -> Result<Option<Burnt>, Abort> {
        let (Some(mut b), Some(at)) = (burnt, behind) else { return Ok(burnt) };
        if b.detail.mode == AbMode::Unlit {
            let m = at.fit.unlit_mach(gas, &b.s5)?;
            (b.detail.m6, b.detail.m7) = (m, m);
        }
        Ok(Some(b))
    }

    /// The state at a shaft speed, the valves decided as at a steady point.
    pub fn try_instant(
        &self, fl: &FlightCondition, nu: f64, throttle: Throttle, cmap: Option<&ComponentMap>,
    ) -> Result<CooledInstant, Abort> {
        self.try_at(fl, nu, throttle, &self.cmap(cmap), Valves::Steady, None, None)
    }

    /// [`try_instant`](Self::try_instant) with the fixed point started from given shares — the start-independence gate's.
    pub fn try_instant_from(
        &self, fl: &FlightCondition, nu: f64, throttle: Throttle, cmap: Option<&ComponentMap>, start: &Start,
    ) -> Result<CooledInstant, Abort> {
        self.try_at(fl, nu, throttle, &self.cmap(cmap), Valves::Steady, Some(start), None)
    }

    /// The shaft speed where the power balances. Rung 33's two balances: the stable one is the higher, and it is met
    /// first walking DOWN from a speed that decelerates, or UP from one that accelerates.
    pub fn try_equilibrium(
        &self, fl: &FlightCondition, tt4: f64, cmap: Option<&ComponentMap>,
    ) -> Result<CooledInstant, Abort> {
        self.try_balance(fl, tt4, &self.cmap(cmap), None, None)
    }

    /// Part 10: the point with the afterburner set to `mode` and `throat`, and the DRY engine beside it (fitted, unlit, its
    /// throat at the dry size), which a lit solve starts from and a refusal is named at.
    pub fn try_fitted(
        &self, fl: &FlightCondition, tt4: f64, cmap: Option<&ComponentMap>, mode: AbMode, throat: Throat,
    ) -> Result<(CooledInstant, CooledInstant), Abort> {
        let (map, fit) = (self.cmap(cmap), self.fit.as_ref().expect("an afterburner is fitted"));
        let dry = self.try_balance(fl, tt4, &map, Some(&fit.dry()), None)?;
        let point = match (mode, throat) {
            (AbMode::Unlit, Throat::Match) => dry.clone(),
            (AbMode::Unlit, Throat::Held(s)) if s == 1.0 => dry.clone(),
            (AbMode::Lit, Throat::Match) if dry.uncooled => {
                let (i, b) = (&dry.inst, dry.burnt.expect("fitted"));
                let at = FlyPoint { eq: *i, detail: b.detail, s5: b.s5, s7: b.s7, a8: fit.a8_dry, s: 1.0 };
                let p = fit.uncooled(&self.st).try_lit_matched(fl, tt4, &map, &at)?;
                let behind = Behind { fit: *fit, mode, a8: p.a8 };
                self.read_uncooled(p.eq, fl, &vec![false; self.eps_d.len()], true, Some(&behind))?.0
            }
            (AbMode::Lit, Throat::Match) => self.relight(&dry, fl)?,
            (_, Throat::Held(s)) => self.try_balance(fl, tt4, &map, Some(&fit.at(mode, s)), Some(&dry))
                .map_err(|e| match mode {
                    AbMode::Lit if e.0.starts_with(NO_SPEED) || e.0.contains("subsonic turbine does not bracket") => Abort(format!(
                        "rung-112: with the nozzle at {s:.2} times its dry size and the afterburner lit, no shaft speed balances: the hot \
                         gas backs up into the turbine, which then cannot keep the compressor turning. Open the nozzle further, or raise \
                         the throttle.")),
                    _ => fit.name(e, &dry.gas, &dry.burnt.expect("fitted")),
                })?,
        };
        Ok((point, dry))
    }

    /// *Match*: the dry point's own turbine exit, lit, through the throat that needs. Nothing ahead of the duct can move.
    fn relight(&self, dry: &CooledInstant, fl: &FlightCondition) -> Result<CooledInstant, Abort> {
        let (mm, fit) = (&self.st.inner.inner, self.fit.as_ref().expect("fitted"));
        let (b, o) = fit.matched(mm.pi_n, &dry.gas, &dry.burnt.expect("fitted"), fl.p0)?;
        let (e, s7, i) = (o.exit, o.burnt.expect("lit").s7, &dry.inst);
        let m9 = s7.mdot / i.mdot_air;
        let push = m9 * dry.gas.r_t_at(s7.far) * e.t9 * (1.0 - fl.p0 / e.p9) / e.v9;
        let sp_thrust = m9 * e.v9 - i.v0 + push;
        let inst = Instant { branch: if e.p9 > fl.p0 + 1e-6 { Branch::Choked } else { Branch::Subsonic }, sp_thrust,
                             thrust: i.mdot_air * sp_thrust, m9: e.m9, pt9_over_p0: mm.pi_n * s7.pt / fl.p0, ..*i };
        Ok(CooledInstant { inst, burnt: o.burnt, throat: throat(Some(&b)), exit: e, ..dry.clone() })
    }

    /// The engine that takes no cooling air, at its own balance: rung 34's, or rung 102's with the afterburner fitted.
    fn try_today(&self, fl: &FlightCondition, tt4: f64, map: &ComponentMap, behind: Option<&Behind>, nu: f64) -> Result<Instant, Abort> {
        match behind {
            None => self.st.try_equilibrium(fl, tt4, Some(map)),
            Some(b) => b.fit.uncooled(&self.st).try_equilibrium_from(fl, tt4, map, b.mode, b.a8, Some(nu)).map(|p| p.eq),
        }
    }

    /// `near`: a point of the same engine to start from. The answer does not hang on it, but the uncooled engine then need not
    /// be solved first.
    fn try_balance(
        &self, fl: &FlightCondition, tt4: f64, map: &ComponentMap, behind: Option<&Behind>, near: Option<&CooledInstant>,
    ) -> Result<CooledInstant, Abort> {
        let map = *map;
        let cold = |i: &Instant| -> Result<Option<CooledInstant>, Abort> {
            let (read, needs) = self.read_uncooled(*i, fl, &vec![false; self.eps_d.len()], true, behind)?;
            Ok(match self.shares {
                Shares::Fixed => self.eps_d.iter().all(|e| *e == 0.0),
                Shares::ReSet => needs.iter().all(|w| *w == 0.0),
            }.then_some(read))
        };
        let hint = near.map_or(NU_DESIGN, |n| n.inst.nu);
        let near = near.filter(|n| !n.uncooled);
        let start = match near {
            Some(n) => n.inst.nu,
            None => {
                let today = self.try_today(fl, tt4, &map, behind, hint);
                if let Ok(i) = &today {
                    if let Ok(Some(read)) = cold(i) { return Ok(read) }
                }
                today.map_or(1.0, |i| i.nu)
            }
        };
        // Each trial starts from the last one's shares; the first starts from zero (or from `near`), so the point depends on
        // nothing before.
        let last: RefCell<Option<Start>> = RefCell::new(near.map(Start::from));
        let at = |nu: f64| -> Result<CooledInstant, Abort> {
            let from = last.borrow().clone();
            let c = self.try_at(fl, nu, Throttle::Tt4(tt4), &map, Valves::Steady, from.as_ref(), behind)?;
            *last.borrow_mut() = Some(Start::from(&c));
            Ok(c)
        };
        let phi = |nu: f64| at(nu).map(|c| c.inst.phi);
        let nu = self.balance(phi, start)?;
        let c = at(nu)?;
        if near.is_some() && c.uncooled {
            // Started from a point that took air, ended on one that takes none: the uncooled engine's own balance.
            if let Ok(Some(read)) = self.try_today(fl, tt4, &map, behind, hint).and_then(|i| cold(&i)) { return Ok(read) }
        }
        if c.inst.phi.abs() > BALANCED {
            // Either the search stopped short of a balance, or the shaft's pull JUMPS past zero. Close in on it and see.
            let left_over = Abort(format!("rung-112: the cooled engine's shaft does not balance at {tt4:.2} K (left over \
                                           {:.1e}).", c.inst.phi));
            let around = |w: f64| Some((at(nu * (1.0 - w)).ok()?, at(nu * (1.0 + w)).ok()?));
            let Some((mut slow, mut fast)) = [1e-5, 1e-4, 1e-3, 1e-2].iter().filter_map(|w| around(*w))
                .find(|(x, y)| x.inst.phi > 0.0 && y.inst.phi < 0.0) else { return Err(left_over) };
            while fast.inst.nu - slow.inst.nu > 1e-11 {
                let mid = at(0.5 * (slow.inst.nu + fast.inst.nu))?;
                if mid.inst.phi.abs() <= 1e-9 { return Ok(mid) }
                if mid.inst.phi > 0.0 { slow = mid } else { fast = mid }
            }
            if slow.inst.phi.min(-fast.inst.phi) <= BALANCED { return Ok(if slow.inst.phi < -fast.inst.phi { slow } else { fast }) }
            return Err(if slow.open == fast.open { left_over } else {
                Abort(format!("rung-112: at {tt4:.2} K the exit-air valve sits at its switch point: with the tap feeding the \
                               engine settles where the tap is short of pressure, and with exit air it settles where the tap \
                               has enough - no steady state exists here."))
            });
        }
        Ok(c)
    }

    fn balance(&self, phi: impl Fn(f64) -> Result<f64, Abort>, nu0: f64) -> Result<f64, Abort> {
        const TOP: f64 = 1.6;
        const BOTTOM: f64 = 0.2;
        // The first speed the engine can be worked out at, near the start.
        let mut from = None;
        let mut why = None;
        for step in 0..=60 {
            let nu = nu0 + 0.01 - 0.02 * step as f64;
            if nu < BOTTOM { break }
            match phi(nu) {
                Ok(v) => { from = Some((nu, v)); break }
                Err(e) => { why.get_or_insert(e); }
            }
        }
        let Some((mut a, mut fa)) = from else { return Err(why.expect("a failed trial")) };
        if fa == 0.0 { return Ok(a) }
        // Which way the shaft goes tells which way to look. Where that way ends without a balance and the shaft was
        // slowing, the start may lie below BOTH balances: look the other way before giving up.
        let start = (a, fa);
        let mut dir = if fa > 0.0 { 1.0 } else { -1.0 };
        let mut turned = fa > 0.0;
        let mut first = None;
        // Small steps near the start: on a weak engine the two balances sit a few percent apart.
        let (mut step, mut taken) = (0.005, 0);
        loop {
            let b = a + dir * step;
            let ended = if !(BOTTOM..=TOP).contains(&b) {
                Some(Abort(format!("{NO_SPEED} from {BOTTOM} to {TOP} of design balances the cooled engine.")))
            } else {
                match phi(b) {
                    Ok(fb) if fa * fb <= 0.0 && dir * fa > 0.0 => return illinois(&phi, a, fa, b, fb),
                    Ok(fb) => {
                        (a, fa) = (b, fb);
                        taken += 1;
                        if taken >= 6 { step = f64::min(1.5 * step, 0.04) }
                        None
                    }
                    // The edge of what can be worked out: close in on it, then say why it is one.
                    Err(e) => { step *= 0.5; (step < 1e-9).then_some(e) }
                }
            };
            if let Some(e) = ended {
                let e = first.take().unwrap_or(e);
                if turned { return Err(e) }
                (first, turned) = (Some(e), true);
                ((a, fa), dir, step, taken) = (start, 1.0, 0.005, 0);
            }
        }
    }

    /// A steady point with its station table, scored on the fuel over all the face air.
    pub fn try_point(&self, fl: &FlightCondition, tt4: f64, cmap: Option<&ComponentMap>) -> Result<CooledPoint, Abort> {
        self.try_table(fl, self.try_equilibrium(fl, tt4, cmap)?)
    }

    /// The station table of a steady instant already solved.
    pub fn try_table(&self, fl: &FlightCondition, at: CooledInstant) -> Result<CooledPoint, Abort> {
        let mm = &self.st.inner.inner;
        let (s0, v0) = mm.freestream_for(fl);
        let (i, e) = (&at.inst, &at.exit);
        let mdot = i.mdot_air;
        let s0 = FlowState { mdot, ..s0 };
        let s2 = FlowState { pt: i.pt2, ..s0 };
        let tapped: f64 = at.rows.iter().filter(|r| r.coolant_tt != i.tt3).map(|r| r.share).sum();
        let s3 = FlowState { tt: i.tt3, pt: i.pi_c * i.pt2, mdot: mdot * (1.0 - tapped), far: 0.0 };
        let s5 = at.burnt.map_or(FlowState { tt: i.tt5, pt: i.pi_t * at.s4.pt, mdot: e.state.mdot, far: e.state.far }, |b| b.s5);
        let mut stations = vec![("0", s0), ("2", s2), ("3", s3), ("4", at.s4), ("5", s5)];
        if let Some(b) = &at.burnt { stations.push(("7", b.s7)) }
        stations.push(("9", e.state));
        let g = &at.gas;
        let performance = try_score_total_or_static(g, &stations, e.state.far, v0, e.t9, e.v9, e.p9, fl.p0, g.hpr())?;
        Ok(CooledPoint { at, stations, performance })
    }

    /// RK4 march of the shaft from `nu0` under `throttle(s)` (rung 34's own stepper). The exit-air valves are STATES:
    /// read at the start of each step in that instant's own state, held through it.
    pub fn slam(
        &self, fl: &FlightCondition, throttle: impl Fn(f64) -> Throttle, nu0: f64, open0: &[bool], s_end: f64, ds: f64,
        cmap: Option<&ComponentMap>,
    ) -> Slam {
        let map = self.cmap(cmap);
        let (points, stop) = (RefCell::new(Vec::new()), RefCell::new(None));
        let mut open = open0.to_vec();
        let mut call = 0usize;
        let mut last: Option<Start> = None;
        let step = |nu: f64, s: f64| -> Result<Instant, Abort> {
            let opening = call % 4 == 0;
            call += 1;
            let mut c = self.try_at(fl, nu, throttle(s), &map, Valves::Held(&open), last.as_ref(), None)?;
            if opening {
                let next: Vec<bool> = (0..open.len()).map(|r| match c.margin[r] {
                    Some(m) if open[r] => m <= VALVE_CLOSE,
                    Some(m) => m < TAP_MARGIN,
                    None => false,
                }).collect();
                if next != open {
                    open = next;
                    c = self.try_at(fl, nu, throttle(s), &map, Valves::Held(&open), last.as_ref(), None)?;
                }
                points.borrow_mut().push(SlamPoint { s, at: c.clone() });
            }
            last = Some(Start::from(&c));
            Ok(c.inst)
        };
        let mut step = step;
        self.st.march(nu0, s_end, ds, |nu, s| step(nu, s).inspect_err(|e| *stop.borrow_mut() = Some(SlamStop { s, nu, why: e.clone() })));
        Slam { points: points.into_inner(), stop: stop.into_inner() }
    }
}

fn throat(b: Option<&Behind>) -> f64 { b.map_or(1.0, |b| b.a8 / b.fit.a8_dry) }

const NO_SPEED: &str = "rung-112: no shaft speed";

/// The search on a known bracket. An unworkable speed inside it ends the search with that speed's own words.
fn illinois(phi: impl Fn(f64) -> Result<f64, Abort>, a: f64, fa: f64, b: f64, fb: f64) -> Result<f64, Abort> {
    crate::turbine_law::illinois_known(phi, a, fa, b, fb, SpoolTransient::N_TOL)
}
