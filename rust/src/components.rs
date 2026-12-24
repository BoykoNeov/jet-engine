//! The five turbojet components, each a pure transform: `state_in -> state_out`.
//!
//! Port of `turbojet/components.py`, rungs 1-6 (phase 2 of `docs/plans/todo-rust-port.md`).
//! The derivations and the *why* of every term live in `docs/rung2-spec.md` and
//! `docs/rung3-variable-cp.md` § Station equations — read those before this.
//!
//! RUNG 4 — reacting products. The hot-section property calls (Turbine, Nozzle, and the
//! Burner's `h_t`) thread the fuel/air ratio `s.far`, which fixes the reacting composition;
//! CPG and frozen-TPG gases ignore it, so the change is additive. The Burner also carries
//! rung 4's load-bearing new mechanic: because `h_t(Tt4, f)` depends on f for a reacting gas,
//! its fuel balance is IMPLICIT (`f = g(f)`) and solved by fixed-point iteration — collapsing
//! to the rung-3 one-shot when `h_t` is f-independent.
//!
//! RUNG 3 — variable cp(T). Rung 2 made each process real (entropy-generating) on a dual-
//! section CALORICALLY-perfect gas; rung 3 lets cp vary with temperature, so the internal
//! components (Compressor 2->3, Burner 3->4, Turbine 4->5) are written in the gas-table
//! PROPERTY forms: `cp*T -> h(T)`, `pi^g -> ` ratios of `pr(T)`. Those three work in totals
//! only (no velocity), so each reduces to its rung-2 closed form BIT-FOR-BIT on a
//! calorically-perfect section — the reduce-to-ideal gate is untouched. The two
//! velocity<->enthalpy coupling stations (the freestream, in `engine.rs`, and the Nozzle
//! here) are the ONLY places the rounded-R trap forces an explicit CPG/TPG branch.
//!
//! Two efficiency *kinds* show up and must not be conflated
//! (`docs/rung2-spec.md` § The two efficiency kinds):
//!
//! - ISENTROPIC efficiency (`eta_c`, `eta_t`): the real machine hits the same PRESSURE as the
//!   ideal one but at a worse TEMPERATURE. Defined against an IDEAL SUBSTATE (`Tt3s`, `Tt5s`)
//!   computed at the actual pressure ratio.
//! - SPECIFIED total-pressure ratio (`pi_d`, `pi_b`, `pi_n`): a flat fractional pt drop, given
//!   as an input like `pi_c`. No substate, no temperature coupling.
//!
//! Both kinds collapse to rung 1 when set to 1 — which is the reduce-to-ideal gate.
//!
//! CONSERVATION ASSERTS RUN ON EVERY CALL (working contract #4), in every profile — they are
//! the model, not a debugging convenience, which is why `Cargo.toml` never turns them off.
//! The rung-1 isentropic-leg check `Tt_out/Tt_in == (pt_out/pt_in)^g` becomes, for `eta < 1`,
//! a check on the ideal SUBSTATE plus an entropy-generation INEQUALITY on the actual
//! temperature.
//!
//! RUNG 30 — the CHOKED CONVERGENT nozzle ([`Nozzle::convergent`], [`sonic_throat`]) arrived with
//! phase 4 slice H, gated by `tests/rung30.rs`. The default `convergent = false` path is the
//! shipped specified-exit-pressure nozzle, untouched, so every rungs 1-6 number is inert by
//! construction — which is the same order the Python grew it in.
//!
//! RUNG 31's [`choked_mfp`] ARRIVED WITH PHASE 5 SLICE I, and not before. It was held out of
//! phase 2 (§ 5.2) and again out of phase 4 slice H (§ 4.15) on the same checked-not-assumed
//! ground: no rungs 1-30 test references it, so shipping it earlier would have put code into a
//! phase whose gate could not exercise it. `tests/rung31.rs` is that gate.

use crate::gas::{Abort, powp, FlowState, Gas};

/// Inlet total-pressure recovery `eta_r` vs flight Mach (MIL-E-5008B correlation).
///
/// ```text
/// eta_r = 1                        for M0 <= 1   (subsonic: no shock loss modelled)
///       = 1 - 0.075*(M0-1)^1.35    for 1 <= M0 <= 5
///       = 800/(M0^4 + 935)         for M0 > 5
/// ```
///
/// The design-point inlet pressure ratio is `pi_d = pi_d_max * eta_r(M0)`. At `M0 <= 1` (e.g.
/// the rung-1 case at M0 = 0.85) `eta_r = 1`, so the reduce-to-ideal gate is untouched.
///
/// Both powers go through [`powp`]: `M0^4` matches Python's `**` on only 64 % of a measured
/// grid when spelled as a product chain (see [`powp`]'s table) — an integer exponent is not
/// licence to multiply.
pub fn ram_recovery(m0: f64) -> f64 {
    if m0 <= 1.0 {
        return 1.0;
    }
    if m0 <= 5.0 {
        return 1.0 - 0.075 * powp(m0 - 1.0, 1.35);
    }
    800.0 / (powp(m0, 4.0) + 935.0)
}

// =======================================================================================
// Station 0 -> 2. The inlet.
// =======================================================================================

/// Real diffuser: total temperature preserved, total pressure lost.
///
/// Governing equations (`docs/rung2-spec.md` § Station 2):
///
/// ```text
/// Tt2 = Tt0            # any adiabatic, work-free duct conserves Tt
/// pt2 = pi_d * pt0     # SPECIFIED pressure ratio (recovery loss)
/// ```
///
/// Physical justification:
/// - `Tt2 = Tt0` holds for ANY inlet (rung 1 and rung 2 alike): no heat, no shaft work =>
///   total temperature constant. Not an idealisation.
/// - `pt2 = pi_d * pt0` is the rung-2 change. A real inlet loses total pressure to friction
///   and shocks, so `pi_d <= 1` (rung 1 was the `pi_d = 1` special case). `pi_d` is the
///   DESIGN-POINT net recovery, `pi_d_max * ram_recovery(M0)`, a flight-condition input folded
///   in once at the design Mach. It is a SPECIFIED ratio, not efficiency-driven — so there is
///   no ideal substate here and the leg is no longer isentropic; we assert the ratio exactly
///   and `pt2 <= pt0`.
#[derive(Clone, Copy, Debug)]
pub struct Inlet {
    /// Design-point net total-pressure recovery `pt2/pt0`.
    pub pi_d: f64,
}

impl Inlet {
    pub fn new(pi_d: f64) -> Self { Inlet { pi_d } }

    pub fn apply(&self, s: &FlowState, _gas: &Gas) -> FlowState {
        // Total temperature passes through; total pressure drops by the recovery.
        let out = FlowState { tt: s.tt, pt: self.pi_d * s.pt, mdot: s.mdot, far: s.far };

        // Conservation checks, every call (contract #4).
        assert!(out.tt == s.tt, "adiabatic inlet conserves total temperature");
        // SPECIFIED ratio — assert exactly (like the burner/nozzle pressure legs), NOT the
        // isentropic relation: a real inlet generates entropy, pt drops at constant Tt.
        // Exact-by-construction here, but it guards the pt-update line.
        assert!((out.pt - self.pi_d * s.pt).abs() < 1e-9 * s.pt, "inlet pt2 != pi_d*pt0");
        assert!(out.pt <= s.pt * (1.0 + 1e-12), "recovery cannot raise total pressure");
        assert!(out.mdot == s.mdot && out.far == s.far, "inlet adds no mass or fuel");
        out
    }
}

// =======================================================================================
// Station 2 -> 3. The compressor.
// =======================================================================================

/// Real compression: pressure ratio `pi_c`, plus ONE efficiency knob.
///
/// Two efficiency knobs, MUTUALLY EXCLUSIVE (`docs/rung2b-polytropic.md` § API):
/// - ISENTROPIC `eta_c` (rung 2): actual exit measured against an ideal substate.
/// - POLYTROPIC `e_c` (rung 2b): the per-stage efficiency, native in the path.
///
/// Pass one or neither (neither => ideal); a non-default `eta_c` AND an `e_c` is
/// contradictory — they are alternatives, not composable — and panics.
///
/// Governing equations, cold-section property functions `h_c`/`pr_c`:
///
/// ```text
/// pt3   = pi_c * pt2
/// Tt3s  = T_from_pr_c( pr_c(Tt2) * pi_c )              # IDEAL substate at pt3 (pr ratio)
///   ISENTROPIC knob (eta on ENTHALPY, not delta-T):
/// h3    = h_c(Tt2) + (h_c(Tt3s) - h_c(Tt2))/eta_c
/// Tt3   = T_from_h_c(h3)
///   POLYTROPIC knob:
/// Tt3   = T_from_pr_c( pr_c(Tt2) * pi_c**(1/e_c) )     # the pr exponent carries the loss
/// ```
///
/// Physical justification: the compressor reaches `pt3` either way — the pressure ratio is the
/// design knob. The IDEAL substate `Tt3s` is the temperature a perfect (isentropic)
/// compression to `pt3` would reach; the gas-table relation says that is ONE pr ratio,
/// `pr(Tt3s) = pr(Tt2)*pi_c`. A real machine spends MORE work to get there, so `Tt3 > Tt3s`;
/// the gap is wasted work the turbine must STILL repay across the shaft — losses cost fuel.
/// The isentropic efficiency is fundamentally an ENTHALPY ratio (ideal work / actual work);
/// rung 2's `Tt3 = Tt2 + (Tt3s-Tt2)/eta_c` was the constant-cp shadow of the h form. The
/// polytropic knob folds the loss into the pr exponent `pi_c^(1/e_c)` — the per-stage
/// relation, integrated — so `Tt3` comes out DIRECTLY and `Tt3s` is just a diagnostic. At
/// `eta_c = 1` (or `e_c = 1`), `Tt3 = Tt3s` and this is rung 1 exactly. Cold-section
/// properties apply: this is fresh air, pre-combustion. On a CPG section every line collapses
/// to the rung-2 closed form bit-for-bit (`pr_c` uses `gc`; the h-ratio cancels cp).
#[derive(Clone, Copy, Debug)]
pub struct Compressor {
    /// Pressure ratio `pt3/pt2` (design knob).
    pub pi_c: f64,
    /// Isentropic (adiabatic) efficiency, <= 1.
    pub eta_c: f64,
    /// Polytropic (small-stage) efficiency, <= 1. `None` => use `eta_c`.
    pub e_c: Option<f64>,
}

impl Compressor {
    /// Panics on the contradictory knob pair, exactly where Python raises `ValueError`. The
    /// project's contract already makes physical violations `assert!`s; a contradictory build
    /// is the same class of programming error, and keeping it a panic is what lets
    /// `build_turbojet` return an `Engine` rather than a `Result` that every rung would thread.
    pub fn new(pi_c: f64, eta_c: f64, e_c: Option<f64>) -> Self {
        assert!(!(e_c.is_some() && eta_c != 1.0),
                "Compressor: set eta_c (isentropic) OR e_c (polytropic), not both");
        Compressor { pi_c, eta_c, e_c }
    }

    pub fn apply(&self, s: &FlowState, gas: &Gas) -> FlowState {
        let pt3 = self.pi_c * s.pt;
        // IDEAL substate at pt3 via the gas-table pr ratio (both knobs).
        let tt3s = gas.t_from_pr_c(gas.pr_c(s.tt) * self.pi_c);
        let tt3 = match self.e_c {
            // POLYTROPIC (rung 2b): actual exit DIRECTLY — pi_c^(1/e_c) carries the loss.
            Some(e_c) => gas.t_from_pr_c(gas.pr_c(s.tt) * powp(self.pi_c, 1.0 / e_c)),
            // ISENTROPIC (rung 2): efficiency on ENTHALPY, then invert h_c for Tt3.
            None => {
                let h3 = gas.h_c(s.tt) + (gas.h_c(tt3s) - gas.h_c(s.tt)) / self.eta_c;
                gas.t_from_h_c(h3)
            }
        };
        let out = FlowState { tt: tt3, pt: pt3, mdot: s.mdot, far: s.far };

        // Conservation checks, every call (contract #4).
        // (1) The IDEAL SUBSTATE is isentropic: pr(Tt3s)/pr(Tt2) == pi_c. This is the rung-1
        //     leg check in pr form, on the substate so it stays valid for eta_c < 1. It
        //     cross-checks the Tt3s line against the pt3 line. Exact by construction (Tt3s
        //     was solved from exactly this).
        assert!((gas.pr_c(tt3s) / gas.pr_c(s.tt) - self.pi_c).abs() < 1e-9 * self.pi_c,
                "compressor substate not isentropic");
        // (2) Entropy generated: the real exit is no cooler than the ideal one. Exact equality
        //     at eta_c = 1; a strict gap for eta_c < 1. This exercises eta_c AND rejects an
        //     invalid e_c > 1 (which would imply Tt3 < Tt3s), so the polytropic knob needs no
        //     separate range guard.
        assert!(tt3 >= tt3s - 1e-9 * tt3, "compressor must generate entropy: Tt3 >= Tt3s");
        // (3) Polytropic cross-check (rung 2b): the implied isentropic efficiency — an
        //     ENTHALPY ratio — read off the realised states. On a CPG section it must equal the
        //     closed-form e_c -> eta_c conversion (to 1e-9, the same gate the equivalence test
        //     pins once). On a TPG section that closed form does not exist, so assert instead
        //     that the enthalpy-ratio efficiency is a valid (0, 1].
        if let Some(e_c) = self.e_c {
            let eta_c_implied =
                (gas.h_c(tt3s) - gas.h_c(s.tt)) / (gas.h_c(tt3) - gas.h_c(s.tt));
            if gas.cold_is_cpg() {
                let gc = gas.g_c();
                let eta_c_closed =
                    (powp(self.pi_c, gc) - 1.0) / (powp(self.pi_c, gc / e_c) - 1.0);
                assert!((eta_c_implied - eta_c_closed).abs() < 1e-9 * eta_c_closed,
                        "compressor implied eta_c != closed-form polytropic conversion");
            } else {
                assert!(0.0 < eta_c_implied && eta_c_implied <= 1.0 + 1e-9,
                        "compressor implied eta_c out of (0,1]");
            }
        }
        assert!(out.mdot == s.mdot && out.far == s.far, "compressor adds no mass or fuel");
        out
    }
}

// =======================================================================================
// Station 3 -> 4. The burner.
// =======================================================================================

/// Heat addition to `Tt4`, with combustion and pressure loss.
///
/// Governing equations (`docs/rung4-reacting-products.md` § Station 4):
///
/// ```text
/// pt4 = pi_b * pt3                                                  # combustor pt loss
/// f   : solve f = (h_t(Tt4,f) - h_c(Tt3)) / (eta_b*hPR - h_t(Tt4,f))   # fixed point
/// ```
///
/// Physical justification:
/// - f comes from a steady-flow energy balance that spans the cold->hot hand-off and books
///   incomplete combustion via `eta_b`:
///   `mdot_air*h_c(Tt3) + eta_b*mdot_fuel*hPR = (mdot_air + mdot_fuel)*h_t(Tt4,f)`.
///   Divide by `mdot_air`, set `f = mdot_fuel/mdot_air`, solve. The products are HOT-section
///   gas and the fuel chemical energy is discounted by `eta_b < 1`. THE BURNER IS THE ONE
///   PLACE ENTHALPY CROSSES SECTIONS (hot `h_t(Tt4)` minus cold `h_c(Tt3)`), so both sections
///   must share the SAME enthalpy datum `h(0)=0` — see `gas.rs`'s `antideriv_h`. At `h = cp*T`
///   this is rung 2's `f = (cpt*Tt4 - cpc*Tt3)/(eta_b*hPR - cpt*Tt4)` bit-for-bit.
/// - THE IMPLICIT SOLVE (rung 4's load-bearing new mechanic). For a REACTING gas
///   `h_t(Tt4, f)` depends on the composition, hence on f, so f appears on BOTH sides:
///   `f = g(f)`. Over the lean range the products' cp differs from air's by only a few percent
///   and enters `h_t` through the ~`f/(1+f)` mass weight, so `|g'(f)| << 1` — g is a
///   contraction and simple fixed-point iteration converges linearly (factor ~0.1, a handful
///   of steps). For a CPG or frozen-TPG gas `h_t` is f-independent, so g is constant and the
///   loop returns the rung-3 one-shot in two passes — reduce-to-ideal untouched. The residual
///   is a STANDING assert (rung-4 gate 3).
/// - FORK B (rung 5): heat release DERIVED, not assumed. A Fork-B gas carries each species'
///   formation enthalpy; `hPR` is SET to the LHV that falls out of them, so the identical
///   fixed point now solves the absolute-enthalpy balance. Because the released chemical
///   energy is IDENTICALLY `f*LHV` for complete combustion, this is rung-4 Fork A with
///   `hPR := LHV` — the solve and asserts are unchanged bar the extra Fork-B closure check.
/// - `pt4 = pi_b * pt3`: a real combustor drops total pressure (friction + Rayleigh
///   heat-addition loss), `pi_b <= 1`. SPECIFIED ratio, asserted exactly.
/// - This leg is NOT isentropic (adding heat raises entropy), so — as in rung 1 — there is no
///   pr-ratio check here; pt is set by `pi_b`, not by `ds = 0`.
#[derive(Clone, Copy, Debug)]
pub struct Burner {
    /// Turbine-inlet (peak) total temperature, K.
    pub tt4: f64,
    /// Combustion efficiency, <= 1.
    pub eta_b: f64,
    /// Combustor total-pressure ratio `pt4/pt3`, <= 1.
    pub pi_b: f64,
}

impl Burner {
    /// Fixed-point relative residual — well below the anchor tolerances.
    const FP_TOL: f64 = 1e-12;
    /// Step cap (measured ~11 steps to 1e-12 from a cold seed).
    const FP_MAX: usize = 100;

    pub fn new(tt4: f64, eta_b: f64, pi_b: f64) -> Self { Burner { tt4, eta_b, pi_b } }

    pub fn apply(&self, s: &FlowState, gas: &Gas) -> FlowState {
        // Rung guard: a single burner is the only fuel source, so the gas arrives as dry air
        // (far == 0) and the balance may book s.mdot as pure air.
        assert!(s.far == 0.0, "burner assumes dry air at entry (far == 0)");

        let pt4 = self.pi_b * s.pt;

        let f = if gas.is_equilibrium() {
            // RUNG 6 — dissociating products. The rung-4/5 fixed point is DERIVED from
            // complete combustion; with dissociation hPR is not the true release, so it is
            // replaced by a ROOT-FIND (bisection) on the scale-B absolute-enthalpy balance,
            // the equilibrium composition re-solved at each trial f. The equilibrium f is a
            // small (+~0.15 %) correction to the Fork-B f — negligible at the lean,
            // high-pressure design point.
            self.solve_equilibrium(s.tt, pt4, gas)
        } else {
            let h3 = gas.h_c(s.tt);                 // cold-air enthalpy in (f-independent)
            // FIXED-POINT solve of f = g(f). Seeded from f = 0 (composition = pure air), so
            // the first pass IS the rung-3 frozen-composition estimate; subsequent passes
            // re-evaluate h_t at the updated composition. h_t(Tt4, f) crosses the cold->hot
            // section boundary -> both share the h(0)=0 datum (see the docstring).
            let mut f = 0.0f64;
            let mut ok = false;
            for _ in 0..Self::FP_MAX {
                let h4 = gas.h_t(self.tt4, f);      // hot-products enthalpy at the current f
                let f_new = (h4 - h3) / (self.eta_b * gas.hpr() - h4);
                let converged = (f_new - f).abs() <= Self::FP_TOL * f_new;
                f = f_new;
                if converged {
                    ok = true;
                    break;
                }
            }
            // STANDING conservation assert (rung-4 gate 3): the contraction must close.
            assert!(ok, "burner fixed point f=g(f) did not converge in {} steps", Self::FP_MAX);
            f
        };

        let mdot4 = s.mdot * (1.0 + f);
        let out = FlowState { tt: self.tt4, pt: pt4, mdot: mdot4, far: f };

        // Conservation checks, every call (contract #4).
        assert!((out.mdot - s.mdot * (1.0 + out.far)).abs() < 1e-9 * s.mdot,
                "burner mass: mdot_out != mdot_in*(1 + f)");
        let mdot_fuel = out.mdot - s.mdot;

        if gas.is_equilibrium() {
            // RUNG 6 closure: FREEZE the station-4 equilibrium mixture for the whole
            // downstream cycle, then close the SCALE-B absolute-enthalpy balance on it (per
            // mol air) — the datum that reduces to Fork B when dissociation is off.
            let comp = gas.freeze_equilibrium(f, self.tt4, pt4);
            let n_fuel = gas.n_fuel_per_air(f);
            let react_abs = gas.h_air_abs_b(s.tt) + n_fuel * gas.hf_fuel_molar();
            let prod_abs = gas.h_products_abs_b(&comp, self.tt4);
            let loss = (1.0 - self.eta_b) * n_fuel * gas.lhv_molar();
            assert!((react_abs - (prod_abs + loss)).abs() < 1e-6 * prod_abs.abs(),
                    "rung-6 equilibrium burner balance: h_air + n_f*hf != Σ n_i h_i + loss");
            // Atom conservation (C/H/O) is a standing assert inside the equilibrium solve.
        } else {
            // Energy balance in enthalpy with eta_b, at the CONVERGED f (h_t evaluated at the
            // burned-gas composition). f is solved FROM this, so a converged run satisfies it;
            // it cross-checks the Tt4 / mdot / far lines and the fixed point.
            let h3 = gas.h_c(s.tt);
            let lhs = s.mdot * h3 + self.eta_b * mdot_fuel * gas.hpr();
            let rhs = out.mdot * gas.h_t(out.tt, f);
            assert!((lhs - rhs).abs() < 1e-6 * rhs, "burner energy balance violated");
            // FORK B (rung 5): the SAME f, re-derived on ABSOLUTE (formation) enthalpies. For
            // a Fork-B gas hPR was SET to the LHV derived from formation enthalpies, so the
            // solve above IS the derived-heat-release balance. Here we (1) check the LHV fell
            // out at the calibration value and (2) close the absolute balance explicitly — the
            // formation bookkeeping shown and checked on every run (rung-5 gates 2 and 4).
            if gas.is_fork_b() {
                assert!((gas.lhv() - gas.hpr()).abs() < 1e-6 * gas.hpr(),
                        "Fork B: derived LHV != hPR slot");
                let react_abs = s.mdot * gas.h_c_abs(s.tt) + mdot_fuel * gas.hf_fuel_mass();
                let prod_abs = out.mdot * gas.h_t_abs(out.tt, f);
                // Incomplete-combustion loss.
                let loss = (1.0 - self.eta_b) * mdot_fuel * gas.lhv();
                assert!((react_abs - (prod_abs + loss)).abs() < 1e-6 * rhs,
                        "Fork B absolute-enthalpy balance: Σ N h̄ react != Σ N h̄ prod + loss");
            }
        }
        // SPECIFIED pressure ratio (near-tautological, but it guards the pt4 line and becomes
        // load-bearing once pi_b < 1 tilts pt4 below pt3).
        assert!((out.pt - self.pi_b * s.pt).abs() < 1e-9 * s.pt, "burner pt4 != pi_b*pt3");
        out
    }

    /// Root-find f on the rung-6 SCALE-B absolute-enthalpy balance (per mol air):
    ///
    /// ```text
    /// h_air_B(Tt3) + n_fuel*hf_fuel = Σ_i n_i(f)*h_i_B(Tt4) + (1-eta_b)*n_fuel*LHV
    /// ```
    ///
    /// with `n_i(f)` the CHEMICAL-EQUILIBRIUM composition at `(f, Tt4, pt4)` — dissociation
    /// included — re-solved every trial. Bisection on f in `[0, f_stoich)`: the balance
    /// residual (react - prod - loss) rises through zero with f (more fuel -> hotter / more
    /// product enthalpy), so a bracketed root is guaranteed. See `docs/rung6-spec.md`.
    ///
    /// The bracket-width test sits AFTER the residual is computed, exactly as the Python
    /// does. That costs one final equilibrium solve whose result is discarded — kept because
    /// the loop's stopping rule is what decides which f is returned, and phase 1 measured
    /// stopping rules to be the port's whole residual risk (`todo-rust-port.md` § 4.1).
    pub fn solve_equilibrium(&self, tt3: f64, pt4: f64, gas: &Gas) -> f64 {
        self.try_solve_equilibrium(tt3, pt4, gas).unwrap_or_else(|e| panic!("{}", e.0))
    }

    /// The FALLIBLE twin of [`solve_equilibrium`](Self::solve_equilibrium) — see [`Abort`].
    ///
    /// **This is the site § 5.4 (f) missed.** Rung 31's `solve_f` calls it on every pass of the
    /// joint `(f, pt4)` fixed point, and it reaches the equilibrium Newton *directly* rather
    /// than through `Gas::freeze_equilibrium` — so the dump behind (f) could not see it. It
    /// raises on five cells that go on to bracket, moving the low bracket as far as 0.35.
    ///
    /// Its OWN 200-step guard stays an `assert!` and that is a measurement, not an oversight:
    /// over the recorded sweep it never fires. Only the Newton beneath it does.
    ///
    /// **2026-10-05 — those five cells no longer raise here.** They were the equilibrium
    /// Newton's `-80` floor (see `gas.rs`), not the burner; with the floor lowered the march
    /// reaches the same matched points from `0.15`, bit-identical. What the floor had been
    /// HIDING is the refusal below: at `M0 = 2` the ram-heated `Tt3` exceeds a 500 / 600 K
    /// `Tt4`, no `f >= 0` closes the balance, and the bisection pins at `f ~ 4e-25`. That was
    /// caught only by `apply`'s balance `assert!` — a PANIC on a route where the Newton's
    /// `Abort` had been skippable, so rung 41's scans would have crashed on it. It is returned
    /// here as an `Abort` with `apply`'s own message, gated so it can fire only where that
    /// assert would: the bracket never left `f = 0` AND the balance is open. Measured past the
    /// gates' grids (single- and two-spool, `M0` 0–3, `Tt4` 400–1200 K): 34 firings, and at
    /// every one the OLD code (floor -80, no refusal) failed too — it rejects nothing Python
    /// accepted, on that sweep.
    ///
    /// `pub` (like [`sonic_throat_bisect`]) so a gate can reach it without a later visibility
    /// churn — rung 31's `solve_f` is its only production caller besides `apply`.
    pub fn try_solve_equilibrium(&self, tt3: f64, pt4: f64, gas: &Gas) -> Result<f64, Abort> {
        let h_air = gas.h_air_abs_b(tt3);
        let (mut lo, mut hi) = (0.0f64, gas.f_stoich_lean() * (1.0 - 1e-6)); // lean bracket
        let mut f = 0.0f64;
        let mut ok = false;
        let (mut res_last, mut prod_last) = (0.0f64, 0.0f64);
        for _ in 0..Self::FP_MAX {
            f = 0.5 * (lo + hi);
            let comp = gas.try_equilibrium_composition(f, self.tt4, pt4)?;
            let n_fuel = gas.n_fuel_per_air(f);
            let prod = gas.h_products_abs_b(&comp, self.tt4);
            let res = h_air + n_fuel * gas.hf_fuel_molar()
                - prod
                - (1.0 - self.eta_b) * n_fuel * gas.lhv_molar();
            (res_last, prod_last) = (res, prod);
            if hi - lo <= Self::FP_TOL * (f + 1e-12) {
                ok = true;
                break;
            }
            if res < 0.0 {
                lo = f;      // reactant enthalpy below product -> more fuel
            } else {
                hi = f;
            }
        }
        assert!(ok, "rung-6 burner root-find did not converge in {} steps", Self::FP_MAX);
        if lo == 0.0 && !(res_last.abs() < 1e-6 * prod_last.abs()) {
            return Err(Abort(
                "rung-6 equilibrium burner balance: h_air + n_f*hf != Σ n_i h_i + loss".to_string()));
        }
        Ok(f)
    }
}

// =======================================================================================
// Station 4 -> 5. The turbine.
// =======================================================================================

/// THE KEYSTONE: its work is *set* by the compressor it drives.
///
/// Two efficiency knobs, mutually exclusive (see [`Compressor`]): ISENTROPIC `eta_t` (rung 2)
/// or POLYTROPIC `e_t` (rung 2b). Pass one or neither.
///
/// Governing equations, hot-section `h_t`/`pr_t`. The engine computes `delta_h` from the
/// enthalpy, mechanical-efficiency shaft balance — INDEPENDENT of turbine efficiency — and
/// hands it in:
///
/// ```text
/// delta_h = (h_c(Tt3) - h_c(Tt2)) / (eta_m*(1 + f))    # (engine-owned)
/// Tt5     = T_from_h_t( h_t(Tt4) - delta_h )           # actual exit (shaft-set)
///   ISENTROPIC knob:
/// h5s     = h_t(Tt4) - delta_h/eta_t                   # IDEAL-work enthalpy
/// Tt5s    = T_from_h_t(h5s);  pt5 = pt4 * pr_t(Tt5s)/pr_t(Tt4)
///   POLYTROPIC knob (Tt5 already known, so pt5 comes DIRECTLY):
/// pt5     = pt4 * (pr_t(Tt5)/pr_t(Tt4))**(1/e_t)       # per-stage relation, integrated
/// Tt5s    = T_from_pr_t( pr_t(Tt4)*(pt5/pt4) )         # diagnostic substate at pt5
/// ```
///
/// Physical justification:
/// - `delta_h` is NOT free — the shaft sets it. The turbine here just gives up that enthalpy;
///   `Tt5` follows by inverting `h_t`. Rung 2's `delta_Tt = cpc*(Tt3-Tt2)/(eta_m*(1+f)*cpt)`
///   was the constant-cp shadow of this enthalpy balance.
/// - `eta_t < 1` means the real expansion yields LESS pressure drop per unit work: to reach
///   `pt5` the gas would isentropically have to fall to a LOWER temperature `Tt5s < Tt5`. So
///   `pt5` is fixed by the ideal substate `Tt5s` (one pr ratio), and the actual exit `Tt5`
///   sits above it — that gap is the turbine's entropy generation. At `eta_t = 1`,
///   `Tt5s = Tt5` and this is rung 1. Hot-section properties apply: this is combustion gas.
/// - The POLYTROPIC knob needs no substate to get `pt5`: with `Tt5` fixed by the shaft, the
///   per-stage pr relation maps `Tt5 -> pt5` directly. That is why polytropic is the natural
///   TURBINE knob — no provisional pass to recover `tau_t`. `Tt5s` then falls out of `pt5` as
///   a diagnostic. On a CPG section every line collapses to the rung-2 closed form bit-for-bit.
///
/// Design note (unchanged from rung 1): the ENGINE owns the shaft balance and its closure
/// assert (it needs `Tt2`/`Tt3`, which the turbine never sees). This `apply` diverges from the
/// bare `(state, gas)` to take `delta_h` — saying IN THE TYPE that it cannot run free-standing.
#[derive(Clone, Copy, Debug)]
pub struct Turbine {
    /// Isentropic (adiabatic) efficiency, <= 1.
    pub eta_t: f64,
    /// Polytropic (small-stage) efficiency, <= 1. `None` => use `eta_t`.
    pub e_t: Option<f64>,
}

impl Turbine {
    pub fn new(eta_t: f64, e_t: Option<f64>) -> Self {
        assert!(!(e_t.is_some() && eta_t != 1.0),
                "Turbine: set eta_t (isentropic) OR e_t (polytropic), not both");
        Turbine { eta_t, e_t }
    }

    /// Expand from station 4 by a *given* enthalpy drop `delta_h`.
    ///
    /// `delta_h` comes from the engine's enthalpy + `eta_m` shaft balance (it alone holds the
    /// compressor states and f) and is INDEPENDENT of turbine efficiency, so
    /// `Tt5 = T_from_h_t(h_t(Tt4) - delta_h)` is known before any knob.
    pub fn apply(&self, s: &FlowState, gas: &Gas, delta_h: f64) -> FlowState {
        // Hot-section gas: EVERY h_t/pr_t/T_from_*_t call threads s.far (station 4's fuel/air
        // ratio) so a reacting gas uses the burned-products composition; for CPG/frozen-TPG
        // far is ignored and this is bit-for-bit rung 3.
        let f = s.far;
        // Actual exit — shaft-set, knob-free.
        let tt5 = gas.t_from_h_t(gas.h_t(s.tt, f) - delta_h, f);
        let (tt5s, pt5) = match self.e_t {
            Some(e_t) => {
                // POLYTROPIC (rung 2b): pt5 DIRECTLY from the integrated per-stage pr relation
                // (Tt5 is already known), then the substate Tt5s follows from pt5.
                let pt5 = s.pt * powp(gas.pr_t(tt5, f) / gas.pr_t(s.tt, f), 1.0 / e_t);
                let tt5s = gas.t_from_pr_t(gas.pr_t(s.tt, f) * (pt5 / s.pt), f);
                (tt5s, pt5)
            }
            None => {
                // ISENTROPIC (rung 2): ideal-work enthalpy -> substate, pt5 from the pr ratio.
                let h5s = gas.h_t(s.tt, f) - delta_h / self.eta_t;  // lower, eta_t <= 1
                let tt5s = gas.t_from_h_t(h5s, f);
                let pt5 = s.pt * gas.pr_t(tt5s, f) / gas.pr_t(s.tt, f);
                (tt5s, pt5)
            }
        };
        let out = FlowState { tt: tt5, pt: pt5, mdot: s.mdot, far: s.far };

        // Conservation checks, every call (contract #4).
        // (1) A turbine extracts work: enthalpy must fall. Catches a sign error or a bad
        //     delta_h handed in (the structural checks below derive pt5 from the substate, so
        //     they hold for ANY delta_h — which is exactly why this one is needed).
        assert!(delta_h > 0.0, "turbine must extract work: delta_h > 0");
        // (2) Ideal SUBSTATE is isentropic: pr(Tt5s)/pr(Tt4) == pt5/pt4 (the rung-1 leg check
        //     in pr form, on the substate so it survives eta_t < 1). Holds by construction in
        //     BOTH modes — the polytropic mode derives Tt5s from pt5.
        assert!((gas.pr_t(tt5s, f) / gas.pr_t(s.tt, f) - out.pt / s.pt).abs()
                    < 1e-9 * (out.pt / s.pt),
                "turbine substate not isentropic");
        // (3) Entropy generated: the actual exit is no cooler than the ideal one. Exercises
        //     eta_t AND rejects an invalid e_t > 1 (which would lift Tt5s above Tt5), so the
        //     polytropic knob needs no separate range guard.
        assert!(tt5 >= tt5s - 1e-9 * tt5s.abs(), "turbine must generate entropy: Tt5 >= Tt5s");
        // (4) Polytropic cross-check (rung 2b): the implied isentropic efficiency, an ENTHALPY
        //     ratio. On a CPG section it must equal the closed-form e_t -> eta_t conversion
        //     (tau_t = Tt5/Tt4 is known — the shaft set it — so no provisional pass is needed).
        //     On a TPG section that closed form does not exist, so assert (0, 1] instead.
        if let Some(e_t) = self.e_t {
            let eta_t_implied = (gas.h_t(s.tt, f) - gas.h_t(tt5, f))
                / (gas.h_t(s.tt, f) - gas.h_t(tt5s, f));
            if gas.hot_is_cpg() {
                let tau_t = tt5 / s.tt;
                let eta_t_closed = (1.0 - tau_t) / (1.0 - powp(tau_t, 1.0 / e_t));
                assert!((eta_t_implied - eta_t_closed).abs() < 1e-9 * eta_t_closed,
                        "turbine implied eta_t != closed-form polytropic conversion");
            } else {
                assert!(0.0 < eta_t_implied && eta_t_implied <= 1.0 + 1e-9,
                        "turbine implied eta_t out of (0,1]");
            }
        }
        assert!(out.mdot == s.mdot && out.far == s.far, "turbine adds no mass or fuel");
        out
    }
}

// =======================================================================================
// Station 5 -> 9. The nozzle.
// =======================================================================================

/// The nozzle's output. Diverges from the other components' bare [`FlowState`].
///
/// Its job is the drop from totals to STATIC, and the static exit quantities (`M9`, `T9`,
/// `V9`, `p9`) are not total quantities, so they ride here rather than on a `FlowState`. `p9`
/// is carried because the ENGINE needs it for the pressure-thrust term when the nozzle is not
/// fully expanded (`p9 != p0`).
#[derive(Clone, Copy, Debug)]
pub struct NozzleExit {
    /// Station-9 TOTALS (`Tt9 = Tt5`, `pt9 = pi_n*pt5`).
    pub state: FlowState,
    /// Exit Mach number.
    pub m9: f64,
    /// Exit STATIC temperature, K.
    pub t9: f64,
    /// Exit velocity, m/s.
    pub v9: f64,
    /// Exit STATIC pressure, Pa.
    pub p9: f64,
}

/// Real nozzle: `pi_n` loss, expand to a SPECIFIED exit pressure.
///
/// Governing equations, hot-section properties. Station 9 is the second velocity<->enthalpy
/// coupling station, so — like the freestream — it is one of the only two places the rounded-R
/// trap forces a CPG/TPG branch:
///
/// ```text
/// Tt9 = Tt5                                    # adiabatic: Tt conserved
/// pt9 = pi_n * pt5                             # SPECIFIED nozzle pressure loss
/// p9  : given (default p9 = p_ambient -> fully expanded)
///   CPG (bit-for-bit rung 2; gamma,R-based so the rounded R never collides with cp):
/// M9  = sqrt( ((pt9/p9)^gt - 1) / ((gamma_t-1)/2) )
/// T9  = Tt9 / (1 + (gamma_t-1)/2 * M9^2);   V9 = M9 * sqrt(gamma_t * Rt * T9)
///   TPG (variable cp):
/// T9  = T_from_pr_t( pr_t(Tt9) * (p9/pt9) )    # isentropic total->static, pr ratio
/// V9  = sqrt( 2*(h_t(Tt9) - h_t(T9)) )         # KE IS the enthalpy drop
/// a9  = sqrt( gamma_t(T9) * Rt * T9 );  M9 = V9/a9   # gamma at the LOCAL T9
/// ```
///
/// Physical justification:
/// - `Tt9 = Tt5`: no heat, no shaft work. `pt9 = pi_n*pt5`: a real nozzle loses total pressure
///   (`pi_n <= 1`), a SPECIFIED ratio.
/// - The nozzle expands to whatever back-pressure it is TOLD, `p9`. When `p9 = p0` all of
///   `pt9` is spent (fully expanded — the rung-1 case, the default). When `p9 > p0` (e.g.
///   Mattingly Example 7.1, `p9 = 2*p0`) the jet leaves still pressurised and a PRESSURE-THRUST
///   term appears in `F/mdot`, booked by the engine. `p9` is an INPUT, so this is
///   straight-line — no choke detection (that is rung 30, phase 4).
/// - With `gamma = gamma(T)` the honest TPG statements are: the total->static expansion is
///   isentropic (the pr ratio gives `T9`), the energy that appears as kinetic IS the enthalpy
///   drop, and the Mach number needs the LOCAL sound speed. The energy-split assert is then
///   EXACT by construction — it was loose in rung 2 only because `cp*T` carried the
///   rounded-constant residual.
#[derive(Clone, Copy, Debug)]
pub struct Nozzle {
    /// `p0`, Pa.
    pub p_ambient: f64,
    /// Nozzle pt ratio, <= 1.
    pub pi_n: f64,
    /// `p9` — defaults to `p_ambient` (fully expanded).
    pub p_exit: f64,
    /// RUNG 30: a FIXED CONVERGENT nozzle, which chokes rather than expanding to a given `p9`.
    ///
    /// The default (`false`) is the shipped specified-exit-pressure nozzle, untouched.
    pub convergent: bool,
}

/// RUNG 30. The general (TPG / reacting) sonic-throat solve: bisect `T*` on the residual
///
/// ```text
/// h_t(Tt9, far) - h_t(T*, far)  -  1/2 * gamma_t(T*, far) * R_t * T*
/// ```
///
/// which is monotone in `T*` — the enthalpy drop rises as `T*` falls while the sonic KE falls —
/// so the root is unique and a bracket suffices.
///
/// **Factored out of [`sonic_throat`] deliberately, and the reason is load-bearing.** Rung 30's
/// gate 2a justifies itself as "two genuinely different code paths onto the same M=1 condition",
/// and it runs on a CPG gas — where [`sonic_throat`] takes the closed form. Without an explicit
/// entry point to THIS loop the gate would silently have compared the closed form against itself.
/// That is the same vacuity shape the port has hit from the other direction, so the split stays.
///
/// `h_tt` and `r` are passed in rather than recomputed: they are loop invariants the caller
/// already holds, and sharing them keeps this byte-for-byte the loop that shipped.
pub fn sonic_throat_bisect(gas: &Gas, tt9: f64, far: f64, h_tt: f64, r: f64) -> f64 {
    try_sonic_throat_bisect(gas, tt9, far, h_tt, r).unwrap_or_else(|e| panic!("{}", e.0))
}

/// The FALLIBLE twin of [`sonic_throat_bisect`] — its bracket `assert` as an [`Abort`] carrying
/// the same message, so a marcher that Python lets `except AssertionError` can `break` on it.
pub fn try_sonic_throat_bisect(
    gas: &Gas, tt9: f64, far: f64, h_tt: f64, r: f64,
) -> Result<f64, Abort> {
    let resid = |t: f64| -> f64 { (h_tt - gas.h_t(t, far)) - 0.5 * gas.gamma_t_at(t, far) * r * t };

    let (lo, hi) = (0.5 * tt9, tt9); // T*/Tt ~ 0.85–0.87; safely bracketed
    let flo = resid(lo); // > 0 (big drop), resid(hi) < 0 (no drop)
    check(flo > 0.0 && resid(hi) <= 0.0, || "sonic-throat bracket does not straddle M=1".into())?;
    // The root first, by secant from a Newton step at 0.865·Tt, then the halving replayed around it (`crate::replay`:
    // the same bits). Beside the gas tables' 1000 K join, where cp steps, it is halved in full.
    let f = |t: f64| -> Result<f64, Abort> { Ok(resid(t)) };
    let x0 = 0.865 * tt9;
    let f0 = resid(x0);
    let x1 = x0 + f0 / (gas.cp_t_at(x0, far) + 0.5 * gas.gamma_t_at(x0, far) * r);
    let window = crate::replay::secant(f, x0, f0, x1, lo, hi, 1e-12 * tt9)
        .filter(|x| (x - crate::gas::T_BREAK).abs() > 0.1)
        .map(|x| (x - 2e-12 * tt9, x + 2e-12 * tt9));
    Ok(crate::replay::halve(f, lo, hi, flo, 1e-13 * tt9, 200, window)?.0)
}

/// RUNG 30. The M=1 (choking) exit state of a convergent nozzle: `(T*, p*, V*)`.
///
/// A convergent nozzle can accelerate the flow only to Mach 1 at its throat, and the throat IS the
/// exit. At M=1 the exit velocity equals the local speed of sound:
///
/// ```text
/// V*^2 = 2*( h_t(Tt9) - h_t(T*) )                 # energy: KE is the enthalpy drop
/// V*   = a(T*) = sqrt( gamma_t(T*) * R_t * T* )   # sonic condition M9 = 1
/// ```
///
/// Eliminating `V*` gives one monotone equation in `T*`, then `p* = pt9·pr_t(T*)/pr_t(Tt9)`.
///
/// **THE CPG BRANCH IS SOLVED, NOT SEARCHED.** On a calorically-perfect hot section `h_t = cp·T`
/// and `gamma_t` is constant, so the residual is EXACTLY LINEAR in T and its root is closed-form —
/// the SAME equation, not an approximation of it. The form used is the residual's own root rather
/// than the textbook `2/(γ+1)`, so it stays correct if a CPG section is ever built with
/// `cp ≠ γR/(γ−1)` — the rounded-constants trap gate 2a exists to avoid.
///
/// **`** 0.5` IS A LIBM `pow`, NOT `sqrt`.** The Python spells `V*` as `(...) ** 0.5`, which is a
/// `pow` call and differs from `sqrt` about one point in 670 — the exact trap phase 2 was caught
/// by. It is [`powp`] here. Note the CONTRAST with rung 26's `math.sqrt(J)`, which really is the
/// sqrt instruction: the rule is per-site and cannot be applied by habit.
/// # The bracket `assert` is an [`Abort`] in [`try_sonic_throat`] — the divergence is CLOSED
///
/// Python's `_sonic_throat` raises `AssertionError`, and its callers that march (rung 35's
/// `integrate_fuel`, rung 43's, every `except AssertionError: break` in the ladder) CATCH it and
/// end the trajectory cleanly. Until the phase-8 pre-repair this function was the only spelling,
/// its `assert!` a `panic!` that unwound straight past the `Result<_, Abort>` chain built to model
/// exactly that (measured at slice T step 1: a degenerate rung-35 march at ~25x design fuel, where
/// Python returns an EMPTY trajectory and Rust crashed).
///
/// **THE REPAIR (phase 8, step 0):** [`try_sonic_throat`] / [`try_sonic_throat_bisect`] /
/// [`try_choked_mfp`] return [`Abort`] with Python's message byte-for-byte, and every call site
/// REACHABLE from a `Result` chain was converted — classified by what each site can reach, not by
/// its enclosing name (the turbine-solve hook and [`Nozzle::try_apply`] included). The three
/// infallible spellings remain as wrappers that panic with the same message, for the callers no
/// Python `except` sits above. The census and the reverse check are in the plan, § 8.0.
pub fn sonic_throat(gas: &Gas, tt9: f64, pt9: f64, far: f64) -> (f64, f64, f64) {
    try_sonic_throat(gas, tt9, pt9, far).unwrap_or_else(|e| panic!("{}", e.0))
}

/// The FALLIBLE twin of [`sonic_throat`] — see [`Abort`].
pub fn try_sonic_throat(gas: &Gas, tt9: f64, pt9: f64, far: f64) -> Result<(f64, f64, f64), Abort> {
    let r = gas.r_t_at(far);
    let h_tt = gas.h_t(tt9, far);

    let tstar = if gas.hot_is_cpg() {
        let t = h_tt / (gas.cp_t_at(tt9, far) + 0.5 * gas.gamma_t_at(tt9, far) * r);
        // The bracket the bisection asserted, kept as a check but paid for in arithmetic rather
        // than in gas calls: a physical sonic throat sits at T*/Tt ~ 0.85–0.87.
        check(0.5 * tt9 < t && t < tt9,
              || "CPG sonic-throat root outside the physical bracket".into())?;
        t
    } else {
        // `h_tt` and `r` are the section's own at `tt9`, so the throat is a function of `tt9` and the section.
        thread_local! { static LAST: crate::gas::Remembered = const { crate::gas::NOTHING_YET }; }
        match gas.hot_id(far) {
            Some(id) => crate::gas::remembered(&LAST, tt9, id, || try_sonic_throat_bisect(gas, tt9, far, h_tt, r))?,
            None => try_sonic_throat_bisect(gas, tt9, far, h_tt, r)?,
        }
    };
    let pstar = pt9 * gas.pr_t(tstar, far) / gas.pr_t(tt9, far);
    let vstar = powp(2.0 * (h_tt - gas.h_t(tstar, far)), 0.5);
    Ok((tstar, pstar, vstar))
}

/// RUNG 31. The sonic (M = 1) mass-flow parameter of the hot gas: `MFP* = mdot*sqrt(Tt)/(A*pt)`.
///
/// A choked throat passes a FIXED corrected mass flow per unit area. Writing `mdot = rho*·V*·A`
/// at the sonic throat and dividing by `A·pt/sqrt(Tt)` (with `rho* = p*/(R_t·T*)`):
///
/// ```text
/// MFP*(Tt, far) = rho*·V*·sqrt(Tt)/pt = (p*/(R_t·T*))·V*·sqrt(Tt)/pt
/// ```
///
/// **The key property: `MFP*` is PRESSURE-LEVEL-INDEPENDENT.** The sonic throat state
/// (`T*`, `p*/pt`, `V*`) comes from ISENTROPIC ratios off `(Tt, pt)` — `p*/pt = pr_t(T*)/pr_t(Tt)`
/// does not depend on the `pt` level — so `MFP*` is a function of `Tt` and composition ALONE.
/// That is exactly what lets it serve as a fixed hardware constant off-design, and it is what
/// rung 31's two choke constraints are built on. Slice H measured the same property one rung
/// early: its `6 × 4` throat grid held SIX roots, not 24, because the residual contains no
/// pressure at all.
///
/// Computed EXACTLY from rung 30's [`sonic_throat`] — no closed-form gamma approximation. On a
/// CPG gas it equals the textbook `sqrt(gamma/R)·(2/(gamma+1))^((gamma+1)/(2(gamma-1)))`.
///
/// **`Tt ** 0.5` IS A LIBM `pow`, NOT `sqrt`** — [`powp`], per the split rule in `lib.rs`. This
/// site was pre-registered as a trap before the port was written (`todo-rust-port.md` § 5.4, P4)
/// precisely because a `sqrt` here would be a silent one-bit defect that a tolerance would hide.
pub fn choked_mfp(gas: &Gas, tt: f64, far: f64) -> f64 {
    try_choked_mfp(gas, tt, far).unwrap_or_else(|e| panic!("{}", e.0))
}

/// The FALLIBLE twin of [`choked_mfp`] — [`try_sonic_throat`]'s [`Abort`] passed through.
pub fn try_choked_mfp(gas: &Gas, tt: f64, far: f64) -> Result<f64, Abort> {
    Ok(try_choked_mfp_throat(gas, tt, far)?.0)
}

/// [`try_choked_mfp`] and the throat temperature `T*` it was read at.
pub(crate) fn try_choked_mfp_throat(gas: &Gas, tt: f64, far: f64) -> Result<(f64, f64), Abort> {
    // pt cancels in the ratio p*/pt, so any positive pt gives the same MFP*; use 1.0.
    let (tstar, pstar, vstar) = try_sonic_throat(gas, tt, 1.0, far)?;
    let r = gas.r_t_at(far);
    let rho_over_pt = pstar / (r * tstar); // = (p*/pt)/(R·T*), the pt-independent group
    Ok((rho_over_pt * vstar * powp(tt, 0.5), tstar))
}

/// The halving both turbine choke matches run (rungs 31 and 38), replayed around a root found first: the same bits, the
/// same count of halvings, a third of the evaluations (`crate::replay`). `resid(pi_t)` gives the residual
/// `pi_t/sqrt(tau_t) - rhs`, `sqrt(tau_t)` and the downstream throat's `T*`; the right side hardly moves with `pi_t`, so
/// `rhs·sqrt(tau_t)` is a good second trial. Where `T*` sits beside the gas tables' 1000 K join it is halved in full.
pub(crate) fn replay_choke_match(
    resid: &impl Fn(f64) -> Result<(f64, f64, f64), Abort>, gas: &Gas, lo: f64, hi: f64, flo: f64, tol: f64, max: usize,
) -> Result<(f64, u64), Abort> {
    let tstar = std::cell::Cell::new(f64::NAN);
    let f = |x: f64| -> Result<f64, Abort> {
        let (r, _, t) = resid(x)?;
        tstar.set(t);
        Ok(r)
    };
    // The window's half-width, at least ten times the residual's own roughness: on a table gas the temperature inversions
    // stop within 1e-11 of `T`, which was measured to reach the root at ~1e-11 (a window of 1e-12 moved last digits); the
    // perfect gas inverts in closed form.
    let half = if gas.hot_is_cpg() { 1e-12 } else { 1e-10 };
    let x0 = 0.6;
    let window = resid(x0).ok()
        .and_then(|(f0, root_tau, _)| crate::replay::secant(f, x0, f0, x0 - f0 * root_tau, lo, hi, 0.25 * half))
        .filter(|_| gas.hot_is_cpg() || (tstar.get() - crate::gas::T_BREAK).abs() > 0.1)
        .map(|x| (x - half, x + half));
    crate::replay::halve(f, lo, hi, flo, tol, max, window)
}

impl Nozzle {
    pub fn new(p_ambient: f64, pi_n: f64, p_exit: Option<f64>) -> Self {
        Nozzle { p_ambient, pi_n, p_exit: p_exit.unwrap_or(p_ambient), convergent: false }
    }

    /// RUNG 30's convergent nozzle — the flow decides `p9`.
    pub fn convergent(p_ambient: f64, pi_n: f64) -> Self {
        Nozzle { p_ambient, pi_n, p_exit: p_ambient, convergent: true }
    }

    pub fn apply(&self, s: &FlowState, gas: &Gas) -> NozzleExit {
        self.try_apply(s, gas).unwrap_or_else(|e| panic!("{}", e.0))
    }

    /// The FALLIBLE twin of [`apply`](Self::apply) — see [`Abort`].
    ///
    /// **EVERY assert in the body is an `Abort` here, not just the `p9 <= pt9` precondition**,
    /// and that is the rule rather than caution: rung 33's bracket march writes a BARE
    /// `except AssertionError`, so Python catches the isentropic check, the energy split, the
    /// choked branch's `M9 == 1` and its `p9 > p0` on exactly the same footing as the
    /// precondition. Wiring only the one that happens to have been measured firing would leave
    /// a Rust panic where Python marched on — which is § 5.4 (i)'s whole lesson, applied
    /// forward instead of after the fact.
    ///
    /// Over the recorded sweep only the precondition is ever taken (132 times). The other five
    /// are `Abort`s on reachability, not on measurement.
    pub fn try_apply(&self, s: &FlowState, gas: &Gas) -> Result<NozzleExit, Abort> {
        // Hot-section gas at the burned-products composition (rung 4): R_t and gamma_t depend
        // on far, so read them at s.far (ignored by CPG/frozen-TPG).
        let f = s.far;
        let r = gas.r_t_at(f);
        let tt9 = s.tt;
        let pt9 = self.pi_n * s.pt;         // specified nozzle pressure loss

        // RUNG 30: a CONVERGENT nozzle lets the FLOW decide p9. Find the sonic (M=1) throat and
        // choke-detect against ambient. If choked the exit is pinned there (underexpanded,
        // p9 = p* > p0); if subcritical, p9 = p0 and control falls through to the shared
        // expansion — bit-for-bit the default nozzle at that condition, which is the reduce.
        let p9 = if self.convergent {
            let (tstar, pstar, vstar) = try_sonic_throat(gas, tt9, pt9, f)?;
            if pstar > self.p_ambient {
                let (p9, t9, v9) = (pstar, tstar, vstar);
                let a9 = powp(gas.gamma_t_at(t9, f) * r * t9, 0.5);
                let m9 = v9 / a9; // == 1 by construction
                let out = FlowState { tt: tt9, pt: pt9, mdot: s.mdot, far: s.far };
                check((out.pt - self.pi_n * s.pt).abs() < 1e-9 * s.pt,
                      || "nozzle pt9 != pi_n*pt5".to_string())?;
                check((gas.pr_t(tt9, f) / gas.pr_t(t9, f) - pt9 / p9).abs() < 1e-9 * (pt9 / p9),
                      || "nozzle static drop not isentropic".to_string())?;
                check((m9 - 1.0).abs() < 1e-9,
                      || "choked convergent nozzle must exit at M9 = 1".to_string())?;
                check(p9 > self.p_ambient,
                      || "choked nozzle is underexpanded: p9 > p0".to_string())?;
                let split_tol = if gas.hot_is_cpg() { 1e-3 } else { 1e-9 };
                let enthalpy_total = gas.h_t(tt9, f);
                check((gas.h_t(t9, f) + 0.5 * (v9 * v9) - enthalpy_total).abs()
                          <= split_tol * enthalpy_total,
                      || "choked nozzle energy split off by more than the constant mismatch"
                          .to_string())?;
                check(out.mdot == s.mdot && out.far == s.far,
                      || "nozzle adds no mass or fuel".to_string())?;
                return Ok(NozzleExit { state: out, m9, t9, v9, p9 });
            }
            self.p_ambient // subcritical: expand fully to ambient
        } else {
            self.p_exit // expand to the specified back-pressure
        };

        // Else the "expansion" would need compression. THE ONE GUARD OF THE SIX THAT IS
        // MEASURED TO FIRE during rung 33's march (132 times over the recorded sweep) — it is
        // the high-`pi_t` wall the march walks in from.
        check(p9 <= pt9, || format!(
            "nozzle back-pressure p9={p9:.0} Pa exceeds total pressure pt9={pt9:.0} Pa \
             — the nozzle cannot expand to it (raise pi_n / lower p_exit)"))?;

        let (m9, t9, v9);
        if gas.hot_is_cpg() {
            // CPG: invert the isentropic pt/p relation for M9 (hot-section gt, gamma).
            let (gt, gamma) = (gas.g_t(), gas.gamma_t());
            let half_gm1 = 0.5 * (gamma - 1.0);
            m9 = powp((powp(pt9 / p9, gt) - 1.0) / half_gm1, 0.5);
            t9 = tt9 / (1.0 + half_gm1 * (m9 * m9));   // static = total minus kinetic share
            let a9 = powp(gamma * r * t9, 0.5);        // local speed of sound at the EXIT
            v9 = m9 * a9;
        } else {
            // TPG/reacting: T9 from the pr ratio, V9 from the enthalpy split, a9 from
            // gamma(T9) — all at the composition f (a no-op for frozen-TPG).
            t9 = gas.t_from_pr_t(gas.pr_t(tt9, f) * (p9 / pt9), f);
            v9 = powp(2.0 * (gas.h_t(tt9, f) - gas.h_t(t9, f)), 0.5);
            let a9 = powp(gas.gamma_t_at(t9, f) * r * t9, 0.5);
            m9 = v9 / a9;
        }

        let out = FlowState { tt: tt9, pt: pt9, mdot: s.mdot, far: s.far };

        // Conservation checks, every call (contract #4).
        // (1) SPECIFIED nozzle pressure ratio.
        check((out.pt - self.pi_n * s.pt).abs() < 1e-9 * s.pt,
              || "nozzle pt9 != pi_n*pt5".to_string())?;
        // (2) Static<->total isentropic relation pr(Tt9)/pr(T9) == pt9/p9. Exact by
        //     construction in BOTH branches (T9 derived to satisfy it) — assert TIGHT.
        check((gas.pr_t(tt9, f) / gas.pr_t(t9, f) - pt9 / p9).abs() < 1e-9 * (pt9 / p9),
              || "nozzle static drop not isentropic".to_string())?;
        check(out.mdot == s.mdot && out.far == s.far,
              || "nozzle adds no mass or fuel".to_string())?;
        // (3) The NON-tautological check: total enthalpy splits into static + kinetic,
        //     h(Tt9) == h(T9) + V9^2/2. On a TPG section V9 came from EXACTLY this drop, so it
        //     is exact — assert TIGHT. On a CPG section the hot-section constants carry the
        //     same rounded-constant mismatch noted in rung 1 (cpt vs gamma_t*Rt/(gamma_t-1)),
        //     a sub-0.1 % residual, so the tolerance stays loose.
        let split_tol = if gas.hot_is_cpg() { 1e-3 } else { 1e-9 };
        let enthalpy_total = gas.h_t(tt9, f);
        let enthalpy_static_plus_ke = gas.h_t(t9, f) + 0.5 * (v9 * v9);
        check((enthalpy_static_plus_ke - enthalpy_total).abs() <= split_tol * enthalpy_total,
              || format!("nozzle energy split off by more than the constant mismatch: {} vs {}",
                         enthalpy_static_plus_ke, enthalpy_total))?;
        Ok(NozzleExit { state: out, m9, t9, v9, p9 })
    }
}

/// `assert!` spelled as a `Result` — the body of every guard [`Nozzle::try_apply`] converts.
///
/// The message closure is lazy for the same reason `assert!`'s format arguments are: on the
/// overwhelmingly common passing path nothing is formatted and nothing is allocated, so making
/// these guards fallible costs the design run exactly nothing.
fn check(ok: bool, msg: impl FnOnce() -> String) -> Result<(), Abort> {
    if ok { Ok(()) } else { Err(Abort(msg())) }
}

// =======================================================================================
// The ordered component list.
// =======================================================================================

/// One entry in an [`crate::engine::Engine`]'s ordered component list.
///
/// Python keeps a `list[(label, Component)]` and dispatches inside `Engine.run` with
/// `isinstance` — because Turbine and Nozzle deliberately diverge from the shared
/// `apply(state, gas)` signature. An enum says the same thing to the compiler: the divergence
/// becomes a `match` the compiler checks is exhaustive, so a sixth component cannot be added
/// without deciding how the engine drives it.
#[derive(Clone, Copy, Debug)]
pub enum Component {
    Inlet(Inlet),
    Compressor(Compressor),
    Burner(Burner),
    Turbine(Turbine),
    Nozzle(Nozzle),
}

impl Component {
    /// The SHARED contract — the three components that honour it. Turbine and Nozzle are
    /// absent on purpose: they need `delta_h` / return a [`NozzleExit`], and the engine calls
    /// them directly. Trying to route one through here is a compile error, not a silent
    /// wrong answer.
    pub fn apply(&self, s: &FlowState, gas: &Gas) -> FlowState {
        match self {
            Component::Inlet(c) => c.apply(s, gas),
            Component::Compressor(c) => c.apply(s, gas),
            Component::Burner(c) => c.apply(s, gas),
            Component::Turbine(_) => panic!("Turbine.apply needs delta_h — the engine owns it"),
            Component::Nozzle(_) => panic!("Nozzle.apply returns a NozzleExit — engine-owned"),
        }
    }
}
