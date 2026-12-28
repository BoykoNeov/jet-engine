//! The settings the PAGE opens on: the model's own defaults, with the turbine's cooling air charged where the template's one
//! constant (`COOLING_OPENS`) says so (rung 112, D14). The model's defaults themselves stay off.

use turbojet::visuals::Json;

fn with(base: &Json, key: &str, v: Json) -> Json {
    let Json::Obj(kv) = base else { panic!("{key}: not an object") };
    let mut kv = kv.clone();
    match kv.iter_mut().find(|(k, _)| k == key) { Some(slot) => slot.1 = v, None => kv.push((key.to_string(), v)) }
    Json::Obj(kv)
}

/// The reply `r` to a `*defaults` op, as the page opens on it.
pub fn page_opening(op: &str, r: Json) -> Json {
    let t = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/sandbox/template.html")).unwrap();
    if !t.contains("const COOLING_OPENS = 1,") {
        assert!(t.contains("const COOLING_OPENS = 0,"), "the template's COOLING_OPENS is neither 0 nor 1");
        return r;
    }
    let reset = || Json::Str("reset".to_string());
    match op {
        "defaults" => with(&r, "cooling", Json::Int(1)),
        "fly_defaults" => { let d = with(r.at("design"), "cooling", Json::Int(1)); with(&with(&r, "cooling", reset()), "design", d) }
        "controls_defaults" => { let c = with(r.at("controls"), "cooling", reset()); with(&r, "controls", c) }
        "blade_defaults" => { let b = with(r.at("blades"), "cooling", reset()); with(&r, "blades", b) }
        _ => r,
    }
}
