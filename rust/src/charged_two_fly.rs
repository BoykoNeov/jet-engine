//! RUNG 112 — THE COOLING AIR CHARGED (part 4: two shafts and the turbofan FLOWN).
//!
//! Anchor: `docs/plans/rung112-anchor-cooling-charged.md` — § 3.3 the split turbine off design, § 3.5 the pins, D35–D39, D44, § 11
//! what was built.
//!
//! The cooled design's hardware ([`crate::charged_two`]) on rungs 110/111's engine: both charts, the fan's split, the free LP
//! turbine below choke and rung 104's flow law are theirs; the turbines are the cooled march.
//!
//! ```text
//! face air    ṁ·(1 − Σε)·(1 + f) = A4·pt4·MFP*(Tt4)/√Tt4               vane 1 meters the BURNER's gas
//! LP inlet    ṁ·M_1·√Tt45/pt45   = W45(pt5/pt45)                       rung 104's law, on the gas entering the LP turbine (D44)
//! nozzle      ṁ·M_n              = A8·ρ9·V9                            everything is back in it; choked or not
//! shafts      each turbine's rotors, less its blades' spin-up, times η_m = its own compressor (the LP: and the fan)
//! ```
//!
//! *Why they hold.* A throat passes what reaches it: cooling air joins after the row that meters. The two stage works are the
//! two unknowns of the two last throats; the compressors then follow from the shafts, as on rung 39.
//!
//! **Solve.** Rung 39's joint loop, widened: burner mixture, `pt4`, the coolants, the blade speeds and the shares settle
//! together; the shares stop moving first, and the rest is then converged at those shares.
//!
//! **Reduce, by dispatch:** where no row needs air, [`FlownTurbofan::try_match`] itself, on these throats.

use std::cell::Cell;

use crate::afterburner::try_score_total_or_static;
use crate::charged_cooling::{check_shares, kind, row_metal, settled, shares_of, tap_air, try_expand, try_row_need, Charge, Expansion,
                             StageGas, Stream, TAP_MARGIN, TOO_DEEP};
use crate::charged_fly::{valve_moves, Air, FlownRow, Throttle, AT_SWITCH};
use crate::charged_two::{check_stages, try_two_shaft_design, try_two_shaft_design_placed, TwoShaftDesign};
use crate::components::{choked_mfp, ram_recovery, try_choked_mfp, Nozzle, NozzleExit, Turbine};
use crate::engine::{FlightCondition, Losses};
use crate::flown_turbofan::{FlownPoint, FlownTurbofan};
use crate::gas::{powp, Abort, FlowState, Gas};
use crate::hp_vane::HpVane;
use crate::map::ComponentMap;
use crate::steady_unchoked::below_idle;
use crate::turbine_law::{illinois_from, LpCapacity};
use crate::turbofan::{score_turbofan, Fan};
use crate::two_spool::{Bypass, FanChart, FanOut, IdleRule, TwoSpoolCore, TwoSpoolMapCore};
use crate::fuel_transient::FuelTransientCore;
use crate::matcher::Branch;
use crate::sandbox_two_slam::RHO;

/// The joint loop's stop, relative, on every quantity but the shares.
const TOL: f64 = 1e-10;
const PASSES: usize = 400;
const NEWTON: usize = 12;
const INSTANT_PASSES: usize = 80;

/// Where a turbine search ended: the two works, their slopes, the LP turbine's inlet temperature.
type Warm = ([f64; 2], Option<[[f64; 2]; 2]>, f64);

/// What one pass hands the next.
#[derive(Clone, Copy, Debug)]
struct State {
    f: f64, pt4: f64,
    /// The compressors: LP exit, HP exit (total temperature and pressure).
    s25: (f64, f64), s3: (f64, f64),
    /// Physical speeds and turbine efficiencies, `[HP, LP]`.
    nu: [f64; 2], eta_t: [f64; 2],
    /// Where the two stage works were found.
    dh: [f64; 2],
    /// The two residuals' slopes there, per relative change of each work (none yet: measured).
    slope: Option<[[f64; 2]; 2]>,
}

/// Both turbines and the core nozzle at one state.
struct Turned { hp: Expansion, lp: Expansion, exit: NozzleExit, dh: [f64; 2], q: [f64; 2], gas: Option<Gas>,
                slope: Option<[[f64; 2]; 2]> }

/// One pass's results.
struct Pass { next: State, t: Turned, mdot: f64, far: f64, cool: Vec<(f64, f64)>, tap_pt: Vec<Option<f64>>, fan: Option<FanChart>,
              /// Corrected flow and speed on each chart, `[HP, LP]`.
              map: [(f64, f64); 2], pi: [f64; 2], tapped: f64 }

/// One flown point of the cooled two-shaft engine.
#[derive(Clone, Debug)]
pub struct TwoFlown {
    /// Rung 110/111's point: its stations carry the cooled masses, its performance all the fuel over all the air.
    pub point: FlownPoint,
    pub rows: Vec<FlownRow>,
    pub stages: Vec<StageGas>,
    pub burner_far: f64,
    pub total_share: f64,
    /// `[HP, LP]`: work per kg in each rotor, J/kg.
    pub dh_stage: [f64; 2],
    pub passes: usize,
}

impl TwoFlown {
    pub fn shares(&self) -> Vec<f64> { self.rows.iter().map(|r| r.share).collect() }
    pub fn valves(&self) -> Vec<bool> { self.rows.iter().map(|r| r.on_exit_air).collect() }
    pub fn hottest(&self) -> (&FlownRow, f64) {
        let r = self.rows.iter().max_by(|a, b| (a.metal - a.limit).total_cmp(&(b.metal - b.limit))).expect("a turbine has rows");
        (r, r.metal - r.limit)
    }
}

/// One quasi-steady instant of the cooled two-shaft engine, both shafts free. Pairs are `[HP, LP]`.
#[derive(Clone, Debug)]
pub struct TwoInstant {
    pub nu: [f64; 2],
    pub tt4: f64,
    /// Core face air, kg/s; all the fuel over it (so `far·mdot` is the fuel flow); the burner's own mixture.
    pub mdot: f64, pub far: f64, pub burner_far: f64,
    pub sp_thrust: f64,
    /// `dν/ds`.
    pub rate: [f64; 2],
    pub pi: [f64; 2],
    /// Each compressor's flow coefficient on its chart.
    pub phi: [f64; 2],
    pub choked: bool,
    pub rows: Vec<FlownRow>,
    pub total_share: f64,
    pub passes: usize,
}

impl TwoInstant {
    pub fn shares(&self) -> Vec<f64> { self.rows.iter().map(|r| r.share).collect() }
}

/// A slam: its instants, and where and why it stopped early.
pub struct TwoSlam { pub points: Vec<(f64, TwoInstant)>, pub stop: Option<(f64, [f64; 2], Abort)> }

/// The refusal of a turbofan's slam, as on the page.
pub const NO_FAN_SLAM: &str = "rung-112: a turbofan's throttle slam is not built.";

/// Rung 43's fuel closure has no equilibrium burner (its open seam): it fails there in words about speed lines.
pub const NO_EQUILIBRIUM_FUEL: &str = "rung-112: metering the fuel is not built for the equilibrium gas; command the temperature.";

const NO_WAY_OUT: &str = "rung-112: the nozzle cannot pass the cooled turbines' gas";

/// A steady point whose pressure runs down pass by pass until the gas cannot get out: past the fold where the engine's running
/// line ends (§ 11).
fn cannot_run(tt4: f64) -> Abort {
    Abort(format!("rung-112: below idle at Tt4={tt4:.0}: with this cooling air taken off, the engine cannot keep itself running \
                   at this throttle - the turbines leave too little pressure to push the gas out."))
}

/// The cooled closure's split, cleared on every exit.
struct Split<'a>(&'a TwoSpoolCore);
impl<'a> Split<'a> {
    fn set(b: &'a TwoSpoolCore, burner_air: f64) -> Self { b.burner_air.set(burner_air); Split(b) }
}
impl Drop for Split<'_> { fn drop(&mut self) { self.0.burner_air.set(1.0) } }

/// The cooled two-shaft design's hardware, flown.
pub struct TwoChargedEngine {
    /// Rung 111's engine on the COOLED design's throats (D38).
    pub ft: FlownTurbofan,
    /// Its slam's plant; `None` with a bypass stream (a turbofan's slam is not built).
    pub plant: Option<FuelTransientCore>,
    pub design: TwoShaftDesign,
    pub charge: Charge,
    pub air: Air,
    rise: Vec<Option<f64>>,
    eps_d: Vec<f64>,
    turned: Cell<u64>,
    /// The nested search alone, Newton off — for the gate that holds the two together.
    pub nested: Cell<bool>,
}

impl TwoChargedEngine {
    /// Size the engine on `gas`, its taps placed on the design's OWN gas (D36), and capture its hardware. `losses` must be the
    /// convergent nozzle's (rung 38 asserts it); the fan ratio is above 1 (one shaft otherwise). `mdot` is the core air.
    #[allow(clippy::too_many_arguments)]
    pub fn try_new(
        own: &Gas, gas: &Gas, pi_c: f64, tt4: f64, losses: Losses, fan: Fan, charge: &Charge, air: Air, fl: &FlightCondition,
        mdot: f64, fan_map: ComponentMap, hp_map: ComponentMap,
    ) -> Result<Self, Abort> {
        check_stages(charge)?;
        let place = try_two_shaft_design(own, pi_c, tt4, losses, fan, charge, fl, mdot)?.placement();
        let design = try_two_shaft_design_placed(gas, pi_c, tt4, losses, fan, charge, fl, mdot, &place)?;
        let mut ft = FlownTurbofan::with_charts(gas, design.components, fl, mdot, fan_map, hp_map);
        let core = ft.map_core_mut().expect("two shafts");
        core.base.fast_joint.set(true);
        resize(core, &design, fl.p0);
        // The slam's plant: rungs 40 and 43 on the same hardware, set up as the page's (`sandbox_two_slam::plant`).
        let plant = (fan.alpha == 0.0).then(|| {
            let mut p = FuelTransientCore::new(design.components.engine(gas, fl.p0), *fl, mdot, fan_map, hp_map, RHO);
            let m = &mut p.inner.inner;
            m.base.below_choke.set(true);
            m.base.standing.set(true);
            m.base.idle_rule.set(IdleRule::Refuse);
            resize(m, &design, fl.p0);
            p
        });
        let eps_d = design.rows.iter().map(|r| r.share).collect();
        Ok(TwoChargedEngine { ft, plant, design, charge: *charge, air, rise: place.rise, eps_d, turned: Cell::new(0), nested: Cell::new(false) })
    }

    fn core(&self) -> &TwoSpoolMapCore { self.ft.map_core().expect("two shafts") }
    /// How many passes of the joint loop this engine has run (the cost's unit).
    pub fn passes_run(&self) -> u64 { self.turned.get() }

    /// The two stage works at which the LP turbine's flow law and the nozzle both pass the gas that reaches them.
    ///
    /// Inner: at an HP work, the LP work the nozzle asks for (its residual falls: more work, less pressure). Outer: the LP
    /// inlet's flow, law over demand (falls too: more HP work thins the gas entering the LP turbine and shrinks its drop).
    /// Where the gas cannot get out at all, both read "passes nothing".
    #[allow(clippy::too_many_arguments)]
    fn turn(&self, p0: f64, tt4: f64, mdot: f64, st: &State, eps: &[f64], cool: &[(f64, f64)], step: f64) -> Result<Turned, Abort> {
        let b = &self.core().base;
        let n = self.charge.stages;
        let total: f64 = eps.iter().sum();
        let gas_out = mdot * (1.0 + (1.0 - total) * st.f);
        let s4 = FlowState { tt: tt4, pt: st.pt4, mdot: mdot * (1.0 - total) * (1.0 + st.f), far: st.f };
        let q = [0, 1].map(|i| {
            let u = self.design.blade_speed[i] * st.nu[i];
            (1.0 - self.charge.pre_swirl) * u * u
        });
        let turbines = st.eta_t.map(|e| Turbine::new(e, None));
        let eq = b.gas().is_equilibrium();
        // The equilibrium gas holds one mixture per fuel ratio, and a mixer's changes with the work: a fresh gas each time.
        let hp_at = |dh: f64| -> Result<(Expansion, Option<Gas>), Abort> {
            let own = if eq { Some(b.gas().clone()) } else { None };
            let gas = own.as_ref().unwrap_or(b.gas());
            let x = try_expand(gas, &Stream::try_burnt(gas, s4)?, mdot, &turbines[0], &eps[..2], &cool[..2], dh, q[0])?;
            Ok((x, own))
        };
        let lp_at = |hp: &Expansion, own: &Option<Gas>, dh: f64| -> Result<(Expansion, NozzleExit, f64, Option<Gas>), Abort> {
            let own = own.clone();
            let gas = own.as_ref().unwrap_or(b.gas());
            if eq {
                // A clone carries no mixture: the LP turbine's inlet gas, frozen where it was last balanced.
                let at = hp.end.frozen_at;
                gas.try_freeze_equilibrium(at.far, at.tt, at.pt)?;
            }
            let x = try_expand(gas, &hp.end, mdot, &turbines[1], &eps[2..], &cool[2..], dh, q[1])?;
            let e = Nozzle::convergent(p0, b.pi_n).try_apply(&x.end.s, gas)?;
            let flux = b.a8 * e.p9 / (gas.r_t_at(x.end.s.far) * e.t9) * e.v9;
            Ok((x, e, flux / gas_out - 1.0, own))
        };
        let law = |hp: &Expansion, x: &Expansion, own: &Option<Gas>| -> Result<f64, Abort> {
            let gas = own.as_ref().unwrap_or(b.gas());
            let s45 = hp.end.s;
            let demand = s45.mdot * powp(s45.tt, 0.5) / s45.pt;
            Ok(b.w45(gas, x.end.s.pt / s45.pt, s45.tt, s45.far, st.eta_t[1])? / demand - 1.0)
        };
        // NEWTON on the pair first (Broyden's update between passes), from where the last pass found it: a few turbine marches
        // where the nested search takes tens. Both residuals are monotone (above), so a root it lands on is the root; anywhere
        // it does not land in a few steps, or meets a wall, the nested search decides.
        let both = |d: [f64; 2]| -> Result<([f64; 2], Expansion, Option<Gas>, Expansion, NozzleExit), Abort> {
            let (hp, own) = hp_at(d[0])?;
            let (x, e, r, own) = lp_at(&hp, &own, d[1])?;
            let l = law(&hp, &x, &own)?;
            Ok(([l, r], hp, own, x, e))
        };
        let newton = || -> Option<Turned> {
            let mut d = st.dh;
            let mut at = both(d).ok()?;
            let mut j = match st.slope {
                Some(j) => j,
                None => {
                    let a = both([d[0] * (1.0 + 1e-5), d[1]]).ok()?.0;
                    let c = both([d[0], d[1] * (1.0 + 1e-5)]).ok()?.0;
                    [0, 1].map(|i| [(a[i] - at.0[i]) / 1e-5, (c[i] - at.0[i]) / 1e-5])
                }
            };
            for _ in 0..NEWTON {
                let r = at.0;
                if r[0].abs().max(r[1].abs()) <= 1e-13 {
                    let (_, hp, gas, lp, exit) = at;
                    return Some(Turned { hp, lp, exit, dh: d, q, gas, slope: Some(j) });
                }
                let det = j[0][0] * j[1][1] - j[0][1] * j[1][0];
                let s = [(-r[0] * j[1][1] + r[1] * j[0][1]) / det, (-r[1] * j[0][0] + r[0] * j[1][0]) / det];
                if !(s[0].abs().max(s[1].abs()) < 0.3) { return None }
                let next = [d[0] * (1.0 + s[0]), d[1] * (1.0 + s[1])];
                let new = match both(next) {
                    Ok(x) => x,
                    Err(_) => return None,
                };
                let ss = s[0] * s[0] + s[1] * s[1];
                if ss > 1e-18 {
                    for i in 0..2 {
                        let miss = new.0[i] - r[i] - j[i][0] * s[0] - j[i][1] * s[1];
                        for k in 0..2 { j[i][k] += miss * s[k] / ss }
                    }
                } else if new.0[0].abs().max(new.0[1].abs()) <= 1e-11 {
                    // A step at the rounding floor: this is the root.
                    let (_, hp, gas, lp, exit) = new;
                    return Some(Turned { hp, lp, exit, dh: next, q, gas, slope: Some(j) });
                }
                (d, at) = (next, new);
            }
            None
        };
        if !self.nested.get() {
            if let Some(t) = newton() { return Ok(t) }
        }
        let stuck = |e: &Abort| e.0.starts_with("nozzle back-pressure") || e.0.starts_with(TOO_DEEP);
        let warm = Cell::new((st.dh[1], step));
        // The LP work at this HP work; `None`: the nozzle cannot pass the gas even with no LP work.
        let lp_work = |hp: &Expansion, own: &Option<Gas>| -> Result<Option<f64>, Abort> {
            let gas = own.as_ref().unwrap_or(b.gas());
            let resid = |dh: f64| match lp_at(hp, own, dh) {
                Ok((_, _, r, _)) => Ok(r),
                Err(e) if stuck(&e) => Ok(-1.0),
                Err(e) => Err(e),
            };
            let s45 = hp.end.s;
            let top = gas.h_t(s45.tt, s45.far) / (n - 1) as f64;
            let least = 1e-4 * top;
            let (at, by) = warm.get();
            if resid(least)? <= 0.0 { return Ok(None) }
            let dh = illinois_from(resid, at, by * at, least, top, 1e-13 * at)?;
            warm.set((dh, 0.01));
            Ok(Some(dh))
        };
        let outer = |dh: f64| -> Result<f64, Abort> {
            let (hp, own) = match hp_at(dh) { Err(e) if stuck(&e) => return Ok(-1.0), x => x? };
            let Some(dl) = lp_work(&hp, &own)? else { return Ok(-1.0) };
            let (x, _, _, own) = lp_at(&hp, &own, dl)?;
            law(&hp, &x, &own)
        };
        let top = 0.9 * tt4 * 1300.0;
        let dh = illinois_from(outer, st.dh[0], step * st.dh[0], 1e-3 * st.dh[0], top, 1e-13 * st.dh[0]).map_err(|e| {
            if e.0.starts_with("rung-104: the turbine flow law does not bracket") {
                Abort(format!("{NO_WAY_OUT} at any stage work."))
            } else { e }
        })?;
        let (hp, own) = hp_at(dh)?;
        let dl = lp_work(&hp, &own)?.ok_or_else(|| Abort(format!("{NO_WAY_OUT}.")))?;
        let (lp, exit, _, own) = lp_at(&hp, &own, dl)?;
        Ok(Turned { hp, lp, exit, dh: [dh, dl], q, gas: own, slope: None })
    }

    /// Each row's coolant — its tap's air, or compressor-exit air (no tap, or its valve open) — and each tap's pressure.
    fn coolants(&self, gas: &Gas, s25: (f64, f64), s3: (f64, f64), open: &[bool]) -> (Vec<(f64, f64)>, Vec<Option<f64>>) {
        let taps: Vec<_> = self.rise.iter().map(|r| r.map(|x| tap_air(gas, s25, s3, x))).collect();
        (taps.iter().zip(open).map(|(t, o)| if *o { s3 } else { t.unwrap_or(s3) }).collect(),
         taps.iter().map(|t| t.map(|(_, p)| p)).collect())
    }

    /// The work each turbine hands its shaft, J per kg of face air, before the bearings: its rotors, less its blades' spin-up.
    fn rotor_work(t: &Turned, mdot: f64, eps: &[f64]) -> [f64; 2] {
        let rotors = |x: &Expansion, dh: f64| x.stages.iter().map(|s| s.after_vane.mdot).sum::<f64>() / mdot * dh;
        [rotors(&t.hp, t.dh[0]) - t.q[0] * eps[1],
         rotors(&t.lp, t.dh[1]) - t.q[1] * eps[3..].iter().step_by(2).sum::<f64>()]
    }

    /// One pass of the joint loop: the turbines at this state, then the compressors the shafts and the vane's choke give.
    #[allow(clippy::too_many_arguments)]
    fn pass(&self, p0: f64, tt4: f64, (tt2, pt2): (f64, f64), st: &State, eps: &[f64], open: &[bool], step: f64) -> Result<Pass, Abort> {
        self.turned.set(self.turned.get() + 1);
        let core = self.core();
        let b = &core.base;
        let owned = b.try_working_gas(st.f, tt4, st.pt4)?;
        let gas = owned.as_ref().unwrap_or(b.gas());
        let burner_air = 1.0 - eps.iter().sum::<f64>();
        let mfp4 = try_choked_mfp(gas, tt4, st.f)?;
        let mdot = b.a4 * st.pt4 * mfp4 / powp(tt4, 0.5) / (burner_air * (1.0 + st.f));
        // The coolants, as the last pass left the HP compressor.
        let (cool, tap_pt) = self.coolants(gas, st.s25, st.s3, open);
        let t = self.turn(p0, tt4, mdot, st, eps, &cool, step)?;
        let far = burner_air * st.f;

        // THE SHAFTS, per kg of core face air.
        let work = Self::rotor_work(&t, mdot, eps);
        let eta_m_lp = b.fan.map_or(b.eta_m, |x| x.bypass.eta_m_lp);
        let w_h = b.eta_m * work[0];
        let w_l = eta_m_lp * work[1];
        let (h2, pr2) = (gas.h_c(tt2), gas.pr_c(tt2));
        let (tt25, fan) = match &b.fan {
            None => (gas.try_t_from_h_c(h2 + w_l)?, None),
            Some(hw) => {
                let sp = core.try_fan_chart_on(hw, gas, tt2, pt2, tt4, mdot, w_l, p0)?;
                (gas.try_t_from_h_c(h2 + (gas.h_c(gas.t_from_pr_c(pr2 * sp.pi_f)) - h2) / sp.eta_root)?, Some(sp))
            }
        };
        // Tapped air leaves the HP compressor early: `P_H = h3 − h25 − Σ ε·(h3 − h_tap)`.
        let on_tap = |r: usize| !open[r] && tap_pt[r].is_some();
        let tapped: f64 = (0..eps.len()).filter(|r| on_tap(*r)).map(|r| eps[r]).sum();
        let early: f64 = (0..eps.len()).filter(|r| on_tap(*r)).map(|r| eps[r] * gas.h_c(cool[r].0)).sum();
        let tt3 = gas.try_t_from_h_c((gas.h_c(tt25) + w_h - early) / (1.0 - tapped))?;

        // THE CHARTS: rung 39's two flow lines, the face air `1/(1 − Σε)` of the burner's.
        let mfp = mfp4 / burner_air;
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
        let tt45 = t.hp.end.s.tt;
        let eta_t = [core.map_hp().eta_t_at(b.eta_hpt, nu[0] * powp(core.tt4_d / tt4, 0.5)),
                     core.map_lp().eta_t_at(b.eta_lpt, nu[1] * powp(core.tt45_d / tt45, 0.5))];
        let next = State { f: b.try_solve_f(tt3, pt4, tt4)?, pt4, s25: (tt25, pt25), s3: (tt3, hp.pi * pt25), nu, eta_t, dh: t.dh, slope: t.slope };
        Ok(Pass { next, t, mdot, far, cool, tap_pt, fan,
                  map: [(hp.m, hp.n), (m_l, n_l)], pi: [hp.pi, pi_l], tapped })
    }

    fn needs(&self, t: &Turned, cool: &[(f64, f64)]) -> Result<Vec<f64>, Abort> {
        (0..self.eps_d.len()).map(|r| try_row_need(r, entering(t, r).tt, cool[r].0, &self.charge.limit)).collect()
    }

    /// The operating point at a held valve state.
    fn settle(&self, p0: f64, tt4: f64, face: (f64, f64), open: &[bool], from: State) -> Result<(Pass, State, Vec<f64>, usize), Abort> {
        let mut st = from;
        let mut eps = if self.air == Air::Fixed { self.eps_d.clone() } else { vec![0.0; self.eps_d.len()] };
        let mut held = self.air == Air::Fixed;
        let mut step = 0.05;
        for n in 1..=PASSES {
            let p = self.pass(p0, tt4, face, &st, &eps, open, step).map_err(|e| {
                check_shares(&eps, tt4).err().unwrap_or(if e.0.starts_with(NO_WAY_OUT) { cannot_run(tt4) } else { e })
            })?;
            let moved = |a: f64, b: f64| (a / b - 1.0).abs();
            let x = &p.next;
            let off = [moved(x.f, st.f), moved(x.pt4, st.pt4), moved(x.s25.0, st.s25.0), moved(x.s3.0, st.s3.0),
                       moved(x.s3.1, st.s3.1), moved(x.nu[0], st.nu[0]), moved(x.nu[1], st.nu[1]),
                       moved(x.eta_t[0], st.eta_t[0]), moved(x.eta_t[1], st.eta_t[1])].into_iter().fold(0.0, f64::max);
            let new = if self.air == Air::Fixed { eps.clone() } else { shares_of(&self.needs(&p.t, &p.cool)?, st.f).0 };
            let still = settled(&eps, &new, self.charge.tol);
            if off <= TOL && still {
                return Ok((p, st, eps, n));
            }
            // The shares follow until they stand still, then are held while the rest converges at them.
            held = still && (held || off < 1e-3);
            if !held { eps = new }
            step = (3.0 * off).clamp(1e-6, 0.05);
            st = p.next;
        }
        Err(Abort(format!("rung-112: the cooled two-shaft engine's operating point did not settle at Tt4={tt4:.0} K.")))
    }

    /// The steady point at a turbine-inlet temperature. Where no row needs air the uncooled engine on
    /// these throats IS the answer. The valve: as
    /// [`crate::charged_fly::ChargedEngine::try_steady`].
    pub fn try_steady(&self, fl: &FlightCondition, tt4: f64) -> Result<TwoFlown, Abort> {
        let b = &self.core().base;
        if b.hp_vane() != HpVane::Pin {
            return Err(Abort("rung-112: the cooled engine flies with the HP turbine's vanes choked only.".to_string()));
        }
        let (s0, v0) = b.try_freestream_for(fl)?;
        let face = (s0.tt, b.pi_d_max * ram_recovery(fl.m0) * s0.pt);
        let shut = vec![false; self.eps_d.len()];
        // From the design's own state; where that does not settle, from the uncooled engine's point.
        let go = |from: State| self.settle(fl.p0, tt4, face, &shut, from);
        let first = match go(self.design_state(face, tt4)) {
            Ok(x) => Ok(x),
            Err(e) => match self.ft.try_match(fl, tt4) { Ok(p) => go(self.state_of(&p)), Err(_) => Err(e) },
        };
        let mut settled_at = first?;
        if settled_at.2.iter().all(|e| *e == 0.0) {
            let (p, _, eps, _) = &settled_at;
            return Ok(TwoFlown { point: self.ft.try_match(fl, tt4)?, rows: self.rows(&p.t, p.mdot, &p.cool, &p.tap_pt, eps, &shut), stages: stages(&p.t),
                                 burner_far: p.next.f, total_share: 0.0, dh_stage: p.t.dh, passes: settled_at.3 });
        }
        let mut open = shut;
        loop {
            let (p, st, eps, passes) = settled_at;
            for r in (0..open.len()).filter(|r| open[*r]) {
                // Were the tap feeding, at the speeds and the air the engine settled at?
                let mut closed = open.clone();
                closed[r] = false;
                let read = self.pass(fl.p0, tt4, face, &st, &eps, &closed, 1e-3)?;
                if !(margin(&read.t, &read.tap_pt, r).expect("a valve has a tap") < TAP_MARGIN) {
                    return Err(Abort(format!(
                        "{AT_SWITCH}: at {tt4:.2} K stage {}'s vanes have too little pressure on their compressor tap, and on \
                         compressor-exit air the shaft slows until the tap would do - no steady balance.", r / 2 + 1)));
                }
            }
            let low = |r: usize| margin(&p.t, &p.tap_pt, r).filter(|m| !open[r] && eps[r] > 0.0 && *m < TAP_MARGIN);
            match (0..open.len()).filter(|r| low(*r).is_some()).min_by(|a, b| low(*a).partial_cmp(&low(*b)).expect("numbers")) {
                Some(r) => {
                    open[r] = true;
                    settled_at = self.settle(fl.p0, tt4, face, &open, st)?;
                }
                None => {
                    check_shares(&eps, tt4)?;
                    return self.out(fl, tt4, face, (s0, v0), p, &st, &eps, &open, passes);
                }
            }
        }
    }

    fn rows(&self, t: &Turned, mdot: f64, cool: &[(f64, f64)], tap_pt: &[Option<f64>], eps: &[f64], open: &[bool])
        -> Vec<FlownRow> {
        (0..eps.len()).map(|r| {
            let g = entering(t, r);
            FlownRow {
                stage: r / 2 + 1, row: kind(r), gas_tt: g.tt, coolant_tt: cool[r].0, share: eps[r],
                metal: row_metal(r, g.tt, cool[r].0, eps[r] * mdot / g.mdot, self.charge.limit.factor),
                limit: self.charge.limit.of(kind(r)), margin: margin(t, tap_pt, r), on_exit_air: open[r] && self.rise[r].is_some(),
            }
        }).collect()
    }

    /// The uncooled point as a state: where the cooled loop starts.
    fn state_of(&self, p: &FlownPoint) -> State {
        let (s25, s3, s4) = (p.station("25"), p.station("3"), p.station("4"));
        let b = &self.core().base;
        State { f: s4.far, pt4: s4.pt, s25: (s25.tt, s25.pt), s3: (s3.tt, s3.pt), nu: [p.n_hp_map, p.n_fan_map],
                eta_t: [b.eta_hpt, b.eta_lpt], dh: self.design.dh_stage.map(|d| d * p.tt4 / b.tt4_design), slope: None }
    }

    /// The design's state carried to this face — the start where the uncooled engine has no point.
    fn design_state(&self, (tt2, pt2): (f64, f64), tt4: f64) -> State {
        let (d, b) = (&self.design, &self.core().base);
        let (s2, s25, s3, s4) = (d.station("2"), d.station("25"), d.station("3"), d.station("4"));
        let (t, p) = (tt2 / s2.tt, pt2 / s2.pt);
        State { f: s4.far * tt4 / b.tt4_design, pt4: s4.pt * p, s25: (s25.tt * t, s25.pt * p), s3: (s3.tt * t, s3.pt * p),
                nu: [1.0; 2], eta_t: [b.eta_hpt, b.eta_lpt], dh: d.dh_stage.map(|x| x * tt4 / b.tt4_design), slope: None }
    }

    /// The engine at two shaft speeds `[HP, LP]`, a throttle and a valve state: rung 40's (or 43's) closure at the burner's
    /// share of the air, the turbines on what it delivers, the shares wrapped around both (as on one shaft).
    pub fn try_instant_from(&self, fl: &FlightCondition, nu: [f64; 2], thr: Throttle, open: &[bool], guess: &[f64])
        -> Result<TwoInstant, Abort> {
        self.instant(fl, nu, thr, open, guess, &mut None)
    }

    /// [`try_instant_from`](Self::try_instant_from), its turbine search started where a neighbour's ended.
    fn instant(&self, fl: &FlightCondition, nu: [f64; 2], thr: Throttle, open: &[bool], guess: &[f64], from: &mut Option<Warm>)
        -> Result<TwoInstant, Abort> {
        let plant = self.plant.as_ref().ok_or_else(|| Abort(NO_FAN_SLAM.to_string()))?;
        let (tr, core) = (&plant.inner, &plant.inner.inner);
        let b = &core.base;
        if b.hp_vane() != HpVane::Pin {
            return Err(Abort("rung-112: the cooled engine flies with the HP turbine's vanes choked only.".to_string()));
        }
        if matches!(thr, Throttle::Fuel(_)) && b.gas().is_equilibrium() {
            return Err(Abort(NO_EQUILIBRIUM_FUEL.to_string()));
        }
        let (tt2, pt2, v0) = tr.inlet(fl);
        let mut eps = if self.air == Air::Fixed { self.eps_d.clone() } else { guess.to_vec() };
        for pass in 1..=INSTANT_PASSES {
            let burner_air = 1.0 - eps.iter().sum::<f64>();
            let (c, tt4) = {
                let _split = Split::set(b, burner_air);
                match thr {
                    Throttle::Temperature(t) => (tr.try_close(nu[1], nu[0], t, tt2, pt2)?, t),
                    Throttle::Fuel(w) => {
                        let c = plant.try_close_fuel(nu[1], nu[0], w / burner_air, tt2, pt2)?;
                        (c.base, c.tt4)
                    }
                }
            };
            let gas = c.gas(core);
            let mdot = c.mdot_air;
            let pt25 = c.pi_lpc * pt2;
            let warm = from.unwrap_or((self.design.dh_stage.map(|d| d * tt4 / b.tt4_design), None, core.tt45_d * tt4 / core.tt4_d));
            let eta_l = |tt45: f64| core.map_lp().eta_t_at(b.eta_lpt, nu[1] * powp(core.tt45_d / tt45, 0.5));
            let st = State {
                f: c.f, pt4: c.pt4, s25: (c.tt25, pt25), s3: (c.tt3, c.pi_hpc * pt25), nu,
                eta_t: [core.map_hp().eta_t_at(b.eta_hpt, nu[0] * powp(core.tt4_d / tt4, 0.5)), eta_l(warm.2)],
                dh: warm.0, slope: warm.1,
            };
            let (cool, tap_pt) = self.coolants(gas, st.s25, st.s3, open);
            let t = self.turn(fl.p0, tt4, mdot, &st, &eps, &cool, if from.is_some() { 0.002 } else { 0.05 })
                .map_err(|e| check_shares(&eps, tt4).err().unwrap_or(e))?;
            let tt45 = t.hp.end.s.tt;
            *from = Some((t.dh, t.slope, tt45));
            let mut still = (eta_l(tt45) - st.eta_t[1]).abs() <= 1e-9;
            if self.air == Air::ReSet {
                let new = shares_of(&self.needs(&t, &cool)?, c.f).0;
                if !settled(&eps, &new, self.charge.tol) {
                    eps = new;
                    still = false;
                }
            }
            if !still { continue }
            let rows = self.rows(&t, mdot, &cool, &tap_pt, &eps, open);
            let total_share: f64 = eps.iter().sum();
            if total_share == 0.0 {
                // The reduce: the two-shaft slam's own instant, on these throats.
                let i = match thr {
                    Throttle::Temperature(x) => tr.try_instant(fl, nu[1], nu[0], x)?,
                    Throttle::Fuel(w) => plant.try_instant_fuel(fl, nu[1], nu[0], w)?.base,
                };
                return Ok(TwoInstant {
                    nu, tt4: i.tt4, mdot: i.close.mdot_air, far: i.close.f, burner_far: i.close.f, sp_thrust: i.sp_thrust,
                    rate: [i.phi_hp_dot, i.phi_lp_dot / plant.rho()], pi: [i.close.pi_hpc, i.close.pi_lpc],
                    phi: [i.close.phi_hp, i.close.phi_lp], choked: i.branch == Branch::Choked, rows, total_share, passes: pass,
                });
            }
            let far = burner_air * c.f;
            let (s5, e) = (t.lp.end.s, &t.exit);
            assert!((s5.mdot - mdot * (1.0 + far)).abs() <= 1e-10 * s5.mdot && (s5.far - far).abs() <= 1e-12,
                    "rung-112: air or fuel lost on the way to the nozzle");
            let work = Self::rotor_work(&t, mdot, &eps);
            let h3 = gas.h_c(c.tt3);
            let early: f64 = eps.iter().zip(&cool).filter(|(_, k)| k.0 != c.tt3).map(|(e, k)| e * (h3 - gas.h_c(k.0))).sum();
            let p_h = b.eta_m * work[0] - (h3 - gas.h_c(c.tt25) - early);
            let p_l = b.eta_m * work[1] - (gas.h_c(c.tt25) - gas.h_c(tt2));
            let r = t.gas.as_ref().unwrap_or(b.gas()).r_t_at(s5.far);
            return Ok(TwoInstant {
                nu, tt4, mdot, far, burner_far: c.f,
                sp_thrust: (1.0 + far) * (e.v9 + r * e.t9 * (1.0 - fl.p0 / e.p9) / e.v9) - v0,
                rate: [mdot * p_h / (tr.p_ref_hp * nu[0]), mdot * p_l / (tr.p_ref_lp * nu[1]) / plant.rho()],
                pi: [c.pi_hpc, c.pi_lpc], phi: [c.phi_hp, c.phi_lp], choked: e.p9 > fl.p0 + 1e-6, rows, total_share,
                passes: pass,
            });
        }
        Err(Abort("rung-112: the cooling that holds the turbines' metal at these shaft speeds did not settle.".to_string()))
    }

    /// March both shafts from a steady point along a throttle schedule — rung 40's RK4 (rung 43's on metered fuel), step for
    /// step. The valve is a state (D37): it opens below 2 % and closes above 2.5 %, read at the start of each step.
    pub fn slam(&self, fl: &FlightCondition, schedule: impl Fn(f64) -> Throttle, start: &TwoFlown, s_end: f64, ds: f64) -> TwoSlam {
        let mut points: Vec<(f64, TwoInstant)> = Vec::new();
        let mut open = start.valves();
        let last = std::cell::RefCell::new(start.shares());
        let warm = std::cell::RefCell::new(None);
        let (mut nu, mut s) = ([start.point.n_hp_map, start.point.n_fan_map], 0.0);
        let steps = (s_end / ds).round_ties_even() as i64;
        for i in 0..=steps {
            let at = match self.valved(fl, nu, schedule(s), &mut open, &last.borrow(), &mut warm.borrow_mut()) {
                Ok(x) => x,
                Err(e) => return TwoSlam { points, stop: Some((s, nu, e)) },
            };
            let k1 = at.rate;
            *last.borrow_mut() = at.shares();
            points.push((s, at));
            if i == steps { break }
            let stage = |nu: [f64; 2], s: f64| {
                let guess = last.borrow().clone();
                let x = self.instant(fl, nu, schedule(s), &open, &guess, &mut warm.borrow_mut()).map_err(|e| (s, nu, e))?;
                *last.borrow_mut() = x.shares();
                Ok(x.rate)
            };
            let go = |k: [f64; 2], h: f64| [nu[0] + h * k[0], nu[1] + h * k[1]];
            let step = || -> Result<[f64; 2], (f64, [f64; 2], Abort)> {
                let k2 = stage(go(k1, 0.5 * ds), s + 0.5 * ds)?;
                let k3 = stage(go(k2, 0.5 * ds), s + 0.5 * ds)?;
                let k4 = stage(go(k3, ds), s + ds)?;
                Ok([0, 1].map(|i| nu[i] + ds / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i])))
            };
            match step() {
                // Rung 40 floors both speeds; rung 43 does not.
                Ok(next) => nu = if matches!(schedule(s), Throttle::Fuel(_)) { next } else { next.map(|x| 0.2f64.max(x)) },
                Err(e) => return TwoSlam { points, stop: Some(e) },
            }
            s += ds;
        }
        TwoSlam { points, stop: None }
    }

    /// A recorded instant: the valves moved on its own margins (each at most once), the caps checked.
    fn valved(&self, fl: &FlightCondition, nu: [f64; 2], thr: Throttle, open: &mut [bool], guess: &[f64], warm: &mut Option<Warm>)
        -> Result<TwoInstant, Abort> {
        let mut moved = vec![false; open.len()];
        loop {
            let at = self.instant(fl, nu, thr, open, guess, warm)?;
            match (0..open.len()).find(|&r| !moved[r] && valve_moves(&at.rows[r], open[r])) {
                Some(r) => { open[r] = !open[r]; moved[r] = true }
                None => {
                    check_shares(&at.shares(), at.tt4)?;
                    return Ok(at);
                }
            }
        }
    }

    /// The settled state as a flown point, its books checked.
    #[allow(clippy::too_many_arguments)]
    fn out(&self, fl: &FlightCondition, tt4: f64, (tt2, pt2): (f64, f64), (s0, v0): (FlowState, f64), p: Pass, st: &State, eps: &[f64],
           open: &[bool], passes: usize) -> Result<TwoFlown, Abort> {
        let b = &self.core().base;
        let gas = p.t.gas.as_ref().unwrap_or(b.gas());
        let air = |tt: f64, pt: f64, mdot: f64| FlowState { tt, pt, mdot, far: 0.0 };
        let (s2, s5, e) = (air(tt2, pt2, p.mdot), p.t.lp.end.s, &p.t.exit);
        assert!((s5.mdot - p.mdot * (1.0 + p.far)).abs() <= 1e-10 * s5.mdot && (s5.far - p.far).abs() <= 1e-12,
                "rung-112: air or fuel lost on the way to the nozzle");
        let alpha = p.fan.map_or(0.0, |f| f.alpha);
        let stations = vec![("0", FlowState { mdot: p.mdot, ..s0 }), ("2", s2), ("25", air(st.s25.0, st.s25.1, p.mdot)),
                            ("3", air(st.s3.0, st.s3.1, p.mdot * (1.0 - p.tapped))), ("4", p.t.hp.stages[0].inlet),
                            ("45", p.t.hp.end.s), ("5", s5), ("9", e.state)];
        let fan = match (&b.fan, &p.fan) {
            (Some(hw), Some(sp)) => {
                let by = Bypass { eta_f: sp.eta_f, ..hw.bypass };
                let s13 = by.s13(&s2, sp.pi_f, alpha, gas);
                let exit = by.try_exit(&s13, fl.p0, gas)?;
                let sc = score_turbofan(gas, &[("2", s2), ("3", stations[3].1), ("4", s5)], alpha, v0, e, &exit, fl.p0, gas.hpr());
                Some((sc.performance, FanOut { alpha, s13, exit, core_thrust: sc.core_thrust, fan_thrust: sc.fan_thrust }))
            }
            _ => None,
        };
        // Below idle first: the shared score cannot take a negative thrust.
        let core_push = (1.0 + p.far) * (e.v9 + gas.r_t_at(s5.far) * e.t9 * (1.0 - fl.p0 / e.p9) / e.v9) - v0;
        let push = fan.as_ref().map_or(core_push, |(_, f)| (f.core_thrust + alpha * f.fan_thrust) / (1.0 + alpha));
        if !(push > 0.0) {
            return Err(below_idle(tt4, push));
        }
        let performance = match &fan {
            Some((x, _)) => *x,
            None => try_score_total_or_static(gas, &stations, s5.far, v0, e.t9, e.v9, e.p9, fl.p0, gas.hpr())?,
        };
        if !gas.is_equilibrium() {
            // The whole engine's energy: neither the stages, the spin-up nor the taps appear in it.
            let bypass = fan.as_ref().map_or(0.0, |(_, f)| alpha * (gas.h_c(f.s13.tt) - gas.h_c(tt2)));
            let lp = gas.h_c(st.s25.0) - gas.h_c(tt2) + bypass;
            let early: f64 = (0..eps.len()).filter(|r| p.cool[*r].0 != st.s3.0)
                .map(|r| eps[r] * (gas.h_c(st.s3.0) - gas.h_c(p.cool[r].0))).sum();
            let hp = gas.h_c(st.s3.0) - gas.h_c(st.s25.0) - early;
            let bearings = hp * (1.0 / b.eta_m - 1.0) + lp * (1.0 / b.fan.map_or(b.eta_m, |x| x.bypass.eta_m_lp) - 1.0);
            let heat = p.far * b.eta_b * gas.hpr();
            let off = (gas.h_c(tt2) + heat - s5.mdot / p.mdot * gas.h_t(s5.tt, s5.far) - bypass - bearings) / heat;
            assert!(off.abs() < 1e-6, "rung-112: the flown engine's energy does not close: {off:.1e} of the fuel's heat");
        }
        let (n_fan, n_hp) = self.ft.d8_speeds(tt2, st.s25.0, p.pi[1], p.pi[0]);
        let point = FlownPoint {
            tt4, m0: fl.m0, alpha, pi_f: p.pi[1], pi_hpc: p.pi[0], performance,
            thrust: p.mdot * (1.0 + alpha) * performance.specific_thrust, mdot_core: p.mdot, v0,
            core_thrust: fan.as_ref().map_or(performance.specific_thrust, |(_, f)| f.core_thrust),
            core_exit: *e, fan: fan.map(|(_, f)| f), n_fan, n_hp, n_fan_map: st.nu[1], n_hp_map: st.nu[0],
            n_fan_corr: p.map[1].1, phi_fan: p.map[1].0 / p.map[1].1, n_hp_corr: p.map[0].1, phi_hp: p.map[0].0 / p.map[0].1,
            stations,
        };
        Ok(TwoFlown { rows: self.rows(&p.t, p.mdot, &p.cool, &p.tap_pt, eps, open), stages: stages(&p.t), burner_far: st.f, total_share: eps.iter().sum(),
                      dh_stage: p.t.dh, passes, point })
    }
}

fn stages(t: &Turned) -> Vec<StageGas> { t.hp.stages.iter().chain(&t.lp.stages).copied().collect() }

/// Row `r`'s tap's spare pressure over the row's inlet.
fn margin(t: &Turned, tap_pt: &[Option<f64>], r: usize) -> Option<f64> {
    let p_in = if r < 2 { t.hp.p_in[0] } else { t.lp.p_in[r / 2 - 1] };
    tap_pt[r].map(|p| p / p_in - 1.0)
}

/// D38: each throat passes what the cooled design sends it — `A4` the burner's gas, `A45` that and blade 1's air, `A8` everything.
fn resize(core: &mut TwoSpoolMapCore, d: &TwoShaftDesign, p0: f64) {
    if d.total_share == 0.0 { return }
    let g = &d.gas;
    let (s4, s45, s5) = (*d.station("4"), *d.station("45"), *d.station("5"));
    let b = &mut core.base;
    let throat = |s: &FlowState, pi: f64| s.mdot * powp(s.tt, 0.5) / (pi * s.pt * choked_mfp(g, s.tt, s.far));
    b.a4 = throat(&s4, 1.0);
    b.a45 = throat(&s45, 1.0);
    b.a8 = if d.p9 <= p0 + 1e-6 {
        s5.mdot / (d.p9 / (g.r_t_at(s5.far) * d.t9) * d.v9)
    } else {
        throat(&s5, b.pi_n)
    };
    b.lp_capacity = LpCapacity::capture(g, s45.far, s4.pt, s45.tt, s45.pt, s5.pt, b.eta_lpt, b.a45);
    // Rung 104's shortcut reads one gas through both turbines; the cooled one's is not.
    b.pin_root_is_design = false;
    core.tt45_d = s45.tt;
}

/// The gas entering row `r`.
fn entering(t: &Turned, r: usize) -> FlowState {
    let s = if r < 2 { &t.hp.stages[0] } else { &t.lp.stages[r / 2 - 1] };
    if r % 2 == 0 { s.inlet } else { s.after_vane }
}
