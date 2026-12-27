//! RUNG 112, part 8 on the page — *Size the blades* with the turbine's cooling air charged (anchor § 17). The steady solve's
//! own gates are `tests/rung112_steady_rig.rs`.

use std::panic::{catch_unwind, AssertUnwindSafe};

use turbojet::blade_speed::{BladeKnobs, Lever, SHAPES};
use turbojet::flown_cooling::Shares;
use turbojet::hp_vane::HpVane;
use turbojet::sandbox::call;
use turbojet::sandbox_blades::{check_cooled_requests, lever_grid, lever_json, lever_words, size_json, BladeGas, BladeSettings};
use turbojet::turbine_law::TurbineLaw;
use turbojet::two_spool::Spool;
use turbojet::visuals::Json;

const ON: [Option<Shares>; 2] = [Some(Shares::ReSet), Some(Shares::Fixed)];
fn d() -> BladeSettings { BladeSettings::defaults() }
fn num(j: &Json, k: &str) -> f64 { match j.get(k) { Some(Json::Float(x)) => *x, o => panic!("no number {k}: {o:?}") } }
fn text(j: &Json, k: &str) -> String { match j.get(k) { Some(Json::Str(s)) => s.clone(), o => panic!("no text {k}: {o:?}") } }
fn ran(j: &Json) -> bool { j.get("ok") == Some(&Json::Int(1)) }

/// Q1: charging the turbine moves nothing about the compressor blades — every sizing number and both staircases, bit for bit.
#[test]
fn the_sizing_does_not_move() {
    for gas in BladeGas::ALL {
        for shape in 0..SHAPES.len() {
            let s = BladeSettings { gas, shape, lp: BladeKnobs { lambda: 0.5, ..d().lp }, ..d() };
            let bare = size_json(&s).unwrap();
            assert!(bare.get("cooling").is_none());
            for cooling in ON {
                let j = size_json(&BladeSettings { cooling, ..s }).unwrap();
                for k in ["lp", "hp", "levels", "stair_lp", "stair_hp", "flight"] {
                    assert_eq!(bare.get(k).unwrap().dump_compact(), j.get(k).unwrap().dump_compact(), "{gas:?} {} {k}", SHAPES[shape]);
                }
                let c = j.get("cooling").unwrap();
                assert!(num(c, "design_vane") > 0.02 && num(c, "design_blade") > 0.01 && num(c, "blade_speed") > 200.0);
            }
        }
    }
}

/// Q3–Q5 and the metal, at the opening settings: printed for the anchor, the signs held here.
#[test]
fn what_the_charge_does_to_the_lever_chart() {
    let mut flips = 0;
    for shape in 0..SHAPES.len() {
        let s = BladeSettings { shape, ..d() };
        for tt4 in lever_grid(&s) {
            let bare = lever_json(&s, tt4).unwrap();
            if !ran(&bare) { println!("{} {tt4}: {}", SHAPES[shape], text(&bare, "reason")); continue }
            for cooling in ON {
                let j = lever_json(&BladeSettings { cooling, ..s }, tt4).unwrap();
                assert!(ran(&j), "{} {tt4} {cooling:?}: {j:?}", SHAPES[shape]);
                let row = |j: &Json| ["n_lp_bare", "n_hp_bare", "n_lp", "n_hp"].map(|k| 100.0 * num(j, k));
                let (a, b) = (row(&bare), row(&j));
                let flip = ["verdict_lp", "verdict_hp"].iter().any(|k| text(&bare, k) != text(&j, k));
                flips += flip as usize;
                println!("{} {tt4} {cooling:?}: bare speeds {:.2}/{:.2} -> {:.2}/{:.2}; lever {:.2}/{:.2} -> {:.2}/{:.2}; travel {:.4} -> {:.4}; air {:.2}+{:.2} %; metal {:.0}/{:.0}{}",
                         SHAPES[shape], a[0], a[1], b[0], b[1], a[2], a[3], b[2], b[3], num(&bare, "travel"), num(&j, "travel"),
                         100.0 * num(&j, "cool_vane"), 100.0 * num(&j, "cool_blade"), num(&j, "metal_vane"), num(&j, "metal_blade"),
                         if flip { format!("  FLIP {}/{} (reached {:?}) -> {}/{} (reached {:?})", text(&bare, "verdict_lp"), text(&bare, "verdict_hp"),
                                           bare.get("reached"), text(&j, "verdict_lp"), text(&j, "verdict_hp"), j.get("reached")) } else { String::new() });
            }
        }
    }
    println!("verdict flips: {flips}");
}

/// One charged request beside its uncooled twin: where the uncooled engine answers, the charged one answers in numbers or in
/// this view's own words, never by a panic the uncooled one does not share; re-set, no metal is over its limit.
#[derive(Default)]
struct Smoke { bad: Vec<String>, answered: usize, refused: usize, only_charged: usize }

impl Smoke {
    fn ask(&mut self, s: BladeSettings, tt4: f64) {
        let ask = |s: &BladeSettings| catch_unwind(AssertUnwindSafe(|| lever_json(s, tt4))).ok();
        let bare = ask(&BladeSettings { cooling: None, ..s });
        let Some(j) = ask(&s) else {
            if bare.is_some() { self.bad.push(format!("PANIC {s:?} at {tt4}")) }
            return;
        };
        self.answered += 1;
        let words = match j {
            Ok(j) if ran(&j) => {
                assert!(["n_lp", "n_hp", "metal_vane", "metal_blade"].iter().all(|k| num(&j, k).is_finite()));
                let over = (num(&j, "metal_vane") - s.limit().vane).max(num(&j, "metal_blade") - s.limit().blade);
                if s.cooling == Some(Shares::ReSet) && over > 1e-5 { self.bad.push(format!("{over} K over: {s:?} at {tt4}")) }
                return;
            }
            Ok(j) => text(&j, "reason"),
            Err(e) => e.0,
        };
        self.refused += 1;
        if matches!(bare, Some(Ok(ref b)) if ran(b)) { self.only_charged += 1; println!("only when charged: {:.70}", words) }
        // A solve that gives up is a bug to find, not a throttle to refuse. So is air as hot as the metal's limit BELOW the design's
        // throttle: 2000 random designs have none, and the ones seen were trial passes, not the engine.
        if words.contains("no running point the model can find") || words.starts_with("At this throttle the compressor delivers air as hot") { self.bad.push(format!("gave up: {s:?} at {tt4}")) }
        if words.contains("rung-") { self.bad.push(format!("no plain words: {words}")) }
    }
    fn done(self) {
        println!("{} answered, {} of them refused, {} of those only when charged", self.answered, self.refused, self.only_charged);
        assert!(self.bad.is_empty(), "{} bad:\n{}", self.bad.len(), self.bad.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
    }
}

/// Every lever, spool and shape under both turbine laws, at four throttles.
fn every_switch(cooling: Option<Shares>) {
    let mut t = Smoke::default();
    for shape in 0..SHAPES.len() {
        for lever in [Lever::Lumped, Lever::AllRows, Lever::FrontRow] {
            for spool in [Spool::Lp, Spool::Hp] {
                for (turbine, hp_vane) in [(TurbineLaw::default(), HpVane::default()), (TurbineLaw::Pin, HpVane::Rows { reaction: 0.5 })] {
                    for tt4 in [700.0, 1000.0, 1250.0, 1500.0] {
                        t.ask(BladeSettings { cooling, shape, lever, spool, turbine, hp_vane, ..d() }, tt4);
                    }
                }
            }
        }
    }
    t.done();
}

/// 200 random designs over the page's slider box (a fixed xorshift, so a failure can be run again).
fn random_designs(cooling: Option<Shares>, seed: u64) {
    let mut x = seed;
    let mut u = || { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x >> 11) as f64 / (1u64 << 53) as f64 };
    let mut t = Smoke::default();
    for k in 0..200 {
        let (tt4, shape) = (1000.0 + 1000.0 * u(), (5.0 * u()) as usize);
        let s = BladeSettings { cooling, pi_lpc: 1.2 + 6.8 * u(), pi_hpc: 1.5 + 18.5 * u(), tt4, shape,
                                cool_loading: 1.0 + 3.0 * u(), cool_pre_swirl: u(), metal_tech: (4.0 * u()) as usize,
                                metal_year: 1950.0 + 80.0 * u(), metal_life: 10f64.powf(2.0 + 4.0 * u()),
                                gas: if k % 40 == 0 { BladeGas::ThermallyPerfect } else { BladeGas::Perfect }, ..d() };
        t.ask(s, tt4 * (0.6 + 0.4 * u()));
    }
    t.done();
}

#[test]
fn every_switch_runs_beside_re_set_air() { every_switch(ON[0]) }
#[test]
fn every_switch_runs_beside_held_air() { every_switch(ON[1]) }
#[test]
fn random_designs_with_re_set_air() { random_designs(ON[0], 0x9E37_79B9_7F4A_7C15) }
#[test]
fn random_designs_with_held_air() { random_designs(ON[1], 0xD1B5_4A32_D192_ED03) }

/// The page's own list: what runs, what is refused, and in whose words; the settings read back what they write.
#[test]
fn the_check_requests_and_the_settings() {
    let r: Vec<Json> = check_cooled_requests().iter().map(|q| Json::parse(&call(q))).collect();
    let ok: Vec<bool> = r.iter().map(ran).collect();
    for (k, j) in r.iter().enumerate() { if !ok[k] { println!("{k}: {}", text(j, "reason")) } }
    assert_eq!(ok, [vec![true; 13], vec![false; 2]].concat());
    assert!(text(&r[13], "reason").contains("stage loading must be between 1 and 4"));
    assert!(text(&r[14], "reason").contains("cooling air charged"));
    let plain = d().to_json();
    assert!(["cooling", "cool_loading", "cool_pre_swirl", "metal_tech", "metal_year", "metal_life"].iter().all(|k| plain.get(k).is_none()));
    let s = BladeSettings { cooling: ON[1], cool_loading: 1.5, cool_pre_swirl: 0.25, metal_tech: 3, metal_year: 2010.0, metal_life: 500.0, ..d() };
    assert_eq!(BladeSettings::from_json(&s.to_json()).unwrap(), s);
    for m in ["rung-112: the charged steady point did not settle at Tt4=1", "rung-112: at 1500 K holding the metal"] {
        assert!(!lever_words(m).contains("rung-"));
    }
}
