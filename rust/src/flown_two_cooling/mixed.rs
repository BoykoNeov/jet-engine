//! RUNG 116 — the cooled mixed engine flown: [`crate::flown_mixed`]'s pipe and search behind rung 112's two cooled turbines.
//!
//! At a held entry Mach the cooled engine is settled as with two nozzles, except that its core's way out is the pipe's entry
//! ([`SteadyLp::Lip`], read in `turn` and `pass`). The exit-air valves (D35) are judged at the closed point, not inside the
//! search: a valve that opened between two trials would put a step in the residual.

use super::*;
use crate::afterburner::Afterburner;
use crate::charged_two_shaft::{try_two_shaft_mixed, try_two_shaft_mixed_on};
use crate::flown_mixed::{carrying, fit_core, light, name_the_edge, try_point, Ahead, Entering};
use crate::mixer::Mixer;

impl FlownTwoCooling {
    /// [`try_new`](Self::try_new) with one exhaust; the slam's plant (rung 117) on the same throats.
    #[allow(clippy::too_many_arguments)]
    pub fn try_new_mixed(
        design_gas: &Gas, gas: &Gas, hw: Hardware, fan: Fan, fan_map: ComponentMap, hp_map: ComponentMap, charge: Charge,
        shares: Shares, mx: &Mixer,
    ) -> Result<Self, Abort> {
        let Hardware { pi_c, tt4, losses, flight, mdot } = hw;
        // The search along `M6` reads the settled engine: shares left anywhere inside a loose bar would be steps in its residual.
        let charge = Charge { tol: charge.tol.min(1e-10), ..charge };
        let taps = try_two_shaft_mixed(design_gas, pi_c, tt4, losses, fan, &charge, &flight, mdot, mx)?.taps();
        let design = try_two_shaft_mixed_on(gas, pi_c, tt4, losses, fan, &charge, &flight, mdot, taps.as_ref(), mx)?;
        let run = design.mixed.as_ref().expect("a mixed design");
        let pipe = Pipe::capture(&carrying(&design.gas, design.mixed_at())?, run, mx);
        let mut ft = FlownTurbofan::with_lip(gas, design.components, &flight, mdot, fan_map, hp_map, run.detail.p_meet, mx.pi_bd);
        // The cooled design's throats; its core has no nozzle of its own, so `resize`'s third is the pipe's.
        let core = ft.map_core_mut().expect("two shafts");
        resize(core, &design, f64::INFINITY, HpVane::default());
        core.base.a8 = pipe.a6;
        fit_core(&mut core.base, &pipe);
        let plant = {
            let lip = run.detail.p_meet;
            let mut p = crate::fan_transient::plant(ft.components.engine(gas, lip).with_lip(lip), flight, mdot, fan_map, hp_map, RHO);
            let m = &mut p.inner.inner;
            resize(m, &design, f64::INFINITY, HpVane::default());
            m.base.a8 = pipe.a6;
            crate::mixed_slam::fit_plant(&mut p, &pipe);
            p
        };
        let tap = tap_shares(&design, taps.as_ref());
        let eps_d = design.rows.iter().map(|r| r.share).collect();
        Ok(FlownTwoCooling { ft, plant, design, charge, shares, tap, eps_d, nested: Cell::new(false), fit: None,
                             exhaust: Some((pipe, None)) })
    }

    /// The same engine with an afterburner behind the mixer.
    pub fn with_mixed_afterburner(mut self, ab: Afterburner) -> Self {
        let (pipe, fit) = self.exhaust.as_mut().expect("a mixed exhaust");
        *fit = Some(pipe.fit(self.design.mixed.as_ref().expect("a mixed design"), ab));
        self
    }

    /// The steady point; with an afterburner fitted: unlit, its dry throat.
    pub fn try_mixed_point(&self, fl: &FlightCondition, tt4: f64) -> Result<TwoCooledPoint, Abort> {
        let (pipe, fit) = self.exhaust.as_ref().expect("a mixed exhaust");
        let dry = fit.map(|f| f.dry());
        let at = |t: f64| self.mixed_point(fl, t, dry.as_ref(), (pipe.mixer.m_core, 0.02));
        at(tt4).map_err(|e| name_the_edge(tt4, e, |t| at(t).map(|_| ())))
    }

    /// The point with the afterburner lit, and the DRY engine beside it.
    pub fn try_mixed_lit(&self, fl: &FlightCondition, tt4: f64, throat: Throat) -> Result<(TwoCooledPoint, TwoCooledPoint), Abort> {
        let (pipe, fit) = self.exhaust.as_ref().expect("a mixed exhaust");
        let dry = self.try_mixed_point(fl, tt4)?;
        // *Match* keeps the dry engine's inside; *Held* has one of its own.
        let own = RefCell::new(None);
        let lit = light(pipe, fit.as_ref().expect("an afterburner is fitted"), dry.mixed.as_ref().expect("a mixed point"), fl, throat, |b, from| {
            let p = self.mixed_point(fl, tt4, Some(b), from)?;
            let m = p.mixed.clone().expect("a mixed point");
            *own.borrow_mut() = Some(p);
            Ok(m)
        })?;
        let inside = if throat == Throat::Match { dry.clone() } else { own.into_inner().expect("a held throat is solved") };
        Ok((TwoCooledPoint { point: lit.point.clone(), burnt: lit.burnt, throat: lit.throat, mixed: Some(lit), ..inside }, dry))
    }

    fn mixed_point(&self, fl: &FlightCondition, tt4: f64, behind: Option<&Behind>, from: (f64, f64)) -> Result<TwoCooledPoint, Abort> {
        let pipe = &self.exhaust.as_ref().expect("a mixed exhaust").0;
        let b = &self.core().base;
        let (s0, v0) = b.try_freestream_for(fl)?;
        let face = (s0.tt, b.pi_d_max * ram_recovery(fl.m0) * s0.pt);
        let mut open = vec![false; self.eps_d.len()];
        let mut from = from;
        let mut near: Option<Near> = None;
        let (mut at, x) = loop {
            let closed = pipe.close(behind, fl.p0, from, |m6| {
                let _held = Entering::at(b, m6);
                let cold = || self.settle(fl.p0, tt4, face, &open, self.design_state(face, tt4), None, None);
                // From the last trial; from the design where that does not settle.
                let at = match &near {
                    Some(n) => self.settle(fl.p0, tt4, face, &open, n.0, Some(&n.1), None).or_else(|_| cold()),
                    None => cold(),
                }?;
                near = Some((at.st, at.eps.clone()));
                let (a, s) = self.arriving(&at, &open, face, (s0, v0))?;
                Ok(((at, a), s))
            })?;
            let (m6, (at, a)) = (closed.m6, closed.core);
            let next = { let _held = Entering::at(b, m6); self.next_valve(fl.p0, tt4, face, &at, &open, None)? };
            let Some(r) = next else { break (at, crate::flown_mixed::Closed { m6, core: a, mixed: closed.mixed, out: closed.out }) };
            open[r] = true;
            (from, near) = ((m6, 0.005), Some((at.st, at.eps)));
        };
        check_shares(&at.eps, tt4)?;
        let (rows, margin) = self.read(&at, &open);
        let m = try_point(&self.ft, pipe, x, fl, tt4, behind)?;
        let mdot = at.p.t.hp.mdot;
        // Moved, not cloned: a clone of the equilibrium gas has forgotten every mixture its turbines froze.
        let gas = at.p.t.own.take().unwrap_or_else(|| b.gas().clone());
        if gas.is_equilibrium() {
            let s4 = m.point.station("4");
            gas.try_freeze_equilibrium(s4.far, s4.tt, s4.pt)?;                  // for the readers of station 4
        }
        Ok(TwoCooledPoint { point: m.point.clone(), rows, open, margin, stages: stages(&at.p.t, mdot), dh_stage: at.p.t.dh, passes: at.passes,
                            gas: Some(Rc::new(gas)), burnt: m.burnt, throat: m.throat, mixed: Some(m) })
    }

    /// A settled core at the pipe's entry, its books checked: what it was doing, and the two streams.
    fn arriving(&self, at: &Settled, open: &[bool], face: (f64, f64), (s0, v0): (FlowState, f64)) -> Result<(Ahead, Arriving), Abort> {
        let b = &self.core().base;
        let Settled { p, st, eps, .. } = at;
        let mdot = p.t.hp.mdot;
        let (rows, _) = self.read(at, open);
        let (stations, s5) = self.to_station_5(p, st, eps, &rows, face, s0);
        let frozen_at = p.t.lp.end.frozen_at;
        let gas = carrying(b.gas(), &frozen_at)?;
        let (sp, hw) = (p.fan.as_ref().expect("a fan"), b.fan.expect("a fan"));
        let s13 = Bypass { eta_f: sp.eta_f, ..hw.bypass }.s13(&stations[1].1, sp.pi_f, sp.alpha, &gas);
        if !gas.is_equilibrium() {
            self.books(&gas, st, &rows, face.0, s5.far, &s5, sp.alpha * (gas.h_c(s13.tt) - gas.h_c(face.0)));
        }
        let ahead = Ahead { stations, v0, mdot, alpha: sp.alpha, s13, pi: p.pi, nu: st.nu, n: [p.map[0].1, p.map[1].1],
                            phi: p.map.map(|(m, n)| m / n) };
        Ok((ahead, Arriving { gas, frozen_at, s5, s13 }))
    }
}
