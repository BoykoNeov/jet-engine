//! RUNG 111 (anchor D8) — *Fly it*'s THROTTLE SLAM on TWO SHAFTS, at bypass 0. NOT a rung of its own.
//!
//! The slam is the two-shaft march the *Controls* view runs — rung 40's (`TwoSpoolTransientCore::integrate`, the
//! turbine-inlet temperature commanded) and rung 43's (`FuelTransientCore::integrate_fuel`, the fuel metered, no
//! limiter) — on the SAME engine *Fly it* flies (`sandbox_two_shaft::build`): the design split onto two shafts by rung
//! 110 (`split_rung109`), the low-pressure compressor on `FlySettings::fan_map` / `phi_surge_fan`, the HP compressor on
//! `map` / `phi_surge`, and every switch that engine's core carries set the same way here
//! (`tests/sandbox_two_slam.rs` holds both endpoints to *Fly it*'s own points). The shaft-inertia ratio `ρ = τ_L/τ_H`
//! is 1 unless rung 113's switch derives it (the *Controls* view has the knob); time is in HP-spool time constants.
//!
//! The request is the one-shaft slam's (`sandbox_transient::SlamSettings`), dispatched on `two_shafts`. The reply keeps
//! the one-shaft keys that do not name a shaft (`s`, `Tt4`, `fuel`, `thrust`, `choked`, …) and carries each shaft's own
//! under `two` — never the one-shaft `nu` / `pi_c` / `phi` for one of them.
//!
//! A turbofan slams too (rung 114, `fan_transient`): the fan on the LP shaft, its reply carrying the bypass ratio beside the rest.

use crate::afterburner::{lp_exit, try_score_total_or_static, AbAt, AbMode, TwoShaftFit};
use crate::components::NozzleExit;
use crate::flown_turbofan::FlownPoint;
use crate::fuel_transient::{FuelLimiters, FuelTransientCore};
use crate::gas::{FlowState, Gas};
use crate::flown_turbofan::split_rung109;
use crate::gas::Abort;
use crate::engine::FlightCondition;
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

/// The shaft-inertia ratio of *Fly it*'s two-shaft slam (anchor D8, the user's decision) unless rung 113's switch derives it from the
/// rotors' weights ([`slam_rho`]).
pub const RHO: f64 = 1.0;

/// The ratio this slam runs at.
pub fn slam_rho(s: &SlamSettings) -> Result<f64, DoesNotRun> {
    if s.weights { crate::sandbox_seconds::derived_rho(&s.fly) } else { Ok(RHO) }
}

/// The two-shaft transient plant on *Fly it*'s own engine: the fuel-metered core (rung 43), whose `inner` is the
/// temperature-commanded one (rung 40). Built exactly as `sandbox_two_shaft::build` builds the steady engine, and with
/// the same switches on its core: the LP turbine free below choke, the standing engine, a below-idle root refused, the
/// HP vane law.
pub fn plant(s: &FlySettings) -> Result<FuelTransientCore, DoesNotRun> { plant_with(s, None) }

/// [`plant`] with the afterburner fitted (rung 102 Part C's `TwoShaftFit`: *Fly it*'s afterburner knobs and throat; never
/// lit by a march — a steady point sets how far lit itself, [`ab_point`]).
pub fn plant_with(s: &FlySettings, fit: Option<TwoShaftFit>) -> Result<FuelTransientCore, DoesNotRun> {
    if crate::sandbox_mixed_fly::mixed(s) { return crate::sandbox_mixed_fly::plain_engine(s).map(|e| e.plant(RHO)) }      // rung 117
    let d = s.capture();
    let tf = build_turbofan(d.gas.gas(), d.pi_c, d.tt4, d.p0, d.losses(), d.fan());
    let fl_d = d.flight();
    tf.try_run(&fl_d, d.mdot).map_err(|e| words(e, "The design does not run: "))?;
    let c = split_rung109(&tf, &fl_d, d.mdot).map_err(|e| words(e, "The design does not split onto two shafts: "))?;
    let engine = c.engine(&tf.engine.gas, fl_d.p0);
    let engine = match fit { Some(f) => engine.with_afterburner(f), None => engine };
    let (fan, hp) = s.charts();
    let core = crate::fan_transient::plant(engine, fl_d, d.mdot, fan, hp, RHO);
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
    /// The CORE's air, kg/s, and the bypass air per kilogram of it (0 with no fan).
    pub mdot_air: f64,
    pub alpha: f64,
    pub fuel: f64,
    pub far: f64,
    pub choked: bool,
    /// RUNG 117: how the two streams met, with one exhaust.
    pub met: Option<Met>,
}

/// The mixer at one instant: `pt16/pt5`, and the Mach numbers the core's gas and the bypass air enter at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Met { pub pressure_ratio: f64, pub m6: f64, pub m16: f64 }

impl Met {
    pub(crate) fn of(x: &crate::mixed_slam::PipeAt) -> Self { Met { pressure_ratio: x.pressure_ratio, m6: x.m6, m16: x.m16 } }
}

impl TwoAt {
    pub fn of(i: &Instant2) -> Self {
        let c = &i.close;
        TwoAt { tt4: i.tt4, nu_lp: i.nu_lp, nu_hp: i.nu_hp, pi_lpc: c.pi_lpc, pi_hpc: c.pi_hpc, phi_lp: c.phi_lp,
                phi_hp: c.phi_hp, m_lp: c.n_lp * c.phi_lp, m_hp: c.n_hp * c.phi_hp, thrust: i.sp_thrust * c.mdot_air,
                mdot_air: c.mdot_air, alpha: c.fan.map_or(0.0, |x| x.alpha), fuel: c.f * c.mdot_air, far: c.f, choked: i.branch == Branch::Choked,
                met: c.fan.as_ref().and_then(|x| x.pipe.as_ref()).map(Met::of) }
    }

    /// A steady point of *Fly it*'s, one exhaust or two; `fuel` in kg/s, `far` the burner's mixture.
    pub(crate) fn of_point(x: &FlownPoint, p0: f64, fuel: f64, met: Option<Met>) -> Self {
        TwoAt { tt4: x.tt4, nu_lp: x.n_fan_map, nu_hp: x.n_hp_map, pi_lpc: x.pi_f, pi_hpc: x.pi_hpc, phi_lp: x.phi_fan,
                phi_hp: x.phi_hp, m_lp: x.n_fan_corr * x.phi_fan, m_hp: x.n_hp_corr * x.phi_hp, thrust: x.thrust,
                mdot_air: x.mdot_core, alpha: x.alpha, fuel, far: x.station("4").far, choked: x.core_exit.p9 > p0 + 1e-6, met }
    }

    fn to_json(self) -> Json {
        let mut j = jobj! { "Tt4" => self.tt4, "thrust" => self.thrust, "fuel" => self.fuel, "far" => self.far,
                "mdot_air" => self.mdot_air, "choked" => Json::Int(self.choked as i64),
                "two" => jobj! { "nu_lp" => self.nu_lp, "nu_hp" => self.nu_hp, "pi_lpc" => self.pi_lpc,
                                 "pi_hpc" => self.pi_hpc, "phi_lp" => self.phi_lp, "phi_hp" => self.phi_hp,
                                 "m_lp" => self.m_lp, "m_hp" => self.m_hp } };
        // A key only a turbofan's reply has.
        if let (Json::Obj(kv), true) = (&mut j, self.alpha > 0.0) { kv.push(("alpha".into(), Json::Float(self.alpha))) }
        if let (Json::Obj(kv), Some(x)) = (&mut j, self.met) {
            kv.push(("mixer".into(), jobj! { "pressure_ratio" => x.pressure_ratio, "M6" => x.m6, "M16" => x.m16 }));
        }
        j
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
    /// RUNG 112: one of the cooled engine's own refusals, each a sentence (`sandbox_cooled_slam`).
    Cooling,
    /// RUNG 117: the two streams can no longer meet in the mixer.
    Mixer,
    /// RUNG 118: on a measured chart, a compressor reached its stall line.
    Stall,
    /// RUNG 118: a compressor left the part of its chart NASA tested, by another edge.
    OffChart,
    /// Any other check of the model.
    Other,
}

impl StopKind {
    pub fn key(self) -> &'static str {
        match self {
            StopKind::Lean => "lean", StopKind::Rich => "rich", StopKind::LowSpeed => "low_speed",
            StopKind::FlameOut => "flame_out", StopKind::Cooling => "cooling", StopKind::Mixer => "mixer", StopKind::Stall => "stall",
            StopKind::OffChart => "off_chart", StopKind::Other => "other",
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
            StopKind::Cooling => crate::sandbox_transient::COOLING_STOP,
            StopKind::Mixer =>
                "The fan's air and the core's gas could no longer meet in the mixer: at these shaft speeds there is no pressure at \
                 which both get in and the one nozzle passes them. Make the move slower or smaller, or give the design a fan \
                 pressure ratio nearer the one that brings both streams in at the same pressure.",
            StopKind::Stall =>
                "One of the compressors reached its stall line, as NASA measured it: the air breaks away from the blades there, and a real \
                 engine would surge. The chart has no readings beyond that line, so the run ends here. Make the move slower or smaller, or \
                 start from a throttle with more stall margin.",
            StopKind::OffChart =>
                "One of the compressors left the part of its chart that NASA tested, so there are no readings to go on with and the run ends \
                 here. Make the move slower or smaller, or pick an invented chart shape for that compressor.",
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
    /// The shaft-inertia ratio it ran at.
    pub rho: f64,
}

/// The steady ends' faster starts (both shafts, over design speed), tried only where rung 40's own refused: hot of a cool
/// design both shafts run far over design speed, and the Newton cannot start from full speed.
const HIGH_STARTS: [f64; 4] = [1.15, 1.3, 1.45, 1.6];

/// The largest flow the closures search, over the design's (corrected): rung 40's literal wall.
const FLOW_SEARCHED: f64 = 2.5;

/// Whether the shafts come back to this steady point when nudged: both eigenvalues of the speeds' rates negative. The
/// two-shaft balance has a second, far slower root (about a tenth of design speed) that they run away from; a throttle
/// move from it is not a running engine's.
fn holds(core: &FuelTransientCore, fl: &FlightCondition, i: &Instant2, tt4: f64) -> bool {
    const H: f64 = 1e-4;
    let at = |a: f64, b: f64| core.inner.try_instant(fl, a, b, tt4).map(|x| (x.phi_lp_dot / core.rho(), x.phi_hp_dot));
    let (l, h) = (i.nu_lp, i.nu_hp);
    match (at(l + H, h), at(l - H, h), at(l, h + H), at(l, h - H)) {
        (Ok(a), Ok(b), Ok(c), Ok(d)) => {
            let (j11, j21, j12, j22) = (a.0 - b.0, a.1 - b.1, c.0 - d.0, c.1 - d.1);
            j11 + j22 < 0.0 && j11 * j22 - j12 * j21 > 0.0
        }
        // A point at the edge of what can be worked out is not judged.
        _ => true,
    }
}

/// RUNG 118: the edge of a measured chart an instant is beyond, if any.
fn off(core: &FuelTransientCore, i: &Instant2) -> Option<Abort> {
    let c = &core.inner.inner;
    crate::chart_forward::off_chart(c, i.close.gas(c), &i.close)
}

/// *Fly it*'s own point, two nozzles or one.
fn flown(s: &FlySettings) -> Result<crate::flown_turbofan::FlownStall, DoesNotRun> {
    if !crate::sandbox_mixed_fly::mixed(s) { return crate::sandbox_two_shaft::fly(s).map(|x| x.1) }
    let e = crate::sandbox_mixed_fly::engine(s)?;
    e.fly(s).map(|f| e.ft().stall_of(f.point.point))
}

/// One steady end: rung 40's equilibrium — *Fly it*'s point — or its refusal in words that name the end.
///
/// RUNG 118: an engine designed on a measured chart stands on a corner of it, a reading a little above its neighbours, and the Newton does
/// not settle on a corner. *Fly it* takes the reading there as the answer, and so does this end.
fn steady_end(core: &FuelTransientCore, s: &SlamSettings, which: &str, tt4: f64) -> Result<TwoAt, DoesNotRun> {
    let f = s.at(tt4);
    let (a, b) = (f.flight(), f.design.flight());
    let designed = tt4 == f.design.tt4 && (a.t0, a.p0, a.m0) == (b.t0, b.p0, b.m0);
    if designed && crate::chart_forward::measured(&core.inner.inner) {
        return on_the_corner(&f).map_err(|DoesNotRun(m)| DoesNotRun(format!("At the {which} throttle ({tt4:.0} K): {m}")));
    }
    newton_end(core, s, which, tt4).map(|i| TwoAt::of(&i))
}

/// *Fly it*'s point as an end of a slam.
fn on_the_corner(s: &FlySettings) -> Result<TwoAt, DoesNotRun> {
    let p0 = s.flight().p0;
    let at = |x: &FlownPoint, met| TwoAt::of_point(x, p0, x.station("4").far * x.mdot_core, met);
    if !crate::sandbox_mixed_fly::mixed(s) { return crate::sandbox_two_shaft::fly(s).map(|x| at(&x.1.point, None)) }
    let f = crate::sandbox_mixed_fly::engine(s)?.fly(s)?;
    let m = &f.point;
    Ok(at(&m.point, Some(Met { pressure_ratio: m.pressure_ratio(), m6: m.detail.m_core, m16: m.detail.m_bypass })))
}

fn newton_end(core: &FuelTransientCore, s: &SlamSettings, which: &str, tt4: f64) -> Result<Instant2, DoesNotRun> {
    let fl = s.fly.flight();
    let solve = |start| core.inner.try_equilibrium(&fl, tt4, start).map(|(i, _, _)| i);
    let first = solve(None);
    let runaway = matches!(&first, Ok(i) if !holds(core, &fl, i, tt4));
    let refused = match first {
        // RUNG 118: a steady end off a measured chart is no end: *Fly it* refuses it by the same edge.
        Ok(i) if !runaway => return match off(core, &i) { Some(e) => Err(words(e, &format!("At the {which} throttle ({tt4:.0} K): "))), None => Ok(i) },
        Ok(_) => None,
        Err(e) => Some(e),
    };
    // RUNG 118: no speed above design is on a measured chart.
    let high = if crate::chart_forward::measured(&core.inner.inner) { &[][..] } else { &HIGH_STARTS[..] };
    if let Some(i) = high.iter().filter_map(|&x| solve(Some((x, x))).ok()).find(|i| holds(core, &fl, i, tt4)) {
        return Ok(i);
    }
    let lead = format!("At the {which} throttle ({tt4:.0} K): ");
    // *Fly it*'s steady solver does not search over the flow, so it can say what stopped this one.
    match (flown(&s.at(tt4)), refused) {
        (Ok(st), _) if st.point.n_fan_corr * st.point.phi_fan > FLOW_SEARCHED => Err(DoesNotRun(format!(
            "{lead}The engine runs here (see Fly it), drawing {:.2} times its design airflow (corrected for the air at its \
             inlet), but the solver that follows the shafts through a slam searches only up to {FLOW_SEARCHED} times. This throttle is far \
             hotter than the engine was designed for: pick a cooler one, or raise the design's turbine-inlet temperature.",
            st.point.n_fan_corr * st.point.phi_fan))),
        // A table miss says where a trial point was, not what the engine lacks: *Fly it*'s own reason where it has one.
        (Err(DoesNotRun(m)), Some(e)) if e.0.contains("root not bracketed") => Err(DoesNotRun(format!("{lead}{m}"))),
        (_, Some(e)) => Err(words(e, &lead)),
        (Err(DoesNotRun(m)), None) => Err(DoesNotRun(format!("{lead}{m}"))),
        (Ok(_), None) => Err(DoesNotRun(format!(
            "{lead}The slam's solver finds only a very slow steady point here, one the shafts would run away from. Pick \
             another throttle."))),
    }
}

impl TwoSlamSolver {
    /// Build the plant, solve both endpoints (rung 40's equilibrium — *Fly it*'s point), and the schedule.
    pub fn new(s: &SlamSettings) -> Result<Self, DoesNotRun> {
        let mut core = plant(&s.fly)?;
        core.inner.rho = slam_rho(s)?;
        let eq = |which: &str, tt4: f64| steady_end(&core, s, which, tt4);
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
        // RUNG 118: rung 40's march steps on over a measured chart's edge; the run ends at the last point on it.
        states.into_iter()
            .map(|(s, a, b)| (s, self.der(a, b, s).expect("a recorded point re-reads").2))
            .take_while(|(_, i)| off(&self.core, i).is_none())
            .map(|(s, i)| (s, TwoAt::of(&i)))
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
        let fails = |a: f64, b: f64, s: f64| match self.der(a, b, s) {
            Ok((_, _, i)) => off(&self.core, &i).map(|Abort(message)| Failure { message, nu_lp: a, nu_hp: b, s }),
            Err(f) => Some(f),
        };
        let failure = match points.last() {
            None => fails(self.start.nu_lp, self.start.nu_hp, 0.0),
            Some((s, p)) => match self.replay_step(p.nu_lp, p.nu_hp, *s) {
                Err(f) => Some(f),
                Ok((a, b)) => fails(a, b, s + DS),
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
    classify_mixture(sv.settings.mode, &f.message, (sv.schedule)(f.s) / last.unwrap_or(&sv.start).mdot_air,
                     sv.core.inner.inner.base.lean_wall.get())
}

/// [`classify`] on the mixture `x` the burner was asked for (read on metered fuel only) and the run's lean wall.
pub(crate) fn classify_mixture(mode: ThrottleMode, m: &str, x: f64, lean_wall: Option<f64>) -> StopKind {
    if m.starts_with(crate::mixed_slam::STOPS) || m == crate::mixed_slam::WINDMILLS {
        return StopKind::Mixer;
    }
    if m.starts_with(crate::flown_turbofan::OFF_CHART) {
        return if m.contains("past the stall line") { StopKind::Stall } else { StopKind::OffChart };
    }
    if m.starts_with("rung-112: ") {
        return StopKind::Cooling;
    }
    if m.contains("the burner would need zero or almost zero fuel") {
        return StopKind::FlameOut;
    }
    if mode != ThrottleMode::Fuel || !m.contains("fuel closure does not bracket") {
        return StopKind::Other;
    }
    let lean_wall = lean_wall.unwrap_or(FuelTransientCore::F_FLOOR);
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
pub fn fuel_reach_check(sv: &TwoSlamSolver) -> Result<(), DoesNotRun> { fuel_reach(sv.settings.mode, sv.start, sv.end) }

pub(crate) fn fuel_reach(mode: ThrottleMode, start: TwoAt, end: TwoAt) -> Result<(), DoesNotRun> {
    if mode != ThrottleMode::Fuel {
        return Ok(());
    }
    let cap = FuelTransientCore::F_CAP;
    for (which, e) in [("starting", start), ("final", end)] {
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
    Ok(TwoSlamOutcome { settings: *s, start: sv.start, end: sv.end, points, stop, rho: sv.core.rho() })
}

/// RUNG 114's requests, appended after every other: the opening engine with 6 kg of bypass air per kg of core air, slammed both
/// ways at equal shafts and at its rotors' own ratio, cut, on the reacting gas standing still, and cooled; and its rotors.
pub fn check_fan_requests() -> Vec<String> {
    use crate::sandbox::{GasModel, Settings};
    let d = SlamSettings::defaults();
    let fan = FlySettings { design: Settings { alpha: 6.0, ..d.fly.design }, ..d.fly };
    let base = SlamSettings { fly: fan, ..d };
    let short = SlamSettings { settle: 1.0, ..base };
    let ask = |s: SlamSettings| jobj! { "op" => "slam", "slam" => s.to_json() }.dump_compact();
    let mut out: Vec<String> = ThrottleMode::ALL.iter().map(|&mode| ask(SlamSettings { mode, ..base })).collect();
    out.push(ask(SlamSettings { weights: true, mode: ThrottleMode::Fuel, ..base }));
    out.push(ask(SlamSettings { from: 1500.0, to: 1200.0, mode: ThrottleMode::Fuel, ..short }));
    let still = FlySettings { gas: GasModel::Reacting, t0: 288.15, p0: 101_325.0, m0: 0.0, ..fan };
    out.push(ask(SlamSettings { fly: still, ..short }));
    out.push(ask(SlamSettings { fly: FlySettings { cooling: Some(crate::flown_cooling::Shares::ReSet), ..fan }, weights: true, ..short }));
    out.push(jobj! { "op" => "rotors", "fly" => fan.to_json() }.dump_compact());
    out
}

/// A stop's message for the page: off a measured chart, without the tag the code sorts it by.
fn untagged(m: &str) -> String {
    m.strip_prefix(crate::flown_turbofan::OFF_CHART).map_or_else(|| m.to_string(), |r| r.trim_start().replacen("the ", "The ", 1))
}

fn num_or_null(x: f64) -> Json { if x.is_finite() { Json::Float(x) } else { Json::Null } }

/// The page's view of a two-shaft slam, FULL precision, as COLUMNS.
pub fn slam_json(o: &TwoSlamOutcome) -> Json {
    let p = &o.points;
    let col = |f: &dyn Fn(&TwoAt) -> f64| Json::List(p.iter().map(|(_, x)| Json::Float(f(x))).collect());
    let fly = &o.settings.fly;
    let mut j = jobj! {
        "ok" => Json::Int(1),
        "slam" => o.settings.to_json(),
        "start" => o.start.to_json(), "end" => o.end.to_json(),
        "expected_points" => Json::Int(o.settings.expected_points() as i64),
        "stopped" => Json::Int(o.stop.is_some() as i64),
        "stop" => match &o.stop {
            None => Json::Null,
            Some(st) => jobj! { "kind" => st.kind.key(), "words" => st.kind.words(), "message" => untagged(&st.failure.message),
                                "s" => num_or_null(st.failure.s), "nu_lp" => num_or_null(st.failure.nu_lp),
                                "nu_hp" => num_or_null(st.failure.nu_hp) },
        },
        "s" => Json::List(p.iter().map(|(s, _)| Json::Float(*s)).collect()),
        "Tt4" => col(&|x| x.tt4), "fuel" => col(&|x| x.fuel), "mdot_air" => col(&|x| x.mdot_air),
        "thrust" => col(&|x| x.thrust),
        "choked" => Json::List(p.iter().map(|(_, x)| Json::Int(x.choked as i64)).collect()),
        "two" => jobj! {
            "rho" => o.rho, "phi_surge_fan" => fly.phi_surge_fan, "phi_surge_hp" => fly.phi_surge,
            "nu_lp" => col(&|x| x.nu_lp), "nu_hp" => col(&|x| x.nu_hp),
            "pi_lpc" => col(&|x| x.pi_lpc), "pi_hpc" => col(&|x| x.pi_hpc),
            "phi_lp" => col(&|x| x.phi_lp), "phi_hp" => col(&|x| x.phi_hp),
            "m_lp" => col(&|x| x.m_lp), "m_hp" => col(&|x| x.m_hp),
        },
    };
    // RUNG 118: on a measured chart the stall line is read at each instant's own speed (`n = m/φ`), in place of the typed number.
    let (fan, hp) = fly.charts();
    let charts: [(&str, _, fn(&TwoAt) -> f64); 2] = [("phi_stall_fan", fan, |x| x.m_lp / x.phi_lp), ("phi_stall_hp", hp, |x| x.m_hp / x.phi_hp)];
    for (key, map, n) in charts {
        let (Some(c), Json::Obj(kv)) = (map.measured, &mut j) else { continue };
        let Some((_, Json::Obj(two))) = kv.iter_mut().find(|(k, _)| k == "two") else { continue };
        two.push((key.into(), col(&|x| c.forward(0.0, n(x)).phi)));
    }
    if let (Json::Obj(kv), true) = (&mut j, fly.design.alpha > 0.0) { kv.push(("alpha".into(), col(&|x| x.alpha))) }
    if let (Json::Obj(kv), Some(_)) = (&mut j, o.start.met) {
        let met = |f: fn(Met) -> f64| col(&move |x: &TwoAt| f(x.met.expect("every instant of a mixed exhaust meets")));
        kv.push(("mixer".into(), jobj! { "pressure_ratio" => met(|m| m.pressure_ratio), "M6" => met(|m| m.m6), "M16" => met(|m| m.m16) }));
    }
    j
}

// =============================================================================================
// THE AFTERBURNER ON TWO SHAFTS (anchor D8): a steady point is the plant's equilibrium with the afterburner held lit
// (`w` = 1), or fitted and unlit (`w` = 0) — rung 102 Part C's own nozzle relation behind the LP turbine.
// =============================================================================================

/// How closely the rebuilt station table must reproduce the plant's own solve at a point: the station-7 state the
/// plant's thrust tail burned and its thrust. The rebuild is the matchers' own (`TwoSpoolCore::try_core_stations`), fed
/// the equilibrium's solved values; `tests/sandbox_two_slam.rs` measured the unfitted table against *Fly it*'s at
/// ≤ 1.3e-10 relative, so a correct continuation closes far inside this and a wrong station misses by percent.
pub const AB_POINT_TOL: f64 = 1e-8;

/// One steady point of the afterburner-fitted plant.
#[derive(Clone)]
pub struct AbPoint {
    /// The equilibrium, re-read once at its root.
    pub inst: Instant2,
    /// What the lit afterburner did there (`None` unlit).
    pub at: Option<AbAt>,
    /// The point as *Fly it* reads one: stations 0 2 25 3 4 45 5 (7) 9, performance, both charts' coordinates.
    pub point: FlownPoint,
    /// The throat over the dry throat (1 unlit).
    pub a8_ratio: f64,
}

/// The steady point at `tt4` with the afterburner `w` lit (0 or 1): the equilibrium, then ONE re-read at its root (the
/// afterburner's readout is the last thrust tail solved — inside the Newton that is a trial point, `sandbox_controls`'
/// `reread` rule); the station table rebuilt forward at the solved values and continued through the plant's own
/// afterburner exit (`afterburner::lp_exit`), and checked against the solve. `ab_w` is put back to 0 whatever happens.
pub fn ab_point(core: &FuelTransientCore, fly: &crate::flown_turbofan::FlownTurbofan, fl: &crate::engine::FlightCondition,
                tt4: f64, w: f64) -> Result<AbPoint, Abort> {
    let b = &core.inner.inner.base;
    b.ab_w.set(w);
    let r = (|| -> Result<AbPoint, Abort> {
        let (i, _, _) = core.inner.try_equilibrium(fl, tt4, None)?;
        b.ab_last.set(None);
        let i = core.inner.try_instant(fl, i.nu_lp, i.nu_hp, tt4)?;
        let at = b.ab_last.get();
        let c = &i.close;
        let (mut stations, v0, gas) = b.try_core_stations(fl, c.pi_lpc, c.pi_hpc, tt4, c.mdot_air, c.eta_lpc, c.eta_hpc,
                                                          i.eta_hpt, i.eta_lpt)?;
        let s5 = stations.last().expect("station 5").1;
        b.ab_last.set(None);
        let (exit, f_total) = lp_exit(b, &gas, &FlowState { mdot: c.mdot_air, ..s5 }, fl.p0)?;
        let at_rebuilt = b.ab_last.get();
        let rel = |a: f64, x: f64| ((a - x) / x).abs();
        let (exit, a8_ratio) = match (at, at_rebuilt) {
            (None, None) => {
                // Unlit: the shipped nozzle on station 5, its flow booked with the fuel (the table's convention).
                (NozzleExit { state: FlowState { mdot: exit.state.mdot * (1.0 + exit.state.far), ..exit.state }, ..exit },
                 1.0)
            }
            (Some(a), Some(r7)) => {
                let s7 = r7.s7;
                let gap = [rel(s7.tt, a.s7.tt), rel(s7.pt, a.s7.pt), rel(s7.mdot, a.s7.mdot), rel(s7.far, a.s7.far)]
                    .into_iter().fold(0.0, f64::max);
                if !(gap <= AB_POINT_TOL) {
                    return Err(Abort(format!("rung-111 afterburner point: the rebuilt station 7 misses the solve's by \
                                              {gap:.2e}")));
                }
                // Conservation (contract #4, rung 102's own): the throat passes the air plus both fuels.
                let m7 = c.mdot_air * (1.0 + s7.far);
                let flux = exit.p9 / (gas.r_t_at(s7.far) * exit.t9) * exit.v9;
                let a8 = r7.s * core.inner.inner.base.afterburner.expect("fitted").a8_dry;
                let gap = (m7 - a8 * flux).abs() / m7;
                if !(gap <= crate::sandbox::FLY_THROAT_TOL) || !(rel(s7.mdot, m7) <= 1e-12) {
                    return Err(Abort(format!("rung-102 throat continuity: the throat passes {:.6} kg/s of {m7:.6} \
                                              (relative gap {gap:.2e})", a8 * flux)));
                }
                stations.push(("7", s7));
                (exit, r7.s)
            }
            _ => unreachable!("the solve and the rebuild light the afterburner alike"),
        };
        stations.push(("9", exit.state));
        let performance = try_score_total_or_static(&gas, &stations, f_total, v0, exit.t9, exit.v9, exit.p9, fl.p0,
                                                    gas.hpr())?;
        let thrust = c.mdot_air * performance.specific_thrust;
        let solved = i.sp_thrust * c.mdot_air;
        // Relative, or a micronewton absolute just above idle (where the thrust itself is near zero).
        if !(rel(thrust, solved) <= AB_POINT_TOL || (thrust - solved).abs() <= 1e-6) {
            return Err(Abort(format!("rung-111 afterburner point: the rebuilt thrust {thrust:.6} N misses the solve's \
                                      {solved:.6} N")));
        }
        let at_st = |l: &str| stations.iter().find(|(x, _)| *x == l).map(|(_, s)| s.tt).expect("station");
        let (n_fan, n_hp) = fly.d8_speeds(at_st("2"), at_st("25"), c.pi_lpc, c.pi_hpc);
        let point = FlownPoint {
            tt4, m0: fl.m0, alpha: 0.0, pi_f: c.pi_lpc, pi_hpc: c.pi_hpc, stations, fan: None, performance, thrust,
            mdot_core: c.mdot_air, v0, core_thrust: performance.specific_thrust, core_exit: exit, n_fan, n_hp,
            n_fan_map: i.nu_lp, n_hp_map: i.nu_hp, n_fan_corr: c.n_lp, phi_fan: c.phi_lp, n_hp_corr: c.n_hp,
            phi_hp: c.phi_hp,
        };
        Ok(AbPoint { inst: i, at, point, a8_ratio })
    })();
    b.ab_w.set(0.0);
    b.ab_last.set(None);
    r
}

/// The afterburner fitted to the plant, from *Fly it*'s knobs.
pub fn fit_of(s: &FlySettings) -> TwoShaftFit {
    TwoShaftFit { ab: s.afterburner(), throat: s.throat(), light_at: None }
}

/// *Fly it* with the afterburner on two shafts: the point (lit, or fitted and unlit), and the dry one beside it (fitted,
/// unlit, the throat at its dry size — the one-shaft reply's `dry`).
pub fn fly_ab(s: &FlySettings) -> Result<(crate::sandbox_two_shaft::TwoShaftFly, AbPoint, AbPoint), DoesNotRun> {
    crate::sandbox::fly_precheck(s)?;
    let t = crate::sandbox_two_shaft::build(s)?;
    let core = plant_with(s, Some(fit_of(s)))?;
    let fl = s.flight();
    let dry = ab_point(&core, &t.ft, &fl, s.tt4, 0.0).map_err(|e| words(e, ""))?;
    let point = match s.ab {
        Some(AbMode::Lit) => ab_point(&core, &t.ft, &fl, s.tt4, 1.0).map_err(|e| words(e, ""))?,
        _ => dry.clone(),
    };
    if !(point.point.thrust > 0.0) {
        return Err(DoesNotRun(format!(
            "At this throttle and flight the engine makes more drag than thrust (net {:.0} N): this is below idle. \
             Raise the throttle.", point.point.thrust)));
    }
    Ok((t, point, dry))
}

/// The gas the readouts use for a point's T–s chart (`sandbox_two_shaft::fly_json`'s rule: a fresh one, with the
/// station-4 mixture frozen on the equilibrium gas).
pub fn ts_gas(s: &FlySettings, p: &FlownPoint) -> Result<Gas, DoesNotRun> {
    let gas = s.gas.gas();
    if gas.is_equilibrium() {
        let s4 = p.station("4");
        gas.try_freeze_equilibrium(s4.far, s4.tt, s4.pt).map_err(|e| words(e, ""))?;
    }
    Ok(gas)
}

/// The page's view of *Fly it* with the afterburner on two shafts: the two-shaft reply at the point
/// (`sandbox_two_shaft::point_json` — stations 7 and 9 behind the afterburner), the afterburner's T–s leg, and the
/// one-shaft reply's `afterburner` block, its `dry` beside it carrying each shaft's own under `two`.
pub fn fly_ab_json(s: &FlySettings) -> Result<Json, DoesNotRun> {
    let (t, p, dry) = fly_ab(s)?;
    let st = t.ft.stall_of(p.point.clone());
    let dst = t.ft.stall_of(dry.point.clone());
    let mut j = crate::sandbox_two_shaft::point_json(s, &t, &st)?;
    let gas = ts_gas(s, &st.point)?;
    let di = &dry.inst;
    push_ab(s, &mut j, &gas, &gas, &AbReply {
        st: &st, dry: &dst, f_main: p.inst.close.f, detail: p.at.map(|a| a.detail), a8_ratio: p.a8_ratio,
        dry_tsfc: di.close.f / di.sp_thrust, dry_fuel: di.close.f * di.close.mdot_air,
    })?;
    Ok(j)
}

/// What the `afterburner` block of a two-shaft reply is read from: the point and the dry engine beside it.
pub(crate) struct AbReply<'a> {
    pub st: &'a crate::flown_turbofan::FlownStall,
    pub dry: &'a crate::flown_turbofan::FlownStall,
    pub f_main: f64,
    /// `None` unlit.
    pub detail: Option<crate::afterburner::AbDetail>,
    pub a8_ratio: f64,
    pub dry_tsfc: f64,
    pub dry_fuel: f64,
}

/// The afterburner's T–s leg and its block, on a two-shaft reply (rung 112's cooled engine writes them too, and rung 116's mixed
/// one, whose `jet` is the mixed gas; elsewhere it is `gas`).
pub(crate) fn push_ab(s: &FlySettings, j: &mut Json, gas: &Gas, jet: &Gas, p: &AbReply) -> Result<(), DoesNotRun> {
    let (st, dst, lit, fl) = (p.st, p.dry, s.ab == Some(AbMode::Lit), s.flight());
    let e = &st.point.core_exit;
    let result = crate::engine::EngineResult { stations: st.point.stations.clone(), performance: st.point.performance,
                                               v0: st.point.v0, v9: e.v9, m9: e.m9, t9: e.t9, p9: e.p9 };
    let ts = crate::sandbox::ts_points_on(gas, jet, &result, &fl);
    let curve = if lit { crate::sandbox::ts_afterburner_leg(jet, &result, &ts) } else { Vec::new() };
    let fin = |x: f64, what: &str| crate::sandbox::finite(x, what);
    let mut leg = Vec::new();
    for &(sv, tt) in &curve {
        leg.push(Json::List(vec![Json::Float(fin(sv, "entropy")?), Json::Float(fin(tt, "temperature")?)]));
    }
    let sm = |m: crate::flown_turbofan::StallMargin| match m {
        crate::flown_turbofan::StallMargin::Margin(x) => Json::Float(x),
        _ => Json::Null,
    };
    let d = &dst.point;
    let (f_ab, pi_ab, pi_heat, m6, m7, passes) = match p.detail {
        Some(a) => (a.f7 - a.f5, a.pi_ab, a.pi_r, Json::Float(a.m6), Json::Float(a.m7), a.passes),
        None => (0.0, s.afterburner().pi_fh, 1.0, Json::Null, Json::Null, 0),
    };
    let block = jobj! {
        "mode" => if lit { "lit" } else { "unlit" }, "match" => Json::Int(s.a8_match as i64),
        "f_main" => p.f_main, "f_ab" => f_ab, "pi_ab" => pi_ab, "pi_heat" => pi_heat, "M6" => m6, "M7" => m7,
        "passes" => Json::Int(passes as i64), "a8_ratio" => fin(p.a8_ratio, "nozzle area ratio")?,
        "dry" => jobj! {
            "thrust" => fin(d.thrust, "thrust")?, "tsfc" => fin(p.dry_tsfc, "TSFC")?,
            "fuel_flow" => p.dry_fuel, "pi_c" => d.pi_f * d.pi_hpc, "mdot" => d.mdot_core,
            "two" => jobj! { "nu_fan" => d.n_fan_map, "nu_hp" => d.n_hp_map, "sm_fan" => sm(dst.fan), "sm_hp" => sm(dst.hp) },
        },
    };
    if let Json::Obj(kv) = j {
        kv.push(("ts_afterburner".into(), Json::List(leg)));
        kv.push(("afterburner".into(), block));
    }
    Ok(())
}
