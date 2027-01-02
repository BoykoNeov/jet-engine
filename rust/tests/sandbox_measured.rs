//! RUNG 118 on *Fly it*'s settings: NASA's charts as a further choice on two shafts, drawn, flown and refused in words.
use turbojet::afterburner::AbMode;
use turbojet::flown_cooling::Shares;
use turbojet::sandbox::{call, FlySettings, GasModel, MapShape, Settings};
use turbojet::sandbox_transient::{SlamSettings, ThrottleMode};
use turbojet::visuals::Json;

fn nasa(d: Settings) -> FlySettings { FlySettings { fan_map: MapShape::Nasa, map: MapShape::Nasa, ..FlySettings::at_design(d) } }
fn ask(op: &str, key: &str, j: Json) -> Json { Json::parse(&call(&format!(r#"{{"op":"{op}","{key}":{}}}"#, j.dump_compact()))) }
fn num(j: &Json, path: &[&str]) -> f64 {
    let mut x = j;
    for k in path { x = x.get(k).unwrap_or_else(|| panic!("no {k} in {}", j.dump_compact())) }
    match x { Json::Float(v) => *v, Json::Int(v) => *v as f64, o => panic!("{path:?}: {o:?}") }
}
fn fan() -> Settings { Settings { alpha: 2.0, pi_f: 1.6, ..Settings::defaults() } }
fn mixed() -> Settings { Settings { alpha: 2.0, pi_f: 2.25, mixed: true, ..Settings::defaults() } }

#[test]
fn every_steady_engine_flies_on_them() {
    for gas in [GasModel::ThermallyPerfect, GasModel::Reacting] {
        for (name, d) in [("two nozzles", fan()), ("no bypass", Settings::defaults()), ("mixed", mixed())] {
            for cooling in [None, Some(Shares::ReSet), Some(Shares::Fixed)] {
                for (ab, a8_match) in [(None, false), (Some(AbMode::Lit), true)] {
                    if ab.is_some() && name != "mixed" { continue; }
                    for tt4 in [1500.0, 1420.0] {
                        let s = FlySettings { gas, cooling, ab, a8_match, tt4, ..nasa(d) };
                        let j = ask("fly", "fly", s.to_json());
                        let w = j.get("reason").map(|e| e.dump_compact());
                        assert!(w.is_none(), "{name} {cooling:?} {ab:?} {tt4}: {w:?}");
                        println!("{name} {gas:?} {cooling:?} {ab:?} {tt4}: fan n {:.4} phi {:.4} (stall {:.4}), HP n {:.4} phi {:.4} (stall {:.4})",
                            num(&j, &["two", "n_fan"]), num(&j, &["two", "phi_fan"]), num(&j, &["two", "phi_surge_fan"]),
                            num(&j, &["two", "n_hp"]), num(&j, &["two", "phi_hp"]), num(&j, &["two", "phi_surge_hp"]));
                        assert!(num(&j, &["two", "phi_surge_fan"]) > 0.9 && num(&j, &["two", "phi_surge_hp"]) > 0.9, "read off the chart");
                    }
                }
            }
        }
    }
}

/// The corners: the HP vane's reaction law, the slowest gas, the rotors' weights (sized on the invented slope, D6), the running line.
#[test]
fn the_corners_run() {
    use turbojet::hp_vane::HpVane;
    let vane = ask("fly", "fly", FlySettings { tt4: 1420.0, hp_vane: HpVane::law(), ..nasa(Settings::defaults()) }.to_json());
    assert!(num(&vane, &["two", "phi_surge_hp"]) > 0.9);
    let eq = Settings { gas: GasModel::Equilibrium, ..fan() };
    let j = ask("fly", "fly", FlySettings { gas: GasModel::Equilibrium, ..nasa(eq) }.to_json());
    assert!((num(&j, &["two", "n_fan"]) - 1.0).abs() < 1e-5, "{}", j.dump_compact());
    for cooling in [None, Some(Shares::ReSet)] {
        let weigh = |s: FlySettings| ask("rotors", "fly", FlySettings { cooling, ..s }.to_json()).dump_compact();
        assert_eq!(weigh(nasa(fan())), weigh(FlySettings::at_design(fan())), "the charts do not size a rotor");
    }
    assert!(matches!(ask("running_grid", "fly", nasa(fan()).to_json()), Json::List(x) if x.len() > 5));
}

/// The choice survives the settings' round trip, and each knob can take it alone.
#[test]
fn one_chart_measured_and_one_not() {
    for s in [FlySettings { map: MapShape::Tilted, ..nasa(fan()) }, FlySettings { fan_map: MapShape::Pressure, ..nasa(fan()) }] {
        let s = FlySettings { tt4: 1400.0, ..s };
        let back = FlySettings::from_json(&Json::parse(&s.to_json().dump_compact())).unwrap();
        assert_eq!(s, back);
        let j = ask("fly", "fly", s.to_json());
        let typed = |k: &str| num(&j, &["two", k]) == 0.65;
        assert_eq!((typed("phi_surge_fan"), typed("phi_surge_hp")), (s.fan_map != MapShape::Nasa, s.map != MapShape::Nasa));
    }
}

/// The point flown sits between the drawn lines: at the design, on the 100 % line.
#[test]
fn the_drawn_chart_is_the_one_flown() {
    let s = nasa(fan());
    let lines = ask("map_lines", "fly", s.to_json());
    for (chart, pi) in [("fan", 1.6), ("hp", 6.25)] {
        let Some(Json::List(all)) = lines.get(chart).and_then(|c| c.get("speed_lines")) else { panic!("lines") };
        assert_eq!(all.len(), 6);
        let Some(Json::List(top)) = all[5].get("points") else { panic!("points") };
        let pts: Vec<(f64, f64)> = top.iter().map(|p| match p { Json::List(v) => match (&v[0], &v[1]) { (Json::Float(a), Json::Float(b)) => (*a, *b), _ => panic!() }, _ => panic!() }).collect();
        let near = pts.iter().map(|p| (p.0 - 1.0).hypot(p.1 / pi - 1.0)).fold(f64::MAX, f64::min);
        println!("{chart}: nearest drawn point to the design {near:.4}");
        assert!(near < 0.02);
        let Some(Json::List(stall)) = lines.get(chart).and_then(|c| c.get("stall_line")) else { panic!("stall") };
        assert_eq!(stall.last().unwrap().dump_compact(), top[0].dump_compact(), "the stall line ends where the 100 % line starts");
    }
    let p = ask("running_point", "fly", FlySettings { tt4: 1400.0, ..s }.to_json());
    assert!(num(&p, &["two", "sm_fan"]) > 0.0);
}

#[test]
fn refusals_in_words() {
    let says = |j: Json, want: &str| {
        let w = j.dump_compact();
        println!("{w}");
        assert!(j.get("reason").is_some() && w.contains(want), "wanted {want:?}");
    };
    let fly = |s: FlySettings| ask("fly", "fly", s.to_json());
    says(fly(nasa(Settings { pi_f: 1.0, ..Settings::defaults() })), "for the engine with two shafts");
    says(fly(FlySettings { ab: Some(AbMode::Lit), a8_match: true, ..nasa(Settings::defaults()) }), "not built for NASA's measured charts yet");
    let sea = |d: Settings, tt4: f64| FlySettings { t0: 288.15, p0: 101_325.0, m0: 0.0, tt4, ..nasa(d) };
    let wide = Settings { alpha: 6.0, ..fan() };
    says(fly(sea(wide, 1200.0)), "Outside NASA's test of the high-pressure compressor: it would have to work past its stall line");
    says(fly(FlySettings { tt4: 950.0, ..nasa(wide) }), "Outside NASA's test of the fan: it would have to pass more air");
    says(fly(FlySettings { tt4: 1540.0, ..nasa(fan()) }), "faster than the fastest speed tested");
    says(fly(FlySettings { tt4: 1200.0, ..nasa(Settings::defaults()) }), "Outside NASA's test of the low-pressure compressor");
}

fn slam(fly: FlySettings, from: f64, to: f64, mode: ThrottleMode) -> Json {
    ask("slam", "slam", SlamSettings { fly, from, to, ramp: 0.52, settle: 1.0, mode, weights: true }.to_json())
}
fn list(j: &Json, path: &[&str]) -> Vec<f64> {
    let mut x = j;
    for k in path { x = x.get(k).unwrap_or_else(|| panic!("no {k} in {}", j.dump_compact())) }
    let Json::List(v) = x else { panic!("{path:?}") };
    v.iter().map(|x| match x { Json::Float(v) => *v, o => panic!("{o:?}") }).collect()
}
/// One slam that runs through: every point right of its stall line, which is read at the point's own speed; its start is *Fly it*'s point.
fn runs(name: &str, fly: FlySettings) {
    for mode in ThrottleMode::ALL {
        let t = std::time::Instant::now();
        let j = slam(fly, 1420.0, 1470.0, mode);
        assert!(j.get("reason").is_none(), "{name}: {}", j.dump_compact());
        assert_eq!(num(&j, &["stopped"]), 0.0, "{name}: {}", j.get("stop").unwrap().dump_compact());
        let f = ask("fly", "fly", FlySettings { tt4: 1420.0, ..fly }.to_json());
        for (a, b) in [("phi_lp", "phi_fan"), ("phi_hp", "phi_hp"), ("nu_lp", "nu_fan"), ("nu_hp", "nu_hp")] {
            let (x, y) = (list(&j, &["two", a])[0], num(&f, &["two", b]));
            assert!((x / y - 1.0).abs() < 1e-6, "{name}: the slam starts at {a} {x}, Fly it stands at {y}");
        }
        for (phi, stall, on) in [("phi_lp", "phi_stall_fan", fly.fan_map), ("phi_hp", "phi_stall_hp", fly.map)] {
            if on != MapShape::Nasa { assert!(j.get("two").unwrap().get(stall).is_none()); continue }
            let (p, s) = (list(&j, &["two", phi]), list(&j, &["two", stall]));
            assert!(p.iter().zip(&s).all(|(p, s)| p > s) && s.iter().any(|x| (x - s[0]).abs() > 1e-4), "{name} {phi}");
        }
        println!("{name} {mode:?}: {} points in {:.1?}", list(&j, &["s"]).len(), t.elapsed());
    }
}
#[test] fn slams_two_nozzles() { runs("two nozzles", nasa(fan())); runs("reacting", FlySettings { gas: GasModel::Reacting, ..nasa(fan()) }) }
#[test] fn slams_one_chart_of_each() {
    runs("an invented HP chart", FlySettings { map: MapShape::Tilted, ..nasa(fan()) });
    runs("an invented fan chart", FlySettings { fan_map: MapShape::Pressure, ..nasa(fan()) });
}
#[test] fn slams_cooled() { for c in [Shares::ReSet, Shares::Fixed] { runs("cooled", FlySettings { cooling: Some(c), ..nasa(fan()) }) } }
#[test] fn slams_no_bypass() { runs("no bypass", nasa(Settings::defaults())) }
#[test] fn slams_mixed() { runs("mixed", nasa(mixed())) }
#[test] fn slams_mixed_cooled() { runs("mixed, cooled", FlySettings { cooling: Some(Shares::ReSet), ..nasa(mixed()) }) }

/// A slam that reaches an edge ends there and says so: the kind, the words, and which compressor, cooled or not. From full throttle and to
/// it, the end is *Fly it*'s design point.
#[test]
fn slams_that_stop_say_why() {
    let wide = Settings { alpha: 6.0, ..fan() };
    for fly in [nasa(fan()), nasa(wide), FlySettings { cooling: Some(Shares::ReSet), ..nasa(fan()) }] {
        for mode in ThrottleMode::ALL {
            let j = slam(fly, 1150.0, 1500.0, mode);
            let stop = j.get("stop").unwrap_or_else(|| panic!("{}", j.dump_compact())).dump_compact();
            println!("{stop}");
            assert!(stop.contains(r#""kind":"stall""#) && stop.contains("high-pressure compressor") && stop.contains("past the stall line"));
            assert!(!stop.contains("rung-118"), "the tag stays inside");
            assert_eq!(num(&j, &["end", "two", "nu_lp"]), num(&ask("fly", "fly", FlySettings { tt4: 1500.0, ..fly }.to_json()), &["two", "nu_fan"]));
        }
    }
    let j = slam(nasa(fan()), 1500.0, 1350.0, ThrottleMode::Fuel);
    assert_eq!(num(&j, &["stopped"]), 0.0, "{}", j.get("stop").unwrap().dump_compact());
    let j = slam(nasa(wide), 950.0, 1400.0, ThrottleMode::Fuel).dump_compact();
    assert!(j.contains("At the starting throttle") && j.contains("Outside NASA's test of the fan"), "{j}");
}
