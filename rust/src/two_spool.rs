//! TWO-SPOOL matching — a second shaft, a third choked throat (rungs 38 and 39).
//!
//! Port of `turbojet/engine.py`'s `build_two_spool_turbojet` / `TwoSpoolEngine` /
//! `TwoSpoolMatcher` / `TwoSpoolMapMatcher` (phase 5 slice K of `docs/plans/todo-rust-port.md`,
//! § 5.7). It arrives beside [`crate::matcher`] and [`crate::map`] rather than inside either:
//! rung 38 + 39 is ~940 lines of Python and would push `matcher.rs` past 1 900, and the
//! dependency is strictly one-way — this module consumes [`OffDesignMatcher`], [`MapMatcher`],
//! [`ComponentMap`], the components and the gas, and nothing consumes it until slice L.
//!
//! **THE RUNG (38).** Rung 31 pinned ONE turbine between two choked throats. Split the shaft and
//! there are THREE: `A4` (the HP NGV), `A45` (the LP NGV) and `A8` (the nozzle). The (★) trick
//! chains TWICE, once per throat pair, and the same parameterised solver serves both:
//!
//! ```text
//! (★-HP)  pi_HPT / sqrt(tau_HPT)  =  A4·MFP(Tt4)  / (A45·1   ·MFP(Tt45))
//! (★-LP)  pi_LPT / sqrt(tau_LPT)  =  A45·MFP(Tt45)/ (A8 ·pi_n·MFP(Tt5))
//! ```
//!
//! Both turbines are then pure geometry, and the two shaft balances hand back the two
//! compressors — **in a TRIANGLE, not a 2×2 solve**. Step 3 (`pi_LPC`) reads no HP quantity at
//! all, and step 4 (`pi_HPC`) reads step 3's `Tt25`. Rung 38's finding is that triangularity,
//! and § 5.7's port of it makes the claim structural: [`hp_eta_loop_closed`] below is a FREE
//! function whose parameter list contains no LP efficiency and no LP pressure ratio, so the
//! closure is a scope fact rather than a numerical coincidence.
//!
//! **THE RUNG (39).** Rung 38 predicted a real map would reintroduce the coupling and force a
//! joint solve. It does not. Referring the HP NGV choke to the HP compressor face cancels
//! `pi_LPC` exactly — `pt4/pt25 = pi_b·pi_HPC` — so the HP map coordinate pair is a closed fixed
//! point in `pi_HPC` alone, while the LP face carries the PRODUCT. The map opens **exactly one
//! arrow, HP → LP**: the cascade is not dissolved, it acquires a DIRECTION. Two maps also mean
//! two shaft speeds, hence the slip `N_L/N_H` — the structural novelty rung 38 has no way to
//! compute.
//!
//! # What this module does that slices I and J did not have to
//!
//! **1. `lp_disabled` IS AN ENUM, WHICH MAKES "EXACT DISPATCH" A COMPILER FACT.** Python's
//! constructors return early holding a delegate and set `self._degenerate`; every later method
//! opens with `if self._degenerate is not None: return self._degenerate.match(...)`. The
//! docstring insists this is "exact dispatch, not a knob-to-zero limit". Here that is the type:
//! [`TwoSpoolMatcher::Degenerate`] holds an [`OffDesignMatcher`] and no two-spool field exists on
//! that variant, so the cascade is not merely unentered — it is unreachable. The reduce ladder
//! closes inside this slice: flat + disabled → rung 31, shaped + disabled → rung 32, flat
//! two-spool → rung 38, shaped two-spool → rung 39.
//!
//! **2. THREE HOOKS WITH ZERO LIVE CALL SITES, AND THAT IS DELIBERATE.** § 5.3's census found
//! `match` overridden by rung 42 and called on `self` at three sites — all three inside rung-41
//! methods (`surge_margin`, `running_line_map`, `flow_coefficient_turn`), which are **slice L's**
//! — and `_hp_eta_loop`/`_lp_eta_loop` overridden by rung 55, phase 7. So [`TwoSpoolHooks`]
//! ships today with nothing dispatching through it, exactly as slice I's `solve_turbine` did
//! (unexercised until phase 6). A hook's job is to exist on the day the overriding rung lands; an
//! instrument's job is to fire, which is why slice J deleted a dead `debug_assert_eq!` and this
//! is kept. **The one thing measured and NOT covered:** rung 55's override reads `self.stack_hp`,
//! a phase-7 field. Phase 7 therefore adds a field to [`TwoSpoolMapCore`] (additive) rather than
//! changing this call site (not additive) — recorded here so it is a known bound and not a
//! surprise.
//!
//! **3. THE REDUCE GATE IS A LOOP SHAPE, NOT A VALUE.** Rung 39's gate 1 — flat maps reproduce
//! rung 38 bit-for-bit — holds because both efficiency loops test the residual BEFORE ever
//! calling the secant, so on a flat map they return having done no secant arithmetic at all, and
//! because the outer turbine-efficiency loop returns on its first pass at `a_t == 0`. A
//! `do`-while shape converges to the same place, looks correct, and breaks the reduce for a
//! reason that reads as a solver artefact. Both loops below are check-first.
//!
//! # Two deliberate duplications, preserved
//!
//! [`TwoSpoolCore::cascade`] and [`TwoSpoolMapCore::cascade_map`] are rung 38's and rung 39's own
//! bodies. The Python leaves rung 38's `match`/`_cascade` "LITERALLY untouched" so the rung-38
//! suite still witnesses them, and so does this. Likewise the HP and LP efficiency loops look
//! like one function with a flag and are not: the HP one is CLOSED and the LP one carries
//! `pi_hpc` — the single arrow the whole rung is about. Folding them together would erase the
//! finding into a parameter. Slice F's lesson, twice.

use crate::components::{choked_mfp, try_choked_mfp, ram_recovery, Burner, Component, Compressor, Inlet, Nozzle,
                        NozzleExit, Turbine};
use crate::engine::{score, try_score, Engine, EngineResult, FlightCondition, Performance};
use crate::gas::{powp, Abort, FlowState, Gas};
use crate::map::{ComponentMap, MapMatcher, MapOffDesignResult};

use std::cell::Cell;
use crate::matcher::{OffDesignMatcher, OffDesignResult};

/// The last perfect-gas choke matches, by the exact bits of everything they read ([`TwoSpoolCore::try_solve_choked_turbine`]):
/// the answer and how many `tau_of` readings it stands for, so the cost counters read as if it had been solved.
mod choke_memo {
    use std::cell::Cell;
    const N: usize = 128;
    type Key = [u64; 9];
    type Entry = Option<(Key, (f64, f64, f64), u64)>;
    thread_local! { static MEMO: [Cell<Entry>; N] = const { [const { Cell::new(None) }; N] }; }
    fn slot(k: &Key) -> usize {
        (k.iter().fold(0u64, |h, x| (h.rotate_left(5) ^ x).wrapping_mul(0x9E37_79B9_7F4A_7C15)) >> 57) as usize
    }
    pub(super) fn get(k: &Key) -> Option<((f64, f64, f64), u64)> {
        MEMO.with(|m| m[slot(k)].get()).filter(|(key, ..)| key == k).map(|(_, v, n)| (v, n))
    }
    pub(super) fn put(k: Key, v: (f64, f64, f64), n: u64) { MEMO.with(|m| m[slot(&k)].set(Some((k, v, n)))) }
}

/// Counters that live INSIDE the shipped loops, for the counts § 5.7 gates.
///
/// Same justification as [`crate::map::psi_calls`] and [`OffDesignMatcher::tau_calls`]: the
/// numbers P2/P4 compare against are properties of loops whose bodies are the thing under test,
/// so the only alternatives are a counter in the shipped loop or a copy of the loop in the gate
/// — and a copy would gate the copy. Python observes the same loops through a delegating
/// subclass. All are `u64` increments: no float arithmetic, so an instrument cannot perturb a
/// value.
///
/// Thread-locals rather than struct fields because three of the five live in FREE functions
/// ([`hp_eta_loop_closed`], [`lp_eta_loop_arrow`], [`secant`]) — which is itself the point of
/// those functions being free (§ 5.7 P1).
pub mod counters {
    use std::cell::{Cell, RefCell};

    thread_local! {
        static CASCADE_CALLS: Cell<u64> = const { Cell::new(0) };
        static TURB_MIN: Cell<u64> = const { Cell::new(u64::MAX) };
        static TURB_MAX: Cell<u64> = const { Cell::new(0) };
        static HP_MAX: Cell<u64> = const { Cell::new(0) };
        static LP_MAX: Cell<u64> = const { Cell::new(0) };
        static HP_MIN: Cell<u64> = const { Cell::new(u64::MAX) };
        static LP_MIN: Cell<u64> = const { Cell::new(u64::MAX) };
        static CLAMPS: Cell<u64> = const { Cell::new(0) };
        static REFINE_CALLS: Cell<u64> = const { Cell::new(0) };
        static LP_BLEED_ABORTS: Cell<u64> = const { Cell::new(0) };
    }

    thread_local! {
        static MEMO_KEYS: RefCell<Vec<f64>> = const { RefCell::new(Vec::new()) };
    }

    /// Zero every counter. Called per cell by the oracle gate, so a count is per-cell and not
    /// cumulative-since-process-start.
    pub fn reset() {
        CASCADE_CALLS.with(|c| c.set(0));
        TURB_MIN.with(|c| c.set(u64::MAX));
        TURB_MAX.with(|c| c.set(0));
        HP_MAX.with(|c| c.set(0));
        LP_MAX.with(|c| c.set(0));
        HP_MIN.with(|c| c.set(u64::MAX));
        LP_MIN.with(|c| c.set(u64::MAX));
        CLAMPS.with(|c| c.set(0));
        REFINE_CALLS.with(|c| c.set(0));
        LP_BLEED_ABORTS.with(|c| c.set(0));
        MEMO_KEYS.with(|c| c.borrow_mut().clear());
    }

    // `pub(crate)` rather than `pub(super)` since SLICE L: rung 42's cascade
    // ([`crate::bleed::try_cascade_bleed`]) is a SEPARATE body in a sibling module, and it feeds
    // the SAME accumulators. That is deliberate, not laziness — `cascade_calls` per cell is how
    // the oracle sees a joint loop CAP at 200 (`r38/n_pass`, `r39/n_pass`), and § 5.8.1 (v)'s
    // rung-42 census counts exactly that, per bleed level. `reset()` is called per cell, so one
    // cell only ever runs one matcher and the two rungs never mix inside a reading.
    pub(crate) fn bump_cascade() { CASCADE_CALLS.with(|c| c.set(c.get() + 1)); }
    pub(crate) fn note_turb(n: u64) {
        TURB_MIN.with(|c| c.set(c.get().min(n)));
        TURB_MAX.with(|c| c.set(c.get().max(n)));
    }
    pub(super) fn note_hp(n: u64) {
        HP_MAX.with(|c| c.set(c.get().max(n)));
        HP_MIN.with(|c| c.set(c.get().min(n)));
    }
    pub(crate) fn note_lp(n: u64) {
        LP_MAX.with(|c| c.set(c.get().max(n)));
        LP_MIN.with(|c| c.set(c.get().min(n)));
    }
    pub(super) fn bump_clamp() { CLAMPS.with(|c| c.set(c.get() + 1)); }
    /// SLICE O: a `solve_n` bracket refusal inside rung 42's BLED LP efficiency loop.
    pub(crate) fn bump_lp_bleed_abort() { LP_BLEED_ABORTS.with(|c| c.set(c.get() + 1)); }

    /// Passes of the JOINT `(f, pt4)` fixed point — one per cascade call.
    pub fn cascade_calls() -> u64 { CASCADE_CALLS.with(|c| c.get()) }
    /// Fewest / most passes of the OUTER turbine-efficiency loop in any one cascade.
    pub fn turb_passes_min() -> u64 { TURB_MIN.with(|c| c.get()) }
    pub fn turb_passes_max() -> u64 { TURB_MAX.with(|c| c.get()) }
    /// Most secant steps taken by one HP / LP efficiency loop. These witness that the
    /// `ETA_MAX = 80` cap is nowhere near approached (measured 4), NOT the loop's shape.
    pub fn hp_passes_max() -> u64 { HP_MAX.with(|c| c.get()) }
    pub fn lp_passes_max() -> u64 { LP_MAX.with(|c| c.get()) }
    /// **SLICE O's DISCHARGED IOU, AS A NUMBER.** How many times rung 42's bled LP efficiency
    /// loop hit `solve_n`'s bracket and returned `Err`. `bleed.rs`'s module note left this site
    /// panicking on a measured zero-firing rule and named rung 61 as the composition that would
    /// reach it; this is the count that replaced the claim. **Zero until slice O**, and never
    /// zero on a ceiling walk over an open valve.
    pub fn lp_bleed_aborts() -> u64 { LP_BLEED_ABORTS.with(|c| c.get()) }
    /// FEWEST secant steps taken by one HP / LP efficiency loop — **and this is the pair
    /// that witnesses the CHECK-FIRST shape.** On a flat map the residual passes on entry,
    /// so the loop returns having called the secant ZERO times; a `do`-while would make the
    /// minimum 1 while leaving the maximum at 4, which is why the maxima alone are blind to
    /// the defect the module note names.
    pub fn hp_passes_min() -> u64 { HP_MIN.with(|c| c.get()) }
    pub fn lp_passes_min() -> u64 { LP_MIN.with(|c| c.get()) }
    /// How often the secant's `[0.3, 1.0]` clamp BOUND. Measured `0` everywhere (§ 5.7 (g)).
    pub fn secant_clamp_hits() -> u64 { CLAMPS.with(|c| c.get()) }

    pub(super) fn bump_refine() { REFINE_CALLS.with(|c| c.set(c.get() + 1)); }

    /// RUNG 41. How many `phi` evaluations the GOLDEN SECTION made — the 2 initial plus one per
    /// loop pass. **It counts the refinement's calls and nothing else**: not the coarse scan's,
    /// and not the closing `od_at(Tstar)`.
    ///
    /// **Naming the instrument is the point, because the memo makes three counts differ** and
    /// § 5.7 (d) corrected a bar one slice ago for exactly that. On a `MIN` run the refinement
    /// makes **33** `phi` calls, the whole method makes **116–140** `match` calls (the coarse
    /// scan's length rides the envelope, so this one is case-dependent), and the golden-section
    /// loop takes **32** passes — of which 31 call `phi` and the last only tests the stopping
    /// rule. A gate that compared 33 against a loop-pass counter would be measuring the wrong
    /// number and would still pass most of the time.
    ///
    /// The 33 is **predictable from the arithmetic**, which is a stronger bar than one merely
    /// observed (the *golden-gate-slice-6* rule): the bracket is `2 * coarse = 20` wide, the stop
    /// is `b - a < 1e-5`, and `ceil(ln(1e-5 / 20) / ln(0.618…)) = 31`, plus the 2 initial.
    ///
    /// **What the count is and is NOT sensitive to, measured rather than assumed** (slice L step
    /// 4, by injecting each defect and reverting): it MOVES on a changed stopping rule (`1e-6`
    /// gives 37) and on a changed bracket width, and it does **not** move if the golden section is
    /// rewritten `do`-while — the two shapes are indistinguishable on this loop. See that loop's
    /// own note.
    pub fn refine_calls() -> u64 { REFINE_CALLS.with(|c| c.get()) }

    /// **P4's INSTRUMENT.** Every throttle
    /// [`flow_coefficient_turn_with`](super::TwoSpoolMapCore::flow_coefficient_turn_with)'s memo
    /// actually MATCHED at, in call order, MISSES ONLY.
    ///
    /// This is not a cache-hit-rate probe: `cache[key] = self.match(flight, key)` passes the
    /// ROUNDED value on as the throttle, so the key sequence IS the sequence of engines the
    /// method solved. The memo is all but dead as a cache anyway (10 hits against 4 206 misses),
    /// which is why the miss list and the call list are nearly the same object.
    ///
    /// **Why a recorder and not a derived fingerprint.** [`round6`](super::round6) is now closed
    /// by construction — format-and-parse IS Python's `round`, and the naive `(x*1e6).round()/1e6`
    /// is demonstrably wrong at `350.0078125`. So P4 is a REGRESSION guard rather than the primary
    /// defence. It is still gated as registered ("one key differing in a bit" is its refutation
    /// condition) rather than proxied through `tt4_star`, because a proxy is a gate that might not
    /// exist: two branch sequences can close on the same midpoint.
    pub(super) fn note_key(t: f64) { MEMO_KEYS.with(|c| c.borrow_mut().push(t)); }

    /// The keys recorded since the last [`reset`] — see [`note_key`].
    pub fn memo_keys() -> Vec<f64> { MEMO_KEYS.with(|c| c.borrow().clone()) }
}

// =========================================================================================
// THE DESIGN-POINT CYCLE — deliberately NOT an `Engine`
// =========================================================================================

/// The rung-38 loss parameters, all defaulting to IDEAL.
///
/// A separate type from [`crate::engine::Losses`] because a two-spool machine has four component
/// efficiencies where a single spool has two, and collapsing them onto one struct with two
/// ignored fields is how a caller silently sets the wrong turbine. Python spells this as a
/// separate keyword list on a separate factory, for the same reason.
#[derive(Clone, Copy, Debug)]
pub struct TwoSpoolLosses {
    pub pi_d: f64,
    pub eta_lpc: f64,
    pub eta_hpc: f64,
    pub eta_b: f64,
    pub pi_b: f64,
    pub eta_hpt: f64,
    pub eta_lpt: f64,
    pub eta_m: f64,
    pub pi_n: f64,
    pub p_exit: Option<f64>,
    /// RUNG 30's fixed convergent nozzle. **Rung 38 REQUIRES it** — `A8` is the throat area of a
    /// convergent nozzle and there is no such area without one.
    pub nozzle_convergent: bool,
}

impl Default for TwoSpoolLosses {
    fn default() -> Self {
        TwoSpoolLosses {
            pi_d: 1.0, eta_lpc: 1.0, eta_hpc: 1.0, eta_b: 1.0, pi_b: 1.0,
            eta_hpt: 1.0, eta_lpt: 1.0, eta_m: 1.0, pi_n: 1.0, p_exit: None,
            nozzle_convergent: false,
        }
    }
}

/// Factory: wire a plain (no-bypass) two-spool turbojet, LPC+LPT / HPC+HPT.
///
/// Order: Inlet → LPC → HPC → Burner → HPT → LPT → Nozzle. Isentropic knobs only (rung-31
/// parity — no polytropic `e_c`/`e_t` here). A SEPARATE entry point from
/// [`crate::engine::build_turbojet`], so it never touches the single-spool design path.
pub fn build_two_spool_turbojet(
    gas: Gas, pi_lpc: f64, pi_hpc: f64, tt4: f64, p_ambient: f64, losses: TwoSpoolLosses,
) -> TwoSpoolEngine {
    let components: Vec<(&'static str, Component)> = vec![
        ("2", Component::Inlet(Inlet::new(losses.pi_d))),
        ("25", Component::Compressor(Compressor::new(pi_lpc, losses.eta_lpc, None))),
        ("3", Component::Compressor(Compressor::new(pi_hpc, losses.eta_hpc, None))),
        ("4", Component::Burner(Burner::new(tt4, losses.eta_b, losses.pi_b))),
        ("45", Component::Turbine(Turbine::new(losses.eta_hpt, None))),
        ("5", Component::Turbine(Turbine::new(losses.eta_lpt, None))),
        ("9", Component::Nozzle(if losses.nozzle_convergent {
            Nozzle::convergent(p_ambient, losses.pi_n)
        } else {
            Nozzle::new(p_ambient, losses.pi_n, losses.p_exit)
        })),
    ];
    TwoSpoolEngine::new(gas, components, losses.eta_m)
}

/// RUNG 110 — THE BYPASS STREAM (`docs/rung110-spec.md`): the LP compressor's air split at its exit, a share going around
/// the core through the fan TIP and its own convergent nozzle. The LP compressor is then the fan's ROOT (the core air at
/// the LP compressor's efficiency) and the LP turbine pays for both streams. Fitted by [`TwoSpoolEngine::with_fan`]; with
/// no fan every path is the two-shaft engine's, line for line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bypass {
    /// The DESIGN bypass ratio, bypass air per kilogram of core air, `> 0`. Off design an OUTPUT of the match.
    pub alpha: f64,
    /// The fan tip's isentropic efficiency on the bypass air.
    pub eta_f: f64,
    /// Bypass duct + fan nozzle total-pressure ratio (13 → 19).
    pub pi_fn: f64,
    /// The LP shaft's mechanical efficiency (the HP shaft keeps the engine's `eta_m`; Mattingly gives the two shafts two).
    pub eta_m_lp: f64,
}

impl Bypass {
    /// Station 13: `alpha` kilograms of the station-2 air per kilogram of core air through the fan's pressure ratio
    /// `pi_f` at the tip's efficiency — the shipped [`Compressor`], so every one of its checks fires.
    pub fn s13(&self, s2: &FlowState, pi_f: f64, alpha: f64, gas: &Gas) -> FlowState {
        Compressor::new(pi_f, self.eta_f, None).apply(&FlowState { mdot: alpha * s2.mdot, ..*s2 }, gas)
    }

    /// The fan nozzle's exit (rung 109's cold convergent nozzle) against `p0`.
    pub fn try_exit(&self, s13: &FlowState, p0: f64, gas: &Gas) -> Result<NozzleExit, Abort> {
        crate::turbofan::try_cold_nozzle(&Nozzle::convergent(p0, self.pi_fn), s13, gas)
    }

    /// The fan nozzle's exit mass flux `ρ19·V19`, kg/(s·m²); 0 where it cannot push the air out against `p0`.
    pub fn flux(&self, s13: &FlowState, p0: f64, gas: &Gas) -> f64 {
        match self.try_exit(s13, p0, gas) {
            Ok(e) => e.p9 * e.v9 / (gas.r_c() * e.t9),
            Err(_) => 0.0,
        }
    }
}

/// RUNG 110: the refusal where the fan nozzle cannot blow any air at the lowest fan pressure ratio the LP turbine leaves.
pub const FAN_NOZZLE_DRY: &str = "rung-110: the fan cannot push its air out here — even at the lowest fan pressure ratio that flows, the LP turbine's work is used up on the core air before any bypass air leaves the fan nozzle.";

/// RUNG 110: the fan's captured hardware on the two-shaft core.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FanHw {
    pub bypass: Bypass,
    /// The fan nozzle's throat, m² — sized at the design's ACTUAL exit (choked or not), from the design bypass flow.
    pub a18: f64,
}

/// RUNG 110: where the bypass cascade stands — the outer loop's `pt4` (the core's flow reads it) and the flight's `p0`
/// (the fan nozzle pushes against it).
#[derive(Clone, Copy, Debug)]
pub struct FanFace {
    pub pt4: f64,
    pub p0: f64,
}

/// RUNG 110: the LP shaft's split between the two streams at one cascade pass.
#[derive(Clone, Copy, Debug)]
pub struct FanSplit {
    /// The fan pressure ratio (both streams).
    pub pi_f: f64,
    /// The bypass ratio — an OUTPUT: the fan nozzle's flow over the core's.
    pub alpha: f64,
    /// Core airflow at this pass, kg/s (from the HP vane's flow at the outer loop's `pt4`).
    pub mdot_core: f64,
    /// RUNG 111: the fan root's and tip's efficiencies this split ran at (the design's on a flat chart).
    pub eta_root: f64,
    pub eta_f: f64,
    /// RUNG 111: the LP shaft's work per kilogram of CORE air, J/kg (both streams' rise: `w/(1+α)` per kilogram of all air).
    pub w: f64,
}

/// RUNG 110: what the bypass stream did at a flown point.
#[derive(Clone, Copy, Debug)]
pub struct FanOut {
    /// The bypass ratio — an OUTPUT.
    pub alpha: f64,
    /// Station 13 (its `mdot` is the bypass airflow, kg/s).
    pub s13: FlowState,
    /// The fan nozzle's exit.
    pub exit: NozzleExit,
    /// Core net thrust per kilogram of CORE air, N·s/kg (it may be negative: the fan then carries the engine).
    pub core_thrust: f64,
    /// Fan net thrust per kilogram of BYPASS air, N·s/kg.
    pub fan_thrust: f64,
}

/// The two-spool design-point cycle: chains the components, closing BOTH shaft balances.
///
/// **Deliberately not an [`Engine`], and it does not call [`Engine::run`]** — so the
/// single-shaft-balance logic every rung-6-and-below cycle depends on is never touched. Each
/// shaft is closed exactly the way `Engine::run` closes its one shaft (enthalpy + `eta_m`
/// balance, then the closure assert), applied twice: HP (25→3 drives 4→45) and LP (2→25 drives
/// 45→5).
///
/// In Rust the separation is stronger than "not a subclass": `Engine::run`'s shaft step reads
/// stations "3" and "2" by name off its own table, so a two-spool component list handed to it
/// would close the WRONG shaft rather than fail. The type keeps that from being expressible.
#[derive(Clone)]
pub struct TwoSpoolEngine {
    pub gas: Gas,
    pub components: Vec<(&'static str, Component)>,
    pub eta_m: f64,
    /// A bare [`Engine`] held ONLY to reuse [`Engine::freestream`]. It owns the gas; see
    /// [`TwoSpoolEngine::gas`].
    fs_engine: Engine,
    /// RUNG 90's CUSTOMER BLEED — the aircraft's demand on the HPC delivery (station 3).
    ///
    /// **[`run`](Self::run) NEVER READS IT**: the hardware is captured with the customer bleed
    /// OFF, as rung 42 captures its valve shut. It lives HERE, on the design engine, and not on a
    /// solver, because it is the aircraft's load and not a lever: every sibling a reader rebuilds
    /// from the design engine (rung 64's sibling trap) keeps it. Rung 38's core copies it; every
    /// solver that cannot model it REFUSES an active one rather than dropping it.
    pub customer: Option<crate::customer_bleed::CustomerBleed>,
    /// RUNG 91's TURBINE COOLING — HPC air that rejoins the gas at the turbines (vane and blade
    /// shares). Like [`customer`](Self::customer): [`run`](Self::run) never reads it (the hardware
    /// is captured with cooling OFF, so the knob is cooling MODULATED on fixed hardware); it lives
    /// on the design engine so every sibling keeps it; every solver that cannot model it REFUSES
    /// an active one.
    pub cooling: Option<crate::turbine_cooling::TurbineCooling>,
    /// RUNG 92's SHAFT-POWER OFFTAKE — the aircraft's generator load on the HP and/or LP shaft.
    /// Like [`customer`](Self::customer): [`run`](Self::run) never reads it (the hardware is sized
    /// unloaded); it lives on the design engine so every sibling keeps it; every solver that
    /// cannot model it REFUSES an active one.
    pub offtake: Option<crate::shaft_offtake::ShaftOfftake>,
    /// RUNG 112: the engine CHARGED for its cooling air ([`crate::charged_rig`]) — the rule, and the cooled design run every
    /// core built from this engine cuts its throats to (D38). [`run`](Self::run) never reads it.
    pub charged: Option<crate::charged_rig::ChargedRig>,
    /// RUNG 102 (Part C): the AFTERBURNER fitted behind the LP turbine. [`run`](Self::run) never reads it (the core is
    /// designed dry); rung 38's core opens its nozzle throat by `1/π_fh` and puts the flame holders in the nozzle's
    /// loss when it is fitted, and lights it at the fit's moment of a march.
    pub afterburner: Option<crate::afterburner::TwoShaftFit>,
    /// RUNG 104: the LP turbine's flow law — copied into every core built from this engine (a sibling keeps it).
    pub turbine_law: crate::turbine_law::TurbineLaw,
    /// RUNG 105: the HP turbine vane's flow law — copied into every core built from this engine.
    pub hp_vane: crate::hp_vane::HpVane,
    /// RUNG 110: the bypass stream ([`Bypass`]). [`run`](Self::run) DOES read it — the turbofan is designed with its fan
    /// — and the core captures the fan nozzle from that run. Every solver but rung 39's map matcher refuses it.
    pub fan: Option<Bypass>,
    /// RUNG 116: the static pressure, Pa, both streams blow against at the design where that is not the outside air: the
    /// mixer's, where they meet. The nozzle and the fan nozzle are then the two openings into the pipe
    /// ([`crate::flown_mixed`]), and the core captures their areas. The run's own score is not an engine's: never read it.
    pub lip: Option<f64>,
}

impl TwoSpoolEngine {
    pub fn new(gas: Gas, components: Vec<(&'static str, Component)>, eta_m: f64) -> Self {
        let fs_engine = Engine::new(gas.clone(), Vec::new(), eta_m);
        TwoSpoolEngine { gas, components, eta_m, fs_engine, customer: None, cooling: None,
                         offtake: None, charged: None, afterburner: None,
                         turbine_law: crate::turbine_law::TurbineLaw::default(),
                         hp_vane: crate::hp_vane::HpVane::default(), fan: None, lip: None }
    }

    /// RUNG 110's refusal at construction, for every two-shaft solver but rung 39's map matcher: a turbofan handed to one
    /// that cannot carry its bypass stream is refused in words, never flown as a turbojet.
    pub fn refuse_fan(&self, who: &str) {
        assert!(self.fan.is_none(),
                "rung-110: {who} cannot fly a turbofan (air blown around the core); fly it through rung 39's map matcher on flat maps (flown_turbofan.rs)");
    }

    /// RUNG 110: the same engine with a fan — the LP compressor's air split, `bypass.alpha` kilograms around the core per
    /// kilogram through it. Unlike the loads above, the DESIGN run reads it.
    pub fn with_fan(mut self, bypass: Bypass) -> Self {
        assert!(bypass.alpha > 0.0, "a fitted fan blows some air around the core: alpha > 0 (no fan is `fan: None`)");
        assert!(0.0 < bypass.eta_f && bypass.eta_f <= 1.0 && 0.0 < bypass.pi_fn && bypass.pi_fn <= 1.0
                    && 0.0 < bypass.eta_m_lp && bypass.eta_m_lp <= 1.0,
                "rung-110 fan knobs out of range: {bypass:?}");
        assert!(self.afterburner.is_none(), "rung 110 flies the turbofan dry: no afterburner with a fan");
        self.fan = Some(bypass);
        self
    }

    /// RUNG 116: the same engine with its two streams blowing into a mixer at static pressure `p` (its nozzle built against `p`).
    pub fn with_lip(mut self, p: f64) -> Self {
        assert!(self.fan.is_some(), "rung-116: two streams meet, so one of them is a fan's");
        self.lip = Some(p);
        self
    }

    /// RUNG 105: the same engine with its HP turbine vane on `law`.
    pub fn with_hp_vane(mut self, law: crate::hp_vane::HpVane) -> Self {
        self.hp_vane = law;
        self
    }

    /// RUNG 104: the same engine with its LP turbine on `law`.
    pub fn with_turbine_law(mut self, law: crate::turbine_law::TurbineLaw) -> Self {
        self.turbine_law = law;
        self
    }

    /// RUNG 102 (Part C): the same engine with an afterburner fitted behind its LP turbine. The design run is unchanged
    /// (see [`afterburner`](Self::afterburner)).
    pub fn with_afterburner(mut self, fit: crate::afterburner::TwoShaftFit) -> Self {
        self.afterburner = Some(fit);
        self
    }

    /// RUNG 92: the same engine with the aircraft drawing shaft power `so` off design. The design
    /// run is unchanged (see [`offtake`](Self::offtake)). **The perfect gas only** — refused in
    /// words otherwise: the steady body is a copy of rung 91's, validated on that gas alone.
    pub fn with_shaft_offtake(mut self, so: crate::shaft_offtake::ShaftOfftake) -> Self {
        assert!(crate::turbine_cooling::is_perfect_gas(&self.gas),
                "rung-92 shaft-power offtake is modelled on the perfect (constant-property) gas \
                 only: its steady body is rung 91's cooled cascade, validated on that gas alone.");
        self.offtake = Some(so);
        self
    }

    /// RUNG 90: the same engine with the aircraft drawing `cb` off station 3 when it flies off
    /// design. The design run is unchanged (see [`customer`](Self::customer)).
    pub fn with_customer_bleed(mut self, cb: crate::customer_bleed::CustomerBleed) -> Self {
        self.customer = Some(cb);
        self
    }

    /// RUNG 91: the same engine with its turbines cooled by `tc` off design. The design run is
    /// unchanged (see [`cooling`](Self::cooling)). **The perfect gas only** — refused in words
    /// otherwise: the mixers would have to re-react the diluted mixture.
    pub fn with_turbine_cooling(mut self, tc: crate::turbine_cooling::TurbineCooling) -> Self {
        assert!(crate::turbine_cooling::is_perfect_gas(&self.gas),
                "rung-91 turbine cooling is modelled on the perfect (constant-property) gas only: \
                 its mixers put compressor air into the hot gas at one fixed heat capacity, and a \
                 reacting or thermally-perfect gas would have to re-mix (and re-react) the diluted \
                 mixture.");
        self.cooling = Some(tc);
        self
    }

    /// Propagate the flow 0 → 9, closing both shafts.
    pub fn run(&self, flight: &FlightCondition, mdot: f64) -> EngineResult {
        let gas = &self.gas;
        let (state0, v0) = self.fs_engine.freestream(flight, mdot);

        let by = |label: &str| -> Component {
            self.components.iter().find(|(l, _)| *l == label)
                .unwrap_or_else(|| panic!("no component at station {label}")).1
        };
        let (inlet, lpc, hpc) = (by("2"), by("25"), by("3"));
        let (burner, hpt, lpt, nozzle) = (by("4"), by("45"), by("5"), by("9"));

        let s2 = inlet.apply(&state0, gas);
        let s25 = lpc.apply(&s2, gas);
        let s3 = hpc.apply(&s25, gas);
        let s4 = burner.apply(&s3, gas);
        let f = s4.far;

        // HP shaft: the HPT (station 45) drives the HPC (25 → 3) ALONE.
        let dh_hpc = gas.h_c(s3.tt) - gas.h_c(s25.tt);
        let s45 = match hpt {
            Component::Turbine(t) => t.apply(&s4, gas, dh_hpc / (self.eta_m * (1.0 + f))),
            _ => panic!("station 45 must be a Turbine"),
        };
        let turbine_power_hp = self.eta_m * (1.0 + s45.far)
            * (gas.h_t(s4.tt, s45.far) - gas.h_t(s45.tt, s45.far));
        assert!((turbine_power_hp - dh_hpc).abs() < 1e-6 * dh_hpc, "HP shaft does not close");

        // LP shaft: the LPT (station 5) drives the LPC (2 → 25) ALONE — and, RUNG 110, the fan tip on the bypass air.
        let dh_lpc = gas.h_c(s25.tt) - gas.h_c(s2.tt);
        let s13 = self.fan.map(|b| match lpc {
            Component::Compressor(x) => b.s13(&s2, x.pi_c, b.alpha, gas),
            _ => panic!("station 25 must be a Compressor"),
        });
        let (dh_lpc, eta_m_lp) = match (self.fan, s13) {
            (Some(b), Some(s13)) => (dh_lpc + b.alpha * (gas.h_c(s13.tt) - gas.h_c(s2.tt)), b.eta_m_lp),
            _ => (dh_lpc, self.eta_m),
        };
        let s5 = match lpt {
            Component::Turbine(t) => t.apply(&s45, gas, dh_lpc / (eta_m_lp * (1.0 + f))),
            _ => panic!("station 5 must be a Turbine"),
        };
        let turbine_power_lp = eta_m_lp * (1.0 + s5.far)
            * (gas.h_t(s45.tt, s5.far) - gas.h_t(s5.tt, s5.far));
        assert!((turbine_power_lp - dh_lpc).abs() < 1e-6 * dh_lpc, "LP shaft does not close");

        let exit = match nozzle {
            Component::Nozzle(n) => n.apply(&s5, gas),
            _ => panic!("station 9 must be a Nozzle"),
        };

        let stations = vec![
            ("0", state0), ("2", s2), ("25", s25), ("3", s3), ("4", s4),
            ("45", s45), ("5", s5), ("9", exit.state),
        ];
        let performance = match (self.fan, s13) {
            // RUNG 110: two jets, per TOTAL air (rung 109's scoring).
            (Some(b), Some(s13)) => {
                let fan_exit = b.try_exit(&s13, self.lip.unwrap_or(flight.p0), gas)
                    .unwrap_or_else(|e| panic!("rung-110 fan design: {}", e.0));
                crate::turbofan::score_turbofan(gas, &stations, b.alpha, v0, &exit, &fan_exit, flight.p0, gas.hpr())
                    .performance
            }
            // RUNG 110: a two-shaft engine DESIGNED standing still (the turbofan's α = 0 end, designed at Mach 0 on the
            // Design view) is scored as the standing engine — every such call panicked in `score` before, so no result
            // moves (the off-design matchers' own Mach-0 words, rung 38's gate, are a different call).
            _ if v0 == 0.0 => crate::engine::score_or_static(gas, &stations, v0, exit.t9, exit.v9, exit.p9, flight.p0,
                                                             gas.hpr()),
            _ => score(gas, &stations, v0, exit.t9, exit.v9, exit.p9, flight.p0, gas.hpr()),
        };
        EngineResult {
            stations, performance, v0, v9: exit.v9, m9: exit.m9, t9: exit.t9, p9: exit.p9,
        }
    }
}

// =========================================================================================
// THE RESULTS
// =========================================================================================

/// One matched two-spool off-design operating point (`docs/rung38-spec.md`).
///
/// `pi_lpc`/`pi_hpc` are OUTPUTS of the triangular cascade, exactly as `pi_c` is in rung 31's
/// [`OffDesignResult`] — which this reduces to bit-for-bit when the LP spool is disabled.
#[derive(Clone, Debug)]
pub struct TwoSpoolResult {
    /// Keyed "0", "2", "25", "3", "4", "45", "5", "9", in flow order.
    pub stations: Vec<(&'static str, FlowState)>,
    pub performance: Performance,
    pub v0: f64,
    pub v9: f64,
    pub m9: f64,
    pub t9: f64,
    pub p9: f64,
    /// Absolute thrust `F = mdot_air * specific_thrust`, N.
    pub thrust: f64,
    /// Throttle setting (input).
    pub tt4: f64,
    /// Flight Mach (input).
    pub m0: f64,
    /// LP compressor pressure ratio — OUTPUT.
    pub pi_lpc: f64,
    /// HP compressor pressure ratio — OUTPUT.
    pub pi_hpc: f64,
    pub tau_lpc: f64,
    pub tau_hpc: f64,
    /// `Tt45/Tt4` — pinned by geometry (★-HP).
    pub tau_hpt: f64,
    pub pi_hpt: f64,
    /// `Tt5/Tt45` — pinned by geometry (★-LP).
    pub tau_lpt: f64,
    pub pi_lpt: f64,
    /// Air mass flow — OUTPUT (set by the HP-NGV choke).
    pub mdot_air: f64,
    pub mdot_ratio: f64,
    /// RUNG 110: the bypass stream (`None` with no fan). With a fan `mdot_air` is the CORE airflow, `performance` is per
    /// TOTAL air and `thrust` is both jets'.
    pub fan: Option<FanOut>,
}

impl TwoSpoolResult {
    /// Station lookup by label. Python's `stations` is an insertion-ordered dict.
    pub fn station(&self, label: &str) -> &FlowState {
        &self.stations.iter().find(|(l, _)| *l == label)
            .unwrap_or_else(|| panic!("no station {label}")).1
    }
}

/// A matched two-spool point WITH component maps (`docs/rung39-spec.md`).
///
/// Composition rather than inheritance: Python's `TwoSpoolMapResult` is a dataclass extending
/// `TwoSpoolResult`, and every field it adds is a map READ-OFF. Both efficiencies per spool and
/// both shaft speeds are now OUTPUTS.
#[derive(Clone, Debug)]
pub struct TwoSpoolMapResult {
    pub base: TwoSpoolResult,
    pub eta_lpc: f64,
    pub eta_hpc: f64,
    pub eta_hpt: f64,
    pub eta_lpt: f64,
    /// LP corrected speed (design = 1).
    pub n_lp: f64,
    /// HP corrected speed (design = 1).
    pub n_hp: f64,
    /// Physical LP shaft-speed ratio `N/N_design`.
    pub n_lp_ratio: f64,
    /// Physical HP shaft-speed ratio.
    pub n_hp_ratio: f64,
    /// `N_L/N_H` — the two-shaft novelty. Exactly 1 on CPG + flat maps, structurally.
    pub slip: f64,
    pub phi_lp: f64,
    pub phi_hp: f64,
    pub nu_hpt: f64,
    pub nu_lpt: f64,
}

/// What a `match_point` call returns, given that `lp_disabled` dispatches to a DIFFERENT solver
/// with a different result type.
///
/// Python simply returns whichever object the delegate produced and lets the caller find out.
/// Naming the two cases is what makes rung 38's "exact dispatch, not a knob-to-zero limit"
/// checkable: a caller that wants the two-spool numbers has to say so, and a reduce gate that
/// compares against rung 31 has to unwrap the single-spool arm.
#[derive(Clone, Debug)]
pub enum Matched {
    /// `lp_disabled` — rung 31's own result, forwarded verbatim.
    Single(OffDesignResult),
    /// The two-spool cascade.
    Two(TwoSpoolResult),
}

impl Matched {
    /// The two-spool arm, or panic. For call sites that have already established the matcher is
    /// not degenerate.
    pub fn two(self) -> TwoSpoolResult {
        match self {
            Matched::Two(r) => r,
            _ => panic!("this matcher is lp_disabled: it returned a single-spool result"),
        }
    }
}

// =========================================================================================
// RUNG 38 — THE TWO-SPOOL MATCHER
// =========================================================================================

/// The four numbers an efficiency fixed point returns: `(eta, pi, m, n)`.
#[derive(Clone, Copy, Debug)]
pub struct EtaLoop {
    pub eta: f64,
    pub pi: f64,
    /// Corrected flow at the compressor FACE, normalised on its design value.
    pub m: f64,
    /// Corrected speed.
    pub n: f64,
}

/// Everything rung 38's cascade produces at a fixed `(Tt2, Tt4, f)`.
#[derive(Clone, Copy, Debug)]
pub struct Cascade {
    pub pi_hpt: f64,
    pub tau_hpt: f64,
    pub tt45: f64,
    pub pi_lpt: f64,
    pub tau_lpt: f64,
    pub tt5: f64,
    pub pi_lpc: f64,
    pub tt25: f64,
    pub pi_hpc: f64,
    pub tt3: f64,
    /// RUNG 105: the effective `A4` the turbine pair used — `A4` itself, bit for bit, where the vane's law is the pin.
    pub a4: f64,
}

/// Rung 39's cascade: rung 38's plus the map read-offs.
#[derive(Clone, Copy, Debug)]
pub struct CascadeMap {
    pub c: Cascade,
    pub eta_lpc: f64,
    pub eta_hpc: f64,
    pub eta_hpt: f64,
    pub eta_lpt: f64,
    pub m_l: f64,
    pub m_h: f64,
    pub n_l: f64,
    pub n_h: f64,
    pub nl: f64,
    pub nh: f64,
    pub phi_l: f64,
    pub phi_h: f64,
    pub nu_hpt: f64,
    pub nu_lpt: f64,
    pub slip: f64,
}

/// RUNG 38. Two-spool (LPC + HPC, no bypass) off-design matching.
///
/// ```text
/// let design = build_two_spool_turbojet(gas, 3.0, 6.0, 1500.0, p0, losses);
/// let m = TwoSpoolMatcher::new(design, flight_design, 1.0);
/// let od = m.match_point(&flight_od, tt4_od).two();   // pi_lpc, pi_hpc are OUTPUTS
/// ```
pub enum TwoSpoolMatcher {
    /// `lp_disabled` — the REDUCE path. `design_engine` is then a PLAIN single-spool
    /// [`Engine`], no LPC/LPT/`A45` is ever built, and every match is forwarded verbatim.
    Degenerate(OffDesignMatcher),
    Full(TwoSpoolCore),
}

impl TwoSpoolMatcher {
    pub fn new(
        design_engine: TwoSpoolEngine, flight_design: FlightCondition, mdot_design: f64,
    ) -> Self {
        design_engine.refuse_fan("rung 38's two-spool matcher");
        TwoSpoolMatcher::Full(TwoSpoolCore::new(design_engine, flight_design, mdot_design))
    }

    /// `lp_disabled=True`. Takes a SINGLE-spool design engine, because that is what the Python
    /// contract says it is handed — a fact the signature can carry and a boolean cannot.
    pub fn lp_disabled(
        design_engine: Engine, flight_design: FlightCondition, mdot_design: f64,
    ) -> Self {
        TwoSpoolMatcher::Degenerate(
            OffDesignMatcher::new(design_engine, flight_design, mdot_design))
    }

    pub fn match_point(&self, flight: &FlightCondition, tt4: f64) -> Matched {
        match self {
            TwoSpoolMatcher::Degenerate(m) => Matched::Single(m.match_point(flight, tt4)),
            TwoSpoolMatcher::Full(c) => Matched::Two(c.match_point(flight, tt4)),
        }
    }

    /// The two-spool core, or panic — for gates that built a non-degenerate matcher.
    pub fn core(&self) -> &TwoSpoolCore {
        match self {
            TwoSpoolMatcher::Full(c) => c,
            TwoSpoolMatcher::Degenerate(_) => panic!("this matcher is lp_disabled"),
        }
    }

    /// The core, mutably — so a gate can perturb ONE captured efficiency and re-run the
    /// cascade, which is how rung 38 gate 3 and rung 39 gate 4 establish triangularity.
    /// Python does it by assigning the attribute; the captured throat areas are deliberately
    /// left alone, which is why this is not "rebuild the matcher with a different eta".
    pub fn core_mut(&mut self) -> &mut TwoSpoolCore {
        match self {
            TwoSpoolMatcher::Full(c) => c,
            TwoSpoolMatcher::Degenerate(_) => panic!("this matcher is lp_disabled"),
        }
    }
}

/// What a steady two-shaft point with no positive net thrust (BELOW IDLE: more intake drag than jet push) gets —
/// sandbox plan §§ 38–39. Judged on thrust per INLET air, as the steady matchers judge it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdleRule {
    /// The old code (§ 37): rung 40's equilibrium returns such a root from its full-speed start and refuses one its
    /// low start found; rung 103's matchers refuse it only unchoked.
    Old,
    /// Refused everywhere, in "below idle" words (the Blades and Cooling views — their shared scoring cannot take a
    /// negative thrust).
    Refuse,
    /// Rung 40's equilibrium returns it from either start, and the page says so (the Controls view, § 39). The steady
    /// matchers read it as [`IdleRule::Old`].
    Accept,
}

/// The captured hardware and the cascade — rung 38's object once `lp_disabled` is ruled out.
pub struct TwoSpoolCore {
    pub eta_m: f64,
    pub flight_design: FlightCondition,
    pub mdot_air_design: f64,
    pub hf_fuel_molar: Option<f64>,
    pub pi_lpc_design: f64,
    pub eta_lpc: f64,
    pub pi_hpc_design: f64,
    pub eta_hpc: f64,
    pub tt4_design: f64,
    pub eta_b: f64,
    pub pi_b: f64,
    pub eta_hpt: f64,
    pub eta_lpt: f64,
    /// No back-pressure is captured — see [`crate::matcher::OffDesignMatcher::pi_n`].
    pub pi_n: f64,
    pub pi_d_max: f64,
    pub f_design: f64,
    /// HP turbine NGV throat area, m².
    pub a4: f64,
    /// LP turbine NGV throat area, m² — **the third throat, and rung 38's structural novelty.**
    pub(crate) a45: f64,
    /// Nozzle throat area, m².
    pub a8: f64,
    /// The design run, kept because rung 39 reads five further stations off it.
    pub reference: EngineResult,
    fs_engine: Engine,
    /// How many times [`tau_of`](TwoSpoolCore::tau_of) has been called — see
    /// [`OffDesignMatcher::tau_calls`], same reason. § 5.7 P3 gates the per-call count, which
    /// lives inside the shipped bisection.
    pub tau_calls: std::cell::Cell<u64>,
    /// RUNG 90's customer bleed, copied off the design engine — see
    /// [`TwoSpoolEngine::customer`]. Read by rung 90's bodies alone; every other body refuses an
    /// ACTIVE one ([`refuse_customer`](Self::refuse_customer)).
    pub customer: Option<crate::customer_bleed::CustomerBleed>,
    /// RUNG 91's turbine cooling, copied off the design engine — see
    /// [`TwoSpoolEngine::cooling`]. Read by rung 91's bodies alone; every other body refuses an
    /// ACTIVE one ([`refuse_cooling`](Self::refuse_cooling)).
    pub cooling: Option<crate::turbine_cooling::TurbineCooling>,
    /// RUNG 112: the charge — spin-up and, re-set, the metal's rule. With the shares held they are in `cooling`; re-set,
    /// `cooling` is empty and each closure carries its own.
    pub charged: Option<crate::charged_rig::RigCooling>,
    /// RUNG 92's shaft-power offtake, copied off the design engine — see
    /// [`TwoSpoolEngine::offtake`]. Read by rung 92's bodies alone; every other body refuses an
    /// ACTIVE one ([`refuse_offtake`](Self::refuse_offtake)).
    pub offtake: Option<crate::shaft_offtake::ShaftOfftake>,
    /// RUNG 97: `true` forces rung 38's two-choked-throat pin on the LP turbine even where the nozzle is unchoked —
    /// "the old model". For the rung's scoring and red check only; nothing on the page or the CLI sets it. Read by
    /// [`crate::unchoked_lp::try_lp_turbine`].
    pub lp_pinned: std::cell::Cell<bool>,
    /// RUNG 102 (Part C): the afterburner, captured off the design engine — when fitted, `a8` and `pi_n` above are the
    /// fitted engine's (`A8/π_fh`, `π_n·π_fh`), so every path runs it unlit unchanged.
    pub afterburner: Option<crate::afterburner::TwoShaftAb>,
    /// How far lit it is now (0–1), set from the march time by every march's derivative and every re-read
    /// ([`light_at`](Self::light_at)); 0 while unfitted or before the light-off.
    pub ab_w: std::cell::Cell<f64>,
    /// The afterburner put out whatever `ab_w` says — the Controls view's cause test for a stop (does this step run
    /// without it?). Never set during a march.
    pub ab_out: std::cell::Cell<bool>,
    /// What the lit afterburner did at the last thrust tail solved (a readout's source; cleared by each re-read).
    pub ab_last: std::cell::Cell<Option<crate::afterburner::AbAt>>,
    /// RUNG 103: `true` lets the six steady matchers re-solve a point their pinned path cannot finish with the LP
    /// turbine free (rung 97's root) — [`crate::steady_unchoked::dispatch`]. `false` by default: every shipped path keeps
    /// rung 38's refusal; the sandbox views and rung 103's tests turn it on.
    pub below_choke: std::cell::Cell<bool>,
    /// THE BELOW-IDLE RULE (sandbox plan §§ 38–39) — what a steady point with no positive net thrust gets.
    /// [`IdleRule::Old`] by default (the old code: § 37's rule); the sandbox views choose another.
    pub idle_rule: std::cell::Cell<IdleRule>,
    /// The STANDING engine (`M0 = 0`, roadmap A3). Off by default: then Mach 0 fails exactly as it always did — the
    /// integral gases' ram check, the efficiency cascade — and rung 41's schedule methods use those failures to skip
    /// their Mach 0 column, so they must keep happening. The Controls view turns it on for the machines it builds; it
    /// changes nothing at any `M0 != 0`.
    pub standing: std::cell::Cell<bool>,
    /// THE FUEL CLOSURES' LEAN WALL (sandbox plan § 40) — the leanest burner mixture the fuel-metered closures (rungs
    /// 43/62/90/91) scan to. `None` by default: rung 43's `F_FLOOR` (0.004), a search bound, not a combustion limit. The
    /// Controls view sets it per run to half the leaner steady end's mixture when that is under it, so a slam can leave a
    /// start leaner than 0.004. Lowering it only extends the scan past the old wall: a closure that bracketed before
    /// brackets on the same samples.
    pub lean_wall: std::cell::Cell<Option<f64>>,
    /// RUNG 103: how the steady cascades solve the LP turbine right now — [`crate::steady_unchoked::SteadyLp`]. `Pin`
    /// except for the length of one re-solve (or the independent-root gate's held search).
    pub steady_lp: std::cell::Cell<crate::steady_unchoked::SteadyLp>,
    /// RUNG 103: an outer matcher's dispatch is running its pinned body, so a body it forwards to does not retry.
    pub dispatching: std::cell::Cell<bool>,
    /// RUNG 103: `true` skips the unchoked refusal and keeps the pin — "the old model" with its numbers. For the rung's
    /// scoring only; nothing on the page or the CLI sets it.
    pub pin_past_choke: std::cell::Cell<bool>,
    /// RUNG 104: the LP turbine's flow law (`crate::turbine_law`), from the design engine.
    pub turbine_law: std::cell::Cell<crate::turbine_law::TurbineLaw>,
    /// RUNG 104: the law's design capture.
    pub lp_capacity: crate::turbine_law::LpCapacity,
    /// RUNG 104: where a law provably IS the pin, use the pin's own solve ([`TwoSpoolCore::law_is_pin`]). `true` by
    /// default; gate R2 turns it off to compare the law's own search with the pin.
    pub law_shortcut: std::cell::Cell<bool>,
    /// RUNG 104's shortcut's premise, captured (repaired at rung 110): on a calorically perfect hot section the LP
    /// turbine's choked-nozzle root is pure geometry (`A45`, `A8`, `π_n`, `η_LPT`), so it is the DESIGN expansion `xd`,
    /// where every law passes its design flow, only when `A8` was sized by the choked formula — a design whose nozzle
    /// was CHOKED. Unchoked at design, `A8` is sized at the actual exit (rung 110's one nozzle rule) and the choked root
    /// is some other `x`: the shortcut would hand back the pin's pair where the law's is different, and the engine's
    /// balance jumps where the nozzle chokes (measured: perfect gas, π_c 2, π_f 1.2, α 1, the joint loop with NO root —
    /// its correction stepping from +8.5 to −14.8 kPa across 1 kPa of pt4). `false` keeps the law's own search.
    pub pin_root_is_design: bool,
    /// RUNG 105: the HP vane's flow law and its design capture (`crate::hp_vane`).
    pub hp_cap: std::cell::Cell<crate::hp_vane::HpCapacity>,
    /// RUNG 105: the flight's `p0` a transient closure solves its turbines against under the HP vane's law, with the
    /// compressor-face `(Tt2, pt2)` that flight's inlet gave — set by the transients' shared inlet step
    /// ([`crate::two_spool_transient::TwoSpoolTransientCore::inlet`]), read only through [`Self::try_hp_p0`], which
    /// hands `p0` only to a closure fed that same face. NaN until then.
    hp_flight: std::cell::Cell<[f64; 3]>,
    /// RUNG 105: where the joint HP search starts — NaN (the design ratio, from cold: every steady solve and every tail)
    /// except for the length of one closure trial under the law, when it holds `hp_last`.
    pub hp_warm: std::cell::Cell<f64>,
    /// RUNG 105: the HP ratio the last closure trial of this instant landed on (anchor C1's count: ~13 joint residuals a
    /// search from cold). Cleared by the inlet step, so each instant runs the same sequence whatever ran before it.
    pub hp_last: std::cell::Cell<f64>,
    /// RUNG 110: the fan, captured off the design engine ([`TwoSpoolEngine::fan`]). Read by rung 39's body alone; every
    /// other body refuses one ([`refuse_fan`](Self::refuse_fan)).
    pub fan: Option<FanHw>,
    /// RUNG 111 (the page's speed): rung 39's joint `(f, pt4)` loop, fast. `false` by default — every shipped path, the
    /// oracle and rungs 38–111's gates keep the plain loop bit for bit; only the sandbox's two-shaft *Fly it* turns it
    /// on. On: the fan's bar (`FAN_TOL`, `FAN_MAX`, the rounding-floor stop) with or without a fan, and the loop jumps
    /// to where its passes are heading once three plain steps shrink by one ratio ([`TwoSpoolCore::JUMP_FROM`]).
    pub fast_joint: std::cell::Cell<bool>,
    /// RUNG 112: vane 1's effective area over the share of the face air that reaches the burner, handed to the transient
    /// closures by `crate::flown_two_cooling` (which has already read the vane's law). `None` everywhere else: `A4`.
    pub(crate) a4_held: std::cell::Cell<Option<f64>>,
    /// RUNG 117: the one exhaust of a slammed mixed engine; `None` on every other core.
    pub exhaust: Option<crate::mixed_slam::Exhaust>,
}

/// RUNG 105: a closure trial's warm start, set for the length of the trial and cleared on every exit, panics included.
pub(crate) struct HpWarm<'a>(&'a TwoSpoolCore);

impl<'a> HpWarm<'a> {
    pub(crate) fn on(core: &'a TwoSpoolCore) -> Self {
        core.hp_warm.set(core.hp_last.get());
        HpWarm(core)
    }
}

impl Drop for HpWarm<'_> {
    fn drop(&mut self) {
        self.0.hp_warm.set(f64::NAN);
    }
}

impl TwoSpoolCore {
    pub const TOL: f64 = 1e-13;
    pub const MAX: usize = 200;
    /// RUNG 110: the joint `(f, pt4)` loop's bar WITH A FAN. The bypass ratio reads `pt4` (the core's flow), so the
    /// cascade's own noise now circulates — and on the table gases that noise is the property inversions' (~1e-11
    /// relative in `Tt25`, measured: the loop's gain is ~0.3 but `pt4_new` scatters ~2e-11 about its line). `TOL` is
    /// then out of reach and the loop flips between two iterates for ever. 1e-10: 3× the floor, 10× inside gate 3.
    /// A step is not the distance to the root: below choke the loop shrinks its step by only r ≈ 0.94 a pass (measured,
    /// below), so the distance is step/(1−r) ≈ 17× the bar, ~2e-9 — still inside gate 4b's 1e-7 home and 1e-6 step bars.
    pub const FAN_TOL: f64 = 1e-10;
    /// RUNG 110: the joint loop's pass cap WITH A FAN. Below choke (rung 103's free LP turbine) the bypass ratio reads
    /// pt4 strongly and the loop CRAWLS: 306 passes worst over a census of ~2 700 points (3 gases × 2 loss sets × 3
    /// design flights × 3 π_c/π_f × 3 design Tt4, flown to 3 flights down 600 K, plus rung 110's P grid), late shrink
    /// ratio ≤ 0.943 — over `MAX`. 1 000 is 3× that. `MAX` itself is shared by eight loops and oracle-gated: untouched.
    pub const FAN_MAX: usize = 1000;
    /// RUNG 110: the step below which a sign-flipping, non-shrinking joint loop is at its rounding floor (the equilibrium
    /// gas's ~1.4e-10, measured), 7× that.
    pub const FAN_FLOOR: f64 = 1e-9;
    /// RUNG 111 (`fast_joint`): the largest relative `pt4` step the loop jumps from — past it the loop is still finding
    /// its way from the design guess (a first step is ~1 relative), and a ratio read there is not the loop's own.
    pub const JUMP_FROM: f64 = 1e-2;
    /// RUNG 111 (`fast_joint`): the slowest shrink jumped along (a jump is `1/(1 − ratio)` steps, here at most 50).
    pub const JUMP_RATIO_MAX: f64 = 0.98;

    /// RUNG 92: does this core carry a shaft load that takes any power? `None` and zero demands
    /// on both shafts are INACTIVE — and an inactive one dispatches to the earlier code.
    pub fn offtake_active(&self) -> bool {
        self.offtake.is_some_and(|o| o.is_active())
    }

    /// RUNG 92's refusal, for every body that cannot model a shaft-power offtake (rungs 90/91's
    /// steady bodies included).
    pub fn refuse_offtake(&self, who: &str) {
        assert!(!self.offtake_active(),
                "rung-92: {who} cannot model a shaft-power offtake (the aircraft's generator \
                 load); build the engine's solver through rung 92 (shaft_offtake.rs) or rung 62's \
                 transient machine");
    }

    /// RUNG 90: does this core carry a customer bleed that takes any air? `None`, a zero share
    /// and a zero amount are all INACTIVE — and an inactive one dispatches to the earlier code.
    pub fn customer_active(&self) -> bool {
        self.customer.is_some_and(|c| c.is_active())
    }

    /// RUNG 91: does this core carry turbine cooling that takes any air? `None` and both shares 0
    /// are INACTIVE — and an inactive one dispatches to the earlier code.
    pub fn cooling_active(&self) -> bool {
        self.cooling.is_some_and(|c| c.is_active()) || self.re_set().is_some()
    }

    /// RUNG 112: the charge, where every point works out its own shares.
    pub fn re_set(&self) -> Option<crate::charged_rig::RigCooling> { self.charged.filter(|c| c.re_set()) }

    /// RUNG 112: what a kilogram of blade air takes from the HP shaft and gives the gas, J/kg — 0 with no charge.
    pub fn blade_spin_up(&self, nu_hp: f64) -> f64 { self.charged.map_or(0.0, |c| c.spin_up(nu_hp)) }

    /// RUNG 112's refusal, for the steady matchers other than rung 39's (which hands a charged engine to
    /// [`crate::charged_steady`]): they hold given shares and no blade speed. The uncooled ones assert it, as their other refusals.
    pub fn refuse_charged(&self, who: &str) { self.try_refuse_charged(who).unwrap_or_else(|e| panic!("{}", e.0)) }

    pub fn try_refuse_charged(&self, who: &str) -> Result<(), Abort> {
        match self.charged {
            None => Ok(()),
            Some(_) => Err(Abort(format!("rung-112: {who} does not work out the charged cooling air."))),
        }
    }

    /// RUNG 91's refusal, for every body that cannot model turbine cooling (rung 90's included).
    pub fn refuse_cooling(&self, who: &str) {
        assert!(!self.cooling.is_some_and(|c| c.is_active()),
                "rung-91: {who} cannot model turbine cooling (HPC air that rejoins at the \
                 turbines); build the engine's solver through rung 91 (turbine_cooling.rs) or \
                 rung 62's transient machine");
    }

    /// RUNG 90's refusal, for every body that cannot model the customer bleed: an explicit
    /// demand is never silently dropped (rung 89's precedent).
    pub fn refuse_customer(&self, who: &str) {
        assert!(!self.customer_active(),
                "rung-90: {who} cannot model a customer bleed (station-3 air the aircraft takes); \
                 build the engine's solver through rung 90 (customer_bleed.rs) or rung 62's \
                 transient machine");
    }

    /// RUNG 110's refusal, for every body that cannot fly a turbofan: a bypass stream is never silently dropped.
    pub fn refuse_fan(&self, who: &str) {
        assert!(self.fan.is_none(),
                "rung-110: {who} cannot fly a turbofan (air blown around the core); fly it through rung 39's map matcher on flat maps (flown_turbofan.rs)");
    }

    /// RUNG 110 — THE LP SHAFT PAYS FOR TWO STREAMS (`docs/rung110-spec.md`, anchor § 1 D2–D3). Per kilogram of core
    /// air the LP turbine's work `W = η_mL·(1+f)·(h45 − h5)` drives the core air through the fan ROOT (the LP compressor's
    /// efficiency) and `α` kilograms of bypass air through the fan TIP, both through ONE isentropic rise `Δh_s(π_f)`:
    ///
    /// ```text
    /// W = Δh_s(π_f)·(1/η_root + α(π_f)/η_f),   α(π_f) = A18·(ρV)_19(π_f) / ṁ_core,   ṁ_core = A4·pt4·MFP*/√Tt4/(1+f)
    /// ```
    ///
    /// The bypass ratio is the fan nozzle's flow over the core's — an OUTPUT, read off the two fixed throats. Both terms
    /// rise with `π_f`, so the root is unique; it is bisected from the lowest ratio that is still a fan and still blows
    /// air out of its nozzle. `ṁ_core` reads `pt4`, which reads `π_HPC`, which reads `Tt25`: with a fan the LP spool hears
    /// the HP one — rung 38's triangle closes into the outer `(f, pt4)` loop, which carries it.
    #[allow(clippy::too_many_arguments)]
    pub fn try_fan_split(
        &self, fan: &FanHw, wgas: &Gas, tt2: f64, pt2: f64, tt4: f64, f: f64, tt45: f64, tt5: f64, a4: f64,
        mfp4_pin: f64, face: FanFace,
    ) -> Result<FanSplit, Abort> {
        self.try_fan_split_at(fan, wgas, tt2, pt2, tt4, f, tt45, tt5, a4, mfp4_pin, face, self.eta_lpc, fan.bypass.eta_f)
    }

    /// RUNG 111: [`try_fan_split`](Self::try_fan_split) at given root and tip efficiencies — the fan's chart moves both
    /// off design (`docs/plans/rung111-anchor-fan-charts.md` § 1 D2). At the design's own two it is rung 110's split.
    #[allow(clippy::too_many_arguments)]
    pub fn try_fan_split_at(
        &self, fan: &FanHw, wgas: &Gas, tt2: f64, pt2: f64, tt4: f64, f: f64, tt45: f64, tt5: f64, a4: f64,
        mfp4_pin: f64, face: FanFace, eta_root: f64, eta_f: f64,
    ) -> Result<FanSplit, Abort> {
        let mdot_core = a4 * face.pt4 * mfp4_pin / powp(tt4, 0.5) / (1.0 + f);
        let w = fan.bypass.eta_m_lp * (1.0 + f) * (wgas.h_t(tt45, f) - wgas.h_t(tt5, f));
        self.try_fan_split_on(fan, wgas, tt2, pt2, mdot_core, w, face.p0, eta_root, eta_f)
    }

    /// The split at a given core airflow `mdot_core` (kg/s) and LP-shaft work `w` (J per kg of core air). RUNG 112's
    /// cooled engine enters here: its turbine's gas is not one mass at one mixture.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_fan_split_on(
        &self, fan: &FanHw, wgas: &Gas, tt2: f64, pt2: f64, mdot_core: f64, w: f64, p0: f64, eta_root: f64, eta_f: f64,
    ) -> Result<FanSplit, Abort> {
        let b = fan.bypass;
        let (h2, pr2) = (wgas.h_c(tt2), wgas.pr_c(tt2));
        let dhs = |pf: f64| wgas.h_c(wgas.t_from_pr_c(pr2 * pf)) - h2;
        let into_mixer = matches!(self.steady_lp.get(), crate::steady_unchoked::SteadyLp::Lip { .. });
        let alpha = |pf: f64, dh: f64| -> f64 {
            let s13 = FlowState { tt: wgas.t_from_h_c(h2 + dh / eta_f), pt: pf * pt2, mdot: 1.0, far: 0.0 };
            // RUNG 116: into a mixer, by the mixer's own entry law.
            let flux = if into_mixer { crate::mixer::bypass_flux(wgas, &FlowState { pt: b.pi_fn * s13.pt, ..s13 }, p0) } else { b.flux(&s13, p0, wgas) };
            fan.a18 * flux / mdot_core
        };
        let g = |pf: f64| -> f64 {
            let dh = dhs(pf);
            dh * (1.0 / eta_root + alpha(pf, dh) / eta_f) - w
        };
        let lo0 = f64::max(1.0, p0 / (b.pi_fn * pt2));
        if !(g(lo0) < 0.0) {
            return Err(Abort(FAN_NOZZLE_DRY.to_string()));
        }
        let mut hi = f64::max(lo0 * 1.05, self.pi_lpc_design);
        while !(g(hi) >= 0.0) {
            hi = lo0 + 2.0 * (hi - lo0);
            if hi > 100.0 {
                return Err(Abort("rung-110: no fan pressure ratio absorbs the LP turbine's work".to_string()));
            }
        }
        // RUNG 116: into a mixer the split is one of three nested searches, so it is found by false position.
        if into_mixer {
            let pi_f = crate::turbine_law::illinois_from(|x| Ok(-g(x)), self.pi_lpc_design.clamp(lo0, hi), 0.05 * (hi - lo0), lo0, hi, 0.0)?;
            return Ok(FanSplit { pi_f, alpha: alpha(pi_f, dhs(pi_f)), mdot_core, eta_root, eta_f, w });
        }
        let mut lo = lo0;
        for _ in 0..Self::MAX {
            let mid = 0.5 * (lo + hi);
            if g(mid) < 0.0 { lo = mid } else { hi = mid }
            if hi - lo <= 1e-15 * hi { break }
        }
        let pi_f = 0.5 * (lo + hi);
        Ok(FanSplit { pi_f, alpha: alpha(pi_f, dhs(pi_f)), mdot_core, eta_root, eta_f, w })
    }

    pub fn gas(&self) -> &Gas { &self.fs_engine.gas }

    /// RUNG 104: `A45` for the PIN law only (the old code). Every other reader goes through `crate::turbine_law`.
    pub fn a45_pin(&self) -> f64 { self.a45 }

    pub fn freestream_for(&self, flight: &FlightCondition) -> (FlowState, f64) {
        self.try_freestream_for(flight).unwrap_or_else(|e| panic!("{}", e.0))
    }

    /// The FALLIBLE twin of [`freestream_for`](Self::freestream_for) — see
    /// [`Engine::try_freestream`].
    pub fn try_freestream_for(
        &self, flight: &FlightCondition,
    ) -> Result<(FlowState, f64), Abort> {
        self.try_freestream_at(flight, self.mdot_air_design)
    }

    /// The machine's scoring: [`try_score`], or with [`standing`](Self::standing) on and the engine at rest
    /// (`v0 == 0`), [`crate::engine::score_or_static`]. Every other call is [`try_score`] unchanged.
    #[allow(clippy::too_many_arguments)]
    pub fn try_score_here(
        &self, gas: &Gas, stations: &[(&'static str, FlowState)], v0: f64, t9: f64, v9: f64, p9: f64, p0: f64,
    ) -> Result<Performance, Abort> {
        if self.standing.get() && v0 == 0.0 {
            return Ok(crate::engine::score_or_static(gas, stations, v0, t9, v9, p9, p0, gas.hpr()));
        }
        try_score(gas, stations, v0, t9, v9, p9, p0, gas.hpr())
    }

    /// [`try_freestream_for`](Self::try_freestream_for) at an EXPLICIT mass flow — what the
    /// forward rebuild needs, where the ingested air is an OUTPUT of the match and not the design
    /// value.
    ///
    /// Rungs 38/39's rebuild reaches `fs_engine` directly because it lives in this module; rung
    /// 42's rebuild is a **separate body** in [`crate::bleed`] (a deliberate duplication, not a
    /// parameterisation) and needs the same call from outside. Nothing else about the field's
    /// privacy changes.
    ///
    /// Every station-0 formation of the two-shaft machines comes through here. With [`standing`](Self::standing) on, a
    /// flight at exactly `M0 = 0` takes the standing state ([`Engine::freestream_or_static`]); off (the default), or at
    /// any other flight, it is `Engine::try_freestream`, unchanged.
    pub fn try_freestream_at(
        &self, flight: &FlightCondition, mdot: f64,
    ) -> Result<(FlowState, f64), Abort> {
        if self.standing.get() && flight.m0 == 0.0 {
            return Ok(self.fs_engine.freestream_or_static(flight, mdot));
        }
        self.fs_engine.try_freestream(flight, mdot)
    }

    /// Capture the fixed hardware from one design run — **three** throat areas, where rung 31
    /// captured two.
    pub fn new(
        design_engine: TwoSpoolEngine, flight_design: FlightCondition, mdot_design: f64,
    ) -> Self {
        let eta_m = design_engine.eta_m;
        let hf_fuel_molar = design_engine.gas.spec.hf_fuel_molar;
        let customer = design_engine.customer;
        let cooling = design_engine.cooling;
        let offtake = design_engine.offtake;
        let turbine_law = design_engine.turbine_law;
        let hp_vane = design_engine.hp_vane;
        let fan_knobs = design_engine.fan;
        let outside = design_engine.lip.unwrap_or(flight_design.p0);

        let by = |label: &str| -> Component {
            design_engine.components.iter().find(|(l, _)| *l == label)
                .unwrap_or_else(|| panic!("no component at station {label}")).1
        };
        let (mut pi_lpc_design, mut eta_lpc, mut e_lpc) = (f64::NAN, f64::NAN, None);
        if let Component::Compressor(x) = by("25") {
            pi_lpc_design = x.pi_c; eta_lpc = x.eta_c; e_lpc = x.e_c;
        }
        let (mut pi_hpc_design, mut eta_hpc, mut e_hpc) = (f64::NAN, f64::NAN, None);
        if let Component::Compressor(x) = by("3") {
            pi_hpc_design = x.pi_c; eta_hpc = x.eta_c; e_hpc = x.e_c;
        }
        let (mut tt4_design, mut eta_b, mut pi_b) = (f64::NAN, f64::NAN, f64::NAN);
        if let Component::Burner(x) = by("4") {
            tt4_design = x.tt4; eta_b = x.eta_b; pi_b = x.pi_b;
        }
        let (mut eta_hpt, mut e_hpt) = (f64::NAN, None);
        if let Component::Turbine(x) = by("45") { eta_hpt = x.eta_t; e_hpt = x.e_t; }
        let (mut eta_lpt, mut e_lpt) = (f64::NAN, None);
        if let Component::Turbine(x) = by("5") { eta_lpt = x.eta_t; e_lpt = x.e_t; }
        let (mut pi_n, mut nozzle_convergent) = (f64::NAN, false);
        if let Component::Nozzle(x) = by("9") {
            pi_n = x.pi_n; nozzle_convergent = x.convergent;
        }
        let mut pi_d_design = f64::NAN;
        if let Component::Inlet(x) = by("2") { pi_d_design = x.pi_d; }

        // Scope: isentropic knobs only (rung-31 parity).
        assert!(e_lpc.is_none() && e_hpc.is_none() && e_hpt.is_none() && e_lpt.is_none(),
                "rung 38 two-spool matching uses isentropic eta_c/eta_t maps only; \
                 polytropic is out of scope");
        assert!(nozzle_convergent,
                "rung 38 matching needs the FIXED CONVERGENT nozzle (rung 30): build the design \
                 engine with nozzle_convergent so its throat area A8 is defined");

        let pi_d_max = pi_d_design / ram_recovery(flight_design.m0);

        // Run the design cycle ONCE to capture the reference state + the THREE throat areas.
        // RUNG 112 (D38): a charged engine's hardware is cut to its COOLED design — each throat to the gas that reaches it.
        let rig = design_engine.charged.clone();
        let reference = match &rig {
            None => design_engine.run(&flight_design, mdot_design),
            Some(r) => {
                assert!(r.flight.t0 == flight_design.t0 && r.flight.p0 == flight_design.p0 && r.flight.m0 == flight_design.m0
                        && r.mdot == mdot_design, "rung-112: this engine was sized with its cooling at another design point");
                r.run.clone()
            }
        };
        let (s4, s45, s5) = (*reference.station("4"), *reference.station("45"),
                             *reference.station("5"));
        let f_design = s4.far;
        let gas = design_engine.gas;
        // The gas through each throat: all of it, or (charged) what has joined by then; and its mixture past the mixers.
        let (mdot4_r, m45, m5, f45) = match &rig {
            None => {
                let m = mdot_design * (1.0 + f_design);
                (m, m, m, f_design)
            }
            Some(_) => (s4.mdot, s45.mdot, s5.mdot, s45.far),
        };
        let a4 = mdot4_r * powp(s4.tt, 0.5) / (s4.pt * choked_mfp(&gas, s4.tt, f_design));
        let a45 = m45 * powp(s45.tt, 0.5) / (s45.pt * choked_mfp(&gas, s45.tt, f45));
        let lp_capacity =
            crate::turbine_law::LpCapacity::capture(&gas, f45, s4.pt, s45.tt, s45.pt, s5.pt, eta_lpt, a45);
        let hp_cap = crate::hp_vane::HpCapacity::capture(&gas, f_design, s4.tt, s45.pt / s4.pt, eta_hpt, a4, hp_vane);
        let (tt9_r, pt9_r) = (s5.tt, pi_n * s5.pt);     // Tt9 = Tt5; pt9 = pi_n * pt5
        let a8 = m5 * powp(tt9_r, 0.5) / (pt9_r * choked_mfp(&gas, tt9_r, f45));
        // RUNG 110: the fan nozzle, sized from the design run's bypass flow at its actual exit; and the core nozzle,
        // when UNCHOKED at design (a turbofan's often is), sized at its actual exit too (the free LP root's own flux,
        // rung 97) — the choked formula above would size a throat that passes the design flow only when sonic, so the
        // engine flown at its own design point would not return to it. Every engine, fan or not (the user's decision,
        // 2026-11-20: one rule, no step on the bypass knob); a choked design keeps the line above, bit for bit.
        let fan = fan_knobs.map(|b| {
            let s13 = b.s13(reference.station("2"), pi_lpc_design, b.alpha, &gas);
            let flux = b.flux(&s13, outside, &gas);
            assert!(flux > 0.0, "rung-110: this fan cannot push its air out at the design point — the fan nozzle's \
                                 pressure does not beat the outside air. Raise the fan pressure ratio.");
            FanHw { bypass: b, a18: b.alpha * mdot_design / flux }
        });
        let design_choked = !(reference.p9 <= outside + 1e-6);
        let a8 = if !design_choked {
            m5 / (reference.p9 / (gas.r_t_at(f45) * reference.t9) * reference.v9)
        } else {
            a8
        };
        // RUNG 102: fitted, the unlit duct costs the flame holders' loss, so the dry throat opens by 1/π_fh — the same
        // choked flow, the core where the unfitted engine has it.
        let afterburner = design_engine.afterburner
            .map(|fit| crate::afterburner::TwoShaftAb::capture(&gas, &s5, a8, pi_n, fit));
        let (a8, pi_n) = match afterburner {
            Some(ab) => (ab.a8_dry, pi_n * ab.fit.ab.pi_fh),
            None => (a8, pi_n),
        };

        TwoSpoolCore {
            eta_m, flight_design, mdot_air_design: mdot_design, hf_fuel_molar,
            pi_lpc_design, eta_lpc, pi_hpc_design, eta_hpc, tt4_design, eta_b, pi_b,
            eta_hpt, eta_lpt, pi_n, pi_d_max, f_design, a4, a45, a8, reference,
            fs_engine: Engine::new(gas, Vec::new(), eta_m),
            tau_calls: std::cell::Cell::new(0),
            customer,
            cooling,
            charged: rig.as_ref().map(|r| r.cooling),
            offtake,
            lp_pinned: std::cell::Cell::new(false),
            afterburner,
            ab_w: std::cell::Cell::new(0.0),
            ab_out: std::cell::Cell::new(false),
            ab_last: std::cell::Cell::new(None),
            below_choke: std::cell::Cell::new(false),
            idle_rule: std::cell::Cell::new(IdleRule::Old),
            standing: std::cell::Cell::new(false),
            lean_wall: std::cell::Cell::new(None),
            steady_lp: std::cell::Cell::new(crate::steady_unchoked::SteadyLp::Pin),
            dispatching: std::cell::Cell::new(false),
            pin_past_choke: std::cell::Cell::new(false),
            turbine_law: std::cell::Cell::new(turbine_law),
            // RUNG 112: with coolant between the throats rungs 104/105's shortcuts do not hold, nor for the uncooled gas on
            // throats cut for a cooled one.
            law_shortcut: std::cell::Cell::new(rig.is_none()),
            pin_root_is_design: design_choked && rig.is_none(),
            lp_capacity,
            hp_cap: std::cell::Cell::new(hp_cap),
            hp_flight: std::cell::Cell::new([f64::NAN; 3]),
            hp_warm: std::cell::Cell::new(f64::NAN),
            hp_last: std::cell::Cell::new(f64::NAN),
            fan,
            fast_joint: std::cell::Cell::new(false),
            a4_held: std::cell::Cell::new(None),
            exhaust: None,
        }
    }

    /// RUNG 105: the HP vane's law now.
    pub fn hp_vane(&self) -> crate::hp_vane::HpVane { self.hp_cap.get().law }

    /// RUNG 105: switch the HP vane's law (recaptured on the same design).
    pub fn set_hp_vane(&self, law: crate::hp_vane::HpVane) {
        self.hp_cap.set(self.hp_cap.get().with_law(self.gas(), law));
    }

    /// RUNG 105: record the flight a transient's inlet step just read — its `p0` and the face `(Tt2, pt2)` it gave.
    pub fn set_hp_flight(&self, p0: f64, tt2: f64, pt2: f64) {
        self.hp_flight.set([p0, tt2, pt2]);
    }

    /// RUNG 105: the flight's `p0` for a transient closure fed the face `(tt2, pt2)` — read at the closure's ENTRY, before
    /// any trial-skipping search can re-word a refusal. NaN on the pin (which never reads it). Under the law, refused in
    /// words where this engine's inlet step has not run, or last ran for a different face: the stored `p0` would be
    /// another flight's, and the turbines would be solved against the wrong ambient pressure without a sign.
    pub fn try_hp_p0(&self, tt2: f64, pt2: f64, who: &str) -> Result<f64, Abort> {
        if self.hp_vane() == crate::hp_vane::HpVane::Pin {
            return Ok(f64::NAN);
        }
        let [p0, t, p] = self.hp_flight.get();
        if p0.is_nan() || t.to_bits() != tt2.to_bits() || p.to_bits() != pt2.to_bits() {
            return Err(crate::hp_vane::no_flight(who));
        }
        Ok(p0)
    }

    /// RUNG 114: the flight's `p0` for a transient closure whose fan nozzle pushes against it, stored by the engine's inlet
    /// step ([`set_hp_flight`](Self::set_hp_flight)) and refused for another face, as [`try_hp_p0`](Self::try_hp_p0). NaN with
    /// no fan, which never reads it.
    pub fn try_fan_p0(&self, tt2: f64, pt2: f64) -> Result<f64, Abort> {
        if self.fan.is_none() {
            return Ok(f64::NAN);
        }
        // RUNG 117: into a mixer the fan blows against the pressure held there.
        if let crate::steady_unchoked::SteadyLp::Room { p } = self.steady_lp.get() { return Ok(p) }
        let [p0, t, p] = self.hp_flight.get();
        if p0.is_nan() || t.to_bits() != tt2.to_bits() || p.to_bits() != pt2.to_bits() {
            return Err(Abort("rung-114: the fan's closure was reached without its flight's outside pressure: call it through \
                              an instant (which reads the flight's inlet first), not on its own".to_string()));
        }
        Ok(p0)
    }

    /// The LP shaft's mechanical efficiency: with a fan its own (rung 110), else the engine's one.
    pub fn eta_m_lp(&self) -> f64 { self.fan.as_ref().map_or(self.eta_m, |f| f.bypass.eta_m_lp) }

    /// RUNG 102: set the afterburner's light-off fraction for march time `s` (a no-op unfitted).
    pub fn light_at(&self, s: f64) {
        if let Some(ab) = &self.afterburner {
            self.ab_w.set(ab.w_at(s));
        }
    }

    /// RUNG 102: the afterburner as lit now, or `None` (unfitted, or not yet lit).
    pub fn lit_ab(&self) -> Option<crate::afterburner::LitAb> {
        let w = self.ab_w.get();
        self.afterburner.filter(|_| w > 0.0 && !self.ab_out.get()).map(|ab| crate::afterburner::LitAb { ab, w })
    }

    // --- a gas whose station-4 mixture is frozen at THIS trial burn condition --------------

    /// See [`OffDesignMatcher::working_gas`] — identical need, same solution. `None` means "use
    /// the shared design gas".
    ///
    /// **Slice K shipped this INFALLIBLE, with the reason written down, and SLICE L IS WHERE THE
    /// REASON EXPIRES.** § 5.7 (e) argued "rungs 38/39 contain no `try`/`except` anywhere, so no
    /// caller here marches past a failure and there is nothing for an [`Abort`] to be control
    /// flow *for*". Correct then, and it is a statement about the CALLERS, not about this
    /// function — rung 41 adds the first three (`surge_margin_schedule`, `running_line_map`,
    /// `flow_coefficient_turn`), and the equilibrium Newton raises **14 times** inside their
    /// caught scope on the dump grid. The twin below is what that costs. Kept as a pair of
    /// functions rather than a rewrite, so slice K's gated body is the one still running.
    /// (2026-10-05: the Newton's `-80` floor, now lowered, was behind those raises; the twin
    /// stays — the burner's own `f >= 0` refusal reaches the same scope as an `Abort`.)
    ///
    /// [`Abort`]: crate::gas::Abort
    pub fn working_gas(&self, f: f64, tt4: f64, pt4: f64) -> Option<Gas> {
        self.try_working_gas(f, tt4, pt4).unwrap_or_else(|e| panic!("{}", e.0))
    }

    /// The FALLIBLE twin of [`working_gas`](Self::working_gas) — see [`Abort`].
    ///
    /// [`Abort`]: crate::gas::Abort
    pub fn try_working_gas(&self, f: f64, tt4: f64, pt4: f64) -> Result<Option<Gas>, Abort> {
        if !self.gas().is_equilibrium() {
            return Ok(None);
        }
        let g = Gas::reacting_equilibrium_with(
            self.hf_fuel_molar.expect("an equilibrium gas carries hf_fuel_molar"), 0.0);
        g.try_freeze_equilibrium(f, tt4, pt4)?;
        Ok(Some(g))
    }

    // --- the shared (★) mechanism: one choked-throat PAIR pins one turbine's tau -----------

    /// `tau_t` and `Tt_out` from the isentropic-efficiency map at a trial `pi_t`.
    ///
    /// Split out of the bisection below because it is called once per residual **and once more
    /// after the loop** — which is why the instrument reads 47 where the loop runs 44 times
    /// (§ 5.7 (d)).
    pub fn tau_of(&self, gas: &Gas, tt_in: f64, f: f64, pi_t: f64, eta: f64) -> (f64, f64) {
        self.try_tau_of(gas, tt_in, f, pi_t, eta).unwrap_or_else(|e| panic!("{}", e.0))
    }

    /// The FALLIBLE twin of [`tau_of`](Self::tau_of) — see [`Abort`].
    ///
    /// **The whole of slice L's new fallible surface below the matcher is this one line**: the
    /// isentropic `t_from_pr_t` at a trial expansion ratio. The two other inversions in this
    /// body (`t_from_h_t`, twice) reach the same solver and raise **0** times on the dump grid,
    /// so they keep their panics — see [`crate::gas::try_solve`].
    ///
    /// The counter is bumped BEFORE the fallible call, so a raising call still counts as a call
    /// — which is what Python's frame count would say, and what the (★) census compares.
    ///
    /// [`Abort`]: crate::gas::Abort
    pub fn try_tau_of(
        &self, gas: &Gas, tt_in: f64, f: f64, pi_t: f64, eta: f64,
    ) -> Result<(f64, f64), Abort> {
        self.tau_calls.set(self.tau_calls.get() + 1);
        let tt_outs = gas.try_t_from_pr_t(gas.pr_t(tt_in, f) * pi_t, f)?;
        let dh_ideal = gas.h_t(tt_in, f) - gas.h_t(tt_outs, f);
        let tt_out = gas.t_from_h_t(gas.h_t(tt_in, f) - eta * dh_ideal, f);
        Ok((tt_out / tt_in, tt_out))
    }

    /// Bisect `pi_t` so `pi_t/sqrt(tau_t) = A_in·MFP(Tt_in) / (A_out·pi_loss·MFP(Tt_out))`.
    ///
    /// **THE (★) TRICK, PARAMETERISED SO IT SERVES BOTH TURBINES** — (★-HP) is
    /// `A_in = A4, A_out = A45, pi_loss = 1` (no loss modelled in the inter-turbine duct);
    /// (★-LP) is `A_in = A45, A_out = A8, pi_loss = pi_n` (the nozzle's real loss). That ONE
    /// function serving two throats pairs is rung 38's whole structural content: a second shaft
    /// costs a third throat, not a second mechanism.
    ///
    /// Same monotone bracket and tolerance as [`OffDesignMatcher`]'s single-spool solve. `TOL`
    /// is used **absolutely** here, so the loop runs `ceil(log2(0.979/1e-13)) = 44` times at
    /// every call, with no spread — measured over 10 502 calls on both interpreters.
    /// Returns `(pi_t, tau_t, Tt_out)`.
    pub fn solve_choked_turbine(
        &self, gas: &Gas, tt_in: f64, f: f64, a_in: f64, a_out: f64, pi_loss: f64, eta: f64,
    ) -> (f64, f64, f64) {
        self.try_solve_choked_turbine(gas, tt_in, f, a_in, a_out, pi_loss, eta)
            .unwrap_or_else(|e| panic!("{}", e.0))
    }

    /// The FALLIBLE twin of [`solve_choked_turbine`](Self::solve_choked_turbine) — see
    /// [`Abort`].
    ///
    /// The bracket-straddle guard STAYS an `assert!` inside the fallible body, and that is not
    /// an oversight: it fires **0** times across slice K's and slice L's grids, so making it an
    /// `Abort` would add a control-flow path with no reachable failure — a gate that measures
    /// nothing (the [`Abort`] rule's own words). What propagates is the residual's inversion.
    ///
    /// [`Abort`]: crate::gas::Abort
    #[allow(clippy::too_many_arguments)]
    pub fn try_solve_choked_turbine(
        &self, gas: &Gas, tt_in: f64, f: f64, a_in: f64, a_out: f64, pi_loss: f64, eta: f64,
    ) -> Result<(f64, f64, f64), Abort> {
        // The perfect gas is its three constants, so there the whole solve is a function of nine numbers: a repeat (rung
        // 104's shortcut solves the pin it has just solved; a march asks again at the same instant) is answered from the
        // last solves. Exact bits only, so nothing can move (2026-12-24, a speed-up).
        let key = gas.hot_is_cpg().then(|| [
            tt_in, f, a_in, a_out, pi_loss, eta, gas.spec.gamma_t, gas.spec.cp_t, gas.spec.r_t].map(f64::to_bits));
        if let Some((v, reads)) = key.and_then(|k| choke_memo::get(&k)) {
            self.tau_calls.set(self.tau_calls.get() + reads);
            return Ok(v);
        }
        let before = self.tau_calls.get();
        let v = self.solve_choked_turbine_afresh(gas, tt_in, f, a_in, a_out, pi_loss, eta)?;
        if let Some(k) = key {
            choke_memo::put(k, v, self.tau_calls.get() - before);
        }
        Ok(v)
    }

    #[allow(clippy::too_many_arguments)]
    fn solve_choked_turbine_afresh(
        &self, gas: &Gas, tt_in: f64, f: f64, a_in: f64, a_out: f64, pi_loss: f64, eta: f64,
    ) -> Result<(f64, f64, f64), Abort> {
        let mfp_in = try_choked_mfp(gas, tt_in, f)?;
        // `try_tau_of`'s body with the inlet's two readings taken once (they do not depend on the trial).
        let (pr_in, h_in) = (gas.pr_t(tt_in, f), gas.h_t(tt_in, f));
        let resid = |pi_t: f64| -> Result<(f64, f64, f64), Abort> {
            let tt_outs = gas.try_t_from_pr_t(pr_in * pi_t, f)?;
            let dh_ideal = h_in - gas.h_t(tt_outs, f);
            let tt_out = gas.t_from_h_t(h_in - eta * dh_ideal, f);
            let root_tau = powp(tt_out / tt_in, 0.5);
            let (mfp_out, tstar) = crate::components::try_choked_mfp_throat(gas, tt_out, f)?;
            let rhs = a_in * mfp_in / (a_out * pi_loss * mfp_out);
            Ok((pi_t / root_tau - rhs, root_tau, tstar))
        };
        // `tau_calls` keeps counting what the halving READS (rung 38's gated 47), evaluated or known.
        let count = |n: u64| self.tau_calls.set(self.tau_calls.get() + n);

        let (lo, hi) = (0.02, 0.999);
        count(1);
        let flo = resid(lo)?.0;
        count(1);
        let fhi = resid(hi)?.0;
        assert!(flo < 0.0 && 0.0 < fhi,
                "rung-38 turbine choke-match bracket does not straddle the root");
        let (pi_t, n) = crate::components::replay_choke_match(&resid, gas, lo, hi, flo, Self::TOL, Self::MAX)?;
        count(n);
        let (tau_t, tt_out) = self.try_tau_of(gas, tt_in, f, pi_t, eta)?;
        Ok((pi_t, tau_t, tt_out))
    }

    // --- the burner f-solve (reuses the shipped burner formulas) ---------------------------

    pub fn solve_f(&self, tt3: f64, pt4: f64, tt4: f64) -> f64 {
        self.try_solve_f(tt3, pt4, tt4).unwrap_or_else(|e| panic!("{}", e.0))
    }

    /// The FALLIBLE twin of [`solve_f`](Self::solve_f) — see [`Abort`]. Both arms can raise
    /// inside rung 41's caught scope: the equilibrium burner 0 times and this loop's own
    /// non-convergence 3 times on the dump grid.
    ///
    /// [`Abort`]: crate::gas::Abort
    pub fn try_solve_f(&self, tt3: f64, pt4: f64, tt4: f64) -> Result<f64, Abort> {
        let gas = self.gas();
        if gas.is_equilibrium() {
            return Burner::new(tt4, self.eta_b, self.pi_b)
                .try_solve_equilibrium(tt3, pt4, gas);
        }
        let h3 = gas.h_c(tt3);
        let mut f = 0.0;
        for _ in 0..Self::MAX {
            let h4 = gas.h_t(tt4, f);
            let f_new = (h4 - h3) / (self.eta_b * gas.hpr() - h4);
            // `f` climbs to its root from below, so a rich iterate means no lean mixture reaches this `Tt4`.
            gas.try_lean(f_new)?;
            if (f_new - f).abs() <= Self::TOL * (f_new + 1e-30) {
                return Ok(f_new);
            }
            f = f_new;
        }
        Err(Abort("rung-38 off-design burner f did not converge".to_string()))
    }

    // --- the triangular cascade at a FIXED (Tt2, Tt4, f) -----------------------------------

    /// Steps 1–4 of `docs/rung38-spec.md`, at a FIXED scalar `f` — the one shared state.
    ///
    /// **THE TRIANGULARITY IS A CODE-LEVEL GUARANTEE, NOT A NUMERICAL COINCIDENCE.** Step 3
    /// (`pi_lpc`) reads only `eta_lpc`, `A45`, `A8`, `eta_lpt`, `eta_m` and `(Tt2, Tt4, f)` —
    /// never `eta_hpc` and never `pi_hpc_design`. Step 4 then reads step 3's `Tt25`. Exposed as
    /// its own method, as the Python's is, so a gate can perturb one spool's constants at a
    /// FIXED `(Tt2, Tt4, f)` and the outer joint loop cannot confound the reading.
    pub fn cascade(&self, wgas: &Gas, tt2: f64, tt4: f64, f: f64) -> Cascade {
        self.try_cascade(wgas, tt2, tt4, f).unwrap_or_else(|e| panic!("{}", e.0))
    }

    /// The FALLIBLE twin of [`cascade`](Self::cascade) — see [`Abort`].
    ///
    /// [`Abort`]: crate::gas::Abort
    pub fn try_cascade(
        &self, wgas: &Gas, tt2: f64, tt4: f64, f: f64,
    ) -> Result<Cascade, Abort> {
        self.refuse_fan("rung 38's cascade");
        counters::bump_cascade();
        // Step 1 (★-HP): tau_HPT from (A4, A45) alone.
        // Step 2 (★-LP): tau_LPT from (A45, A8) alone — needs the nozzle choked (rung 103: or the re-solve's root).
        // RUNG 104: under a flow law the two are one joint solve (the pin: the old order, literally).
        let (((pi_hpt, tau_hpt, tt45), (pi_lpt, tau_lpt, tt5)), a4) = self.try_turbine_pair_hp(
            wgas, tt4, f, self.eta_hpt,
            |tt45, pi_hpt| Ok((crate::steady_unchoked::try_lp_steady(self, wgas, tt45, f, self.eta_lpt, pi_hpt)?,
                               self.eta_lpt)))?;

        // Step 3: LP shaft balance -> pi_LPC. NO reference to the HP spool.
        let dh_lpt = self.eta_m * (1.0 + f) * (wgas.h_t(tt45, f) - wgas.h_t(tt5, f));
        let tt25 = wgas.t_from_h_c(wgas.h_c(tt2) + dh_lpt);
        let (h2, h25) = (wgas.h_c(tt2), wgas.h_c(tt25));
        let tt25s = wgas.t_from_h_c(h2 + self.eta_lpc * (h25 - h2));
        let pi_lpc = wgas.pr_c(tt25s) / wgas.pr_c(tt2);

        // Step 4: HP shaft balance -> pi_HPC. Needs Tt25, just solved in step 3.
        let dh_hpt = self.eta_m * (1.0 + f) * (wgas.h_t(tt4, f) - wgas.h_t(tt45, f));
        let tt3 = wgas.t_from_h_c(wgas.h_c(tt25) + dh_hpt);
        let (h25b, h3) = (wgas.h_c(tt25), wgas.h_c(tt3));
        let tt3s = wgas.t_from_h_c(h25b + self.eta_hpc * (h3 - h25b));
        let pi_hpc = wgas.pr_c(tt3s) / wgas.pr_c(tt25);

        Ok(Cascade { pi_hpt, tau_hpt, tt45, pi_lpt, tau_lpt, tt5, pi_lpc, tt25, pi_hpc, tt3, a4 })
    }

    // --- match one operating point ---------------------------------------------------------

    /// Match the two-spool engine at `(flight, Tt4)`. `pi_lpc`, `pi_hpc` are OUTPUTS.
    ///
    /// Python spells this `match`, which is a Rust keyword.
    ///
    /// The joint `(f, pt4)` fixed point is the ONE place the two spools share state; everything
    /// under it is the triangular cascade with no 2×2 solve. **It caps out far more often than
    /// slice I's single-spool one** — 23 of 105 matched cells against two — and when it does,
    /// both halves of the stopping rule cycle TOGETHER over 2 to 6 distinct values, where the
    /// single spool failed the two halves for different reasons (§ 5.7 (b)). So the answer is
    /// the 200th iterate of a fixed count, and every pass is reproduced deliberately. Worse:
    /// **whether it caps is interpreter-dependent** — CPython and PyPy disagree at 29 of 126
    /// cells, between ~8 passes and never (§ 5.7 (c)).
    pub fn match_point(&self, flight: &FlightCondition, tt4: f64) -> TwoSpoolResult {
        self.refuse_customer("rung 38's two-spool matcher");
        self.refuse_fan("rung 38's two-spool matcher");
        self.refuse_cooling("rung 38's two-spool matcher");
        self.refuse_charged("rung 38's two-spool matcher");
        self.refuse_offtake("rung 38's two-spool matcher");
        let pi_d = self.pi_d_max * ram_recovery(flight.m0);
        let (state0, _v0) = self.freestream_for(flight);
        let (tt2, pt2) = (state0.tt, pi_d * state0.pt);

        let (mut f, mut pt4) =
            (self.f_design, self.pi_b * self.pi_hpc_design * self.pi_lpc_design * pt2);
        let mut c = Cascade { pi_hpt: f64::NAN, tau_hpt: f64::NAN, tt45: f64::NAN,
                              pi_lpt: f64::NAN, tau_lpt: f64::NAN, tt5: f64::NAN,
                              pi_lpc: f64::NAN, tt25: f64::NAN, pi_hpc: f64::NAN,
                              tt3: f64::NAN, a4: f64::NAN };
        for _ in 0..Self::MAX {
            crate::steady_unchoked::track_pt4(self, pt4);
            let owned = self.working_gas(f, tt4, pt4);
            let wgas = owned.as_ref().unwrap_or(self.gas());
            c = self.cascade(wgas, tt2, tt4, f);

            let pt4_new = self.pi_b * c.pi_hpc * c.pi_lpc * pt2;
            let f_new = self.solve_f(c.tt3, pt4_new, tt4);
            let done = (f_new - f).abs() <= Self::TOL * (f_new + 1e-30)
                && (pt4_new - pt4).abs() <= Self::TOL * pt4_new;
            f = f_new;
            pt4 = pt4_new;
            if done {
                break;
            }
        }

        assert!(c.pi_lpc > 1.0 && c.pi_hpc > 1.0 && 0.0 < c.tau_hpt && c.tau_hpt < 1.0
                    && 0.0 < c.tau_lpt && c.tau_lpt < 1.0,
                "rung-38 two-spool match unphysical");

        let owned = self.working_gas(f, tt4, pt4);
        let wgas = owned.as_ref().unwrap_or(self.gas());
        let mdot4 = c.a4 * pt4 * choked_mfp(wgas, tt4, f) / powp(tt4, 0.5);
        let mdot_air = mdot4 / (1.0 + f);

        // Rung 38's `match` is DELIBERATELY the infallible one: Python's rung 38 has no caller
        // that catches, and the twin rule is about the CALLERS. Rung 39's — which rung 41 does
        // catch — is the fallible one below.
        let r = self.try_rebuild(flight, pi_d, c.pi_lpc, c.pi_hpc, tt4, mdot_air,
                                 self.eta_lpc, self.eta_hpc, self.eta_hpt, self.eta_lpt, 0.0, None)
            .unwrap_or_else(|e| panic!("{}", e.0));
        let nozzle_choked = r.exit_p9 > flight.p0 + 1e-6;

        // RUNG 103: with the switch on, the guard's point is re-solved with the LP turbine free (this matcher is
        // infallible, so it re-solves here only and its branch's failures panic in their own words).
        if !nozzle_choked {
            use crate::steady_unchoked::{refuse_unchoked, rung38_below_choke, SteadyLp};
            if self.below_choke.get() && self.steady_lp.get() == SteadyLp::Pin {
                return rung38_below_choke(self, flight.p0, tt4, || self.match_point(flight, tt4), |x| x.thrust);
            }
            let refuse = refuse_unchoked(self, tt4, (1.0 + r.s4.far) * r.exit_v9 - r.v0)
                .unwrap_or_else(|e| panic!("{}", e.0));
            // SCOPE GUARD (`docs/rung38-spec.md` § Scope). Unchoke relocates rung 33's inversion one
            // throat upstream onto the LP spool — a genuinely different solve, BUILT BY RUNG 103 behind its
            // switch. FLAG, DON'T LIE, where rung 33 could DISPATCH. It fires on 23 of the 147-cell dump
            // grid, so it is a live band along the cold/slow edge and not a corner (§ 5.7 (e)).
            assert!(!refuse,
                "rung-38 two-spool match at Tt4={tt4:.0}, M0={:.2}: nozzle UNCHOKED -- OUT OF \
                 SCOPE (docs/rung38-spec.md 'Scope'). The LP turbine's geometric tau_LPT pin \
                 (*-LP) is only valid while the nozzle stays choked; a rung-33-shaped follow-on \
                 would resolve the LP spool's own subsonic branch.", flight.m0);
        }

        r.into_result(self, flight, tt4, mdot_air, &c)
    }

    /// The FORWARD rebuild both rungs end with — freestream through nozzle at the derived
    /// `(pi_lpc, pi_hpc, mdot_air)` and the four efficiencies, on a fresh gas.
    ///
    /// Fires every shipped conservation assert (both compressors, burner, both turbines,
    /// nozzle) — rung 31's discipline on two shafts. The four efficiencies are PARAMETERS for
    /// the reason slice J made rung 31's two parameters: rung 38 passes its fixed design values
    /// and reads exactly as before, rung 39 passes the map's values at the operating point, and
    /// the Python duplicates the whole body across the two `match` methods.
    #[allow(clippy::too_many_arguments)]
    ///
    /// RUNG 111 (*Fly it*'s afterburner on two shafts): the forward rebuild's core stations 0 → 5 at a solved point's
    /// `(π_LPC, π_HPC, ṁ_air)` and four efficiencies — [`try_rebuild`](Self::try_rebuild) itself, at this flight's inlet
    /// recovery, with no fan — plus `V0` and the rebuild's gas. The caller continues from station 5 (the afterburner's
    /// own exit, `afterburner::lp_exit`); the rebuild's own dry nozzle is not read.
    #[allow(clippy::too_many_arguments)]
    pub fn try_core_stations(
        &self, flight: &FlightCondition, pi_lpc: f64, pi_hpc: f64, tt4: f64, mdot_air: f64, eta_lpc: f64,
        eta_hpc: f64, eta_hpt: f64, eta_lpt: f64,
    ) -> Result<(Vec<(&'static str, FlowState)>, f64, Gas), Abort> {
        assert!(self.fan.is_none(), "the afterburner is not modelled with a fan");
        let pi_d = self.pi_d_max * ram_recovery(flight.m0);
        let r = self.try_rebuild(flight, pi_d, pi_lpc, pi_hpc, tt4, mdot_air, eta_lpc, eta_hpc, eta_hpt, eta_lpt, 0.0,
                                 None)?;
        Ok((vec![("0", r.state0), ("2", r.s2), ("25", r.s25), ("3", r.s3), ("4", r.s4), ("45", r.s45), ("5", r.s5)],
            r.v0, r.gas))
    }

    /// RUNG 110: with a fan, `alpha` kilograms of bypass air per kilogram of core air go through the fan tip at `pi_lpc`
    /// and out of the fan nozzle, and the LP turbine pays for them. Read only with a fan. Stations 0 to 5 and 13: RUNG 116's
    /// streams go on into a mixer from here.
    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    pub(crate) fn try_rebuild_core(
        &self, flight: &FlightCondition, pi_d: f64, pi_lpc: f64, pi_hpc: f64, tt4: f64,
        mdot_air: f64, eta_lpc: f64, eta_hpc: f64, eta_hpt: f64, eta_lpt: f64, alpha: f64, eta_f: Option<f64>,
    ) -> Result<(RebuiltCore, Option<FanHw>), Abort> {
        let rgas = if self.gas().is_equilibrium() {
            Gas::reacting_equilibrium_with(
                self.hf_fuel_molar.expect("an equilibrium gas carries hf_fuel_molar"), 0.0)
        } else {
            self.gas().clone()
        };
        let (state0, v0) = self.try_freestream_at(flight, mdot_air)?;
        let s2 = Inlet::new(pi_d).apply(&state0, &rgas);
        let s25 =Compressor::new(pi_lpc, eta_lpc, None).apply(&s2, &rgas);
        let s3 = Compressor::new(pi_hpc, eta_hpc, None).apply(&s25, &rgas);
        let s4 = Burner::new(tt4, self.eta_b, self.pi_b).apply(&s3, &rgas);
        let dh_hpt_reb = (rgas.h_c(s3.tt) - rgas.h_c(s25.tt)) / (self.eta_m * (1.0 + s4.far));
        let s45 = Turbine::new(eta_hpt, None).apply(&s4, &rgas, dh_hpt_reb);
        // RUNG 111: the tip at the chart's efficiency (`None`: the captured one, rung 110).
        let fan = self.fan.map(|fh| FanHw { bypass: Bypass { eta_f: eta_f.unwrap_or(fh.bypass.eta_f), ..fh.bypass }, ..fh });
        let s13 = fan.map(|fh| fh.bypass.s13(&s2, pi_lpc, alpha, &rgas));
        let dh_lpt_reb = match (fan, s13) {
            (Some(fh), Some(s13)) => {
                let w = (rgas.h_c(s25.tt) - rgas.h_c(s2.tt)) + alpha * (rgas.h_c(s13.tt) - rgas.h_c(s2.tt));
                w / (fh.bypass.eta_m_lp * (1.0 + s4.far))
            }
            _ => (rgas.h_c(s25.tt) - rgas.h_c(s2.tt)) / (self.eta_m * (1.0 + s4.far)),
        };
        let s5 = Turbine::new(eta_lpt, None).apply(&s45, &rgas, dh_lpt_reb);
        Ok((RebuiltCore { state0, v0, s2, s25, s3, s4, s45, s5, s13, gas: rgas }, fan))
    }

    /// The rebuilt core and its own exits.
    #[allow(clippy::too_many_arguments)]
    fn try_rebuild(
        &self, flight: &FlightCondition, pi_d: f64, pi_lpc: f64, pi_hpc: f64, tt4: f64,
        mdot_air: f64, eta_lpc: f64, eta_hpc: f64, eta_hpt: f64, eta_lpt: f64, alpha: f64, eta_f: Option<f64>,
    ) -> Result<TwoSpoolRebuilt, Abort> {
        let (RebuiltCore { state0, v0, s2, s25, s3, s4, s45, s5, s13, gas: rgas }, fan) =
            self.try_rebuild_core(flight, pi_d, pi_lpc, pi_hpc, tt4, mdot_air, eta_lpc, eta_hpc, eta_hpt, eta_lpt, alpha, eta_f)?;
        let exit = Nozzle::convergent(flight.p0, self.pi_n).try_apply(&s5, &rgas)?;
        let fan = match (fan, s13) {
            (Some(fh), Some(s13)) => Some((alpha, s13, fh.bypass.try_exit(&s13, flight.p0, &rgas)?)),
            _ => None,
        };
        Ok(TwoSpoolRebuilt {
            state0, v0, s2, s25, s3, s4, s45, s5,
            exit_state: exit.state, exit_m9: exit.m9, exit_t9: exit.t9, exit_v9: exit.v9,
            exit_p9: exit.p9, gas: rgas, fan,
        })
    }
}

/// The forward rebuild ahead of its nozzles.
pub(crate) struct RebuiltCore {
    pub state0: FlowState, pub v0: f64, pub s2: FlowState, pub s25: FlowState, pub s3: FlowState, pub s4: FlowState,
    pub s45: FlowState, pub s5: FlowState, pub s13: Option<FlowState>, pub gas: Gas,
}

/// The forward rebuild's eight stations plus the nozzle exit.
struct TwoSpoolRebuilt {
    state0: FlowState,
    v0: f64,
    s2: FlowState,
    s25: FlowState,
    s3: FlowState,
    s4: FlowState,
    s45: FlowState,
    s5: FlowState,
    exit_state: FlowState,
    exit_m9: f64,
    exit_t9: f64,
    exit_v9: f64,
    exit_p9: f64,
    gas: Gas,
    /// RUNG 110: `(alpha, station 13, the fan nozzle's exit)` with a fan.
    fan: Option<(f64, FlowState, NozzleExit)>,
}

impl TwoSpoolRebuilt {
    /// Score the rebuilt cycle and assemble the result both rungs return.
    fn into_result(
        self, core: &TwoSpoolCore, flight: &FlightCondition, tt4: f64, mdot_air: f64,
        c: &Cascade,
    ) -> TwoSpoolResult {
        self.try_into_result(core, flight, tt4, mdot_air, c)
            .unwrap_or_else(|e| panic!("{}", e.0))
    }

    /// The FALLIBLE twin — see [`Abort`]. The only thing that can raise here is
    /// [`try_score`]'s efficiency cascade, and it does: **27 cells** of the dump grid, every one
    /// a cell rung 41's schedule methods skip.
    ///
    /// [`Abort`]: crate::gas::Abort
    fn try_into_result(
        self, core: &TwoSpoolCore, flight: &FlightCondition, tt4: f64, mdot_air: f64,
        c: &Cascade,
    ) -> Result<TwoSpoolResult, Abort> {
        if let Some(fan) = self.fan_out(flight.p0) {
            return Ok(self.into_fan_result(core, flight, tt4, mdot_air, c, fan));
        }
        let TwoSpoolRebuilt { state0, v0, s2, s25, s3, s4, s45, s5,
                              exit_state, exit_m9, exit_t9, exit_v9, exit_p9, gas: rgas, fan: _ } = self;
        let stations = vec![
            ("0", state0), ("2", s2), ("25", s25), ("3", s3), ("4", s4),
            ("45", s45), ("5", s5), ("9", exit_state),
        ];
        let perf = core.try_score_here(&rgas, &stations, v0, exit_t9, exit_v9, exit_p9, flight.p0)?;
        let thrust = mdot_air * perf.specific_thrust;
        Ok(TwoSpoolResult {
            stations, performance: perf, v0, v9: exit_v9, m9: exit_m9, t9: exit_t9, p9: exit_p9,
            thrust, tt4, m0: flight.m0, pi_lpc: c.pi_lpc, pi_hpc: c.pi_hpc,
            tau_lpc: s25.tt / s2.tt, tau_hpc: s3.tt / s25.tt,
            tau_hpt: c.tau_hpt, pi_hpt: c.pi_hpt, tau_lpt: c.tau_lpt, pi_lpt: c.pi_lpt,
            mdot_air, mdot_ratio: mdot_air / core.mdot_air_design, fan: None,
        })
    }

    /// The eight core stations, in flow order.
    fn stations(&self) -> Vec<(&'static str, FlowState)> {
        vec![("0", self.state0), ("2", self.s2), ("25", self.s25), ("3", self.s3), ("4", self.s4),
             ("45", self.s45), ("5", self.s5), ("9", self.exit_state)]
    }

    /// RUNG 110: both jets scored per TOTAL air (rung 109's [`crate::turbofan::score_turbofan`]); `None` with no fan.
    fn fan_out(&self, p0: f64) -> Option<FanOut> {
        let (alpha, s13, exit) = self.fan?;
        let core_exit = NozzleExit { state: self.exit_state, m9: self.exit_m9, t9: self.exit_t9, v9: self.exit_v9,
                                     p9: self.exit_p9 };
        let sc = crate::turbofan::score_turbofan(&self.gas, &self.stations(), alpha, self.v0, &core_exit, &exit, p0,
                                                 self.gas.hpr());
        Some(FanOut { alpha, s13, exit, core_thrust: sc.core_thrust, fan_thrust: sc.fan_thrust })
    }

    /// RUNG 110: the net thrust per TOTAL air the unchoked guard and the below-idle rule judge — the WHOLE engine's,
    /// since with a fan the core's own may be negative while the engine still pushes. Without a fan, the core's
    /// (the guard's old expression, unchanged).
    fn guard_thrust(&self, p0: f64) -> f64 {
        match self.fan_out(p0) {
            Some(fo) => (fo.core_thrust + fo.alpha * fo.fan_thrust) / (1.0 + fo.alpha),
            None => (1.0 + self.s4.far) * self.exit_v9 - self.v0,
        }
    }

    fn into_fan_result(
        self, core: &TwoSpoolCore, flight: &FlightCondition, tt4: f64, mdot_air: f64, c: &Cascade, fan: FanOut,
    ) -> TwoSpoolResult {
        let stations = self.stations();
        let core_exit = NozzleExit { state: self.exit_state, m9: self.exit_m9, t9: self.exit_t9, v9: self.exit_v9,
                                     p9: self.exit_p9 };
        let perf = crate::turbofan::score_turbofan(&self.gas, &stations, fan.alpha, self.v0, &core_exit, &fan.exit,
                                                   flight.p0, self.gas.hpr()).performance;
        TwoSpoolResult {
            stations, performance: perf, v0: self.v0, v9: self.exit_v9, m9: self.exit_m9, t9: self.exit_t9,
            p9: self.exit_p9, thrust: mdot_air * (1.0 + fan.alpha) * perf.specific_thrust, tt4, m0: flight.m0,
            pi_lpc: c.pi_lpc, pi_hpc: c.pi_hpc, tau_lpc: self.s25.tt / self.s2.tt, tau_hpc: self.s3.tt / self.s25.tt,
            tau_hpt: c.tau_hpt, pi_hpt: c.pi_hpt, tau_lpt: c.tau_lpt, pi_lpt: c.pi_lpt,
            mdot_air, mdot_ratio: mdot_air / core.mdot_air_design, fan: Some(fan),
        }
    }
}

// =========================================================================================
// RUNG 39 — TWO-SPOOL + COMPONENT MAPS: the cascade acquires a DIRECTION
// =========================================================================================
//
// THE ALGEBRA. The HPT NGV choke fixes the corrected flow at station 4; refer it to the HP
// compressor face at station 25. Since pt4 = pi_b*pi_HPC*pi_LPC*pt2 and pt25 = pi_LPC*pt2, the
// ratio pt4/pt25 = pi_b*pi_HPC — pi_LPC CANCELS:
//
//   (†)  mdot_corr,25 = A4 * pi_b * pi_HPC          * MFP*(Tt4,f) * sqrt(Tt25/Tt4) / (1+f)
//   (‡)  mdot_corr,2  = A4 * pi_b * pi_HPC * pi_LPC * MFP*(Tt4,f) * sqrt(Tt2 /Tt4) / (1+f)
//
// The LP compressor raises pressure and mass flow PROPORTIONALLY, so the HP core sees the same
// CORRECTED flow whatever the LP spool delivers, and no modelled loss between 25 and 4 puts
// pi_LPC back. Tt25/Tt3 come from rung 38's ENERGY cascade (no compressor efficiency anywhere),
// so the HP compressor's whole map coordinate pair is a closed fixed point in pi_HPC alone. The
// LP face (‡) DOES carry pi_HPC.
//
// So the map opens EXACTLY ONE arrow, HP -> LP. Rung 38's VERDICT survives; rung 38's stated
// REASON for expecting it to fail is refuted — the rung-28 shape. The solve below is written
// triangular ON PURPOSE, with (†)/(‡) in exactly those closed forms, so the closed leaf is a
// bit-for-bit code-level guarantee rather than the ~1e-15 noise a jointly-iterated
// implementation would leave behind.

/// The virtual table § 5.3's census requires rung 39 to ship.
///
/// **Slice K shipped it with NOTHING dispatching through it; SLICE L MAKES `try_match_point`
/// THE PORT'S FIRST LIVE VIRTUAL DISPATCH.** Rung 42 overrides it, and rung 41's `surge_margin`
/// / `running_line_map` / `flow_coefficient_turn` call it on `self` — so a rung-42 object
/// running `bleed_trade` reaches `surge_margin` (rung 41's code) which reaches rung 42's own
/// override. That chain is the reason the table exists, and
/// `rung42.rs::gate_the_dispatch_is_live` is what witnesses it: no value key can.
/// `hp_eta_loop`/`lp_eta_loop` are still unexercised — they are overridden by rung 55 (phase 7).
pub struct TwoSpoolHooks {
    /// Match one point, FALLIBLY. Rung 42's `TwoSpoolBleedMatcher` overrides this.
    ///
    /// The table holds the `try_` half of the twin, not the panicking half, because the
    /// panicking half is a two-line wrapper that must NOT be overridable independently — a cell
    /// that overrode only one of the pair would give `surge_margin_schedule` and
    /// `surge_margin` different physics.
    pub try_match_point:
        fn(&TwoSpoolMapCore, &FlightCondition, f64) -> Result<TwoSpoolMapResult, Abort>,
    /// The CLOSED HP efficiency fixed point. Rung 55's `StageStackMatcher` overrides it.
    pub hp_eta_loop:
        fn(&TwoSpoolMapCore, &Gas, f64, f64, f64, f64, f64, &ComponentMap)
           -> Result<EtaLoop, Abort>,
    /// The LP efficiency fixed point — the one that reads `pi_hpc`.
    pub lp_eta_loop:
        fn(&TwoSpoolMapCore, &Gas, f64, f64, f64, f64, f64, f64, &ComponentMap)
           -> Result<EtaLoop, Abort>,
}

/// RUNG 39's table.
pub const R39: TwoSpoolHooks = TwoSpoolHooks {
    try_match_point: r39_try_match_point,
    hp_eta_loop: r39_hp_eta_loop,
    lp_eta_loop: r39_lp_eta_loop,
};

/// RUNG 39. Two-spool off-design matching WITH a [`ComponentMap`] on EACH spool.
///
/// ```text
/// let mm = TwoSpoolMapMatcher::new(design, flight, 1.0,
///                                  ComponentMap::flow_dominated(),
///                                  ComponentMap::pressure_dominated());
/// let od = mm.match_point(&flight, 1200.0).two_map();   // both etas AND both N are OUTPUTS
/// ```
pub enum TwoSpoolMapMatcher {
    /// `lp_disabled` forwards to rung 32's [`MapMatcher`], which itself reduces to rung 31 on a
    /// flat map — so ONE dispatch completes the whole four-rung ladder. The single remaining
    /// compressor plays the HPC role, so it carries `map_hp`.
    Degenerate(MapMatcher),
    Full(TwoSpoolMapCore),
}

impl TwoSpoolMapMatcher {
    pub fn new(
        design_engine: TwoSpoolEngine, flight_design: FlightCondition, mdot_design: f64,
        map_lp: ComponentMap, map_hp: ComponentMap,
    ) -> Self {
        TwoSpoolMapMatcher::Full(
            TwoSpoolMapCore::new(design_engine, flight_design, mdot_design, map_lp, map_hp))
    }

    /// `lp_disabled=True`. Takes a SINGLE-spool design engine and `map_hp`, which is exactly
    /// what the Python's early return builds.
    pub fn lp_disabled(
        design_engine: Engine, flight_design: FlightCondition, mdot_design: f64,
        map_hp: ComponentMap,
    ) -> Self {
        TwoSpoolMapMatcher::Degenerate(
            MapMatcher::new(design_engine, flight_design, mdot_design, map_hp))
    }

    pub fn match_point(&self, flight: &FlightCondition, tt4: f64) -> MatchedMap {
        match self {
            TwoSpoolMapMatcher::Degenerate(m) => MatchedMap::Single(m.match_point(flight, tt4)),
            TwoSpoolMapMatcher::Full(c) => MatchedMap::Two(c.match_point(flight, tt4)),
        }
    }

    pub fn core(&self) -> &TwoSpoolMapCore {
        match self {
            TwoSpoolMapMatcher::Full(c) => c,
            TwoSpoolMapMatcher::Degenerate(_) => panic!("this matcher is lp_disabled"),
        }
    }

    /// See [`TwoSpoolMatcher::core_mut`] — rung 39 gate 4 perturbs `eta_lpc`/`eta_hpc` and the
    /// two turbine efficiencies at a FIXED operating point.
    pub fn core_mut(&mut self) -> &mut TwoSpoolMapCore {
        match self {
            TwoSpoolMapMatcher::Full(c) => c,
            TwoSpoolMapMatcher::Degenerate(_) => panic!("this matcher is lp_disabled"),
        }
    }
}

/// Rung 39's two dispatch arms — see [`Matched`], same reasoning.
#[derive(Clone, Debug)]
pub enum MatchedMap {
    Single(MapOffDesignResult),
    Two(TwoSpoolMapResult),
}

impl MatchedMap {
    pub fn two(self) -> TwoSpoolMapResult {
        match self {
            MatchedMap::Two(r) => r,
            MatchedMap::Single(_) => panic!("this matcher is lp_disabled"),
        }
    }
}

/// Rung 39's object once `lp_disabled` is ruled out: rung 38's core plus the two maps and the
/// per-FACE design references the two sets of map coordinates are normalised on.
pub struct TwoSpoolMapCore {
    pub base: TwoSpoolCore,
    /// **THE LIVE MAPS, AND THEY ARE `Cell` FOR EXACTLY ONE REASON.** Rung 57's `_arm` assigns
    /// both from inside `_close`/`_close_fuel` and **never restores them** — not the
    /// save/set/restore shape § 5.19 (iv)'s census matched, so that census could not see it. The
    /// mutation is observable: § 5.20 (ii) measures a port that scopes it moving `margin_min_lp`,
    /// rung 57's own currency, by **15.4 %** with all 59 ported gates green. `&self` cannot
    /// assign, and the value is read deep inside a marched hook chain, so it cannot become a
    /// parameter either — hence interior mutability, which is Python's shape exactly.
    ///
    /// **Reset at the START of every stator march** (2026-10-14): both maps go back to the as-built
    /// ones (`stator_transient::reset_built_maps`), because a reused machine otherwise started its
    /// next march on the map the last one left (`tests/reused_machine.rs`). A march still LEAVES
    /// its last map behind, as Python does — slice V gates that persistence.
    ///
    /// Private on purpose: [`map_lp`](Self::map_lp) / [`set_map_lp`](Self::set_map_lp) keep ONE
    /// spelling at 40-odd call sites and make every write greppable.
    map_lp: Cell<ComponentMap>,
    map_hp: Cell<ComponentMap>,
    pub tt2_d: f64,
    pub tt25_d: f64,
    pub tt4_d: f64,
    pub tt45_d: f64,
    /// Design corrected flow at the LPC face (station 2).
    pub mcorr_lp_d: f64,
    /// Design corrected flow at the HPC face (station 25).
    pub mcorr_hp_d: f64,
    pub tau_lpc_d: f64,
    pub tau_hpc_d: f64,
    /// RUNG 111: the fan's chart at the FAN FACE, for ALL the air (`docs/plans/rung111-anchor-fan-charts.md` § 1 D1) —
    /// the design corrected flow `(1+α)·ṁ·√Tt2/pt2` and the design MASS-AVERAGED temperature ratio. NaN with no fan.
    pub mcorr_fan_d: f64,
    pub tau_fan_d: f64,
    pub hooks: &'static TwoSpoolHooks,
    /// RUNG 42's station-25 extraction fraction — **read by `R42`'s body ALONE, and 0.0 for every
    /// rung-39 matcher.** Rung 39 has no valve; this field is here because Python's `self` inside
    /// rung 39's methods IS the rung-42 object when one is running, and the port's `fn`-pointer
    /// tables put the descendant's state on the shared core rather than on the leaf.
    ///
    /// It is NOT the *`l` mistake* of slice J → K (a field ported ahead of its consumer): the
    /// consumer, [`crate::bleed::TwoSpoolBleedMatcher`], ships in the same slice, and the `b == 0`
    /// dispatch to rung 39's verbatim body is what P7 gates.
    pub bleed: f64,
    /// RUNG 55's LP stage stack — **read by `R55`'s efficiency-loop bodies ALONE, and `None` for
    /// every rung-39/42/53 matcher.** [`bleed`](Self::bleed)'s precedent, and the same reason:
    /// Python's `self` inside rung 39's `_lp_eta_loop` IS the rung-55 object when one is running,
    /// so the descendant's state goes on the shared core rather than on the leaf.
    ///
    /// **AND THE FOURTH GATED-CODE EDIT OF SLICE N LANDS HERE, AT STEP 3, IN A FILE STEP 1 NEVER
    /// OPENED.** § 5.10's step table called step 1 *"ALL changes to already-gated code"* and P2
    /// enumerated three edits in `stator.rs`; P2's literal text survives (its three call sites are
    /// still three), but the table row does not. The plan asked what carrier
    /// [`crate::stator::StatorHooks::at_setting`] needs and never asked what carrier the
    /// *efficiency-loop hook* needs — and that hook's `self` is this INNER core, which cannot see
    /// [`crate::stator::VariableStatorCore::descendant`] above it. It is § 5.9 (a)'s burn again
    /// (three files enumerated, the unit was four) and this slice's own headline one level down:
    /// **a carrier claim checked on one hook says nothing about the next hook's.**
    ///
    /// Held BY VALUE and not behind a handle: [`crate::stage::StageStack`]'s per-row capacity
    /// cache is a `OnceCell`, and § 5.10 (vi)'s 120-built / 4 360-hit census is only Python's if
    /// there is exactly ONE stack object per spool per matcher for readers to share.
    pub stack_lp: Option<crate::stage::StageStack>,
    /// RUNG 55's HP stage stack — see [`stack_lp`](Self::stack_lp).
    pub stack_hp: Option<crate::stage::StageStack>,
}

impl TwoSpoolMapCore {
    /// RUNG 105: the effective `A4` at a transient closure's trial — the turbine pair at the trial's `pt4` against the
    /// flight's `p0` (the nozzle choked or not), at the speeds' turbine efficiencies. `A4` itself on the pin.
    ///
    /// The shortcut, CHEAP: on the perfect gas with both turbines at their design efficiencies and no afterburner lit
    /// behind a held throat, the pins' pair is the design expansions, so the law IS the pin wherever the nozzle is choked
    /// there — read at the design expansions, never solved per trial (the prototype's per-trial solves cost 25×: G5).
    ///
    /// `m4` is the gas the trial's compressor delivers through the burner (kg/s): the turbines' expansions follow from it
    /// and the LP side alone ([`TwoSpoolCore::try_hp_from_flow`]); the vane's law is then read once. `p0` is the flight's,
    /// as the closure's entry read it ([`TwoSpoolCore::try_hp_p0`]).
    #[allow(clippy::too_many_arguments)]
    pub fn try_a4_trial(
        &self, wg: &Gas, tt4: f64, f: f64, pt4: f64, m4: f64, nu_lp: f64, nu_hp: f64, p0: f64,
    ) -> Result<f64, Abort> {
        let b = &self.base;
        if let Some(a4) = b.a4_held.get() {
            return Ok(a4);
        }
        if b.hp_vane() == crate::hp_vane::HpVane::Pin {
            return Ok(b.a4);
        }
        let eta_hpt = self.map_hp().eta_t_at(b.eta_hpt, nu_hp * powp(self.tt4_d / tt4, 0.5));
        let lp_eta = |tt45: f64| self.map_lp().eta_t_at(b.eta_lpt, nu_lp * powp(self.tt45_d / tt45, 0.5));
        let cap = b.hp_cap.get();
        if b.law_shortcut.get() && wg.hot_is_cpg() && !b.lit_held() && eta_hpt == cap.eta {
            let tt45 = crate::turbine_law::tau_free(wg, tt4, f, cap.yd, eta_hpt)?;
            let eta_l = lp_eta(tt45);
            if b.turbine_law.get() == crate::turbine_law::TurbineLaw::Pin || b.law_is_pin(wg, eta_l) {
                let xd = b.lp_capacity.xd;
                let tt5 = crate::turbine_law::tau_free(wg, tt45, f, xd, eta_l)?;
                let s5 = crate::gas::FlowState { tt: tt5, pt: xd * cap.yd * pt4, mdot: 1.0, far: f };
                if Nozzle::convergent(p0, b.pi_n).try_apply(&s5, wg).is_ok_and(|e| e.p9 > p0 + 1e-6) {
                    return Ok(b.a4);
                }
            }
        }
        let ph = {
            let _warm = HpWarm::on(b);
            b.try_hp_from_flow(wg, pt4, m4, |ph| {
                let tt45 = crate::turbine_law::tau_free(wg, tt4, f, ph, eta_hpt)?;
                let e = lp_eta(tt45);
                Ok((tt45, crate::unchoked_lp::try_lp_turbine(b, wg, tt45, f, e, ph * pt4, p0).map(|(x, _, _)| (x, e)), f))
            })?
        };
        b.hp_last.set(ph);
        cap.a4_at(wg, ph, tt4, f, eta_hpt)
    }

    /// Per-spool efficiency secant tolerance (rung 32's).
    pub const ETA_TOL: f64 = 1e-11;
    /// Secant step cap (positive-feedback edge guard, rung 32's).
    pub const ETA_MAX: usize = 80;
    /// Outer turbine-efficiency loop cap — INERT when `a_t == 0`.
    pub const TURB_MAX: usize = 60;

    pub fn new(
        design_engine: TwoSpoolEngine, flight_design: FlightCondition, mdot_design: f64,
        map_lp: ComponentMap, map_hp: ComponentMap,
    ) -> Self {
        Self::with_hooks(design_engine, flight_design, mdot_design, map_lp, map_hp, &R39)
    }

    pub fn with_hooks(
        design_engine: TwoSpoolEngine, flight_design: FlightCondition, mdot_design: f64,
        map_lp: ComponentMap, map_hp: ComponentMap, hooks: &'static TwoSpoolHooks,
    ) -> Self {
        let base = TwoSpoolCore::new(design_engine, flight_design, mdot_design);
        let (s2, s25, s3) = (*base.reference.station("2"), *base.reference.station("25"),
                             *base.reference.station("3"));
        let (s4, s45) = (*base.reference.station("4"), *base.reference.station("45"));
        // RUNG 111 (D1): the fan face sees the core air AND the bypass air, and the speed line the work given to both.
        let (mcorr_fan_d, tau_fan_d) = match base.fan {
            Some(fh) => {
                let g = base.gas();
                let s13 = fh.bypass.s13(&s2, base.pi_lpc_design, fh.bypass.alpha, g);
                let (h2, a) = (g.h_c(s2.tt), fh.bypass.alpha);
                let w = (g.h_c(s25.tt) - h2) + a * (g.h_c(s13.tt) - h2);
                ((1.0 + a) * mdot_design * powp(s2.tt, 0.5) / s2.pt, g.t_from_h_c(h2 + w / (1.0 + a)) / s2.tt)
            }
            None => (f64::NAN, f64::NAN),
        };
        TwoSpoolMapCore {
            // RUNG 112: the HP rotor's design speed is corrected by the gas it was designed in: past the vane's air.
            tt2_d: s2.tt, tt25_d: s25.tt,
            tt4_d: base.charged.map_or(s4.tt, |_| base.reference.station("41").tt), tt45_d: s45.tt, mcorr_fan_d, tau_fan_d,
            mcorr_lp_d: mdot_design * powp(s2.tt, 0.5) / s2.pt,
            mcorr_hp_d: mdot_design * powp(s25.tt, 0.5) / s25.pt,
            tau_lpc_d: s25.tt / s2.tt,
            tau_hpc_d: s3.tt / s25.tt,
            // The valve is SHUT unless rung 42's constructor opens it — which is also how the
            // Python captures its hardware: from a BLEED-FREE design run.
            bleed: 0.0,
            // ...and the compressors are LUMPED unless rung 55's constructor stacks them, which
            // is Python's `self.stack_lp = self.stack_hp = None` before its two `if K > 1`.
            stack_lp: None,
            stack_hp: None,
            base, map_lp: Cell::new(map_lp), map_hp: Cell::new(map_hp), hooks,
        }
    }

    /// The LIVE LP map — rung 57's arming included. See the field's note.
    pub fn map_lp(&self) -> ComponentMap { self.map_lp.get() }
    /// The LIVE HP map. See the field's note.
    pub fn map_hp(&self) -> ComponentMap { self.map_hp.get() }
    /// Rung 57's `_arm`, LP side: set and **never restore**, which is what Python does.
    pub fn set_map_lp(&self, m: ComponentMap) { self.map_lp.set(m) }
    /// Rung 57's `_arm`, HP side.
    pub fn set_map_hp(&self, m: ComponentMap) { self.map_hp.set(m) }

    pub fn gas(&self) -> &Gas { self.base.gas() }

    // --- THE DISPATCH POINT ----------------------------------------------------------------

    /// Match one point **through the virtual table** — rung 39's body, or rung 42's override.
    ///
    /// This pair is the port's first LIVE dispatch: rung 41's [`surge_margin`](Self::
    /// surge_margin), [`running_line_map`](Self::running_line_map) and
    /// [`flow_coefficient_turn`](Self::flow_coefficient_turn) all reach the concrete cell
    /// through here, which is exactly what Python's `self.match(...)` does inside those three
    /// methods.
    pub fn match_point(&self, flight: &FlightCondition, tt4: f64) -> TwoSpoolMapResult {
        self.try_match_point(flight, tt4).unwrap_or_else(|e| panic!("{}", e.0))
    }

    /// The FALLIBLE half — see [`Abort`]. Rung 41's three schedule methods call THIS one and
    /// skip the point on `Err`, which is what Python's `except AssertionError: continue` means.
    ///
    /// [`Abort`]: crate::gas::Abort
    pub fn try_match_point(
        &self, flight: &FlightCondition, tt4: f64,
    ) -> Result<TwoSpoolMapResult, Abort> {
        (self.hooks.try_match_point)(self, flight, tt4)
    }

    // --- the triangular map cascade at a FIXED (Tt2, pt2, Tt4, f) --------------------------

    /// Rung 38's steps 1–4 with both maps live, TRIANGULAR by construction.
    ///
    /// Order: geometry (★-HP, ★-LP) → ENERGY (`Tt25`, `Tt3`; map-free) → HP eta loop (closed) →
    /// LP eta loop (reads `pi_HPC`), wrapped in an OUTER turbine-efficiency loop that is INERT
    /// when both `a_t == 0` — `eta_t_at` then returns its base, so the loop converges on its
    /// first pass and the closed leaf stays exact. Measured: 1 pass at `a_t = 0`, 3 to 4 at
    /// `a_t = 0.02`.
    ///
    /// Exposed as its own method so the finding is testable at a fixed `(Tt2, pt2, Tt4, f)` —
    /// rung 38 gate 3's isolation protocol, so the outer `f` loop cannot confound it.
    ///
    /// `pt2` is UNUSED, in the Python too: the whole map cascade works in corrected coordinates
    /// normalised on the design faces, and the only absolute pressure it would need — `pt4` —
    /// cancels out of (†) and (‡). It is kept in the signature because rung 38 gate 3's protocol
    /// hands a caller the converged `(Tt2, pt2, Tt4, f)` four-tuple, and dropping one element
    /// here would make the two isolation entry points differ for no reason.
    pub fn cascade_map(&self, wgas: &Gas, tt2: f64, pt2: f64, tt4: f64, f: f64) -> CascadeMap {
        self.try_cascade_map(wgas, tt2, pt2, tt4, f).unwrap_or_else(|e| panic!("{}", e.0))
    }

    /// The FALLIBLE twin of [`cascade_map`](Self::cascade_map) — see [`Abort`]. Both efficiency
    /// loops and the outer turbine loop keep their panics: measured **0** raises.
    ///
    /// [`Abort`]: crate::gas::Abort
    pub fn try_cascade_map(
        &self, wgas: &Gas, tt2: f64, pt2: f64, tt4: f64, f: f64,
    ) -> Result<CascadeMap, Abort> {
        self.try_cascade_map_at(wgas, tt2, pt2, tt4, f, None).map(|(c, _)| c)
    }

    /// [`try_cascade_map`](Self::try_cascade_map) with, RUNG 110, the fan's [`FanFace`]: with a fan the LP shaft's work
    /// is split between the core and the bypass air ([`TwoSpoolCore::try_fan_split`]), and that split reads the core's
    /// flow (the outer loop's `pt4`) and the fan nozzle's back-pressure (`p0`), so a fan needs the face. With no fan the
    /// face is never read and this is rung 39's cascade, line for line.
    pub fn try_cascade_map_at(
        &self, wgas: &Gas, tt2: f64, pt2: f64, tt4: f64, f: f64, face: Option<FanFace>,
    ) -> Result<(CascadeMap, Option<FanChart>), Abort> {
        counters::bump_cascade();
        let mfp4_pin = try_choked_mfp(wgas, tt4, f)?;
        let (mut eta_hpt, mut eta_lpt) = (self.base.eta_hpt, self.base.eta_lpt);
        for turb_pass in 0..Self::TURB_MAX {
            // Steps 1–2: both turbines pinned by geometry, at the current turbine efficiencies.
            let (((pi_hpt, tau_hpt, tt45), (pi_lpt, tau_lpt, tt5)), a4) = self.base.try_turbine_pair_hp(
                wgas, tt4, f, eta_hpt,
                |tt45, pi_hpt| Ok((crate::steady_unchoked::try_lp_steady(&self.base, wgas, tt45, f, eta_lpt, pi_hpt)?,
                                   eta_lpt)))?;
            // RUNG 105: the vane's law reaches the corrected-flow lines (†)/(‡) as the A4 flow per pinned area — `MFP*`
            // itself, bit for bit, where the law is the pin (`a4 / A4` is then exactly 1).
            let mfp4 = mfp4_pin * (a4 / self.base.a4);

            // ENERGY (map-free): the LP balance fixes Tt25, the HP balance fixes Tt3 onto it.
            // RUNG 110: with a fan the LP balance pays for the bypass air too, so Tt25 comes out of the split.
            let (tt25, split) = match (self.base.fan, face) {
                (None, _) => {
                    let dh_lpt = self.base.eta_m * (1.0 + f) * (wgas.h_t(tt45, f) - wgas.h_t(tt5, f));
                    (wgas.t_from_h_c(wgas.h_c(tt2) + dh_lpt), None)
                }
                (Some(fan), Some(face)) => {
                    // RUNG 111: the fan's efficiency is NOT a terminal leaf (Tt25 reads the root's), so its chart loop
                    // closes here, before Tt25 and the HP loop (anchor § 1 D3). On a flat chart: rung 110's split.
                    // RUNG 116: into a mixer the fan's air leaves against the pressure where the streams meet.
                    let face = match self.base.steady_lp.get() {
                        crate::steady_unchoked::SteadyLp::Lip { m6 } =>
                            FanFace { p0: crate::flown_mixed::p_meet(wgas, f, tt5, pi_lpt * pi_hpt * face.pt4, m6), ..face },
                        _ => face,
                    };
                    let sp = self.try_fan_chart(&fan, wgas, tt2, pt2, tt4, f, tt45, tt5, a4, mfp4_pin, face)?;
                    let tt25 = wgas.t_from_h_c(wgas.h_c(tt2) + (wgas.h_c(wgas.t_from_pr_c(wgas.pr_c(tt2) * sp.pi_f))
                        - wgas.h_c(tt2)) / sp.eta_root);
                    (tt25, Some(sp))
                }
                (Some(_), None) => return Err(Abort(
                    "rung-110: the bypass cascade needs the outer loop's pt4 and the flight's p0 (try_cascade_map_at)"
                        .to_string())),
            };
            let dh_hpt = self.base.eta_m * (1.0 + f) * (wgas.h_t(tt4, f) - wgas.h_t(tt45, f));
            let tt3 = wgas.t_from_h_c(wgas.h_c(tt25) + dh_hpt);

            // THE TRIANGLE: HP closes on itself, THEN LP closes onto pi_HPC.
            let hp = (self.hooks.hp_eta_loop)(self, wgas, tt4, f, tt25, tt3, mfp4,
                                              &self.map_hp())?;
            // RUNG 111: with a fan the LP side IS the fan's chart, already closed: its `(‡)` loop (core air only) would
            // overwrite the fan's efficiency, flow and speed. Its pressure ratio is read as that loop's first pass reads
            // it, so a flat chart is rung 110 bit for bit.
            let lp = match split {
                Some(sp) => {
                    let (h2, pr2) = (wgas.h_c(tt2), wgas.pr_c(tt2));
                    let pi = wgas.pr_c(wgas.t_from_h_c(h2 + sp.eta_root * (wgas.h_c(tt25) - h2))) / pr2;
                    EtaLoop { eta: sp.eta_root, pi, m: sp.m_fan, n: sp.n_fan }
                }
                None => (self.hooks.lp_eta_loop)(self, wgas, tt2, tt4, f, tt25, mfp4, hp.pi, &self.map_lp())?,
            };

            // Two physical shaft speeds — the structural novelty (rung 38 computes none).
            let nl = lp.n * powp(tt2 / self.tt2_d, 0.5);
            let nh = hp.n * powp(tt25 / self.tt25_d, 0.5);
            let nu_hpt = nh * powp(self.tt4_d / tt4, 0.5);
            let nu_lpt = nl * powp(self.tt45_d / tt45, 0.5);

            let out = CascadeMap {
                c: Cascade { pi_hpt, tau_hpt, tt45, pi_lpt, tau_lpt, tt5,
                             pi_lpc: lp.pi, tt25, pi_hpc: hp.pi, tt3, a4 },
                eta_lpc: lp.eta, eta_hpc: hp.eta, eta_hpt, eta_lpt,
                m_l: lp.m, m_h: hp.m, n_l: lp.n, n_h: hp.n, nl, nh,
                phi_l: lp.m / lp.n, phi_h: hp.m / hp.n, nu_hpt, nu_lpt, slip: nl / nh,
            };

            // OUTER turbine-efficiency loop. With a_t == 0 these targets ARE the current
            // values, so this returns on the FIRST pass and the leaf above stays exact.
            let t_hpt = self.map_hp().eta_t_at(self.base.eta_hpt, nu_hpt);
            let t_lpt = self.map_lp().eta_t_at(self.base.eta_lpt, nu_lpt);
            if (t_hpt - eta_hpt).abs() <= Self::ETA_TOL
                && (t_lpt - eta_lpt).abs() <= Self::ETA_TOL {
                counters::note_turb(turb_pass as u64 + 1);
                return Ok((out, split));
            }
            eta_hpt = t_hpt;
            eta_lpt = t_lpt;
        }
        Err(Abort(format!("rung-39 turbine-efficiency loop did not converge at Tt4={tt4}; moderate a_t")))
    }

    /// RUNG 111 — THE FAN'S CHART (`docs/plans/rung111-anchor-fan-charts.md` § 1 D1–D3). The fan is read at its face for
    /// ALL the air: corrected flow `m = (1+α)·ṁ_core·√Tt2/pt2` over its design value, and the speed line's work the
    /// MASS-AVERAGED rise `w/(1+α)` (the LP shaft's work per kilogram of all the air — what the blade speed sets).
    /// The chart's efficiency drop off its design island, `δη`, is taken by both streams (`η_root,d − δη`,
    /// `η_f,d − δη`); a drop moves the split (`π_f`, `α`), hence `m` and `τ`, hence the speed and the flow coefficient,
    /// hence the drop: a fixed point, secant on `δη` with rung 39's check-first.
    ///
    /// On a FLAT chart `δη ≡ 0`: the split is rung 110's, run once, and the speed is the flat speed line's closed form
    /// (no bracket that could refuse a point rung 110 flies).
    #[allow(clippy::too_many_arguments)]
    pub fn try_fan_chart(
        &self, fan: &FanHw, wgas: &Gas, tt2: f64, pt2: f64, tt4: f64, f: f64, tt45: f64, tt5: f64, a4: f64,
        mfp4_pin: f64, face: FanFace,
    ) -> Result<FanChart, Abort> {
        let mdot_core = a4 * face.pt4 * mfp4_pin / powp(tt4, 0.5) / (1.0 + f);
        let w = fan.bypass.eta_m_lp * (1.0 + f) * (wgas.h_t(tt45, f) - wgas.h_t(tt5, f));
        self.try_fan_chart_on(fan, wgas, tt2, pt2, tt4, mdot_core, w, face.p0)
    }

    /// The fan's chart at a given core airflow and LP-shaft work ([`TwoSpoolCore::try_fan_split_on`]).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_fan_chart_on(
        &self, fan: &FanHw, wgas: &Gas, tt2: f64, pt2: f64, tt4: f64, mdot_core: f64, w: f64, p0: f64,
    ) -> Result<FanChart, Abort> {
        let b = &self.base;
        let cmap = self.map_lp();
        let (root_d, tip_d) = (b.eta_lpc, fan.bypass.eta_f);
        let at = |d: f64| -> Result<(FanSplit, f64, f64), Abort> {
            let sp = b.try_fan_split_on(fan, wgas, tt2, pt2, mdot_core, w, p0, root_d - d, tip_d - d)?;
            let m = (1.0 + sp.alpha) * sp.mdot_core * powp(tt2, 0.5) / pt2 / self.mcorr_fan_d;
            let tau = wgas.t_from_h_c(wgas.h_c(tt2) + sp.w / (1.0 + sp.alpha)) / tt2;
            Ok((sp, m, tau))
        };
        let done = |sp: FanSplit, m: f64, n: f64, d: f64| FanChart {
            pi_f: sp.pi_f, alpha: sp.alpha, mdot_core: sp.mdot_core, eta_root: sp.eta_root, eta_f: sp.eta_f, w: sp.w,
            m_fan: m, n_fan: n, delta_eta: d,
        };
        if cmap.is_flat() {
            let (sp, m, tau) = at(0.0)?;
            return Ok(done(sp, m, powp((tau - 1.0) / (self.tau_fan_d - 1.0), 0.5), 0.0));
        }
        // The secant runs on the ROOT's efficiency (rung 39's variable, and its [0.3, 1] clamp is an efficiency's); the
        // drop is `root_d − η`, and the tip takes the same drop.
        let (mut eta, mut eta_prev, mut r_prev) = (root_d, None, f64::NAN);
        let read = |eta: f64| -> Result<(FanChart, f64), Abort> {
            let d = root_d - eta;
            let (sp, m, tau) = at(d)?;
            let (n, tgt) = cmap.try_read(m, tau, self.tau_fan_d, root_d)?;
            Ok((done(sp, m, n, d), tgt))
        };
        for pass in 0..eta_passes(&cmap) {
            let (x, tgt) = read(eta)?;
            let r = tgt - eta;
            if r.abs() <= Self::ETA_TOL || at_reference(&cmap, pass, x.n_fan, r) {
                return Ok(x);
            }
            let nxt = secant(eta, eta_prev, r, r_prev, tgt);
            eta_prev = Some(eta);
            r_prev = r;
            eta = nxt;
        }
        if let Some((_, x)) = bracket_eta(&cmap, root_d, |e| read(e).map(|(x, t)| ((e, x), t)))? { return Ok(x); }
        Err(Abort(format!("rung-111: the fan's chart did not settle at Tt4={tt4:.0} K (its efficiency drop kept moving)")))
    }

    /// RUNG 111 (anchor § 1 D5): the fan's pressure ratio at an ARBITRARY point `(n, φ)` of its chart — rung 41's
    /// [`pi_c_spool`](Self::pi_c_spool) for the fan: the speed line's mass-averaged work through the efficiency that maps
    /// it onto `π_f`, `1/η_avg = (1/η_root + α/η_f)/(1+α)`, both streams at the chart's drop there and `α` held at the
    /// operating point. At the operating `(n, φ)` it reproduces the shipped `π_f`.
    pub fn pi_fan_at(&self, n: f64, phi: f64, alpha: f64, tt2: f64) -> f64 {
        let cmap = self.map_lp();
        let tau = 1.0 + (self.tau_fan_d - 1.0) * cmap.psi(phi) * n * n;
        assert!(tau > 1.0, "the fan's chart does no work (tau<=1) at n={n:.4}, phi={phi:.4}");
        self.pi_fan_of(tau, -cmap.eta_c_at(0.0, phi, n), alpha, tt2)
    }

    /// [`pi_fan_at`](Self::pi_fan_at) from the speed line's temperature ratio and the chart's efficiency drop there.
    pub(crate) fn pi_fan_of(&self, tau: f64, d: f64, alpha: f64, tt2: f64) -> f64 {
        let (gas, fan) = (self.gas(), self.base.fan.expect("pi_fan_at reads a fan"));
        let eta = (1.0 + alpha) / (1.0 / (self.base.eta_lpc - d) + alpha / (fan.bypass.eta_f - d));
        let h2 = gas.h_c(tt2);
        gas.pr_c(gas.t_from_h_c(h2 + eta * (gas.h_c(tt2 * tau) - h2))) / gas.pr_c(tt2)
    }
}

/// RUNG 111: the fan's chart solved at one cascade pass — rung 110's split at the chart's efficiencies, plus where the
/// fan sits on its chart.
#[derive(Clone, Copy, Debug)]
pub struct FanChart {
    pub pi_f: f64,
    pub alpha: f64,
    pub mdot_core: f64,
    pub eta_root: f64,
    pub eta_f: f64,
    /// The LP shaft's work per kilogram of core air, J/kg.
    pub w: f64,
    /// The fan face's corrected flow (all the air) over its design value.
    pub m_fan: f64,
    /// The fan's corrected speed (design 1).
    pub n_fan: f64,
    /// The chart's efficiency drop off its design island (0 on a flat chart).
    pub delta_eta: f64,
}

/// One rung-32 secant step on the fixed-point residual `R(eta) = eta_map(eta) - eta`.
///
/// **The `[0.3, 1.0]` clamp is DEAD on every cell measured** — 0 bindings across all 72 matched
/// cells of a 144-cell shaped grid (§ 5.7 (g)). Ported as written, because it guards a path this
/// grid does not reach, and recorded as dead so a reader does not infer it is load-bearing.
///
/// **The one place the two languages genuinely differ, and it is unreachable:** Python's
/// `min(max(x, 0.3), 1.0)` propagates a NaN `x`, while Rust's `f64::max`/`min` return the
/// non-NaN operand and would hand back `0.3`. Written down rather than papered over — the clamp
/// never binds at all on any measured cell, and a NaN reaching here would already have poisoned
/// the residual that produced it.
pub fn secant(eta: f64, eta_prev: Option<f64>, r: f64, r_prev: f64, target: f64) -> f64 {
    let nxt = match eta_prev {
        // `abs(R - R_prev) < 1e-300`: a flat residual, so the secant slope is unusable and
        // Python falls back to plain substitution — the same branch the first step takes.
        Some(ep) if (r - r_prev).abs() >= 1e-300 => eta - r * (eta - ep) / (r - r_prev),
        _ => target,
    };
    if nxt < 0.3 || nxt > 1.0 {
        counters::bump_clamp();
    }
    nxt.max(0.3).min(1.0)
}

/// RUNG 118: an efficiency loop's passes before [`bracket_eta`] takes over: the formulas keep rung 39's cap.
fn eta_passes(cmap: &ComponentMap) -> usize { if cmap.measured.is_some() { 25 } else { TwoSpoolMapCore::ETA_MAX } }

/// RUNG 118: is this the design point of a measured chart? It is a reading, so an answer by construction; but 74A's stands on a small
/// spike of its line, which the loop only touches: an engine's own rounding (2e-6 on the cooled one) would lose it for the next
/// answer, 0.6 % of flow away. First pass only, and only there.
fn at_reference(cmap: &ComponentMap, pass: usize, n: f64, r: f64) -> bool {
    cmap.measured.is_some() && pass == 0 && (n - 1.0).abs() <= 1e-5 && r.abs() <= 1e-5
}

/// RUNG 118: a measured chart's straight pieces have corners, and a secant can circle one for ever. The loop's own question (the
/// chart's efficiency there less the one tried) is then bracketed, outward from the design's efficiency. `None`: the formulas, whose
/// loop has already said all it can, or no change of sign within the chart's own spread. Where the sign changes over a step and not
/// through zero (a stand-in past the last reading), the far side is handed back: the finished point is then refused by its edge.
fn bracket_eta<T>(cmap: &ComponentMap, base: f64, at: impl Fn(f64) -> Result<(T, f64), Abort>) -> Result<Option<T>, Abort> {
    if cmap.measured.is_none() { return Ok(None); }
    const STEP: f64 = 0.01;
    let open = |eta: f64| at(eta).map(|(x, t)| (x, t - eta));
    let (mut up, mut down) = ((base, open(base)?.1), (base, open(base)?.1));
    for k in 1..=20 {
        for (from, to) in [(&mut up, (base + k as f64 * STEP).min(1.0)), (&mut down, base - k as f64 * STEP)] {
            // A trial the gas or the chart's range cannot follow ends that side.
            let Ok((_, r)) = open(to) else { continue };
            if (r > 0.0) == (from.1 > 0.0) { *from = (to, r); continue; }
            let (mut a, mut b) = (*from, (to, r));
            for _ in 0..60 {
                let mid = 0.5 * (a.0 + b.0);
                let r = open(mid)?.1;
                if (r > 0.0) == (a.1 > 0.0) { a = (mid, r) } else { b = (mid, r) }
            }
            let best = if a.1.abs() <= b.1.abs() { a } else { b };
            return open(best.0).map(|x| Some(x.0));
        }
    }
    Ok(None)
}

/// **THE CLOSED LEAF, AS A FREE FUNCTION — this signature IS rung 39's finding A.**
///
/// Solve `(eta_HPC, pi_HPC)` self-consistently on the HP map. It reads NO LP quantity **except
/// `Tt25`**, which the LP energy balance produced and which is map-free by rung 38's cascade;
/// no LP EFFICIENCY and no LP PRESSURE RATIO is in scope at all, because none is a parameter.
/// That narrow statement is what rung 39's gate 4 actually tests, and the first draft of
/// § 5.7's P1 over-claimed it as "no LP quantity" — false on the signature itself.
///
/// Check-first: the residual is tested BEFORE the secant is called, so on a flat map this
/// returns having done no secant arithmetic at all. That is what makes rung 39's flat-map
/// reduce to rung 38 bit-for-bit rather than merely close.
#[allow(clippy::too_many_arguments)]
pub fn hp_eta_loop_closed(
    wgas: &Gas, tt4: f64, f: f64, tt25: f64, tt3: f64, mfp4: f64, cmap: &ComponentMap,
    eta_hpc_base: f64, a4: f64, pi_b: f64, mcorr_hp_d: f64, tau_hpc_d: f64,
) -> Result<EtaLoop, Abort> {
    let (h25, h3, pr25) = (wgas.h_c(tt25), wgas.h_c(tt3), wgas.pr_c(tt25));
    let tau_hpc = tt3 / tt25;
    let (mut eta, mut eta_prev, mut r_prev) = (eta_hpc_base, None, f64::NAN);
    let at = |eta: f64| -> Result<(EtaLoop, f64), Abort> {
        let pi = wgas.pr_c(wgas.t_from_h_c(h25 + eta * (h3 - h25))) / pr25;
        // (†): pi_LPC-FREE by construction.
        let m = (a4 * pi_b * pi * mfp4 * powp(tt25 / tt4, 0.5) / (1.0 + f)) / mcorr_hp_d;
        let (n, tgt) = cmap.try_read(m, tau_hpc, tau_hpc_d, eta_hpc_base)?;
        Ok((EtaLoop { eta, pi, m, n }, tgt))
    };
    for pass in 0..eta_passes(cmap) {
        let (x, tgt) = at(eta)?;
        let r = tgt - eta;
        if r.abs() <= TwoSpoolMapCore::ETA_TOL || at_reference(cmap, pass, x.n, r) {
            counters::note_hp(pass as u64);
            return Ok(x);
        }
        let nxt = secant(eta, eta_prev, r, r_prev, tgt);
        eta_prev = Some(eta);
        r_prev = r;
        eta = nxt;
    }
    if let Some((_, x)) = bracket_eta(cmap, eta_hpc_base, |e| at(e).map(|(x, t)| ((e, x), t)))? { return Ok(x); }
    Err(Abort(format!("rung-39 HP efficiency secant did not converge at Tt4={tt4}; moderate the HP map \
            coefficients or the throttle.")))
}

/// The LP efficiency fixed point — **it reads `pi_hpc`, and that is THE ONE ARROW the map
/// opens.**
///
/// Deliberately not folded together with [`hp_eta_loop_closed`]: the two bodies differ by one
/// factor in `m`, and that one factor IS the rung. A shared function with a
/// `pi_hpc: Option<f64>` parameter would turn a finding into a flag.
#[allow(clippy::too_many_arguments)]
pub fn lp_eta_loop_arrow(
    wgas: &Gas, tt2: f64, tt4: f64, f: f64, tt25: f64, mfp4: f64, pi_hpc: f64,
    cmap: &ComponentMap, eta_lpc_base: f64, a4: f64, pi_b: f64, mcorr_lp_d: f64,
    tau_lpc_d: f64,
) -> Result<EtaLoop, Abort> {
    let (h2, h25, pr2) = (wgas.h_c(tt2), wgas.h_c(tt25), wgas.pr_c(tt2));
    let tau_lpc = tt25 / tt2;
    let (mut eta, mut eta_prev, mut r_prev) = (eta_lpc_base, None, f64::NAN);
    let at = |eta: f64| -> Result<(EtaLoop, f64), Abort> {
        let pi = wgas.pr_c(wgas.t_from_h_c(h2 + eta * (h25 - h2))) / pr2;
        // (‡): carries pi_hpc — the ONE arrow.
        let m = (a4 * pi_b * pi_hpc * pi * mfp4 * powp(tt2 / tt4, 0.5) / (1.0 + f)) / mcorr_lp_d;
        let (n, tgt) = cmap.try_read(m, tau_lpc, tau_lpc_d, eta_lpc_base)?;
        Ok((EtaLoop { eta, pi, m, n }, tgt))
    };
    for pass in 0..eta_passes(cmap) {
        let (x, tgt) = at(eta)?;
        let r = tgt - eta;
        if r.abs() <= TwoSpoolMapCore::ETA_TOL || at_reference(cmap, pass, x.n, r) {
            counters::note_lp(pass as u64);
            return Ok(x);
        }
        let nxt = secant(eta, eta_prev, r, r_prev, tgt);
        eta_prev = Some(eta);
        r_prev = r;
        eta = nxt;
    }
    if let Some((_, x)) = bracket_eta(cmap, eta_lpc_base, |e| at(e).map(|(x, t)| ((e, x), t)))? { return Ok(x); }
    Err(Abort(format!("rung-39 LP efficiency secant did not converge at Tt4={tt4}; moderate the LP map \
            coefficients or the throttle.")))
}

// --- the hook bodies: state off the core, arithmetic in the free functions -----------------

#[allow(clippy::too_many_arguments)]
fn r39_hp_eta_loop(
    core: &TwoSpoolMapCore, wgas: &Gas, tt4: f64, f: f64, tt25: f64, tt3: f64, mfp4: f64,
    cmap: &ComponentMap,
) -> Result<EtaLoop, Abort> {
    hp_eta_loop_closed(wgas, tt4, f, tt25, tt3, mfp4, cmap,
                       core.base.eta_hpc, core.base.a4, core.base.pi_b,
                       core.mcorr_hp_d, core.tau_hpc_d)
}

#[allow(clippy::too_many_arguments)]
fn r39_lp_eta_loop(
    core: &TwoSpoolMapCore, wgas: &Gas, tt2: f64, tt4: f64, f: f64, tt25: f64, mfp4: f64,
    pi_hpc: f64, cmap: &ComponentMap,
) -> Result<EtaLoop, Abort> {
    lp_eta_loop_arrow(wgas, tt2, tt4, f, tt25, mfp4, pi_hpc, cmap,
                      core.base.eta_lpc, core.base.a4, core.base.pi_b,
                      core.mcorr_lp_d, core.tau_lpc_d)
}

/// RUNG 39's `match`. The outer `(f, pt4)` fixed point is rung 38's, unchanged — the one place
/// the two spools share state. `pi_lpc`, `pi_hpc`, all four efficiencies AND both shaft speeds
/// are OUTPUTS. Scope (inherited, re-asserted): the nozzle must stay choked.
fn r39_try_match_point(
    core: &TwoSpoolMapCore, flight: &FlightCondition, tt4: f64,
) -> Result<TwoSpoolMapResult, Abort> {
    // RUNG 103: behind the switch, a point the pinned body cannot finish is re-solved with the LP turbine free.
    // RUNG 112: an engine charged for its cooling air has a steady body of its own.
    if core.base.charged.is_some() {
        return crate::steady_unchoked::dispatch(
            &core.base, flight.p0, tt4, || crate::charged_steady::body(core, flight, tt4, || r39_uncooled(core, flight, tt4)),
            |x| x.base.thrust);
    }
    crate::steady_unchoked::dispatch(&core.base, flight.p0, tt4, || r39_body(core, flight, tt4), |x| x.base.thrust)
}

fn r39_body(
    core: &TwoSpoolMapCore, flight: &FlightCondition, tt4: f64,
) -> Result<TwoSpoolMapResult, Abort> {
    core.base.refuse_customer("rung 39's map matcher");
    core.base.refuse_cooling("rung 39's map matcher");
    core.base.refuse_charged("rung 39's map matcher");
    core.base.refuse_offtake("rung 39's map matcher");
    r39_uncooled(core, flight, tt4)
}

/// Rung 39's joint loop settled: the inlet's recovery, the burner's fuel-air ratio and exit pressure, the cascade and the fan.
pub(crate) struct Joint { pub pi_d: f64, pub f: f64, pub pt4: f64, pub c: CascadeMap, pub split: Option<FanChart> }

/// Rung 39's joint `(f, pt4)` loop, from the design's own values or (RUNG 116's outer search) a neighbour's.
pub(crate) fn try_joint(core: &TwoSpoolMapCore, flight: &FlightCondition, tt4: f64, from: Option<(f64, f64)>) -> Result<Joint, Abort> {
    // RUNG 111: a turbofan flies on its fan's chart (`try_fan_chart`); on a flat one it is rung 110's textbook engine.
    let b = &core.base;
    let pi_d = b.pi_d_max * ram_recovery(flight.m0);
    let (state0, _v0) = b.try_freestream_for(flight)?;
    let (tt2, pt2) = (state0.tt, pi_d * state0.pt);

    let (mut f, mut pt4) = from.unwrap_or((b.f_design, b.pi_b * b.pi_hpc_design * b.pi_lpc_design * pt2));
    let mut c: Option<CascadeMap> = None;
    let mut split: Option<FanChart> = None;
    let mut converged = false;
    // RUNG 111: `fast_joint` (off by default) runs the fan's bar with or without a fan, and jumps.
    let fast = b.fast_joint.get();
    let fan_bar = b.fan.is_some() || fast;
    let cap = if fan_bar { TwoSpoolCore::FAN_MAX } else { TwoSpoolCore::MAX };
    let mut prev_dpt4 = f64::NAN;
    // The jump's state: the plain steps since the last jump (newest last), the plain point a jump left (where a jump
    // that lands somewhere the cascade refuses goes back to), and whether a refused jump has turned jumping off.
    let mut steps: Vec<f64> = Vec::new();
    let mut fallback: Option<(f64, f64)> = None;
    let mut jumps_off = false;
    let mut dry = matches!(b.steady_lp.get(), crate::steady_unchoked::SteadyLp::Lip { .. }).then(crate::flown_mixed::Backing::default);
    for _ in 0..cap {
        crate::steady_unchoked::track_pt4(b, pt4);
        let pass = (|| -> Result<_, Abort> {
            let owned = b.try_working_gas(f, tt4, pt4)?;
            let wgas = owned.as_ref().unwrap_or(b.gas());
            let (cm, sp) = core.try_cascade_map_at(wgas, tt2, pt2, tt4, f,
                                                   b.fan.map(|_| FanFace { pt4, p0: flight.p0 }))?;
            let pt4_new = b.pi_b * cm.c.pi_hpc * cm.c.pi_lpc * pt2;
            let f_new = b.try_solve_f(cm.c.tt3, pt4_new, tt4)?;
            Ok((cm, sp, pt4_new, f_new))
        })();
        let (cm, sp, pt4_new, f_new) = match (pass, fallback.take()) {
            (Ok(x), _) => x,
            // A jump landed where the cascade refuses: back to the plain point it left, and no more jumps — the plain
            // loop's own refusals are the only ones this loop gives.
            (Err(_), Some((ff, pp))) => {
                (f, pt4, jumps_off) = (ff, pp, true);
                steps.clear();
                continue;
            }
            // RUNG 116: refused at a pressure on the way, not at the answer: come down and look again.
            (Err(e), None) => {
                let Some(back) = dry.as_mut() else { return Err(e) };
                pt4 = back.off(pt4, e)?;
                steps.clear();
                continue;
            }
        };
        if let Some(back) = dry.as_mut() {
            if let Some(to) = back.short(pt4, pt4_new)? {
                (f, pt4) = (f_new, to);
                steps.clear();
                continue;
            }
        }
        split = sp;
        let tol = if fan_bar { TwoSpoolCore::FAN_TOL } else { TwoSpoolCore::TOL };
        let done = (f_new - f).abs() <= tol * (f_new + 1e-30)
            && (pt4_new - pt4).abs() <= tol * pt4_new;
        // RUNG 110: with a fan, the loop at its rounding floor. On the equilibrium gas the cascade's table inversions can
        // leave pt4 flipping between two neighbours ~1.4e-10 apart for ever (measured: equilibrium, lossless, π_c 2,
        // π_f 1.2, α 1, design Tt4 1500 at standing, flown to cruise at Tt4 1300), just over FAN_TOL. A step that is
        // below FAN_FLOOR, flips sign, and has not shrunk is that floor, not a crawl (a crawl keeps its sign).
        let dpt4 = (pt4_new - pt4) / pt4_new;
        let floor = fan_bar && dpt4.abs() <= TwoSpoolCore::FAN_FLOOR
            && (f_new - f).abs() <= TwoSpoolCore::FAN_FLOOR * f_new
            && dpt4 * prev_dpt4 < 0.0 && dpt4.abs() >= 0.5 * prev_dpt4.abs();
        prev_dpt4 = dpt4;
        c = Some(cm);
        if done || floor {
            (f, pt4, converged) = (f_new, pt4_new, true);
            break;
        }
        // RUNG 111 (`fast_joint`): the jump. Far from the root the loop's step shrinks by one ratio `ρ` a pass (measured
        // 0.70–0.84 on the page's standing engines, steady to 3–4 digits), so the plain passes are heading for
        // `pt4 + step/(1 − ρ)`. Jump there once three plain steps agree on `ρ` (to a tenth of `1 − ρ`); `f` rides the same
        // `1/(1 − ρ)`, as it is slaved to `pt4`. The stop test above is unchanged — it reads a plain step, never a jump.
        if fast && !jumps_off {
            steps.push(dpt4);
            if let [.., s0, s1, s2] = steps[..] {
                let (rho, rho_before) = (s2 / s1, s1 / s0);
                if s2.abs() <= TwoSpoolCore::JUMP_FROM && rho > 0.0 && rho < TwoSpoolCore::JUMP_RATIO_MAX
                    && (rho - rho_before).abs() <= 0.1 * (1.0 - rho)
                {
                    let w = 1.0 / (1.0 - rho);
                    fallback = Some((f_new, pt4_new));
                    (f, pt4) = (f + w * (f_new - f), pt4 + w * (pt4_new - pt4));
                    steps.clear();
                    continue;
                }
            }
        }
        f = f_new;
        pt4 = pt4_new;
    }
    let c = c.expect("the joint loop runs at least once");
    // RUNG 110: with a fan the bypass ratio rides this loop (it reads pt4), so an exhausted loop is REFUSED rather than
    // handed on as an answer. Without one the old fall-through stands — oracle-gated behaviour, untouched.
    if b.fan.is_some() && !converged {
        return Err(Abort(format!("rung-110: the turbofan's operating point did not settle at Tt4={tt4:.0} K, \
                                  M0={:.2} (the fan's split and the burner did not agree) — the joint loop was still \
                                  moving after {} passes", flight.m0, TwoSpoolCore::FAN_MAX)));
    }

    assert!(c.c.pi_lpc > 1.0 && c.c.pi_hpc > 1.0 && 0.0 < c.c.tau_hpt && c.c.tau_hpt < 1.0
                && 0.0 < c.c.tau_lpt && c.c.tau_lpt < 1.0,
            "rung-39 two-spool map match unphysical");
    Ok(Joint { pi_d, f, pt4, c, split })
}

/// Rung 39's body past its refusals: RUNG 112 comes here at a point whose metal needs no air.
fn r39_uncooled(
    core: &TwoSpoolMapCore, flight: &FlightCondition, tt4: f64,
) -> Result<TwoSpoolMapResult, Abort> {
    let b = &core.base;
    let Joint { pi_d, f, pt4, c, split } = try_joint(core, flight, tt4, None)?;

    let owned = b.try_working_gas(f, tt4, pt4)?;
    let wgas = owned.as_ref().unwrap_or(b.gas());
    let mdot_air = c.c.a4 * pt4 * try_choked_mfp(wgas, tt4, f)? / powp(tt4, 0.5) / (1.0 + f);

    // Rebuild FORWARD at the MAP-CONSISTENT efficiencies.
    let r = b.try_rebuild(flight, pi_d, c.c.pi_lpc, c.c.pi_hpc, tt4, mdot_air,
                          c.eta_lpc, c.eta_hpc, c.eta_hpt, c.eta_lpt, split.map_or(0.0, |s| s.alpha),
                          split.map(|s| s.eta_f))?;

    // SCOPE GUARD (inherited from rung 38 — unchoke is still a rung-33-shaped follow-on).
    // An `Abort` rather than a panic FROM SLICE L ON: rung 41's schedule methods SKIP such a
    // point, and this is much the commonest reason they do — 23 of the 147-cell dump grid at
    // `b = 0`, rising to 25 at `b = 0.10`, which IS rung 42 gate 6's shrinking envelope, as a
    // count.
    if r.exit_p9 <= flight.p0 + 1e-6
        && crate::steady_unchoked::refuse_unchoked(b, tt4, r.guard_thrust(flight.p0))? {
        return Err(Abort(format!(
            "rung-39 two-spool map match at Tt4={tt4:.0}, M0={:.2}: nozzle UNCHOKED -- OUT \
             OF SCOPE (docs/rung38-spec.md 'Scope'). The LP turbine's geometric tau_LPT pin \
             (*-LP) is only valid while the nozzle stays choked.", flight.m0)));
    }

    let base = r.try_into_result(b, flight, tt4, mdot_air, &c.c)?;
    Ok(TwoSpoolMapResult {
        base,
        eta_lpc: c.eta_lpc, eta_hpc: c.eta_hpc, eta_hpt: c.eta_hpt, eta_lpt: c.eta_lpt,
        n_lp: c.n_l, n_hp: c.n_h, n_lp_ratio: c.nl, n_hp_ratio: c.nh, slip: c.slip,
        phi_lp: c.phi_l, phi_hp: c.phi_h, nu_hpt: c.nu_hpt, nu_lpt: c.nu_lpt,
    })
}

// =========================================================================================
// RUNG 41 — THE TWO-SPOOL SURGE LINE: the exposure SPLITS onto the LP spool
// =========================================================================================
//
// Rung 36 hung a surge line on ONE compressor and read the margin off it. Split the shaft and
// there are two faces, two speed lines and two floors — and the exposure does not divide evenly.
// The LP face takes the throttle excursion; the HP face is SHIELDED, because the HP NGV choke
// refers its corrected flow to the HP face and `pi_LPC` cancels out of it (rung 39's (†)). So the
// HP spool's flow coefficient barely moves while the LP spool's falls hard.
//
// (★) IS THE SECOND, INDEPENDENT FINDING, and it costs ZERO new constants. On a choked-NGV
// running line the compressor's flow coefficient is STATIONARY at
//
//       pi_c* = gamma_c^(gamma_c/(gamma_c-1))
//
// — the COLD gamma alone. Below pi* a throttled face walks AWAY from surge in flow coefficient;
// above it, toward. That is a CPG, flat-map statement (it takes gamma_c as a constant and psi as
// 1); on shaped maps and a variable-cp gas it shifts a few percent, and the whole residual is the
// fuel fraction — rung 41's own kill test drives `hPR` up, `f` to zero, and watches the offset
// vanish monotonically.
//
// # What this section adds to the port, beyond six methods
//
// **1. THE PORT'S FIRST LIVE VIRTUAL DISPATCH.** All three schedule methods reach the concrete
// cell through [`TwoSpoolMapCore::try_match_point`], never through `r39_try_match_point`. That is
// not a style preference: rung 42 overrides exactly that slot, so a `bleed_trade` running on a
// rung-42 object must reach rung 42's body THROUGH rung 41's code. Naming the rung-39 function
// here would compile, return a number, and silently give rung 42 rung 39's physics.
//
// **2. THE `except AssertionError` IS CONTROL FLOW, AND IT IS ASYMMETRIC.**
// [`TwoSpoolMapCore::surge_margin_schedule`] and [`TwoSpoolMapCore::running_line_map`] SKIP a
// failing throttle and carry on; [`TwoSpoolMapCore::flow_coefficient_turn`] guards **only its
// coarse scan** and leaves the golden section NAKED. Both halves are copied as they stand — see
// that method's own note for why the asymmetry is measured rather than assumed.
//
// **3. TWO PYTHON ASSERTS BECOME UNREACHABLE BY TYPE, AND THAT IS NAMED, NOT SILENT.**
// `assert spool in ("hp", "lp")` cannot be written wrong against a [`Spool`] enum. And these six
// methods sit on [`TwoSpoolMapCore`] rather than on [`TwoSpoolMapMatcher`], so they cannot be
// called on a `lp_disabled` matcher at all — where Python would raise `AttributeError` from the
// rung-32 delegate, not `AssertionError`. Both are the type carrying a guard the source spends a
// line on; neither changes a number.

/// Which spool a rung-41 diagnostic is asked about.
///
/// Python passes the strings `"hp"` / `"lp"` and opens `flow_coefficient_turn` with
/// `assert spool in ("hp", "lp")`. That assert has no Rust counterpart because it has no Rust
/// failure mode — which is the type doing the source's work, not a guard being dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spool {
    Lp,
    Hp,
}

/// Constant-speed surge margin on BOTH spools at one running-line point.
///
/// Every margin MAGNITUDE is disclaimed — it rides on the two imposed floors. What is
/// load-bearing is the SPLIT (`phi_lp` takes the excursion, `phi_hp` is shielded) and, at matched
/// map shapes with a common floor, the COLLAPSE of the ratio `sm_lp/sm_hp` with throttle. The
/// ORDERING's level is partly a design-split artefact: `sm_lp < sm_hp` already holds at the
/// design point because `pi_LPC = 3 < pi_HPC = 6`, not because the LP face is more exposed there.
#[derive(Clone, Copy, Debug)]
pub struct SurgeMargin {
    pub tt4: f64,
    /// `Tt4/Tt2` — the LP spool's own throttle coordinate.
    pub x_lp: f64,
    /// `Tt4/Tt25` — the HP spool's.
    pub x_hp: f64,
    pub phi_lp: f64,
    pub phi_hp: f64,
    pub n_lp: f64,
    pub n_hp: f64,
    pub pi_lpc: f64,
    pub pi_hpc: f64,
    pub slip: f64,
    pub sm_lp: f64,
    pub sm_hp: f64,
    /// Whichever margin is smaller. **Ties go to `Lp`** — Python's `"lp" if SM_lp <= SM_hp`.
    ///
    /// **Registered with a VACUITY NOTE, like the argmin's first-wins rule.** Every row of every
    /// swept schedule came back `Lp` (30 rows over three gases), so neither the `Hp` arm nor the
    /// `<=` tie rule is exercised by any data this rung produces — and that is not a grid
    /// deficiency, it is the rung's own headline: the LP spool is the exposed one. So the rule is
    /// written to match the source and recorded as untestable here, rather than left for a reader
    /// to assume the branch was checked.
    pub binding: Spool,
}

/// One point of the two running lines in MAP coordinates.
#[derive(Clone, Copy, Debug)]
pub struct RunningLinePoint {
    pub tt4: f64,
    pub x_lp: f64,
    pub x_hp: f64,
    pub phi_lp: f64,
    pub phi_hp: f64,
    pub n_lp: f64,
    pub n_hp: f64,
    pub pi_lpc: f64,
    pub pi_hpc: f64,
}

/// Which branch [`TwoSpoolMapCore::flow_coefficient_turn`] took.
///
/// **NOT cosmetic — see [`FlowTurn`].** `Rail` is the majority branch on the LP spool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnKind {
    /// The flow-coefficient minimum is INTERIOR to the runnable band and was golden-sectioned.
    Min,
    /// The minimum sits at an end of the band — the turn is outside the choked envelope.
    Rail,
}

/// The located flow-coefficient stationary point (★) on one spool.
///
/// **THE TWO BRANCHES RETURN DIFFERENT SHAPES, AND A FLOAT DUMP IS BLIND TO IT.** Python's `MIN`
/// dict carries `pi_star`, `star_form`, `gamma_c` and `far`; its `RAIL` dict sets the first two to
/// `None` and **omits the last two entirely**. Measured, the null branch is not a corner: **60
/// `MIN` / 20 `RAIL`** over rung 41's four shapes plus flat at two floors and two flight Machs,
/// and **16 of 19 `lp` cases RAIL** on flat maps — the LP spool normally lives there.
///
/// So a port writing `0.0` where Python writes `None` would produce a column that COMPARES EQUAL
/// and means something else, and no value oracle could see it. [`Option`] is what makes that
/// unwritable; the dump carries an explicit discriminant column plus a declared sentinel, and the
/// gate asserts the branch COUNT rather than only the numbers (§ 5.8.1's P9).
#[derive(Clone, Copy, Debug)]
pub struct FlowTurn {
    pub kind: TurnKind,
    pub spool: Spool,
    /// The located throttle. **Unrounded** — see [`round6`]: only the `match` ARGUMENT is rounded.
    pub tt4_star: f64,
    pub phi_star: f64,
    /// `None` on [`TurnKind::Rail`].
    pub pi_star: Option<f64>,
    /// `1 + eta_c*(tau_c - 1)`, the measured left-hand side of (★). `None` on `Rail`.
    ///
    /// `eta_c` here is the CAPTURED DESIGN efficiency, not the map read-off at the located point —
    /// Python reads `self.eta_hpc` / `self.eta_lpc` off the matcher, not `o.eta_hpc` off the
    /// result. On a shaped map those differ, so the distinction moves the number.
    pub star_form: Option<f64>,
    /// `gamma_c^(gamma_c/(gamma_c-1))` — the closed form, on BOTH branches.
    pub closed_form: f64,
    /// `None` on `Rail`, where Python's dict has no such key at all.
    pub gamma_c: Option<f64>,
    /// The station-4 fuel-air ratio at the located point — the whole (★) residual. `None` on
    /// `Rail`, where Python's dict has no such key at all.
    pub far: Option<f64>,
    /// `(lowest, highest)` throttle the coarse scan actually reached.
    pub band: (f64, f64),
}

/// Python's `round(x, 6)`, which is NOT `(x * 1e6).round() / 1e6`.
///
/// **THIS IS A THROTTLE, NOT A CACHE KEY.** `flow_coefficient_turn`'s memo does
/// `cache[key] = self.match(flight, key)` — it passes the ROUNDED value on as the throttle
/// actually matched. So the rounding moves VALUES, not merely cache identity, and getting it
/// wrong makes the port solve a silently different engine. (The memo is also all but dead as a
/// cache: **10 hits against 4 206 misses**, every hit the closing `od_at(Tstar)` landing on an
/// abscissa already visited. It must not be read as a caching device.)
///
/// **FORMAT-AND-PARSE IS NOT AN APPROXIMATION OF PYTHON'S `round` — IT IS PYTHON'S `round`.**
/// CPython's `double_round` calls `_Py_dg_dtoa(x, mode 3, ndigits)` for the correctly-rounded,
/// half-to-EVEN decimal string and `_Py_dg_strtod` to convert back; PyPy's `rfloat.round_double`
/// does the same. Rust's `{:.6}` is exact and rounds half-to-even, and `str::parse::<f64>` is
/// correctly rounded, so the two are the same two steps.
///
/// **The naive spelling is not merely riskier — it is DEMONSTRABLY WRONG on reachable inputs, and
/// that upgrades § 5.8.1's P4.** The pre-registration measured 0 disagreements over 4 216 live
/// keys and a 600 000-point synthetic sweep, and said so while recording that the zero was NOT a
/// proof (≈0.1 expected events at the estimated rate). It can now be settled by construction. An
/// exact tie at the 6th decimal needs `x = (2j+1)/(2·10^6)`; for a dyadic `x = m/2^k` that forces
/// `k = 7` and `m` odd, so the ties are exactly the odd multiples of `1/128` — **representable,
/// and inside the [350, 1500] band the scan sweeps.** At `x = 350.0078125` PyPy and this function
/// both give `350.007812` (half to even) where `(x*1e6).round()/1e6` gives `350.007813`. The
/// divergence class is therefore CLOSED here rather than merely gated downstream, and P4's key
/// dump becomes a regression guard instead of the primary defence.
pub fn round6(x: f64) -> f64 {
    format!("{:.6}", x).parse::<f64>().expect("a formatted finite double parses back")
}

impl TwoSpoolMapCore {
    /// (★): the pressure ratio at which a choked-NGV compressor's running-line flow coefficient
    /// is STATIONARY — `pi_c* = gamma_c^(gamma_c/(gamma_c-1))`, from **`gamma_c` ALONE**.
    ///
    /// A CPG statement (it uses the cold-section gamma as a constant) and a flat-map one
    /// (`psi == 1`, `eta` constant); on shaped maps and on a variable-`cp` gas it shifts by a few
    /// percent — disclaimed, rung-32 methodology. Below `pi*` a throttled face walks AWAY from
    /// surge in flow coefficient; above it, toward.
    ///
    /// Spelled with [`powp`] and not `f64::powf`, per `tests/porting_rules.rs`: this is a
    /// general power, not a square, and the two spellings differ in the last bit.
    pub fn critical_flow_turn_pi(&self) -> f64 {
        let g = self.gas().gamma_c();
        powp(g, g / (g - 1.0))
    }

    /// Rung 36's `_pi_c_map`, parameterised by spool: the compressor pressure ratio at an
    /// ARBITRARY map point `(n, phi)`, through the SAME forward speed-line + efficiency-island
    /// arithmetic the two efficiency loops use.
    ///
    /// At the OPERATING `(n, phi)` it reproduces the shipped `pi` bit-for-bit on each spool —
    /// which is rung 41's gate 2 and the reason the margin is non-tautological: two code paths,
    /// one `pi`, per spool. A margin computed off some other map would be measuring a different
    /// machine from the one that set the running line.
    ///
    /// The `tau > 1` guard stays an `assert!`: swept over four map shapes × two floors × three
    /// gases it fires **0** times, and a fallible path with no reachable failure is a gate that
    /// measures nothing ([`Abort`]'s own rule).
    ///
    /// [`Abort`]: crate::gas::Abort
    #[allow(clippy::too_many_arguments)]
    pub fn pi_c_spool(
        &self, cmap: &ComponentMap, tau_d: f64, eta_base: f64, n: f64, phi: f64, tt_in: f64,
    ) -> f64 {
        let tau = 1.0 + (tau_d - 1.0) * cmap.psi(phi) * n * n;
        assert!(tau > 1.0,
                "surge-margin map point does no work (tau<=1) at n={n:.4}, phi={phi:.4} — \
                 phi below the loading-law positive-work edge.");
        self.pi_c_of(tau, cmap.eta_c_at(eta_base, phi, n), tt_in)
    }

    /// A compressor's pressure ratio from its temperature ratio and efficiency.
    pub(crate) fn pi_c_of(&self, tau: f64, eta: f64, tt_in: f64) -> f64 {
        let gas = self.gas();
        let tt_out = tt_in * tau;
        let (h_in, h_out) = (gas.h_c(tt_in), gas.h_c(tt_out));
        let tts = gas.t_from_h_c(h_in + eta * (h_out - h_in));
        gas.pr_c(tts) / gas.pr_c(tt_in)
    }

    /// The [`pi_c_spool`](Self::pi_c_spool) reproduction of the SHIPPED `pi` at the operating
    /// point — rung 41's gate 2 in one call.
    pub fn pi_c_spool_shipped(&self, od: &TwoSpoolMapResult, spool: Spool) -> f64 {
        match spool {
            Spool::Lp => self.pi_c_spool(&self.map_lp(), self.tau_lpc_d, self.base.eta_lpc,
                                         od.n_lp, od.phi_lp, od.base.station("2").tt),
            Spool::Hp => self.pi_c_spool(&self.map_hp(), self.tau_hpc_d, self.base.eta_hpc,
                                         od.n_hp, od.phi_hp, od.base.station("25").tt),
        }
    }

    /// Constant-speed surge margin on BOTH spools at the running-line point for `tt4`:
    /// `SM = pi_c(n0, phi_surge)/pi_c,op - 1`, each spool on its OWN speed line `n0`.
    ///
    /// Rung 36's primary currency — what a frozen-spool fuel step consumes — doubled. Each spool
    /// reads its stall flow coefficient off its own map, so there are now TWO imposed constants
    /// and the disclosed cost is doubled with them.
    pub fn surge_margin(&self, flight: &FlightCondition, tt4: f64) -> SurgeMargin {
        self.try_surge_margin(flight, tt4).unwrap_or_else(|e| panic!("{}", e.0))
    }

    /// The FALLIBLE twin of [`surge_margin`](Self::surge_margin) — see [`Abort`]. What propagates
    /// is the MATCH's failure, which is what
    /// [`surge_margin_schedule`](Self::surge_margin_schedule) skips on.
    ///
    /// **The two asserts inside stay asserts, and one of them has a consequence worth naming.**
    /// Both fire **0** times on the swept grid (four shapes × two floors × three gases), so the
    /// zero-firing rule keeps them panics. But `phi_surge > 0.0` is reachable BY CONSTRUCTION
    /// rather than by throttle: on an UNARMED pair of maps, Python's `surge_margin_schedule`
    /// catches it at every point and returns `[]`, where this panics on the first. That is a real
    /// difference in behaviour on an input no gate supplies, recorded rather than papered over —
    /// adding a `Result` for it would re-open an adjudication a measurement already settled.
    ///
    /// [`Abort`]: crate::gas::Abort
    pub fn try_surge_margin(
        &self, flight: &FlightCondition, tt4: f64,
    ) -> Result<SurgeMargin, Abort> {
        let (ml, mh) = (self.map_lp(), self.map_hp());
        assert!(ml.phi_surge > 0.0 && mh.phi_surge > 0.0,
                "two-spool surge_margin needs a surge line on BOTH maps: build each with \
                 .with_phi_surge(phi_surge).");
        let od = self.try_match_point(flight, tt4)?;
        let (tt2, tt25) = (od.base.station("2").tt, od.base.station("25").tt);
        assert!(ml.phi_surge < od.phi_lp && mh.phi_surge < od.phi_hp,
                "steady point already at/over surge at Tt4={tt4:.0}: phi=({:.4},{:.4}) vs \
                 floors ({:.4},{:.4}).", od.phi_lp, od.phi_hp, ml.phi_surge, mh.phi_surge);
        let sl = self.pi_c_spool(&ml, self.tau_lpc_d, self.base.eta_lpc, od.n_lp, ml.phi_surge,
                                 tt2);
        let sh = self.pi_c_spool(&mh, self.tau_hpc_d, self.base.eta_hpc, od.n_hp, mh.phi_surge,
                                 tt25);
        let (sm_lp, sm_hp) = (sl / od.base.pi_lpc - 1.0, sh / od.base.pi_hpc - 1.0);
        Ok(SurgeMargin {
            tt4, x_lp: tt4 / tt2, x_hp: tt4 / tt25,
            phi_lp: od.phi_lp, phi_hp: od.phi_hp, n_lp: od.n_lp, n_hp: od.n_hp,
            pi_lpc: od.base.pi_lpc, pi_hpc: od.base.pi_hpc, slip: od.slip, sm_lp, sm_hp,
            binding: if sm_lp <= sm_hp { Spool::Lp } else { Spool::Hp },
        })
    }

    /// `[surge_margin(Tt4)]` along the running line, **SKIPPING** points off the choked branch.
    ///
    /// The skip is control flow, not error handling — Python's `except AssertionError: continue`
    /// — so the length of the returned list is itself a measurement. Over four map shapes × two
    /// floors × three gases on a 13-point throttle grid, **10 of 13 survive** on every CPG and
    /// TPG combination and on 6 of 8 equilibrium ones; 9 of 13 on the equilibrium `steep` pair.
    /// The skip REASONS split by GAS and are identical across all four shapes and both floors,
    /// which is the census that says the surge line itself is not what is failing.
    pub fn surge_margin_schedule(
        &self, flight: &FlightCondition, tt4_grid: &[f64],
    ) -> Vec<SurgeMargin> {
        let mut out = Vec::new();
        for &tt4 in tt4_grid {
            if let Ok(sm) = self.try_surge_margin(flight, tt4) {
                out.push(sm);
            }
        }
        out
    }

    /// The two running lines in map coordinates — `(x, phi, n, pi)` per spool, same skip rule.
    ///
    /// This is the object behind the SPLIT: `phi_hp` collapses on `x_hp = Tt4/Tt25` across flight
    /// conditions while `phi_lp` rides `x_lp = Tt4/Tt2`.
    pub fn running_line_map(
        &self, flight: &FlightCondition, tt4_grid: &[f64],
    ) -> Vec<RunningLinePoint> {
        let mut out = Vec::new();
        for &tt4 in tt4_grid {
            let od = match self.try_match_point(flight, tt4) {
                Ok(r) => r,
                Err(_) => continue,
            };
            let (tt2, tt25) = (od.base.station("2").tt, od.base.station("25").tt);
            out.push(RunningLinePoint {
                tt4, x_lp: tt4 / tt2, x_hp: tt4 / tt25,
                phi_lp: od.phi_lp, phi_hp: od.phi_hp, n_lp: od.n_lp, n_hp: od.n_hp,
                pi_lpc: od.base.pi_lpc, pi_hpc: od.base.pi_hpc,
            });
        }
        out
    }

    /// Locate the running-line flow-coefficient STATIONARY point (★) on one spool, with rung 41's
    /// own defaults (`Tt4_hi = Tt4_design`, `Tt4_lo = 350`, `coarse = 10`) — every Python caller
    /// in the suite and in `main.py` uses them.
    pub fn flow_coefficient_turn(&self, flight: &FlightCondition, spool: Spool) -> FlowTurn {
        self.flow_coefficient_turn_with(flight, spool, None, 350.0, 10.0)
    }

    /// [`flow_coefficient_turn`](Self::flow_coefficient_turn) with the scan parameters spelled
    /// out. Coarse-scans `Tt4` down the choked branch, then golden-sections the interior minimum.
    ///
    /// # Why this is INFALLIBLE, and why that had to be measured
    ///
    /// The coarse scan is wrapped — a failing throttle ENDS the band and the scan keeps what it
    /// has. The golden section is **NOT**: `phi(c)` / `phi(d)` are naked, so a failure there
    /// propagates out of the whole method. Copying that asymmetry means deciding whether this
    /// method returns a `Result`, and the answer is not guessable from the source: an infallible
    /// port meeting a live refinement failure PANICS exactly where Python skips, and no value
    /// comparison can see the difference.
    ///
    /// So it was measured, on two grids, because the first did not back the bar. **2 706
    /// refinement calls over 118 runs, 0 aborts, and the coarse guard live on 118 of 118.** The
    /// second grid exists because the first was flat-mapped (gate 5's own construction), which
    /// backed nothing about the shaped cells a dump naturally sweeps; the re-measurement covers
    /// rung 41's four shapes plus flat, at floors 0.0 and 0.55, at two flight Machs, both spools.
    ///
    /// Two consequences, and the second was not anticipated:
    ///
    /// * this stays infallible, and a refinement `Err` panics — which IS Python's behaviour, an
    ///   uncaught `AssertionError` leaving the method, not an approximation of it;
    /// * **`tt4_lo` is DEAD.** The scan always terminated on the abort, never on `t > tt4_lo`, so
    ///   the band's low end is set by the choked envelope and not by this parameter. Ported as
    ///   written and recorded as dead, so no reader infers it is load-bearing.
    ///
    /// # The band, and the memo
    ///
    /// `ts` stores the UNROUNDED `t` and `tt4_star` is returned unrounded: [`round6`] applies to
    /// the `match` ARGUMENT alone. `t` accumulates by `t -= coarse` rather than
    /// `start - k*coarse`, because those are different doubles after the first step.
    pub fn flow_coefficient_turn_with(
        &self, flight: &FlightCondition, spool: Spool, tt4_hi: Option<f64>, tt4_lo: f64,
        coarse: f64,
    ) -> FlowTurn {
        /// One memoised match. Returns an INDEX so the borrow ends at the call.
        fn od_index(
            core: &TwoSpoolMapCore, flight: &FlightCondition,
            cache: &mut Vec<(f64, TwoSpoolMapResult)>, t: f64,
        ) -> Result<usize, Abort> {
            let key = round6(t);
            // Python's `key not in cache` on a float dict is value equality; a linear scan is the
            // same predicate. No NaN and no signed zero reaches here (the band is [350, 1500]).
            if let Some(i) = cache.iter().position(|(k, _)| *k == key) {
                return Ok(i);
            }
            // P4's instrument, on the MISS branch — which is where the throttle is actually set.
            counters::note_key(key);
            let r = core.try_match_point(flight, key)?;
            cache.push((key, r));
            Ok(cache.len() - 1)
        }
        fn phi_of(r: &TwoSpoolMapResult, spool: Spool) -> f64 {
            match spool { Spool::Hp => r.phi_hp, Spool::Lp => r.phi_lp }
        }

        let cf = self.critical_flow_turn_pi();
        let mut cache: Vec<(f64, TwoSpoolMapResult)> = Vec::new();

        // --- the COARSE scan, guarded: a failing throttle ends the band ---------------------
        let (mut ts, mut vals): (Vec<f64>, Vec<f64>) = (Vec::new(), Vec::new());
        let mut t = tt4_hi.unwrap_or(self.base.tt4_design);
        while t > tt4_lo {
            match od_index(self, flight, &mut cache, t) {
                // Python appends `phi(T)` FIRST, so an abort pushes NEITHER and the two lists
                // stay the same length.
                Ok(i) => { vals.push(phi_of(&cache[i].1, spool)); ts.push(t); }
                Err(_) => break,
            }
            t -= coarse;
        }
        assert!(vals.len() >= 3, "flow_coefficient_turn: runnable band too short to scan");

        // FIRST-WINS argmin, spelled as an explicit fold with `<`. Python's `min(range(n), key=…)`
        // returns the first minimal index and Rust's `min_by` also would, but a hand-rolled fold
        // with `<=` flips it — and TIES ARE UNREACHABLE on this grid (0 across 118 runs), so no
        // gate here can distinguish the two spellings. Registered rather than measured, which is
        // the honest reading of a rule the data cannot test.
        let mut i = 0usize;
        for j in 1..vals.len() {
            if vals[j] < vals[i] {
                i = j;
            }
        }
        let band = (ts[ts.len() - 1], ts[0]);
        if i == 0 || i == vals.len() - 1 {
            return FlowTurn {
                kind: TurnKind::Rail, spool, tt4_star: ts[i], phi_star: vals[i],
                pi_star: None, star_form: None, closed_form: cf,
                gamma_c: None, far: None, band,
            };
        }

        // --- the GOLDEN SECTION, unguarded ---------------------------------------------------
        let (mut a, mut b) = (ts[i + 1], ts[i - 1]);        // ts DESCENDS, so a < b
        let gr = (powp(5.0, 0.5) - 1.0) / 2.0;
        let (mut c, mut d) = (b - gr * (b - a), a + gr * (b - a));
        {
            let mut rphi = |t: f64| -> f64 {
                counters::bump_refine();
                let k = od_index(self, flight, &mut cache, t)
                    .unwrap_or_else(|e| panic!("{}", e.0));
                phi_of(&cache[k].1, spool)
            };
            let (mut fc, mut fd) = (rphi(c), rphi(d));
            // CHECK-FIRST, copied from the source — but the shape is **NOT** load-bearing here,
            // and this comment said the opposite until slice L step 4 MEASURED it. Rewriting the
            // loop `do`-while moves nothing: not the refinement count (33 either way), not
            // `tt4_star`, not one bit of any oracle. The reason is structural — the bracket is
            // ALWAYS `2 * coarse = 20` wide on entry, so the stopping rule cannot be met before
            // the first pass, which is the only condition that separates the two shapes. Contrast
            // the efficiency loops (`hp_eta_loop_closed` / `lp_eta_loop_arrow`), where a FLAT map
            // meets the residual on entry and the distinction is live and gated.
            //
            // Kept check-first anyway, because it is what the Python spells; recorded as
            // indistinguishable so no reader takes the `rung39.rs` shape gate to cover this loop
            // too. Exhausting the 90 is not an error in the source either — it simply stops.
            for _ in 0..90 {
                if b - a < 1e-5 {
                    break;
                }
                if fc < fd {
                    b = d; d = c; fd = fc;
                    c = b - gr * (b - a); fc = rphi(c);
                } else {
                    a = c; c = d; fc = fd;
                    d = a + gr * (b - a); fd = rphi(d);
                }
            }
        }
        let tstar = 0.5 * (a + b);
        let oi = od_index(self, flight, &mut cache, tstar)
            .unwrap_or_else(|e| panic!("{}", e.0));
        let o = &cache[oi].1;
        // `eta` is the CAPTURED DESIGN efficiency, not the map read-off at this point.
        let (pi_s, tau, eta, phi_s) = match spool {
            Spool::Hp => (o.base.pi_hpc, o.base.station("3").tt / o.base.station("25").tt,
                          self.base.eta_hpc, o.phi_hp),
            Spool::Lp => (o.base.pi_lpc, o.base.station("25").tt / o.base.station("2").tt,
                          self.base.eta_lpc, o.phi_lp),
        };
        FlowTurn {
            kind: TurnKind::Min, spool, tt4_star: tstar, phi_star: phi_s,
            pi_star: Some(pi_s), star_form: Some(1.0 + eta * (tau - 1.0)), closed_form: cf,
            gamma_c: Some(self.gas().gamma_c()), far: Some(o.base.station("4").far), band,
        }
    }
}
