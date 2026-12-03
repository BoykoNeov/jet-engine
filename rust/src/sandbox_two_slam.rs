//! RUNG 111 (anchor D8) — *Fly it*'s THROTTLE SLAM on TWO SHAFTS, at bypass 0. NOT a rung of its own.
//!
//! The slam is the two-shaft march the *Controls* view runs — rung 40's (`TwoSpoolTransientCore::integrate`, the
//! turbine-inlet temperature commanded) and rung 43's (`FuelTransientCore::integrate_fuel`, the fuel metered, no
//! limiter) — on the SAME engine *Fly it* flies (`sandbox_two_shaft::build`): the design split onto two shafts by rung
//! 110 (`split_rung109`), the low-pressure compressor on `FlySettings::fan_map` / `phi_surge_fan`, the HP compressor on
//! `map` / `phi_surge`, and every switch that engine's core carries set the same way here
//! (`tests/sandbox_two_slam.rs` holds both endpoints to *Fly it*'s own points). The shaft-inertia ratio `ρ = τ_L/τ_H`
//! is fixed at 1 (the *Controls* view has the knob); time is in HP-spool time constants.
//!
//! The request is the one-shaft slam's (`sandbox_transient::SlamSettings`), dispatched on `two_shafts`. The reply keeps
//! the one-shaft keys that do not name a shaft (`s`, `Tt4`, `fuel`, `thrust`, `choked`, …) and carries each shaft's own
//! under `two` — never the one-shaft `nu` / `pi_c` / `phi` for one of them.
//!
//! On a turbofan the slam waits for rung 112 (refused in words by `sandbox_transient::slam_precheck`).

use crate::fuel_transient::{FuelLimiters, FuelTransientCore};
use crate::flown_turbofan::split_rung109;
use crate::gas::Abort;
use crate::hp_vane::HpVane;
use crate::jobj;
use crate::matcher::Branch;
use crate::sandbox::{DoesNotRun, FlySettings};
use crate::sandbox_transient::{slam_precheck, SlamSettings, ThrottleMode, DS};
use crate::sandbox_two_shaft::words;
use crate::turbofan::build_turbofan;
use crate::two_spool::IdleRule;
use crate::two_spool_transient::Instant2;
use crate::visuals::Json;

/// The shaft-inertia ratio of *Fly it*'s two-shaft slam (anchor D8, the user's decision).
pub const RHO: f64 = 1.0;

/// The two-shaft transient plant on *Fly it*'s own engine: the fuel-metered core (rung 43), whose `inner` is the
/// temperature-commanded one (rung 40). Built exactly as `sandbox_two_shaft::build` builds the steady engine, and with
/// the same switches on its core: the LP turbine free below choke, the standing engine, a below-idle root refused, the
/// HP vane law.
pub fn plant(s: &FlySettings) -> Result<FuelTransientCore, DoesNotRun> {
    let d = s.capture();
    let tf = build_turbofan(d.gas.gas(), d.pi_c, d.tt4, d.p0, d.losses(), d.fan());
    let fl_d = d.flight();
    tf.try_run(&fl_d, d.mdot).map_err(|e| words(e, "The design does not run: "))?;
    let c = split_rung109(&tf, &fl_d, d.mdot).map_err(|e| words(e, "The design does not split onto two shafts: "))?;
    let core = FuelTransientCore::new(c.engine(&tf.engine.gas, fl_d.p0), fl_d, d.mdot,
                                      s.fan_map.map().with_phi_surge(s.phi_surge_fan),
                                      s.map.map().with_phi_surge(s.phi_surge), RHO);
    let b = &core.inner.inner.base;
    b.below_choke.set(true);
    b.standing.set(true);
    b.idle_rule.set(IdleRule::Refuse);
    if s.hp_vane != HpVane::default() {
        b.set_hp_vane(s.hp_vane);
    }
    Ok(core)
}

/// Where the engine is at one instant, both shafts — a steady endpoint or a marched point (re-read at its recorded
/// state, which is the march's own evaluation there: `tests/sandbox_two_slam.rs` holds them bit for bit).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TwoAt {
    pub tt4: f64,
    pub nu_lp: f64,
    pub nu_hp: f64,
    pub pi_lpc: f64,
    pub pi_hpc: f64,
    /// Each compressor's flow coefficient (design = 1) and corrected flow (design = 1) — the map's abscissa.
    pub phi_lp: f64,
    pub phi_hp: f64,
    pub m_lp: f64,
    pub m_hp: f64,
    pub thrust: f64,
    pub mdot_air: f64,
    pub fuel: f64,
    pub far: f64,
    pub choked: bool,
}

impl TwoAt {
    pub fn of(i: &Instant2) -> Self {
        let c = &i.close;
        TwoAt { tt4: i.tt4, nu_lp: i.nu_lp, nu_hp: i.nu_hp, pi_lpc: c.pi_lpc, pi_hpc: c.pi_hpc, phi_lp: c.phi_lp,
                phi_hp: c.phi_hp, m_lp: c.n_lp * c.phi_lp, m_hp: c.n_hp * c.phi_hp, thrust: i.sp_thrust * c.mdot_air,
                mdot_air: c.mdot_air, fuel: c.f * c.mdot_air, far: c.f, choked: i.branch == Branch::Choked }
    }

    fn to_json(self) -> Json {
        jobj! { "Tt4" => self.tt4, "thrust" => self.thrust, "fuel" => self.fuel, "far" => self.far,
                "mdot_air" => self.mdot_air, "choked" => Json::Int(self.choked as i64),
                "two" => jobj! { "nu_lp" => self.nu_lp, "nu_hp" => self.nu_hp, "pi_lpc" => self.pi_lpc,
                                 "pi_hpc" => self.pi_hpc, "phi_lp" => self.phi_lp, "phi_hp" => self.phi_hp,
                                 "m_lp" => self.m_lp, "m_hp" => self.m_hp } }
    }
}

/// The ramp, spelled as the one-shaft slam's (`sandbox_transient::ramp`).
fn ramp(lo: f64, hi: f64, r: f64) -> impl Fn(f64) -> f64 {
    move |s: f64| if s <= 0.0 { lo } else if s >= r { hi } else { lo + (hi - lo) * (s / r) }
}

/// Everything one two-shaft slam needs, built once.
pub struct TwoSlamSolver {
    pub settings: SlamSettings,
    pub core: FuelTransientCore,
    pub schedule: Box<dyn Fn(f64) -> f64>,
    pub start: TwoAt,
    pub end: TwoAt,
}

/// A march evaluation that failed: the model's message and where.
#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    pub message: String,
    pub nu_lp: f64,
    pub nu_hp: f64,
    pub s: f64,
}

/// What stopped a two-shaft run — the *Controls* view's kinds for its plain march (`sandbox_controls::classify`, the
/// same walls and the same mixture rule), plus the temperature-commanded march's flame-out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopKind {
    /// Fuel metered, a fast cut: the mixture fell below the fuel-metered closure's lean wall.
    Lean,
    /// Fuel metered, a fast slam: the mixture would pass the closure's richest (rung 43's `F_CAP`).
    Rich,
    /// Fuel metered: the closure found no burner state at all at these shaft speeds (neither wall near).
    LowSpeed,
    /// Temperature commanded, on a fast cut: the burner would need zero or almost zero fuel.
    FlameOut,
    /// Any other check of the model.
    Other,
}

impl StopKind {
    pub fn key(self) -> &'static str {
        match self {
            StopKind::Lean => "lean", StopKind::Rich => "rich", StopKind::LowSpeed => "low_speed",
            StopKind::FlameOut => "flame_out", StopKind::Other => "other",
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            StopKind::Lean =>
                "The fuel fell faster than the air: on this power cut the mixture got leaner than the leanest the \
                 model's fuel-metered solver searches (0.004 kg of fuel per kg of air, or half the leaner steady end's \
                 mixture when that is lower), so the run stops. (A real burner has a lean blow-out limit too; this one \
                 is the solver's search bound, not a combustion model.) Cut the throttle more slowly, or not so far.",
            StopKind::Rich =>
                "The fuel arrived faster than the shafts could bring in air to burn it: the mixture would need more \
                 than 0.065 kg of fuel per kg of air, the richest the model's fuel-metered solver searches (burning \
                 every bit of the oxygen takes about 0.068). A real engine's fuel controls exist to prevent exactly \
                 this (the Controls view has them). Make the move slower, or start from a higher throttle.",
            StopKind::LowSpeed =>
                "The shafts are too slow here for the model's step-by-step fuel search: at these speeds it finds no \
                 state of the burner to work from, so the run stops. This happens when a move starts at a low throttle \
                 (near or below idle). The starting point itself is a steady one, so this is a limit of the model's \
                 search, not proof the engine could not move from there. Start from a higher throttle.",
            StopKind::FlameOut =>
                "The temperature you are commanding has fallen to the temperature of the air already leaving the \
                 compressors, which are still spinning fast: to hold it the burner would have to burn next to no fuel \
                 at all. A real engine would flame out here. Cut the throttle more slowly or not so far, or meter the \
                 fuel instead (what a real engine does).",
            StopKind::Other => "The model stopped on one of its internal checks at this point of the run.",
        }
    }
}

/// Why and where a run stopped early.
#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    pub failure: Failure,
    pub kind: StopKind,
}

/// One two-shaft slam.
pub struct TwoSlamOutcome {
    pub settings: SlamSettings,
    pub start: TwoAt,
    pub end: TwoAt,
    /// Each recorded point, re-read (`TwoAt::of` at the march's own state).
    pub points: Vec<(f64, TwoAt)>,
    pub stop: Option<Stop>,
}

impl TwoSlamSolver {
    /// Build the plant, solve both endpoints (rung 40's equilibrium — *Fly it*'s point), and the schedule.
    pub fn new(s: &SlamSettings) -> Result<Self, DoesNotRun> {
        let core = plant(&s.fly)?;
        let fl = s.fly.flight();
        let eq = |which: &str, tt4: f64| {
            core.inner.try_equilibrium(&fl, tt4, None).map(|(i, _, _)| TwoAt::of(&i))
                .map_err(|e| words(e, &format!("At the {which} throttle ({tt4:.0} K): ")))
        };
        let (start, end) = (eq("starting", s.from)?, eq("final", s.to)?);
        // The Controls view's lean wall (plan § 40): rung 43's 0.004 is a search bound, and a steady end can burn
        // leaner; the wall drops to half the leaner end's mixture there, so the march's first closure reaches its start.
        let wall = 0.5 * start.far.min(end.far);
        if s.mode == ThrottleMode::Fuel && wall < FuelTransientCore::F_FLOOR {
            core.inner.inner.base.lean_wall.set(Some(wall));
        }
        let schedule: Box<dyn Fn(f64) -> f64> = match s.mode {
            ThrottleMode::Temperature => Box::new(ramp(s.from, s.to, s.ramp)),
            // Rung 43's `fuel_for_tt4`: the equilibrium's `f · mdot_air`, read off the same solves.
            ThrottleMode::Fuel => Box::new(ramp(start.fuel, end.fuel, s.ramp)),
        };
        Ok(TwoSlamSolver { settings: *s, core, schedule, start, end })
    }

    /// The march's own evaluation at a state: `(dν_L/ds, dν_H/ds)` and the instant. Rung 40's `der` (temperature) or
    /// rung 43's plain `der` (fuel, no leg armed — its below-ceiling cut has nothing to cut, so it returns the error).
    pub fn der(&self, a: f64, b: f64, s: f64) -> Result<(f64, f64, Instant2), Failure> {
        let fl = self.settings.fly.flight();
        let x = (self.schedule)(s);
        let i = match self.settings.mode {
            ThrottleMode::Temperature => self.core.inner.try_instant(&fl, a, b, x),
            ThrottleMode::Fuel => self.core.try_instant_fuel(&fl, a, b, x).map(|i| i.base),
        }.map_err(|Abort(message)| Failure { message, nu_lp: a, nu_hp: b, s })?;
        Ok((i.phi_lp_dot / self.core.rho(), i.phi_hp_dot, i))
    }

    /// The march — `integrate` or `integrate_fuel` itself, from the starting equilibrium's speeds — and each recorded
    /// point re-read.
    pub fn march(&self) -> Vec<(f64, TwoAt)> {
        let fl = self.settings.fly.flight();
        let nu0 = (self.start.nu_lp, self.start.nu_hp);
        let s_end = self.settings.s_end();
        let states: Vec<(f64, f64, f64)> = match self.settings.mode {
            ThrottleMode::Temperature => self.core.inner.integrate(&fl, |s| (self.schedule)(s), nu0, s_end, DS)
                .iter().map(|p| (p.s, p.nu_lp, p.nu_hp)).collect(),
            ThrottleMode::Fuel => {
                let lim = FuelLimiters { below_ceiling: true, ..FuelLimiters::default() };
                self.core.integrate_fuel(&fl, |s| (self.schedule)(s), nu0, s_end, DS, &lim)
                    .iter().map(|p| (p.s, p.nu_lp, p.nu_hp)).collect()
            }
        };
        states.into_iter()
            .map(|(s, a, b)| (s, TwoAt::of(&self.der(a, b, s).expect("a recorded point re-reads").2)))
            .collect()
    }

    /// One RK4 step from `(a, b, s)`, replayed in the march's order and arithmetic (rung 40 floors both speeds at 0.2;
    /// rung 43 does not): the next state, or the first failure met.
    pub fn replay_step(&self, a: f64, b: f64, s: f64) -> Result<(f64, f64), Failure> {
        let (k1a, k1b, _) = self.der(a, b, s)?;
        let (k2a, k2b, _) = self.der(a + 0.5 * DS * k1a, b + 0.5 * DS * k1b, s + 0.5 * DS)?;
        let (k3a, k3b, _) = self.der(a + 0.5 * DS * k2a, b + 0.5 * DS * k2b, s + 0.5 * DS)?;
        let (k4a, k4b, _) = self.der(a + DS * k3a, b + DS * k3b, s + DS)?;
        let (na, nb) = (a + DS / 6.0 * (k1a + 2.0 * k2a + 2.0 * k3a + k4a),
                        b + DS / 6.0 * (k1b + 2.0 * k2b + 2.0 * k3b + k4b));
        Ok(match self.settings.mode {
            ThrottleMode::Temperature => (0.2f64.max(na), 0.2f64.max(nb)),
            ThrottleMode::Fuel => (na, nb),
        })
    }

    /// Why a run that stopped early stopped: replay the step from its last point, then the next step's opening
    /// evaluation. `None` if it ran to the end.
    pub fn stop_reason(&self, points: &[(f64, TwoAt)]) -> Option<Stop> {
        if points.len() >= self.settings.expected_points() {
            return None;
        }
        let failure = match points.last() {
            None => self.der(self.start.nu_lp, self.start.nu_hp, 0.0).err(),
            Some((s, p)) => match self.replay_step(p.nu_lp, p.nu_hp, *s) {
                Err(f) => Some(f),
                Ok((a, b)) => self.der(a, b, s + DS).err(),
            },
        }.unwrap_or_else(|| Failure { message: "the march stopped, but replaying its last step does not fail".into(),
                                      nu_lp: f64::NAN, nu_hp: f64::NAN, s: f64::NAN });
        let kind = classify(self, &failure, points.last().map(|(_, p)| p));
        Some(Stop { failure, kind })
    }
}

/// A failure's kind: by its message, and for a failed fuel closure by the mixture it was asked for — the fuel handed to
/// the failing call over the last recorded point's air (the start's, at the first step), against the run's own walls,
/// as `sandbox_controls::classify` reads its plain march (plan § 39–40).
pub fn classify(sv: &TwoSlamSolver, f: &Failure, last: Option<&TwoAt>) -> StopKind {
    let m = &f.message;
    if m.contains("the burner would need zero or almost zero fuel") {
        return StopKind::FlameOut;
    }
    if sv.settings.mode != ThrottleMode::Fuel || !m.contains("fuel closure does not bracket") {
        return StopKind::Other;
    }
    let air = last.unwrap_or(&sv.start).mdot_air;
    let x = (sv.schedule)(f.s) / air;
    let lean_wall = sv.core.inner.inner.base.lean_wall.get().unwrap_or(FuelTransientCore::F_FLOOR);
    let split = crate::sandbox_controls::lean_rich_split();
    if x < split && x < 2.0 * lean_wall {
        StopKind::Lean
    } else if x >= split && x > 0.5 * FuelTransientCore::F_CAP {
        StopKind::Rich
    } else {
        StopKind::LowSpeed
    }
}

/// Fuel metered: an endpoint whose own mixture is beyond rung 43's closure search cannot be reached by any ramp.
pub fn fuel_reach_check(sv: &TwoSlamSolver) -> Result<(), DoesNotRun> {
    if sv.settings.mode != ThrottleMode::Fuel {
        return Ok(());
    }
    let cap = FuelTransientCore::F_CAP;
    for (which, e) in [("starting", sv.start), ("final", sv.end)] {
        if e.far > cap {
            return Err(DoesNotRun(format!(
                "Metering the fuel cannot reach the {which} throttle ({:.0} K): holding it steady takes {:.4} kg of fuel \
                 per kg of air, above the {cap} the model's fuel-metered solver searches. Command the temperature \
                 instead, or pick a cooler throttle.", e.tt4, e.far)));
        }
    }
    Ok(())
}

/// Run one two-shaft slam.
pub fn slam(s: &SlamSettings) -> Result<TwoSlamOutcome, DoesNotRun> {
    slam_precheck(s)?;
    let sv = TwoSlamSolver::new(s)?;
    fuel_reach_check(&sv)?;
    let points = sv.march();
    let stop = sv.stop_reason(&points);
    Ok(TwoSlamOutcome { settings: *s, start: sv.start, end: sv.end, points, stop })
}

fn num_or_null(x: f64) -> Json { if x.is_finite() { Json::Float(x) } else { Json::Null } }

/// The page's view of a two-shaft slam, FULL precision, as COLUMNS.
pub fn slam_json(o: &TwoSlamOutcome) -> Json {
    let p = &o.points;
    let col = |f: &dyn Fn(&TwoAt) -> f64| Json::List(p.iter().map(|(_, x)| Json::Float(f(x))).collect());
    let fly = &o.settings.fly;
    jobj! {
        "ok" => Json::Int(1),
        "slam" => o.settings.to_json(),
        "start" => o.start.to_json(), "end" => o.end.to_json(),
        "expected_points" => Json::Int(o.settings.expected_points() as i64),
        "stopped" => Json::Int(o.stop.is_some() as i64),
        "stop" => match &o.stop {
            None => Json::Null,
            Some(st) => jobj! { "kind" => st.kind.key(), "words" => st.kind.words(), "message" => st.failure.message.clone(),
                                "s" => num_or_null(st.failure.s), "nu_lp" => num_or_null(st.failure.nu_lp),
                                "nu_hp" => num_or_null(st.failure.nu_hp) },
        },
        "s" => Json::List(p.iter().map(|(s, _)| Json::Float(*s)).collect()),
        "Tt4" => col(&|x| x.tt4), "fuel" => col(&|x| x.fuel), "mdot_air" => col(&|x| x.mdot_air),
        "thrust" => col(&|x| x.thrust),
        "choked" => Json::List(p.iter().map(|(_, x)| Json::Int(x.choked as i64)).collect()),
        "two" => jobj! {
            "rho" => RHO, "phi_surge_fan" => fly.phi_surge_fan, "phi_surge_hp" => fly.phi_surge,
            "nu_lp" => col(&|x| x.nu_lp), "nu_hp" => col(&|x| x.nu_hp),
            "pi_lpc" => col(&|x| x.pi_lpc), "pi_hpc" => col(&|x| x.pi_hpc),
            "phi_lp" => col(&|x| x.phi_lp), "phi_hp" => col(&|x| x.phi_hp),
            "m_lp" => col(&|x| x.m_lp), "m_hp" => col(&|x| x.m_hp),
        },
    }
}
