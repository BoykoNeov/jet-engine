//! RUNG 112 — THE COOLING AIR CHARGED (part 2: the ONE-SHAFT engine FLOWN and SLAMMED).
//!
//! Anchor: `docs/plans/rung112-anchor-cooling-charged.md` — § 3.5 the off-design pins, § 9 what was built and measured.
//! Part 1 ([`crate::charged_cooling`]) sizes the engine; here that hardware is frozen and flown on rung 34's spool.
//!
//! # The governing equations (anchor § 3.5), per kg of compressor FACE air
//!
//! ```text
//! face air    ṁ = A4·pt4·MFP*(Tt4,f)/√Tt4 / [(1 − Σε)(1 + f)]        the vane choke fixes the BURNER's gas
//! nozzle      ṁ·(1 + f_n) = A8·ρ9·V9,   f_n = (1 − Σε)·f              choked or not: one residual, on the stage work Δh
//! shaft       Φ ∝ η_m·[Δh·Σ R_j − (1−k)·U²·Σ ε_bj] − W_c,   U = U_d·ν    the blades are hardware: U follows the SHAFT
//! compressor  W_c = h3 − h2 − Σ_taps ε·(h3 − h_tap)
//! ```
//!
//! *Why they hold.* Cooling air joins after the first vane's throat, so that throat passes only what was burnt, and the
//! nozzle passes everything. The turbine takes whatever work leaves the gas just able to get out through the nozzle.
//!
//! **One nest fewer than the anchor planned.** § 3.5 (b) kept the overall ratio `pt5/pt4` as the search variable, with
//! the stage work an inner root. Searching the stage work itself makes the whole march explicit: same root, one loop.
//!
//! # Reduce — by DISPATCH
//!
//! A point where no row needs air IS [`SpoolTransient`]'s own (bit for bit), on the throats this design sized; a design
//! that needs no air keeps the throats rung 34 captured, bit for bit. Nothing on the page calls this module yet.

use std::cell::Cell;

use crate::charged_cooling::{check_shares, kind, row_metal, settled, tap_air, try_charged_design, try_charged_design_placed,
                             try_expand, try_row_need, shares_of, Charge, ChargedDesign, Expansion, Path, Placement, StageGas,
                             Stream, TAP_MARGIN, TOO_DEEP};
use crate::components::{choked_mfp, ram_recovery, Nozzle, NozzleExit, Turbine};
use crate::engine::{build_turbojet, FlightCondition, Losses};
use crate::gas::{powp, Abort, FlowState, Gas};
use crate::hp_vane::HpVane;
use crate::map::ComponentMap;
use crate::matcher::Branch;
use crate::metal_temperature::{Row, MAX_PASSES};
use crate::spool::{CompState, Instant, SpoolTransient};
use crate::turbine_law::{illinois_from, illinois_known};

/// D37: in a slam an exit-air valve closes again only when its tap's margin is back over this.
pub const VALVE_CLOSES: f64 = 0.025;
/// The steady speed search's tolerance on `ν`. Below it lies the shares' own tolerance, not the engine.
const NU_TOL: f64 = 1e-9;
/// The top of rung 34's speed search.
const NU_MAX: f64 = 1.6;

/// D20: what the cooling air does off design.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Air {
    /// Every row's air re-set at every point and instant, to hold its metal at the limit (D15; the default).
    ReSet,
    /// Every row's share frozen at the design's; the metal is a reading and can pass its limit.
    Fixed,
}

/// What the pilot sets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Throttle {
    /// The turbine-inlet temperature, K.
    Temperature(f64),
    /// The fuel flow, kg/s (rung 35): the temperature floats.
    Fuel(f64),
}

/// The words of D37's refusal: neither valve position gives a steady balance.
pub const AT_SWITCH: &str = "rung-112: the valve sits at its switch point";

/// One row of airfoils at a flown point.
#[derive(Clone, Copy, Debug)]
pub struct FlownRow {
    pub stage: usize,
    pub row: Row,
    pub gas_tt: f64,
    pub coolant_tt: f64,
    /// Share of the face air.
    pub share: f64,
    pub metal: f64,
    pub limit: f64,
    /// The tap's spare pressure over the row's inlet, read in this state whether or not it is feeding (`None`: no tap).
    pub margin: Option<f64>,
    /// A tapped vane on compressor-exit air (D35).
    pub on_exit_air: bool,
}

/// Does a slam's valve move here (D37)? It opens when its tap's margin falls below 2 % and closes only above 2.5 %.
pub(crate) fn valve_moves(r: &FlownRow, open: bool) -> bool {
    r.share > 0.0 && match r.margin {
        Some(m) if open => m > VALVE_CLOSES,
        Some(m) => m < TAP_MARGIN,
        None => false,
    }
}

/// One quasi-steady state of the cooled engine.
#[derive(Clone, Debug)]
pub struct Flown {
    /// Rung 34's instant. Its `f` is all the fuel over all the FACE air, so `f·mdot_air` is the fuel flow.
    pub inst: Instant,
    /// The burner's own fuel-air ratio.
    pub burner_far: f64,
    pub rows: Vec<FlownRow>,
    pub total_share: f64,
    pub stages: Vec<StageGas>,
    pub path: Path,
    pub passes: usize,
    /// Work per kg in every rotor, J/kg; the spin-up, J per kg of face air.
    pub dh_stage: f64,
    pub spin_up: f64,
}

impl Flown {
    /// The row furthest over (or least under) its metal limit: `(row, metal − limit)`.
    pub fn hottest(&self) -> (&FlownRow, f64) {
        let r = self.rows.iter().max_by(|a, b| (a.metal - a.limit).total_cmp(&(b.metal - b.limit))).expect("a turbine has rows");
        (r, r.metal - r.limit)
    }
    /// Which tapped vanes are on compressor-exit air, by row.
    pub fn valves(&self) -> Vec<bool> { self.rows.iter().map(|r| r.on_exit_air).collect() }
    pub fn shares(&self) -> Vec<f64> { self.rows.iter().map(|r| r.share).collect() }
    pub fn fuel_flow(&self) -> f64 { self.inst.f * self.inst.mdot_air }
    pub fn tsfc(&self) -> f64 { self.inst.f / self.inst.sp_thrust }
}

/// The turbine and nozzle solved at one closure.
struct Turned { x: Expansion, exit: NozzleExit, dh: f64, q: f64, far: f64,
                /// The gas constant of the mixture that reaches the nozzle.
                r: f64 }

/// One recorded instant of a slam.
#[derive(Clone, Debug)]
pub struct SlamPoint { pub s: f64, pub nu: f64, pub at: Flown }

/// A slam: its instants, and where and why it stopped early.
pub struct Slam { pub points: Vec<SlamPoint>, pub stop: Option<(f64, f64, Abort)> }

/// The cooled design's hardware, flown.
pub struct ChargedEngine {
    /// Rung 34's spool on the COOLED design's throats (D38).
    pub st: SpoolTransient,
    pub design: ChargedDesign,
    pub charge: Charge,
    pub air: Air,
    /// Per row, its tap's share of the compressor's pressure rise.
    rise: Vec<Option<f64>>,
    eps_d: Vec<f64>,
    turned: Cell<u64>,
}

struct Split<'a>(&'a SpoolTransient);
impl<'a> Split<'a> {
    fn set(st: &'a SpoolTransient, burner_air: f64) -> Self { st.burner_air.set(burner_air); Split(st) }
}
impl Drop for Split<'_> { fn drop(&mut self) { self.0.burner_air.set(1.0) } }

impl ChargedEngine {
    /// Size the engine on `gas`, its taps placed on the design's OWN gas (D36), and capture its hardware. The nozzle is
    /// rung 30's convergent one: `losses` must say so, as rung 31 asserts.
    #[allow(clippy::too_many_arguments)]
    pub fn try_new(
        own: &Gas, gas: &Gas, pi_c: f64, tt4: f64, losses: Losses, charge: &Charge, air: Air, fl: &FlightCondition, mdot: f64,
        map: ComponentMap,
    ) -> Result<Self, Abort> {
        let place = Placement::of(&try_charged_design(own, pi_c, tt4, losses, charge, fl, mdot)?);
        let design = try_charged_design_placed(gas, pi_c, tt4, losses, charge, fl, mdot, &place)?;
        let mut st = SpoolTransient::new(build_turbojet(gas.clone(), pi_c, tt4, fl.p0, losses), *fl, mdot, map);
        st.inner.inner.standing.set(true);
        st.march_below_choke.set(true);
        if design.path != Path::Uncooled {
            // D38: `A4` passes the burner's gas, `A8` everything — each at the condition the cooled design meets it.
            let (g, s4, s5) = (&design.gas, design.station("4"), design.station("5"));
            let m = &mut st.inner.inner;
            m.a4 = s4.mdot * powp(s4.tt, 0.5) / (s4.pt * choked_mfp(g, s4.tt, s4.far));
            m.a8 = if design.p9 <= fl.p0 + 1e-6 {
                s5.mdot / (design.p9 / (g.r_t_at(s5.far) * design.t9) * design.v9)
            } else {
                s5.mdot * powp(s5.tt, 0.5) / (m.pi_n * s5.pt * choked_mfp(g, s5.tt, s5.far))
            };
        }
        let eps_d = design.rows.iter().map(|r| r.share).collect();
        Ok(ChargedEngine { st, design, charge: *charge, air, rise: place.rise, eps_d, turned: Cell::new(0) })
    }

    /// How many share passes this engine has run (the cost's unit).
    pub fn passes_run(&self) -> u64 { self.turned.get() }

    /// The compressor face at this flight: `Tt2`, `pt2`, `V0`.
    fn face(&self, fl: &FlightCondition) -> (f64, f64, f64) {
        let m = &self.st.inner.inner;
        let (s0, v0) = m.freestream_for(fl);
        (s0.tt, m.pi_d_max * ram_recovery(fl.m0) * s0.pt, v0)
    }

    /// Rung 34's (or 35's) closure at a given split of the air: only the burner's part passes the vane.
    #[allow(clippy::too_many_arguments)]
    fn close(&self, thr: Throttle, tt2: f64, pt2: f64, cmap: &ComponentMap, n: f64, burner_air: f64, marched: bool)
        -> Result<CompState, Abort> {
        let _split = Split::set(&self.st, burner_air);
        match thr {
            Throttle::Temperature(t) if marched => self.st.try_close_compressor_marched(t, tt2, pt2, cmap, n),
            Throttle::Temperature(t) => self.st.try_close_compressor(t, tt2, pt2, cmap, n),
            Throttle::Fuel(w) => self.st.try_close_compressor_fuel(tt2, pt2, cmap, n, w / burner_air),
        }
    }

    /// The stage work at which the nozzle passes exactly the gas that reaches it. The residual falls through its root:
    /// more work leaves less pressure, and where the gas cannot get out at all the nozzle passes nothing.
    #[allow(clippy::too_many_arguments)]
    fn turn(&self, fl: &FlightCondition, nu: f64, c: &CompState, tt4: f64, eta_t: f64, eps: &[f64], cool: &[(f64, f64)],
            start: (f64, f64)) -> Result<Turned, Abort> {
        self.turned.set(self.turned.get() + 1);
        let m = &self.st.inner.inner;
        let total: f64 = eps.iter().sum();
        let far = (1.0 - total) * c.f;
        let gas_out = c.mdot_air * (1.0 + far);
        let s4 = FlowState { tt: tt4, pt: c.pt4, mdot: c.mdot_air * (1.0 - total) * (1.0 + c.f), far: c.f };
        let turbine = Turbine::new(eta_t, None);
        let u = self.design.blade_speed * nu;
        let q = (1.0 - self.charge.pre_swirl) * u * u;
        // The equilibrium gas holds ONE mixture per fuel ratio, and a mixer's changes with the work: a fresh gas each time.
        let eq = m.gas().is_equilibrium();
        let run = |dh: f64| -> Result<(Expansion, NozzleExit, f64), Abort> {
            let own = if eq { Some(c.gas(m).clone()) } else { None };
            let gas = own.as_ref().unwrap_or(m.gas());
            let x = try_expand(gas, &Stream::try_burnt(gas, s4)?, c.mdot_air, &turbine, eps, cool, dh, q)?;
            let exit = Nozzle::convergent(fl.p0, m.pi_n).try_apply(&x.end.s, gas)?;
            let r = gas.r_t_at(x.end.s.far);
            Ok((x, exit, r))
        };
        let resid = |dh: f64| -> Result<f64, Abort> {
            match run(dh) {
                Ok((_, e, r)) => Ok(m.a8 * e.p9 / (r * e.t9) * e.v9 / gas_out - 1.0),
                Err(e) if e.0.starts_with("nozzle back-pressure") || e.0.starts_with(TOO_DEEP) => Ok(-1.0),
                Err(e) => Err(e),
            }
        };
        let top = c.gas(m).h_t(tt4, c.f) / self.charge.stages as f64;
        let dh = illinois_from(resid, start.0, start.1 * start.0, 1e-4 * top, top, 1e-13 * start.0)
            .map_err(|_| Abort("rung-112: the nozzle cannot pass the turbine's gas at any stage work.".to_string()))?;
        let (x, exit, r) = run(dh)?;
        Ok(Turned { x, exit, dh, q, far, r })
    }

    /// Each row's coolant: its tap's air, or compressor-exit air (no tap, or its valve open).
    fn coolants(&self, tt2: f64, pt2: f64, c: &CompState, open: &[bool]) -> (Vec<(f64, f64)>, Vec<Option<f64>>) {
        let exit = (c.tt3, c.pi_c * pt2);
        let taps: Vec<_> = self.rise.iter()
            .map(|r| r.map(|x| tap_air(self.st.inner.inner.gas(), (tt2, pt2), exit, x))).collect();
        (taps.iter().zip(open).map(|(t, o)| if *o { exit } else { t.unwrap_or(exit) }).collect(),
         taps.iter().map(|t| t.map(|(_, p)| p)).collect())
    }

    /// The engine at a shaft speed, a throttle and a valve state — what a slam's every instant and the steady search's every
    /// trial call. The shares are wrapped AROUND the closure (anchor § 3.5 (e)): inside its root they would leave the
    /// residual with a fixed point's leftover. It starts from
    /// zero air; inside one search or one march a trial starts from its neighbour's shares instead, which moves the answer by
    /// less than the share tolerance (gate 11).
    /// The caps are the CALLER's to check ([`check_shares`]): a search's trial may pass them on the way to a point that does not.
    pub fn try_instant(
        &self, fl: &FlightCondition, nu: f64, thr: Throttle, cmap: &ComponentMap, open: &[bool], marched: bool,
    ) -> Result<Flown, Abort> {
        self.try_instant_from(fl, nu, thr, cmap, open, marched, &vec![0.0; self.eps_d.len()])
    }

    /// [`try_instant`](Self::try_instant) from a given first guess of the shares (gate 11's door).
    #[allow(clippy::too_many_arguments)]
    pub fn try_instant_from(
        &self, fl: &FlightCondition, nu: f64, thr: Throttle, cmap: &ComponentMap, open: &[bool], marched: bool, guess: &[f64],
    ) -> Result<Flown, Abort> {
        let mm = &self.st.inner.inner;
        if mm.hp_vane() != HpVane::Pin {
            return Err(Abort("rung-112: the cooled engine flies with the HP turbine's vanes choked only.".to_string()));
        }
        let (tt2, pt2, v0) = self.face(fl);
        let n = nu * powp(self.st.inner.tt2_d / tt2, 0.5);
        let mut eps = if self.air == Air::Fixed { self.eps_d.clone() } else { guess.to_vec() };
        let mut from: Option<f64> = None;
        for pass in 1..=MAX_PASSES {
            let burner_air = 1.0 - eps.iter().sum::<f64>();
            let c = self.close(thr, tt2, pt2, cmap, n, burner_air, marched)?;
            let tt4 = match thr { Throttle::Temperature(t) => t, Throttle::Fuel(_) => c.tt4 };
            let eta_t = cmap.eta_t_at(mm.eta_t, nu * powp(self.st.inner.tt4_d / tt4, 0.5));
            let (cool, tap_pt) = self.coolants(tt2, pt2, &c, open);
            let start = from.map_or((self.design.dh_stage * tt4 / mm.tt4_design, 0.02), |d| (d, 0.002));
            // Starved of gas, a trial fails at the nozzle; the reason is the air its metal asked for.
            let t = self.turn(fl, nu, &c, tt4, eta_t, &eps, &cool, start)
                .map_err(|e| check_shares(&eps, tt4).err().unwrap_or(e))?;
            from = Some(t.dh);
            let entering = |r: usize| { let s = &t.x.stages[r / 2]; if r % 2 == 0 { s.inlet } else { s.after_vane } };
            if self.air == Air::ReSet {
                let w = (0..eps.len()).map(|r| try_row_need(r, entering(r).tt, cool[r].0, &self.charge.limit))
                    .collect::<Result<Vec<_>, _>>()?;
                let new = shares_of(&w, c.f).0;
                if !settled(&eps, &new, self.charge.tol) {
                    eps = new;
                    continue;
                }
            }
            let rows = (0..eps.len()).map(|r| {
                let g = entering(r);
                FlownRow {
                    stage: r / 2 + 1, row: kind(r), gas_tt: g.tt, coolant_tt: cool[r].0, share: eps[r],
                    metal: row_metal(r, g.tt, cool[r].0, eps[r] * c.mdot_air / g.mdot, self.charge.limit.factor),
                    limit: self.charge.limit.of(kind(r)), margin: tap_pt[r].map(|p| p / t.x.p_in[r / 2] - 1.0),
                    on_exit_air: open[r] && self.rise[r].is_some(),
                }
            }).collect();
            let inst = if t.x.path == Path::Uncooled {
                // The reduce: today's own instant, on these throats.
                match thr {
                    Throttle::Temperature(t4) if marched => self.st.try_instant_marched(fl, nu, t4, Some(cmap))?,
                    Throttle::Temperature(t4) => self.st.try_instant_below_choke(fl, nu, t4, Some(cmap))?,
                    Throttle::Fuel(w) => self.st.try_instant_fuel_marched(fl, nu, w, Some(cmap))?,
                }
            } else {
                self.instant_out(fl, nu, tt4, &c, n, (tt2, pt2, v0), eta_t, &eps, &cool, &t)
            };
            return Ok(Flown { inst, burner_far: c.f, rows, total_share: eps.iter().sum(), dh_stage: t.dh, path: t.x.path,
                              spin_up: t.q * eps.iter().skip(1).step_by(2).sum::<f64>(), stages: t.x.stages, passes: pass });
        }
        Err(Abort("rung-112: the cooling that holds the turbine's metal at this shaft speed did not settle.".to_string()))
    }

    /// The shaft's imbalance and the thrust, from the turbine's own outputs.
    #[allow(clippy::too_many_arguments)]
    fn instant_out(
        &self, fl: &FlightCondition, nu: f64, tt4: f64, c: &CompState, n: f64, (tt2, pt2, v0): (f64, f64, f64), eta_t: f64,
        eps: &[f64], cool: &[(f64, f64)], t: &Turned,
    ) -> Instant {
        let mm = &self.st.inner.inner;
        let g = c.gas(mm);
        let s5 = t.x.end.s;
        assert!((s5.mdot - c.mdot_air * (1.0 + t.far)).abs() <= 1e-10 * s5.mdot && (s5.far - t.far).abs() <= 1e-12,
                "rung-112: air or fuel lost on the way to the nozzle");
        let rotors = t.x.stages.iter().map(|s| s.after_vane.mdot).sum::<f64>() / c.mdot_air * t.dh;
        let spin = t.q * eps.iter().skip(1).step_by(2).sum::<f64>();
        let h3 = g.h_c(c.tt3);
        let work_c = h3 - g.h_c(tt2)
            - eps.iter().zip(cool).filter(|(_, k)| k.0 != c.tt3).map(|(e, k)| e * (h3 - g.h_c(k.0))).sum::<f64>();
        let p_net_spec = mm.eta_m * (rotors - spin) - work_c;
        let e = &t.exit;
        let push = (1.0 + t.far) * t.r * e.t9 * (1.0 - fl.p0 / e.p9) / e.v9;
        let sp_thrust = (1.0 + t.far) * e.v9 - v0 + push;
        let branch = if e.p9 > fl.p0 + 1e-6 { Branch::Choked } else { Branch::Subsonic };
        Instant {
            nu, tt4, branch, pi_c: c.pi_c, tau_c: c.tau_c, eta_c: c.eta_c, eta_t, m: c.m, n, flowcoef: c.phi,
            mdot_air: c.mdot_air, f: t.far, pi_t: s5.pt / c.pt4, tau_t: s5.tt / tt4, tt3: c.tt3, tt5: s5.tt,
            nu_t: nu * powp(self.st.inner.tt4_d / tt4, 0.5), p_net_spec,
            phi: c.mdot_air * p_net_spec / (self.st.p_ref * nu), sp_thrust, thrust: c.mdot_air * sp_thrust, m9: e.m9,
            pt9_over_p0: mm.pi_n * s5.pt / fl.p0, tt2, pt2, v0,
        }
    }

    /// The steady point at a turbine-inlet temperature.
    ///
    /// The uncooled engine on these throats is solved first: where none of its rows needs air it IS the answer. Otherwise
    /// its speed is where the cooled search starts — a property of the point, not of what ran before.
    ///
    /// **The valve (D35/D37).** Decided as if arriving from design, every tap feeding. A tap that then gives less than 2 %
    /// goes onto compressor-exit air, worst first; the point is accepted only if, at the speed the engine settles at, the
    /// tap would still give less than 2 % were it feeding. If not, neither position balances and the point is refused.
    pub fn try_steady(&self, fl: &FlightCondition, tt4: f64, cmap: &ComponentMap) -> Result<Flown, Abort> {
        let thr = Throttle::Temperature(tt4);
        let mut open = vec![false; self.eps_d.len()];
        // Uncooled, a hot engine runs faster than the cooled one, up to speeds the cooled one cannot be evaluated at: a
        // failure there is a lost guess, never a refusal.
        let mut guess = None;
        if let Ok(eq) = self.st.try_equilibrium(fl, tt4, Some(cmap)) {
            if let Ok(at) = self.try_instant(fl, eq.nu, thr, cmap, &open, false) {
                if at.path == Path::Uncooled {
                    return Ok(Flown { inst: eq, ..at });
                }
                guess = Some(eq.nu);
            }
        }
        loop {
            let at = self.balance(fl, thr, cmap, &open, guess)?;
            for r in (0..open.len()).filter(|r| open[*r]) {
                let mut shut = open.clone();
                shut[r] = false;
                let read = self.try_instant(fl, at.inst.nu, thr, cmap, &shut, false)?;
                if !(read.rows[r].margin.expect("a valve has a tap") < TAP_MARGIN) {
                    return Err(Abort(format!(
                        "{AT_SWITCH}: at {tt4:.2} K stage {}'s vanes have too little pressure on their compressor tap, and on \
                         compressor-exit air the shaft slows until the tap would do - no steady balance.", r / 2 + 1)));
                }
            }
            let low = |r: &FlownRow| r.margin.filter(|m| !r.on_exit_air && r.share > 0.0 && *m < TAP_MARGIN);
            match (0..open.len()).filter(|r| low(&at.rows[*r]).is_some())
                .min_by(|a, b| at.rows[*a].margin.partial_cmp(&at.rows[*b].margin).expect("margins are numbers")) {
                Some(r) => open[r] = true,
                None => {
                    check_shares(&at.shares(), tt4)?;
                    return Ok(at);
                }
            }
        }
    }

    /// The shaft speed where the power balances, at a held valve state: from `guess` out to a falling sign change, or rung
    /// 34's own bracket march where there is no guess or a trial beside it fails.
    fn balance(&self, fl: &FlightCondition, thr: Throttle, cmap: &ComponentMap, open: &[bool], guess: Option<f64>)
        -> Result<Flown, Abort> {
        let why: std::cell::RefCell<Option<Abort>> = Default::default();
        // Each trial starts from the last trial's shares; the point returned starts from zero air again.
        let last = std::cell::RefCell::new(vec![0.0; self.eps_d.len()]);
        let phi = |nu: f64| -> Result<f64, Abort> {
            let guess = last.borrow().clone();
            let x = self.try_instant_from(fl, nu, thr, cmap, open, false, &guess).inspect_err(|e| {
                if e.0.starts_with("rung-112") { *why.borrow_mut() = Some(e.clone()) }
            })?;
            *last.borrow_mut() = x.shares();
            Ok(x.inst.phi)
        };
        let near = |nu0: f64| -> Result<(f64, f64, f64, f64), Abort> {
            let (mut a, mut fa) = (nu0, phi(nu0)?);
            let dir = if fa > 0.0 { 1.0 } else { -1.0 };
            let mut step = 0.005;
            loop {
                let b = a + dir * step;
                if !(0.2..=NU_MAX).contains(&b) { return Err(Abort("off the speed range".to_string())) }
                let fb = phi(b)?;
                if fa * fb <= 0.0 { return Ok(if dir > 0.0 { (a, b, fa, fb) } else { (b, a, fb, fa) }) }
                (a, fa) = (b, fb);
                step *= 2.0;
            }
        };
        let (a, b, fa, fb) = match guess.map(near) {
            Some(Ok(x)) => x,
            _ => SpoolTransient::try_bracket_nu(&mut |nu| phi(nu), true).map_err(|words| match why.borrow().as_ref() {
                Some(e) => Abort(format!("{} ({words})", e.0)),
                None => Abort(words),
            })?,
        };
        let nu = illinois_known(phi, a, fa, b, fb, NU_TOL)?;
        self.try_instant(fl, nu, thr, cmap, open, false)
    }

    /// March the shaft from a steady point along a throttle schedule — rung 34's RK4, step for step.
    ///
    /// The valve is a STATE here (D37): it opens when its tap's margin falls below 2 % and closes only above 2.5 %, read at
    /// the start of each step and held through it. The air caps are checked at every recorded instant.
    pub fn slam(&self, fl: &FlightCondition, schedule: impl Fn(f64) -> Throttle, start: &Flown, s_end: f64, ds: f64,
                cmap: &ComponentMap) -> Slam {
        let mut points: Vec<SlamPoint> = Vec::new();
        let mut open = start.valves();
        let last = std::cell::RefCell::new(start.shares());
        let (mut nu, mut s) = (start.inst.nu, 0.0);
        let steps = (s_end / ds).round_ties_even() as i64;
        for i in 0..=steps {
            let at = match self.valved(fl, nu, schedule(s), cmap, &mut open, &last.borrow()) {
                Ok(x) => x,
                Err(e) => return Slam { points, stop: Some((s, nu, e)) },
            };
            let k1 = at.inst.phi;
            *last.borrow_mut() = at.shares();
            points.push(SlamPoint { s, nu, at });
            if i == steps { break }
            let stage = |nu: f64, s: f64| {
                let guess = last.borrow().clone();
                let x = self.try_instant_from(fl, nu, schedule(s), cmap, &open, true, &guess).map_err(|e| (s, nu, e))?;
                *last.borrow_mut() = x.shares();
                Ok(x.inst.phi)
            };
            let step = || -> Result<f64, (f64, f64, Abort)> {
                let k2 = stage(nu + 0.5 * ds * k1, s + 0.5 * ds)?;
                let k3 = stage(nu + 0.5 * ds * k2, s + 0.5 * ds)?;
                let k4 = stage(nu + ds * k3, s + ds)?;
                Ok(0.2f64.max(nu + ds / 6.0 * (k1 + 2.0 * k2 + 2.0 * k3 + k4)))
            };
            match step() {
                Ok(next) => nu = next,
                Err(e) => return Slam { points, stop: Some(e) },
            }
            s += ds;
        }
        Slam { points, stop: None }
    }

    /// A recorded instant: the valves moved on this instant's own margins (each at most once), the caps checked.
    fn valved(&self, fl: &FlightCondition, nu: f64, thr: Throttle, cmap: &ComponentMap, open: &mut [bool], guess: &[f64])
        -> Result<Flown, Abort> {
        let mut moved = vec![false; open.len()];
        loop {
            let at = self.try_instant_from(fl, nu, thr, cmap, open, true, guess)?;
            let flip = (0..open.len()).find(|&r| !moved[r] && valve_moves(&at.rows[r], open[r]));
            match flip {
                Some(r) => { open[r] = !open[r]; moved[r] = true }
                None => {
                    check_shares(&at.shares(), at.inst.tt4)?;
                    return Ok(at);
                }
            }
        }
    }
}
