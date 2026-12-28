//! RUNG 112, part 7 on the page — the *Controls* view with the turbine's cooling air charged (anchor § 3.6, § 16). The rig's
//! own gates are `tests/rung112_rig.rs`.

use std::io::Write;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use turbojet::burner_hold::Hold;
use turbojet::flown_cooling::Shares;
use turbojet::mach_axis::SpeedCorr;
use turbojet::visuals::Json;
use turbojet::sandbox::call;
use turbojet::sandbox_controls::{
    build, check_cooled_requests, controls, controls_json, controls_precheck, BleedMode, ControlsSettings, CustomerMode, FloorRef,
    GeneratorBy, GeneratorMode, LeverChoice, SpeedLaw, ThrustBy, CONTROL_SHAPES,
};
use turbojet::two_spool::Spool;
use turbojet::two_spool_transient::counters;

/// One test of this program at a time. One of them is a stopwatch: the re-set march allocates far more than the held one, and on
/// Windows, beside the others on the same heap, it read 18.8-20.8 times the held one's time (GitHub, 2026-12-28) against 5 alone on Linux.
static TURN: Mutex<()> = Mutex::new(());
fn turn() -> MutexGuard<'static, ()> { TURN.lock().unwrap_or_else(PoisonError::into_inner) }

fn on(shares: Shares) -> ControlsSettings { ControlsSettings { cooling: Some(shares), ..ControlsSettings::defaults() } }
fn col(j: &Json, k: &str) -> Vec<f64> {
    match j.get(k) {
        Some(Json::List(v)) => v.iter().map(|x| if let Json::Float(x) = x { *x } else { f64::NAN }).collect(),
        o => panic!("no column {k}: {o:?}"),
    }
}
fn text(j: &Json, k: &str) -> String { match j.get(k) { Some(Json::Str(s)) => s.clone(), o => panic!("no text {k}: {o:?}") } }
fn reply(s: &ControlsSettings) -> Json {
    let (sv, o) = controls(s).unwrap_or_else(|e| panic!("{}", e.0));
    controls_json(&sv, &o)
}
fn total(j: &Json) -> Vec<f64> {
    let c = j.get("cooling").expect("charged");
    col(c, "vane").iter().zip(col(c, "blade")).map(|(a, b)| a + b).collect()
}

/// D15/D20 through the opening slam, on the four maps: re-set, the metal never passes its limit and the air peaks with the
/// gas; held, the air never moves and the metal passes its limit in the overshoot. P9 is scored in the anchor (§ 16).
#[test]
fn the_opening_slam_holds_the_metal_or_the_air() {
    let _turn = turn();
    for shape in 0..CONTROL_SHAPES.len() {
        let j = reply(&ControlsSettings { shape, ..on(Shares::ReSet) });
        assert_eq!(j.get("stopped"), Some(&Json::Int(0)), "{}", CONTROL_SHAPES[shape]);
        let (mv, mb, lim) = (col(&j, "metal_vane"), col(&j, "metal_blade"), j.get("metal_limit").unwrap());
        let l = |k: &str| match lim.get(k) { Some(Json::Float(x)) => *x, _ => panic!() };
        let over = mv.iter().map(|x| x - l("vane")).chain(mb.iter().map(|x| x - l("blade"))).fold(f64::MIN, f64::max);
        assert!(over.abs() < 1e-6, "the metal sits at its limit: {over}");
        let t = total(&j);
        let peak = t.iter().cloned().fold(0.0, f64::max);
        println!("P9 {}: peak total share {:.3} %, start {:.3}, end {:.3}", CONTROL_SHAPES[shape], 100.0 * peak, 100.0 * t[0],
                 100.0 * t[t.len() - 1]);
        assert!(peak > 1.2 * t[t.len() - 1] && peak < 0.25);

        let j = reply(&ControlsSettings { shape, ..on(Shares::Fixed) });
        let t = total(&j);
        assert!(t.iter().all(|x| x.to_bits() == t[0].to_bits()), "held air does not move");
        assert!(col(&j, "metal_vane").iter().any(|x| *x > l("vane") + 1.0), "held air lets the slam overheat the metal");
    }
}

/// P11(a): the re-set slam against the held one, native. The frozen bar (8×) is scored in the anchor; the gate is looser.
#[test]
fn the_re_set_slam_costs_a_few_times_the_held_one() {
    let _turn = turn();
    for shape in 0..CONTROL_SHAPES.len() {
        let time = |s: Shares| {
            let sv = build(&ControlsSettings { shape, ..on(s) }).unwrap();
            (0..5).map(|_| { let t = Instant::now(); sv.march_marked(); t.elapsed().as_secs_f64() }).fold(f64::MAX, f64::min)
        };
        let (r, f) = (time(Shares::ReSet), time(Shares::Fixed));
        // Straight to the log, so a passing run shows its number too.
        let _ = writeln!(std::io::stderr(), "P11a {}: re-set {:.1} ms, held {:.1} ms, x{:.2}", CONTROL_SHAPES[shape], 1e3 * r, 1e3 * f, r / f);
        assert!(r < 20.0 * f);
    }
}

/// Every limiter, lever, load, governor and table the view has, beside the charged air: each runs or is refused in words —
/// never the model's own panic — and no charged run is stopped for a cause this view cannot name.
#[test]
fn every_switch_of_the_view_runs_beside_the_charged_air() {
    let _turn = turn();
    let d = on(Shares::ReSet);
    let valve = ControlsSettings { lever: LeverChoice::Bleed, bleed_mode: BleedMode::Valve, ..d };
    let gov = ControlsSettings { govern: true, hold: Hold::Thrust, ..d };
    let cells = [
        ControlsSettings { redline_on: true, ..d },
        ControlsSettings { redline_on: true, gov_lag_on: true, ..d },
        ControlsSettings { redline_on: true, gov_lag_on: true, gov_lag_two: true, ..d },
        ControlsSettings { accel_on: true, ..d },
        ControlsSettings { floor_on: true, ..d },
        ControlsSettings { floor_on: true, floor_ref: FloorRef::Incidence, lever: LeverChoice::Stator, ..d },
        ControlsSettings { floor_on: true, release_on: true, ..d },
        ControlsSettings { lever: LeverChoice::Stator, stator_spool: Spool::Hp, ..d },
        ControlsSettings { lever: LeverChoice::Bleed, ..d },
        ControlsSettings { lever: LeverChoice::Both, ..d },
        valve,
        ControlsSettings { valve_lag_on: true, valve_close_own: true, ..valve },
        ControlsSettings { customer: CustomerMode::Share, ..d },
        ControlsSettings { customer: CustomerMode::Amount, ..d },
        ControlsSettings { generator: GeneratorMode::Hp, ..d },
        ControlsSettings { generator: GeneratorMode::Lp, generator_by: GeneratorBy::Share, ..d },
        ControlsSettings { generator: GeneratorMode::Hp, hold: Hold::Thrust, ..d },
        gov,
        ControlsSettings { hold: Hold::HpSpeed, ..gov },
        ControlsSettings { hold: Hold::HpSpeed, speed_law: SpeedLaw::Prop, m0: 0.6, ..gov },
        ControlsSettings { thrust_by: ThrustBy::Epr, m0: 0.6, ..gov },
        ControlsSettings { thrust_by: ThrustBy::N1, generator: GeneratorMode::Lp, m0: 1.2, ..gov },
        ControlsSettings { thrust_by: ThrustBy::Epr, speed_corr: SpeedCorr::Formula, m0: 1.2, ..gov },
        ControlsSettings { airflow: turbojet::airflow_source::AirflowFrom::Exhaust, exhaust_lag: true, thrust_by: ThrustBy::Epr,
                           speed_corr: SpeedCorr::Formula, m0: 1.2, ..gov },
        ControlsSettings { hp_vane: turbojet::hp_vane::HpVane::Rows { reaction: 0.5 }, ..d },
        ControlsSettings { turbine: turbojet::turbine_law::TurbineLaw::Pin, ..d },
        ControlsSettings { ab: Some(turbojet::afterburner::AbMode::Lit), ..d },
        ControlsSettings { from: 1400.0, to: 900.0, ..d },
    ];
    for (k, s) in cells.iter().enumerate() {
        for cooling in [Some(Shares::ReSet), Some(Shares::Fixed)] {
            let s = ControlsSettings { cooling, ..*s };
            let bare = ControlsSettings { cooling: None, ..s };
            match (controls(&s), controls(&bare)) {
                (Ok((sv, o)), bare) => {
                    let j = controls_json(&sv, &o);
                    let stopped = j.get("stopped") == Some(&Json::Int(1));
                    let bare_stops = bare.is_ok_and(|(_, o)| o.stop.is_some());
                    if stopped {
                        println!("cell {k} {cooling:?} stops (uncooled stops: {bare_stops}): {:?}", j.get("stop"));
                    }
                    assert!(!stopped || bare_stops, "cell {k} {cooling:?} stops, and the uncooled run does not");
                    assert!(o.points.iter().zip(col(&j, "thrust")).all(|(_, t)| t.is_finite()), "cell {k}: a point did not re-read");
                    let over = col(&j, "metal_vane").iter().map(|x| x - sv.settings.metal_limit().unwrap().vane).fold(f64::MIN, f64::max);
                    assert!(cooling == Some(Shares::Fixed) || over < 1e-6, "cell {k}: the vane is {over} K over");
                }
                (Err(e), bare) => panic!("cell {k} {cooling:?} is refused: {} (uncooled: {})", e.0, bare.is_ok()),
            }
        }
    }
}

/// D41 and Traps 1–2: your own shares are ignored, even absurd ones; the cap at the metal's limit is refused with the air
/// re-set before the model is asked anything (counted), and works with it held; a default reply carries none of the keys.
#[test]
fn the_metal_knobs_mean_what_the_anchor_says() {
    let _turn = turn();
    let d = on(Shares::ReSet);
    let (a, b) = (reply(&d), reply(&ControlsSettings { cool_vane: 0.9, cool_blade: 0.1, ..d }));
    assert_eq!(col(&a, "thrust"), col(&b, "thrust"));
    let cap = ControlsSettings { govern: true, hold: Hold::Thrust, hold_cap: true, to: 1700.0, ..d };
    counters::take();
    assert!(controls(&cap).err().unwrap().0.contains("Hold the cooling air fixed"));
    assert_eq!(counters::take().eq_calls, 0, "refused before the model is asked");
    let j = reply(&ControlsSettings { cooling: Some(Shares::Fixed), ..cap });
    let end = j.get("end").unwrap();
    assert_eq!(end.get("hold_capped"), Some(&Json::Int(1)), "above the design's 1500 K the held air lets the metal cap the end");
    let plain = ControlsSettings::defaults().to_json();
    assert!(["cooling", "cool_loading", "cool_pre_swirl"].iter().all(|k| plain.get(k).is_none()));
    let s = ControlsSettings { cool_loading: 1.5, cool_pre_swirl: 0.25, ..on(Shares::Fixed) };
    assert_eq!(ControlsSettings::from_json(&s.to_json()).unwrap(), s);
    for bad in [ControlsSettings { cool_loading: f64::NAN, ..d }, ControlsSettings { cool_loading: 0.5, ..d },
                ControlsSettings { cool_pre_swirl: 1.1, ..d }, ControlsSettings { metal_year: 1500.0, ..d }] {
        assert!(controls_precheck(&bad).is_err());
    }
}

/// The page's own list: every request answers in words or numbers, and says which it should.
#[test]
fn the_check_requests_run_stop_and_refuse_as_written() {
    let _turn = turn();
    let r: Vec<Json> = check_cooled_requests().iter().map(|q| Json::parse(&call(q))).collect();
    let ok: Vec<bool> = r.iter().map(|j| j.get("ok") == Some(&Json::Int(1))).collect();
    for (k, j) in r.iter().enumerate() {
        println!("{k}: {}", if ok[k] { format!("stop {:?}", j.get("stop").and_then(|s| s.get("kind"))) } else { text(j, "reason") });
    }
    assert_eq!(ok, [vec![true; 11], vec![false; 3]].concat());
    assert_eq!(text(r[10].get("stop").unwrap(), "kind"), "cooling");
    assert!(text(&r[13], "reason").contains("more than a quarter of the compressor's air"));
}
