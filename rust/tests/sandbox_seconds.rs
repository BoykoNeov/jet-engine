//! RUNG 113, part 2: the rotors weighed for the page (`sandbox_seconds`), and D3's switch on *Fly it*'s two-shaft slam.
//! Anchor: `docs/plans/rung113-anchor-real-seconds.md` § 11; its predictions W1–W4 were frozen before any slam ran at a derived `ρ`.

use turbojet::flown_cooling::Shares;
use turbojet::sandbox::{call, FlySettings, GasModel, Settings};
use turbojet::sandbox_cooled_fly::{solver, two_solver};
use turbojet::sandbox_seconds::{derived_rho, design_rotors, fly_rotors, Weighed};
use turbojet::sandbox_transient::{SlamSettings, SlamSolver, ThrottleMode};
use turbojet::sandbox_two_slam::plant;
use turbojet::visuals::Json;

const GASES: [GasModel; 4] = [GasModel::Perfect, GasModel::ThermallyPerfect, GasModel::Reacting, GasModel::ForkB];

fn ask(op: &str, key: &str, j: Json) -> Json { Json::parse(&call(&Json::Obj(vec![("op".into(), op.into()), (key.into(), j)]).dump_compact())) }
fn at<'a>(j: &'a Json, path: &str) -> &'a Json { path.split('.').fold(j, |j, k| j.get(k).unwrap_or_else(|| panic!("no {path}"))) }
fn num(j: &Json, path: &str) -> f64 { match at(j, path) { Json::Float(x) => *x, Json::Int(n) => *n as f64, o => panic!("{path}: {o:?}") } }
fn text(j: &Json, path: &str) -> String { match at(j, path) { Json::Str(s) => s.clone(), o => panic!("{path}: {o:?}") } }
fn col(j: &Json, path: &str) -> Vec<f64> {
    let Json::List(v) = at(j, path) else { panic!("{path}") };
    v.iter().map(|x| match x { Json::Float(x) => *x, Json::Int(n) => *n as f64, o => panic!("{o:?}") }).collect()
}
fn slam(s: &SlamSettings) -> Json { ask("slam", "slam", s.to_json()) }

/// Seconds are `I·ω²` over the number the MARCH divides by: the weighed rotors' own is that plant's, on every slam gas,
/// cooled and not, one shaft and two.
#[test]
fn the_seconds_divide_by_the_marching_plants_own_power() {
    let same = |a: f64, b: f64, what: &str| assert!((a / b - 1.0).abs() < 1e-9, "{what}: weighed {a} W, marched {b} W");
    for gas in GASES {
        for cooling in [None, Some(Shares::ReSet), Some(Shares::Fixed)] {
            let tag = format!("{gas:?} {cooling:?}");
            let two = FlySettings { gas, cooling, ..FlySettings::defaults() };
            let Weighed::Two { lp, hp } = fly_rotors(&two).unwrap_or_else(|e| panic!("{tag}: {}", e.0)) else { panic!("two shafts") };
            let p = match cooling { None => plant(&two).ok().unwrap(), Some(_) => two_solver(&two).ok().unwrap().plant.unwrap() };
            same(lp.p_ref, p.inner.p_ref_lp, &tag);
            same(hp.p_ref, p.inner.p_ref_hp, &tag);
            let one = FlySettings { gas, cooling, ..FlySettings::one_shaft() };
            let Weighed::One(r) = fly_rotors(&one).unwrap_or_else(|e| panic!("{tag}: {}", e.0)) else { panic!("one shaft") };
            let p = match cooling {
                None => SlamSolver::new(&SlamSettings { fly: one, ..SlamSettings::defaults() }).ok().unwrap().st.p_ref,
                Some(_) => solver(&one).ok().unwrap().st.p_ref,
            };
            same(r.p_ref, p, &tag);
        }
    }
}

/// The switch off is the slam before this rung (its bytes: no key, `rho` 1); on, the ratio is the rotors' own; and at a derived
/// ratio of 1 the two are one run.
#[test]
fn the_switch_moves_only_the_ratio() {
    for cooling in [None, Some(Shares::ReSet)] {
        let off = SlamSettings { fly: FlySettings { cooling, ..FlySettings::defaults() }, settle: 0.5, ..SlamSettings::defaults() };
        let on = SlamSettings { weights: true, ..off };
        assert!(off.to_json().get("weights").is_none() && text(&on.to_json(), "weights") == "rotors");
        assert_eq!(SlamSettings::from_json(&on.to_json()).unwrap(), on);
        let (a, b) = (slam(&off), slam(&on));
        assert_eq!(num(&a, "two.rho"), 1.0);
        let rho = derived_rho(&on.fly).ok().unwrap();
        assert_eq!(num(&b, "two.rho"), rho);
        assert_eq!(rho, num(&ask("rotors", "fly", on.fly.to_json()), "rho"));
        // The steady ends do not see a weight.
        assert_eq!(at(&a, "start").dump_compact(), at(&b, "start").dump_compact());
        assert_eq!(at(&a, "end").dump_compact(), at(&b, "end").dump_compact());
        assert_ne!(at(&a, "two.nu_lp").dump_compact(), at(&b, "two.nu_lp").dump_compact());
    }
    // One shaft has no ratio: the switch changes nothing but its own echo.
    let one = SlamSettings { fly: FlySettings::one_shaft(), settle: 0.5, ..SlamSettings::defaults() };
    let (a, b) = (slam(&one), slam(&SlamSettings { weights: true, ..one }));
    assert_eq!(at(&a, "nu").dump_compact(), at(&b, "nu").dump_compact());
}

/// The derived ratio set to 1 by hand on the switch's own path is today's run, bit for bit.
#[test]
fn a_ratio_of_one_is_todays_run() {
    use turbojet::sandbox_two_slam::{TwoSlamSolver, RHO};
    for mode in ThrottleMode::ALL {
        let off = SlamSettings { settle: 0.5, mode, ..SlamSettings::defaults() };
        let mut sv = TwoSlamSolver::new(&SlamSettings { weights: true, ..off }).ok().unwrap();
        assert!(sv.core.rho() > 1.2);
        sv.core.inner.rho = RHO;
        assert_eq!(sv.march(), TwoSlamSolver::new(&off).ok().unwrap().march(), "{mode:?}");
    }
}

#[test]
fn what_cannot_be_weighed_says_so_and_never_runs_at_equal_weights() {
    let d = FlySettings::defaults();
    // A fan: no slam either, but the reason is this request's own.
    let fan = FlySettings { design: Settings { alpha: 6.0, ..d.design }, ..d };
    let r = ask("rotors", "fly", fan.to_json());
    assert!(num(&r, "ok") == 0.0 && text(&r, "reason").contains("fan is not weighed"), "{}", r.dump_compact());
    // A knob out of range refuses the weighing, and the slam that asked for it; the slam that did not runs.
    let bad = FlySettings { design: Settings { rotor_hub_tip: 0.99, ..d.design }, ..d };
    let s = SlamSettings { fly: bad, settle: 0.5, ..SlamSettings::defaults() };
    let on = slam(&SlamSettings { weights: true, ..s });
    assert!(num(&on, "ok") == 0.0 && text(&on, "reason").contains("hub-to-tip ratio must be between"), "{}", on.dump_compact());
    assert_eq!(num(&slam(&s), "ok"), 1.0);
    // The Design view's uncooled turbine has no stages.
    let r = ask("rotors", "settings", Settings::defaults().to_json());
    assert!(text(&r, "reason").contains("no stages to weigh"), "{}", r.dump_compact());
    for r in [ask("rotors", "fly", fan.to_json()), on, r] { assert!(!text(&r, "reason").contains("rung-1"), "{}", r.dump_compact()) }
}

/// Lit or not, a design's rotors are the same: the afterburner is behind them.
#[test]
fn the_afterburner_has_no_say_in_the_rotors() {
    for pi_f in [1.0, 1.6] {
        let s = Settings { cooling: true, pi_f, ..Settings::defaults() };
        let show = |s: &Settings| turbojet::sandbox_seconds::json(&design_rotors(s).ok().unwrap()).ok().unwrap().dump_compact();
        assert_eq!(show(&s), show(&Settings { afterburner: true, ..s }));
    }
}

/// The three knobs do what they say, and the reply writes them only off their defaults.
#[test]
fn the_knobs_reach_the_rotors() {
    let s = Settings { cooling: true, ..Settings::defaults() };
    let d = s.to_json();
    assert!(["rotor_exit_mach", "rotor_hub_tip", "rotor_safety"].iter().all(|k| d.get(k).is_none()));
    let read = |s: &Settings| ask("rotors", "settings", s.to_json());
    let hp = |j: &Json| -> Json { let Json::List(v) = at(j, "shafts") else { panic!() }; v[1].clone() };
    let base = hp(&read(&s));
    let safe = hp(&read(&Settings { rotor_safety: 2.0, ..s }));
    assert!(num(&safe, "inertia") > num(&base, "inertia") && num(&safe, "rpm") == num(&base, "rpm"));
    let far = hp(&read(&Settings { rotor_hub_tip: 0.85, ..s }));
    assert!(num(&far, "turbine_speed") > num(&base, "turbine_speed"));
    // A faster exit passes the gas through shorter blades: less stress, longer life.
    let fast = hp(&read(&Settings { rotor_exit_mach: 0.6, ..s }));
    let stress = |j: &Json| { let Json::List(v) = at(j, "turbine") else { panic!() }; num(&v[0], "stress") };
    assert!(stress(&fast) < stress(&base));
    let off = Settings { rotor_safety: 2.0, rotor_exit_mach: 0.6, rotor_hub_tip: 0.85, ..s };
    assert_eq!(Settings::from_json(&off.to_json()).unwrap(), off);
    // Nothing else reads them.
    let run = |s: &Settings| at(&ask("run", "settings", s.to_json()), "stations").dump_compact();
    assert_eq!(run(&s), run(&off));
}

/// § 11.2's predictions on the page's opening slam (`-- --nocapture` prints every number).
#[test]
fn w1_to_w4_the_opening_slam_with_the_rotors_own_weights() {
    let fly = FlySettings { cooling: Some(Shares::ReSet), ..FlySettings::defaults() };
    let w = fly_rotors(&fly).ok().unwrap();
    println!("W1 rho {:.4}, one unit of time {:.4} s", w.rho().unwrap(), w.clock());
    assert!((1.70..=1.80).contains(&w.rho().unwrap()));
    for mode in ThrottleMode::ALL {
        let s = SlamSettings { fly, mode, ..SlamSettings::defaults() };
        let (a, b) = (slam(&s), slam(&SlamSettings { weights: true, ..s }));
        assert_eq!((num(&a, "stopped"), num(&b, "stopped")), (0.0, 0.0));
        let low = |j: &Json, k: &str| col(j, k).into_iter().fold(f64::INFINITY, f64::min);
        let top = |j: &Json| col(j, "Tt4").into_iter().fold(0.0, f64::max);
        let t90 = |j: &Json, k: &str| {
            let (lo, hi) = (num(j, &format!("start.two.{k}")), num(j, &format!("end.two.{k}")));
            let i = col(j, &format!("two.{k}")).iter().position(|v| (v - lo) / (hi - lo) >= 0.9).expect("gets there");
            col(j, "s")[i]
        };
        println!("{mode:?}: lowest phi LP {:.4} -> {:.4}, HP {:.4} -> {:.4}; peak Tt4 {:.1} -> {:.1} K; 90 % LP {:.2} -> {:.2}, HP {:.2} -> {:.2} tau",
                 low(&a, "two.phi_lp"), low(&b, "two.phi_lp"), low(&a, "two.phi_hp"), low(&b, "two.phi_hp"), top(&a), top(&b),
                 t90(&a, "nu_lp"), t90(&b, "nu_lp"), t90(&a, "nu_hp"), t90(&b, "nu_hp"));
        // W2, under 1 %: a hit, four of four. W3, 5 to 50 K hotter on metered fuel: a hit. W4: the LP half (1.2 to 1.75) hits, the HP
        // half (longer) MISSES in both modes: the HP shaft is there sooner.
        for k in ["two.phi_lp", "two.phi_hp"] { assert!((low(&b, k) / low(&a, k) - 1.0).abs() < 0.01, "W2 {k}") }
        let hotter = top(&b) - top(&a);
        if mode == ThrottleMode::Fuel { assert!((13.0..17.0).contains(&hotter), "W3: recorded 15.1 K, got {hotter}") }
        let slower = |k: &str| t90(&b, k) / t90(&a, k);
        assert!((1.2..=1.75).contains(&slower("nu_lp")), "W4 LP {}", slower("nu_lp"));
        assert!((0.9..1.0).contains(&slower("nu_hp")), "W4 HP, a miss: {}", slower("nu_hp"));
    }
}
