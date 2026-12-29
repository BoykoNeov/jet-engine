//! The sandbox page's JOINTS (`docs/sandbox/`), as `tests/visuals.rs` checks the other two pages.
//!
//! These hold the page's TEXT to the model's code. They cannot see whether the embedded browser
//! build is CURRENT (`tests/sandbox_committed_page.rs` holds its template half), nor run the page —
//! `rust/sandbox-wasm/check.ps1` does both, in the gate
//! (`rust/test-all.ps1`): it rebuilds the build and compares it with the committed page, checks the
//! build against the native model on a grid, and drives the page in a headless Chrome.

#[path = "common/page_opening.rs"]
mod common;

use turbojet::blade_speed::SHAPES;
use turbojet::sandbox::{base64, call, unbase64, GasModel, MapShape, NozzleMode,
                        WASM_PLACEHOLDER};
use turbojet::sandbox_blades::{lever_key, BladeGas};
use turbojet::visuals::Json;

fn repo(rel: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(rel)
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo(rel)).unwrap_or_else(|e| panic!("cannot read {rel}: {e}"))
}

/// Every `open … close` span in `text`, in order.
fn spans<'a>(text: &'a str, open: &str, close: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find(open) {
        rest = &rest[i + open.len()..];
        let j = rest.find(close).expect("unclosed span");
        out.push(&rest[..j]);
        rest = &rest[j + close.len()..];
    }
    out
}

const TEMPLATE: &str = "docs/sandbox/template.html";
const PAGE: &str = "docs/sandbox/turbojet-sandbox.html";

#[test]
fn base64_matches_the_rfc_vectors_and_round_trips() {
    for (plain, coded) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="),
                           ("fooba", "Zm9vYmE="), ("foobar", "Zm9vYmFy")] {
        assert_eq!(base64(plain.as_bytes()), coded);
        assert_eq!(unbase64(coded), plain.as_bytes());
    }
    let all: Vec<u8> = (0..=255u8).chain((0..=255u8).rev()).collect();
    assert_eq!(unbase64(&base64(&all)), all);
}

/// Roadmap A10: the shipped build must not carry the folder it was built in. Rust's panic locations
/// name each source file by the path rustc was handed — absolute for the model (a path dependency) —
/// so an unremapped build differs per checkout and a re-cloned or worktree-built page fails
/// `check.ps1`'s freshness check with no change at all. Building the browser crate as a member of
/// the `rust/` workspace keeps them relative (`rust/sandbox-wasm/build.ps1`); this holds the
/// COMMITTED page to it. (The same build from a second folder must also be byte-identical: that
/// needs the crate hashes folder-free too, which this test cannot see — see the build script.)
#[test]
fn the_embedded_build_names_no_absolute_folder() {
    let page = read(PAGE);
    let wasm = unbase64(spans(&page, "const WASM_B64 = \"", "\";")[0]);
    // A drive-letter path: `X:\` or `X:/` at a word start (the start, or after a non-alphanumeric
    // byte — so a mangled symbol's `…fmt:/_RNv…` is not one).
    let drive: Vec<String> = (0..wasm.len().saturating_sub(2))
        .filter(|&i| wasm[i].is_ascii_alphabetic() && wasm[i + 1] == b':' && matches!(wasm[i + 2], b'\\' | b'/')
                     && (i == 0 || !wasm[i - 1].is_ascii_alphanumeric()))
        .map(|i| String::from_utf8_lossy(&wasm[i..(i + 60).min(wasm.len())]).into_owned())
        .collect();
    assert!(drive.is_empty(), "the embedded build names {} absolute path(s), e.g. {:?}: rebuild with \
            rust/sandbox-wasm/build.ps1 (a workspace member)", drive.len(), &drive[..drive.len().min(3)]);
    // And this checkout's own folder, in either spelling — exactly the original bug.
    let root = std::fs::canonicalize(repo("")).unwrap().to_string_lossy().trim_start_matches(r"\\?\").to_string();
    for spelling in [root.clone(), root.replace('\\', "/")] {
        let hits = wasm.windows(spelling.len()).filter(|w| *w == spelling.as_bytes()).count();
        assert_eq!(hits, 0, "the embedded build names this checkout's folder {spelling:?} {hits} time(s)");
    }
}

#[test]
fn the_template_holds_the_placeholder_once() {
    assert_eq!(read(TEMPLATE).matches(WASM_PLACEHOLDER).count(), 1);
}

#[test]
fn every_element_the_script_looks_up_is_declared() {
    let t = read(TEMPLATE);
    let declared: Vec<&str> = spans(&t, " id=\"", "\"");
    // Literal lookups only: an id straight after the opening quote, closed by `quote)`. A computed
    // one (`$("v-" + id)`) fails that shape and is listed below by hand.
    let lookups = |open: &str, quote: char| -> Vec<String> {
        t.match_indices(open).filter_map(|(i, _)| {
            let rest = &t[i + open.len()..];
            let id: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
            rest[id.len()..].starts_with(&format!("{quote})")).then_some(id).filter(|id| !id.is_empty())
        }).collect()
    };
    let mut looked_up = lookups("$(\"", '"');
    looked_up.extend(lookups("getElementById('", '\''));
    // `$(k)` / `$(k + "-r")` over the NUM list: each knob and its slider, if it has one.
    let num = num_list(&t);
    looked_up.extend(num.iter().cloned());
    looked_up.extend(["altitude", "delta_t", "altitude-r", "delta_t-r"].map(String::from));
    // `$(id)` / `$(id + "-r")` over the FLY_NUM map: the fly view's own knobs and sliders.
    for id in fly_num(&t).into_iter().map(|(id, _)| id) {
        looked_up.push(format!("{id}-r"));
        looked_up.push(id);
    }
    // `$(id)` / `$(id + "-r")` over the blade view's two knob maps, the slam's and the Controls view's.
    for (id, _) in js_map(&t, "BLADE_NUM").into_iter().chain(js_map(&t, "BLADE_KNOB"))
                   .chain(js_map(&t, "SLAM_NUM")).chain(js_map(&t, "CTL_NUM")) {
        looked_up.push(format!("{id}-r"));
        looked_up.push(id);
    }
    // `$("ctl-" + k)` over the Controls switches, `$("ctlq-" + q)` over its chart quantities, and
    // `$("v-" + id)` / `$("d-" + id)` over its tiles.
    looked_up.extend(js_list(&t, "CTL_SW").into_iter().map(|k| format!("ctl-{k}")));
    looked_up.extend(["Tt4", "speed", "fuel", "phi_lp", "phi_hp", "thrust", "lever"].map(|q| format!("ctlq-{q}")));
    let view = spans(&t, "const CTL_VIEW = [", "];");
    assert_eq!(view.len(), 1);
    looked_up.extend(spans(view[0], "\"", "\"").into_iter().map(String::from));
    // `$(id)` over the id arrays the script hides, shows and greys out as a group.
    looked_up.extend(["cycle-set", "components-set", "nozzle-set", "fly-set", "fly-tiles", "map-card",
                      "out", "ts", "stations", "perf", "map", "flight-set", "ts-card", "stations-card", "perf-card",
                      "blades-out", "bl-machine-card", "bl-stair-card", "bl-lever-card", "st-lp", "st-hp"].map(String::from));
    let view = spans(&t, "const BLADE_VIEW = [", "];");
    assert_eq!(view.len(), 1);
    looked_up.extend(spans(view[0], "\"", "\"").into_iter().map(String::from));
    // The blade view's helpers take the id as their first argument: `click("id", …)`, `press("id", …)`.
    // A helper id ending in `-` is a PREFIX the script completes, `press("ctl-cust-" + m, …)`: each one is
    // expanded here by name, so a new one cannot pass unexpanded.
    for helper in ["click(\"", "press(\""] {
        let ids: Vec<&str> = spans(&t, helper, "\"");
        assert!(ids.len() >= 6, "{helper}: {ids:?}");
        for id in ids {
            match id {
                // Rung 90's customer-bleed switch: `for (const m of ["off", "share", "amount"])`.
                "ctl-cust-" => looked_up.extend(["off", "share", "amount"].map(|m| format!("{id}{m}"))),
                // Rung 92's generator switches: `["off", "hp", "lp"]` and `["power", "share"]`.
                "ctl-gen-" => looked_up.extend(["off", "hp", "lp"].map(|m| format!("{id}{m}"))),
                "ctl-genby-" => looked_up.extend(["power", "share"].map(|m| format!("{id}{m}"))),
                // Rung 93's cooling technologies (`TECH`) and the Cool the turbine chart's quantities.
                "ctl-mtech-" | "bl-mtech-" | "cl-tech-" =>
                    looked_up.extend(["convection", "coated", "film", "transpiration"].map(|m| format!("{id}{m}"))),
                // Rung 94's hold toggle.
                "ctl-hold-" => looked_up.extend(["tt4", "thrust", "speed"].map(|m| format!("{id}{m}"))),
                // Rung 96's thrust reading.
                "ctl-by-" => looked_up.extend(["true", "epr", "n1"].map(|m| format!("{id}{m}"))),
                // Rung 98's tables made at the design flight or this one.
                "ctl-tat-" => looked_up.extend(["design", "flight"].map(|m| format!("{id}{m}"))),
                "ctl-spd-" => looked_up.extend(["grid", "formula", "none"].map(|m| format!("{id}{m}"))),
                // Rung 101's airflow source under the formula.
                "ctl-air-" => looked_up.extend(["table", "grid", "exhaust"].map(|m| format!("{id}{m}"))),
                "clq-" => looked_up.extend(["air", "st", "tsfc", "tt3", "speed"].map(|m| format!("{id}{m}"))),
                _ => {
                    assert!(!id.ends_with('-'), "{helper}: the prefix #{id} has no expansion in this census");
                    looked_up.push(id.to_string());
                }
            }
        }
    }
    // The burner (slice 5): `$(id)` / `$(id + "-r")` over BN_NUM, `$("bn-" + k)` over its switches, its view
    // group, and `$("bn-q-" + q)` over the dilution toggle. (Its mixing-model knobs are BUILT by the script,
    // `bn-k-…`, so they are created, never looked up undeclared.)
    let bn = spans(&t, "const BN_NUM = {", "};");
    assert_eq!(bn.len(), 1);
    for id in spans(bn[0], "\"", "\"").into_iter().filter(|s| s.starts_with("bn-")) {
        looked_up.push(format!("{id}-r"));
        looked_up.push(id.to_string());
    }
    looked_up.extend(js_list(&t, "BN_SW").into_iter().map(|k| format!("bn-{k}")));
    looked_up.extend(js_list(&t, "BN_VIEW"));
    looked_up.extend(["instant", "time", "jets"].map(|q| format!("bn-q-{q}")));
    // `$("v-" + id)` / `$("d-" + id)` for the tiles (the fly view's three computed ones included).
    for tile in ["thrust", "st", "tsfc", "eo", "nu", "pic", "mdot", "klp", "khp", "rlp", "rhp", "cpk", "cslp", "cshp", "ccut",
                 "bei", "bflow", "btp", "bmix"] {
        looked_up.push(format!("v-{tile}"));
        looked_up.push(format!("d-{tile}"));
    }
    assert!(looked_up.len() > 40, "census too small: {}", looked_up.len());
    for id in looked_up {
        assert!(declared.contains(&id.as_str()), "the script looks up #{id}, which the template never declares");
    }
}

/// A knob map of the script, `const NAME = { "id": "setting", … };`, as (id, setting) pairs.
fn js_map(t: &str, name: &str) -> Vec<(String, String)> {
    let body = spans(t, &format!("const {name} = {{"), "};");
    assert_eq!(body.len(), 1, "{name}");
    let q: Vec<&str> = spans(body[0], "\"", "\"");
    assert!(q.len() % 2 == 0 && !q.is_empty(), "{name}: {q:?}");
    q.chunks(2).map(|c| (c[0].to_string(), c[1].to_string())).collect()
}

/// A list of the script, `const NAME = [ "a", … ];`.
fn js_list(t: &str, name: &str) -> Vec<String> {
    let body = spans(t, &format!("const {name} = ["), "];");
    assert_eq!(body.len(), 1, "{name}");
    spans(body[0], "\"", "\"").into_iter().map(String::from).collect()
}

#[test]
fn every_controls_knob_and_switch_is_a_setting_and_every_one_has_its_knob() {
    let t = read(TEMPLATE);
    // Rung 101's three keys are written only off their defaults, so the settings are read with them set.
    let d = turbojet::sandbox_controls::ControlsSettings {
        airflow: turbojet::airflow_source::AirflowFrom::Exhaust, exhaust_lag: true, exhaust_tau: 0.5,
        // Rung 102's five likewise (`ab` is a dropdown, text, so neither a number knob nor a switch).
        ab: Some(turbojet::afterburner::AbMode::Lit), tt7: 1900.0, light_at: 1.0, a8_ratio: 1.2, a8_match: true,
        // Rung 108's two likewise (the page ticks the box itself; the model's default is off).
        gov_lag_two: true, gov_lag_att: 0.05,
        // Rung 112's two likewise (`cooling` is a dropdown, text).
        cool_loading: 1.5, cool_pre_swirl: 0.25,
        // Rung 113's stage count likewise (`weights` is a dropdown, text).
        stages: 5.0,
        ..turbojet::sandbox_controls::ControlsSettings::defaults()
    }.to_json();
    let mut knobs: Vec<String> = js_map(&t, "CTL_NUM").into_iter().map(|(_, k)| k).collect();
    // Rung 93's part life is a number set from a dropdown of preset lives, not a slider.
    knobs.push("metal_life".to_string());
    // Plan § 27: the air is set through the shared Flight fieldset (`FLIGHT`, written to the view's settings by
    // `target()`); Mach is in that list but not a Controls setting (the design's Mach is kept).
    let flight = js_list(&t, "FLIGHT");
    assert!(t.contains(r#"mode === "controls" ? C"#), "target() writes the Flight knobs into the Controls settings");
    knobs.extend(flight.into_iter().filter(|k| d.get(k).is_some()));
    knobs.sort();
    assert_eq!(knobs, numeric_keys(&d), "the Controls number knobs");
    // The switches: every 0/1 setting, and nothing else.
    let mut flags: Vec<String> = match &d {
        Json::Obj(kv) => kv.iter().filter(|(_, v)| matches!(v, Json::Int(_))).map(|(k, _)| k.clone()).collect(),
        _ => unreachable!(),
    };
    flags.sort();
    let mut sw = js_list(&t, "CTL_SW");
    sw.sort();
    assert_eq!(sw, flags, "the Controls switches");
}

/// The fly view's knob map, `FLY_NUM`.
fn fly_num(t: &str) -> Vec<(String, String)> { js_map(t, "FLY_NUM") }

fn numeric_keys(j: &Json) -> Vec<String> {
    let mut v: Vec<String> = match j {
        Json::Obj(kv) => kv.iter().filter(|(_, v)| matches!(v, Json::Float(_))).map(|(k, _)| k.clone()).collect(),
        _ => unreachable!(),
    };
    v.sort();
    v
}

#[test]
fn every_blade_knob_is_a_blade_setting_and_every_numeric_one_has_a_knob() {
    let t = read(TEMPLATE);
    // What the view opens on: the `blade_defaults` reply, which carries rung 112's keys even at their defaults. The turbine
    // part's life is a list, not a number box.
    let d = Json::parse(&call(r#"{"op":"blade_defaults"}"#)).get("blades").unwrap().clone();
    assert!(t.contains("id=\"bl-metal_life\"") && t.contains("id=\"bl-cooling\""));
    let mut engine: Vec<String> = js_map(&t, "BLADE_NUM").into_iter().map(|(_, k)| k).chain(["metal_life".into()]).collect();
    engine.sort();
    assert_eq!(engine, numeric_keys(&d), "the engine knobs");
    let mut blade: Vec<String> = js_map(&t, "BLADE_KNOB").into_iter().map(|(_, k)| k).collect();
    blade.sort();
    assert_eq!(blade, numeric_keys(d.get("lp").unwrap()), "the blade knobs (each spool's)");
    assert_eq!(numeric_keys(d.get("lp").unwrap()), numeric_keys(d.get("hp").unwrap()));
}

/// The shared flight knobs, `const FLIGHT = [ … ];`.
fn flight_list(t: &str) -> Vec<String> {
    let body = spans(t, "const FLIGHT = [", "];");
    assert_eq!(body.len(), 1);
    spans(body[0], "\"", "\"").into_iter().map(String::from).collect()
}

#[test]
fn every_fly_knob_is_a_fly_setting_and_every_numeric_fly_setting_has_a_knob() {
    let t = read(TEMPLATE);
    // The fly view's numbers: its own knobs, plus the flight knobs it shares with the design.
    let mut knobs: Vec<String> = fly_num(&t).into_iter().map(|(_, k)| k).chain(flight_list(&t)).collect();
    knobs.sort();
    // What the fly view opens on: the `fly_defaults` reply, which carries rung 102's keys even at their defaults.
    let mut numeric: Vec<String> = match Json::parse(&call(r#"{"op":"fly_defaults"}"#)) {
        Json::Obj(kv) => kv.into_iter().filter(|(_, v)| matches!(v, Json::Float(_))).map(|(k, _)| k).collect(),
        _ => unreachable!(),
    };
    numeric.sort();
    assert_eq!(knobs, numeric);
    // ...and every shared flight knob is a design knob too (one input, two owners).
    let num = num_list(&t);
    for k in flight_list(&t) { assert!(num.contains(&k), "flight knob {k} is not a design knob"); }
}

fn num_list(t: &str) -> Vec<String> {
    let body = spans(t, "const NUM = [", "];");
    assert_eq!(body.len(), 1);
    spans(body[0], "\"", "\"").into_iter().map(String::from).collect()
}

#[test]
fn every_knob_is_a_setting_and_every_numeric_setting_has_a_knob() {
    let t = read(TEMPLATE);
    let mut knobs = num_list(&t);
    knobs.sort();
    // What the page opens on: the `defaults` reply, which carries rung 102's knobs even at their defaults
    // (a run's own settings echo leaves them out there).
    let mut numeric: Vec<String> = match Json::parse(&call(r#"{"op":"defaults"}"#)) {
        Json::Obj(kv) => kv.into_iter().filter(|(_, v)| matches!(v, Json::Float(_))).map(|(k, _)| k).collect(),
        _ => unreachable!(),
    };
    numeric.sort();
    assert_eq!(knobs, numeric);
}

#[test]
fn the_selects_offer_exactly_the_models_choices() {
    let t = read(TEMPLATE);
    let options = |id: &str| -> Vec<String> {
        let sel = spans(&t, &format!("<select id=\"{id}\""), "</select>");
        assert_eq!(sel.len(), 1, "select #{id}");
        let mut v: Vec<String> = spans(sel[0], "<option value=\"", "\"").into_iter().map(String::from).collect();
        v.sort();
        v
    };
    let mut gases: Vec<String> = GasModel::ALL.iter().map(|g| g.key().to_string()).collect();
    gases.sort();
    let mut nozzles: Vec<String> = NozzleMode::ALL.iter().map(|n| n.key().to_string()).collect();
    nozzles.sort();
    assert_eq!(options("gas"), gases);
    assert_eq!(options("fly-gas"), gases);
    assert_eq!(options("nozzle"), nozzles);
    let mut maps: Vec<String> = MapShape::ALL.iter().map(|m| m.key().to_string()).collect();
    maps.sort();
    assert_eq!(options("fly-map"), maps);
    // Rung 102: the afterburner fitted to the engine you fly (`FlySettings::from_json`'s three words).
    assert_eq!(options("fly-ab"), ["lit", "none", "unlit"]);
    let mut bg: Vec<String> = BladeGas::ALL.iter().map(|g| g.key().to_string()).collect();
    bg.sort();
    assert_eq!(options("bl-gas"), bg);
    let mut sh: Vec<String> = SHAPES.iter().map(|s| s.to_string()).collect();
    sh.sort();
    assert_eq!(options("bl-shape"), sh);
    let mut lv: Vec<String> = [turbojet::blade_speed::Lever::Lumped, turbojet::blade_speed::Lever::AllRows,
                               turbojet::blade_speed::Lever::FrontRow].iter().map(|l| lever_key(*l).to_string()).collect();
    lv.sort();
    assert_eq!(options("bl-lever"), lv);
    let mut cs: Vec<String> = turbojet::sandbox_controls::CONTROL_SHAPES.iter().map(|s| s.to_string()).collect();
    cs.sort();
    assert_eq!(options("ctl-shape"), cs);
    let mut cl: Vec<String> = turbojet::sandbox_controls::LeverChoice::ALL.iter().map(|l| l.key().to_string()).collect();
    cl.sort();
    assert_eq!(options("ctl-lever"), cl);
    let mut bm: Vec<String> = turbojet::sandbox_burner::Closure::ALL.iter().map(|c| c.key().to_string()).collect();
    bm.sort();
    assert_eq!(options("bn-closure"), bm);
    // Cool the turbine (rung 93): the same maps as Controls; the part lives inside the model's range.
    assert_eq!(options("cl-shape"), cs);
    for id in ["cl-life", "ctl-metal_life"] {
        for o in options(id) {
            let h: f64 = o.parse().unwrap_or_else(|_| panic!("#{id} offers {o:?}, not a number of hours"));
            assert!((turbojet::sandbox_cooling::LIFE_MIN..=turbojet::sandbox_cooling::LIFE_MAX).contains(&h), "#{id}: {h}");
        }
    }
}

#[test]
fn every_cooling_knob_is_a_cooling_setting_and_every_toggle_is_a_choice() {
    use turbojet::sandbox_cooling::{Framing, TECH_KEYS};
    let t = read(TEMPLATE);
    // The opening reply, not to_json: that leaves rung 112's three out at their defaults.
    let d = Json::parse(&turbojet::sandbox::call(r#"{"op":"cooling_defaults"}"#)).get("cooling").unwrap().clone();
    let mut knobs: Vec<String> = js_map(&t, "CL_NUM").into_iter().map(|(_, k)| k).collect();
    knobs.push("life".to_string());   // a dropdown of preset lives
    knobs.sort();
    assert_eq!(knobs, numeric_keys(&d), "the Cool the turbine number knobs");
    let mut tech = js_list(&t, "TECH");
    tech.sort();
    let mut want: Vec<String> = TECH_KEYS.iter().map(|s| s.to_string()).collect();
    want.sort();
    assert_eq!(tech, want, "the technology toggles are the model's technologies");
    for f in Framing::ALL {
        assert!(t.contains(&format!("id=\"cl-fr-{}\"", f.key())), "a toggle for framing {}", f.key());
    }
    let sizing = spans(&t, "<select id=\"cl-sizing\"", "</select>");
    for k in ["cooled", "uncooled"] {
        assert!(sizing[0].contains(&format!("value=\"{k}\"")), "a choice for the engine cut {k}");
    }
    for k in TECH_KEYS {
        assert!(t.contains(&format!("id=\"cl-tech-{k}\"")) && t.contains(&format!("id=\"ctl-mtech-{k}\""))
                && t.contains(&format!("id=\"bl-mtech-{k}\"")), "toggles for {k}");
    }
}

#[test]
fn every_burner_knob_is_a_burner_setting_and_every_mixing_models_knob_has_words() {
    use turbojet::sandbox_burner::{BurnerSettings, Closure};
    let t = read(TEMPLATE);
    let d = BurnerSettings::defaults().to_json();
    // BN_NUM's entries are `"id": ["setting", scale, "kind"]`: the setting is the string after `["`.
    let bn = spans(&t, "const BN_NUM = {", "};");
    let mut knobs: Vec<String> = spans(bn[0], "[\"", "\"").into_iter().map(String::from).collect();
    knobs.sort();
    assert_eq!(knobs, numeric_keys(&d), "the burner's number knobs");
    let mut flags: Vec<String> = match &d {
        Json::Obj(kv) => kv.iter().filter(|(_, v)| matches!(v, Json::Int(_))).map(|(k, _)| k.clone()).collect(),
        _ => unreachable!(),
    };
    flags.sort();
    let mut sw = js_list(&t, "BN_SW");
    sw.sort();
    assert_eq!(sw, flags, "the burner's switches");
    // Every mixing model's knob has its row in BN_KNOB, and every model its one line in BN_MODEL_WORDS.
    let knob_table = spans(&t, "const BN_KNOB = {", "};");
    let words = spans(&t, "const BN_MODEL_WORDS = {", "};");
    assert_eq!((knob_table.len(), words.len()), (1, 1));
    for c in Closure::ALL {
        assert!(words[0].contains(&format!("  {}: \"", c.key())), "no words for mixing model {}", c.key());
        for (k, _) in c.knob_defaults() {
            assert!(knob_table[0].contains(&format!("  {k}: [")), "mixing model {}'s knob {k} has no row", c.key());
        }
    }
}

#[test]
fn every_export_the_javascript_calls_exists_in_the_shell() {
    let shell = read("rust/sandbox-wasm/src/lib.rs");
    let exported: Vec<&str> = spans(&shell, "extern \"C\" fn ", "(");
    assert!(exported.len() >= 8, "exports found: {exported:?}");
    for file in [TEMPLATE, "rust/sandbox-wasm/check.mjs"] {
        let js = read(file);
        let called: Vec<&str> = spans(&js, "ex.", "(").into_iter()
            .filter(|n| n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).collect();
        assert!(called.len() >= 6, "{file}: calls found {called:?}");
        for name in called {
            assert!(exported.contains(&name), "{file} calls ex.{name}(), which the shell does not export");
        }
    }
}

#[test]
fn every_op_the_page_sends_is_answered() {
    let t = read(TEMPLATE);
    let ops: Vec<&str> = spans(&t, "op: \"", "\"");
    assert!(ops.len() >= 4, "ops found: {ops:?}");
    for op in ops {
        let reply = call(&format!(r#"{{"op":"{op}"}}"#));
        assert!(!reply.contains("unknown op"), "the page sends op {op:?}, which `sandbox::call` does not know");
    }
}

// ---------------------------------------------------------------- "Try this" (roadmap A1)

/// The views that carry a "Try this" menu. Size the blades has none: `docs/sandbox/EXPERIMENTS.md` measured no
/// experiment there, and an entry's words must come from a reading of the page.
const TRY_VIEWS: [&str; 5] = ["design", "fly", "controls", "burner", "cooling"];

/// The script's experiment table, `const EXPERIMENTS = /* JSON */ [ … ]; // end EXPERIMENTS` — strict JSON, so
/// read with the crate's own reader (which takes non-ASCII only escaped: the page keeps τ readable).
fn experiments(t: &str) -> Vec<Json> {
    let body = spans(t, "const EXPERIMENTS = /* JSON */ ", "; // end EXPERIMENTS");
    assert_eq!(body.len(), 1, "one experiment table");
    let mut ascii = String::new();
    for c in body[0].chars() {
        if c.is_ascii() {
            ascii.push(c)
        } else {
            for u in c.encode_utf16(&mut [0u16; 2]) { ascii.push_str(&format!("\\u{u:04x}")) }
        }
    }
    match Json::parse(&ascii) { Json::List(v) => v, other => panic!("EXPERIMENTS is not a list: {other:?}") }
}

fn reply(req: &str) -> Json { Json::parse(&call(req)) }

/// A view's opening settings, as the page reads them.
fn opening(view: &str) -> Json {
    let page = |op: &str| common::page_opening(op, reply(&format!("{{\"op\":\"{op}\"}}")));
    match view {
        "design" => page("defaults"),
        "fly" => page("fly_defaults"),
        "controls" => page("controls_defaults").at("controls").clone(),
        "cooling" => reply(r#"{"op":"cooling_defaults"}"#).at("cooling").clone(),
        "burner" => reply(r#"{"op":"burner_defaults"}"#).at("burner").clone(),
        _ => panic!("no view {view:?}"),
    }
}

/// `base` with `patch`'s keys replaced or added (the page's `Object.assign`).
fn merged(base: &Json, patch: &Json) -> Json {
    let (Json::Obj(b), Json::Obj(p)) = (base, patch) else { panic!("merge needs two objects") };
    let mut out = b.clone();
    for (k, v) in p {
        match out.iter_mut().find(|(o, _)| o == k) {
            Some(slot) => slot.1 = v.clone(),
            None => out.push((k.clone(), v.clone())),
        }
    }
    Json::Obj(out)
}

/// The same kind of value: a number (an int or a float: the page writes `30` for 30.0), or the same other kind.
fn same_kind(a: &Json, b: &Json) -> bool {
    let num = |j: &Json| matches!(j, Json::Int(_) | Json::Float(_));
    (num(a) && num(b)) || std::mem::discriminant(a) == std::mem::discriminant(b)
}

/// Each key of `patch` is a setting of `of`, holding the same kind of value.
fn keys_are_settings(what: &str, patch: &Json, of: &Json) {
    for k in patch.keys() {
        let d = of.get(k).unwrap_or_else(|| panic!("{what}: {k:?} is not a setting of this view"));
        assert!(same_kind(patch.at(k), d), "{what}: {k:?} is {:?}, the setting is {d:?}", patch.at(k));
    }
}

/// An experiment's patch without its nested parts (Fly it's `slam`, the burner's `design`).
fn own_part(patch: &Json) -> Json {
    let mut own = patch.clone();
    if let Json::Obj(kv) = &mut own { kv.retain(|(k, _)| k != "slam" && k != "design"); }
    own
}

fn text_of<'a>(e: &'a Json, k: &str) -> &'a str {
    match e.at(k) { Json::Str(s) => s, other => panic!("{k} is not a string: {other:?}") }
}

#[test]
fn every_experiment_is_on_a_menu_view_and_patches_only_that_views_settings() {
    let ex = experiments(&read(TEMPLATE));
    for v in TRY_VIEWS {
        assert!(ex.iter().any(|e| text_of(e, "view") == v), "the {v} view has no experiment");
    }
    let slam = merged(reply(r#"{"op":"slam_defaults"}"#).at("slam"),
                      &Json::Obj(vec![("mode".into(), "both".into())]));   // the page's own slam knob
    for e in &ex {
        assert_eq!(e.keys(), ["view", "title", "patch", "text"], "an experiment's fields");
        let (view, title, text) = (text_of(e, "view"), text_of(e, "title"), text_of(e, "text"));
        assert!(TRY_VIEWS.contains(&view), "{title}: {view:?} is not a view with a menu");
        assert!(!title.is_empty() && text.len() > 60, "{title}: a title and a few sentences");
        let patch = e.at("patch");
        assert!(!patch.keys().is_empty(), "{title}: an empty patch is the opening itself");
        if let Some(s) = patch.get("slam") {
            assert_eq!(view, "fly", "{title}: only Fly it has a slam");
            keys_are_settings(title, s, &slam);
        }
        if let Some(d) = patch.get("design") {
            assert_eq!(view, "burner", "{title}: only the burner patches the Design engine");
            keys_are_settings(title, d, &opening("design"));
        }
        keys_are_settings(title, &own_part(patch), &opening(view));
    }
}

#[test]
fn every_experiment_runs_on_the_native_model_and_its_sea_level_is_the_atmospheres() {
    let runs = |what: &str, r: &Json| {
        assert!(!matches!(r.get("ok"), Some(Json::Int(0))), "{what} does not run: {:?}", r.get("reason"));
    };
    let obj = |kv: Vec<(&str, Json)>| Json::Obj(kv.into_iter().map(|(k, v)| (k.to_string(), v)).collect());
    for e in experiments(&read(TEMPLATE)) {
        let (view, title, patch) = (text_of(&e, "view"), text_of(&e, "title"), e.at("patch"));
        let set = merged(&opening(view), &own_part(patch));
        let ask = |op: &str, key: &str, body: Json| reply(&obj(vec![("op", op.into()), (key, body)]).dump_compact());
        match view {
            "design" => runs(title, &ask("run", "settings", set)),
            "fly" => {
                runs(title, &ask("fly", "fly", set.clone()));
                if let Some(s) = patch.get("slam") {
                    // The page's slam: from its starting throttle up to the fly throttle, each mode its own run.
                    let sl = merged(reply(r#"{"op":"slam_defaults"}"#).at("slam"), s);
                    for mode in ["temperature", "fuel"] {
                        runs(title, &ask("slam", "slam", obj(vec![("fly", set.clone()), ("from", sl.at("from").clone()),
                            ("to", set.at("Tt4").clone()), ("ramp", sl.at("ramp").clone()),
                            ("settle", sl.at("settle").clone()), ("mode", mode.into())])));
                    }
                }
            }
            "controls" => runs(title, &ask("controls", "controls", set)),
            "cooling" => runs(title, &ask("cooling_knob", "cooling", set)),
            "burner" => {
                let design = merged(&opening("design"), patch.get("design").unwrap_or(&Json::Obj(Vec::new())));
                runs(title, &reply(&obj(vec![("op", "burner".into()), ("settings", design), ("burner", set)]).dump_compact()));
            }
            _ => unreachable!(),
        }
        // An entry that sets the air to sea level sets the atmosphere's own sea level, not a number typed near it.
        if let (Some(t0), Some(p0)) = (patch.get("T0"), patch.get("p0")) {
            let a = reply(&obj(vec![("op", "atmosphere".into()), ("T0", t0.clone()), ("p0", p0.clone())]).dump_compact());
            let num = |k: &str| match a.at(k) { Json::Float(x) => *x, Json::Int(n) => *n as f64, o => panic!("{k}: {o:?}") };
            assert!(num("altitude").abs() < 1e-9 && num("delta_t").abs() < 1e-9, "{title}: not sea level: {a:?}");
        }
    }
}

#[test]
fn the_try_menu_and_its_note_are_declared() {
    let t = read(TEMPLATE);
    for id in ["try-row", "try", "try-note"] { assert!(t.contains(&format!(r#"id="{id}""#)), "#{id} is missing"); }
}

// ---------------------------------------------------------------- the Engine view (roadmap A9)

/// The Engine view's drawing script: `const ENG = (() => { … })();`.
fn engine_script(t: &str) -> &str {
    let i = t.find("const ENG = (() => {").expect("the Engine view's script (const ENG) is missing");
    let j = i + t[i..].find("\n})();").expect("the Engine view's script is not closed");
    &t[i..j]
}

/// What the old cutaway page DREW as a constant and the model now computes: none may come back. The browser check
/// (browser.mjs § 17f) holds what the drawing USED to the reply; this holds the script's text, so a constant cannot
/// creep back even where the three check designs happen not to look.
#[test]
fn the_engine_view_draws_no_computed_number_as_a_constant() {
    let t = read(TEMPLATE);
    let e = engine_script(&t);
    for banned in ["T_PRIMARY", "2150", "0.87", "*.45", "* .45", "i < 8;", "i<8;"] {
        assert!(!e.contains(banned), "the Engine script holds the old drawn constant {banned:?}");
    }
    // Each computed item is read from the reply where the drawing uses it.
    for read_from in ["G.rpm / 60 / SLOW", "rows(G.K,", "rows(G.nT,", "G.flame", "G.throatT", "G.V0", "G.vx", "G.V9",
                      "r.compressor.stages", "r.compressor.rpm", "r.turbine_stages", "r.throat.t", "r.speeds.v0",
                      "r.speeds.vx", "r.speeds.v9",
                      // Roadmap A11: the fan's and the lit afterburner's numbers, read from the reply where they are drawn.
                      "r.fan.rpm : lp", "G.lpRpm / 60 / SLOW", "rows(G.fan.K,", "r.fan.stages", "r.fan.rpm", "r.fan.radius_ratio",
                      "r.fan.bypass_share", "r.fan.vx", "r.fan.throat.t", "run.fan.T19", "run.fan.V19", "st[\"13\"].Tt",
                      "r.ab_throat_scale", "st[\"7\"].Tt", "G.ab.scale",
                      // Rung 112: the charged design's two compressors, its turbine's stages and its cooling streams.
                      "r.lp_compressor", "lp.stages", "lp.rpm", "cool.turbine[0]", "r.share", "r.tap", "r.air_Tt",
                      "st[\"25\"].Tt", "st[\"41\"].Tt", "st[\"45\"].Tt"] {
        assert!(e.contains(read_from), "the Engine script no longer reads {read_from:?}");
    }
    // ...and the two fan sentences (showEngine, beside the drawing script) are THIS design's: its shaft by its own two
    // speeds, its hub by the reply's second sizing.
    for read_from in ["fn.rpm < c.compressor.rpm", "c.fan.typical_hub", "hub.r_tip / c.fan.r_tip", "hub.rpm / c.fan.rpm"] {
        assert!(t.contains(read_from), "the Engine view no longer reads {read_from:?}");
    }
}

/// The view says what it draws without the model: each item of the plan's "stays drawn" list is on it.
#[test]
fn the_engine_view_lists_what_it_draws() {
    let t = read(TEMPLATE);
    let listed: Vec<&str> = spans(&t, "data-drawn=\"", "\"");
    for item in ["geometry", "turbine", "blades", "speeds", "colours", "slow", "ramp", "flame-gas", "blade-choices",
                 "fan-blades", "fan-shaft", "fan-duct", "fan-speeds", "ab-hardware", "cool-streams", "two-compressors"] {
        assert!(listed.contains(&item), "the Engine view's \"Drawn, not computed\" list lacks {item:?}: {listed:?}");
    }
    // The three requests the view sends (built as `ask(op, …)`, so the `op: "…"` scan above cannot see them).
    for op in ["cutaway", "cutaway_flame", "rotors"] {
        assert!(t.contains(&format!("ask(\"{op}\"")), "the Engine view no longer sends {op}");
        assert!(!call(&format!(r#"{{"op":"{op}"}}"#)).contains("unknown op"), "`sandbox::call` does not answer {op}");
    }
}
