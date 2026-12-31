# Rung 111 — THE TURBOFAN ON CHARTS: rung 110's flown turbofan with a fan chart, an HP-compressor chart and two stall margins

**Code:** the fan's chart lives INSIDE rung 39's cascade in `rust/src/two_spool.rs` (`try_fan_chart` — the fan's
efficiency loop, closed before the HP compressor's; `FanChart`; `pi_fan_at` — the fan's pressure ratio at any
`(n, φ)`; `try_cascade_map_at` — the cascade at a fixed `(Tt2, pt2, Tt4, f, pt4)`, rung 39's isolation).
`rust/src/flown_turbofan.rs`: `FlownTurbofan::with_charts` (one chart shape and one stall line per compressor),
`try_stall` → `FlownStall` (two `StallMargin`s, `PastStallLine` past a line, never a panic), `name_the_edge` (D7), and
`FlownPoint`'s chart readings (`n_fan_corr`, `phi_fan`, `n_hp_corr`, `phi_hp`). **Gates and scoring:**
`rust/tests/rung111.rs` (gates), `rust/tests/rung111_predictions_{0,2,6,10,6_default}.rs` (§ 3, one engine design each;
the checks in `common/fan_predictions.rs`). **Panel:** `print_fan_charts_table` (born in Rust, held to `rust/oracle/rust_owned/`; a change
detector only — its engine is § 3's (6, 1.6) equilibrium cell on the flow/flow pair, so the grid checks its numbers).
**Anchor:** `docs/plans/rung111-anchor-fan-charts.md`, committed before any rung-111 code.

Roadmap B1's last half; rung 110's first and last concessions (no maps; the edge of running gives a solver message).
The scope was the user's (memory `rung111-decisions`): this rung brings the charts, both stall margins, *Fly it* on
the one engine (steady) and the edge's real reason; **rung 114** brings the throttle slam on a turbofan (renumbered twice on 2026-12-07: rung 112 is the turbine cooling air charged, rung 113 real seconds). One chart
shape and one stall line EACH for the fan and the HP compressor; a bypass-0 engine with a fan ratio above 1 flies on
two shafts (rung 110's rule).

> **THE HEADLINE — a fan opens the street rung 39 kept one-way.** On charts, a 0.01 weaker fan LOWERS the HP
> compressor's pressure ratio at every fan point that runs (1 439 of 1 439; 6e−5 to 1.4e−3 of itself) at a fixed
> turbine entry — the anchor's reasoning: the LP turbine's fixed work is shared, a weaker fan blows less bypass air,
> each kilogram of core air takes more of it, the HP compressor starts hotter. Rung 39's bypass-0 engine hears its LP
> compressor only through the turbine charts' slope (≤ 2.4e−7; exactly 0 without it). And the charts move the
> standing low-throttle edge UP at high bypass (19 points the flat-chart engine still runs); at (10, 1.48), 900 K, the
> three chart pairs that still run have the fan past its stall line. **Not a headline:** the fan's cruise margin falls while its flow moves away from stall — the chart's
> form, measured (§ 3, P3).

## The device (anchor § 1)

Stations as rung 110. The fan's chart is rung 39's LP chart; the HP compressor's is rung 39's HP chart, unchanged.

* **D1 — the fan's chart is read at the fan face, for ALL the air (my call).** Corrected flow
  `m_fan = (1+α)·ṁ_core·√θ2/δ2`; the speed line's work is the mass-averaged rise `h_fan = (h25 + α·h13)/(1+α)` — the
  work the blade speed sets, whichever stream it goes to. Both references are re-captured at the fan face, so the design
  sits at `n = φ = 1`.
* **D2 — one island, two streams (my call):** the chart's efficiency drop `δη` is taken by both the root (core air) and
  the tip (bypass air). On a flat chart `δη ≡ 0`.
* **D3 — the fan's loop closes FIRST,** inside each pass of rung 39's cascade, before `Tt25` and the HP compressor's
  loop; at bypass 0 no fan loop is entered (rung 39's code path).
* **D4 — the turbines** on their charts' efficiency slope (rung 39), the fan's on the LP turbine.
* **D5 — the stall readings:** rung 41's constant-speed margin on each chart, the fan's through its mass-averaged
  efficiency `1/η_avg = (1/η_root + α/ηf)/(1+α)`, `α` held at the operating point.
* **D7 — the edge of running (the user's "real reason"):** where the flown turbofan refuses with "did not settle",
  the throttle is stepped down 1 K at a time (at most 50) to the first refusal that names a physical reason; that
  reason is reported in its own words first, then where it was found. A step that runs ends the search, and the
  solver's own words stand.
* **D6, D8, D9** (*Fly it* on the one engine; slam and afterburner at bypass 0; the page's refusals) — built on the page;
  see § *Fly it* on two shafts below.

**Built and found while building** (each a solver fact, not physics):
* **The fan's secant runs on the root's EFFICIENCY, not on the drop `δη`.** The anchor wrote "a secant on `δη`"; the
  secant's clamp is shaped for an efficiency, and stepping on the drop let it run out of passes (gate 5's first run
  panicked "the fan's chart did not settle"). Same fixed point, same check-first: a flat chart still returns on the
  first pass (gate 1 bit for bit).
* **Gate 6's bar is the loops' own, 1e−10, not the anchor's 1e−12** — see gate 6.

## Gates (anchor § 2) — measured

1. **Flat charts ARE rung 110:** 175 points, every station, thrust, `α`, `πf`, `πcH`, `f`, `ṁ` bit for bit (the
   shaft speeds are replaced, as rung 110's D8 promised; their gap is P5).
2. **Bypass 0 with charts IS rung 39's map matcher** (below choke, standing engine, idle refused — the switches the
   page's matcher carries): 162 points, bit for bit.
3. ***Fly it* at `α = 0, πf = 1` IS today's *Fly it*** — by routing: `sandbox_two_shaft::two_shafts` false sends a
   request down the unchanged one-shaft code. Because the opening design now flies two shafts, the page's request list
   keeps a ONE-shaft copy of every request built on the defaults (`check_one_shaft_copies`, appended last so every
   earlier request keeps its number), and the browser check compares those to the native model as before.
4. **The design reduce:** 135 cases (2 gases × designs × shape pairs), worst 8.0e−11 against rung 110's 1e−9.
5. **Two code paths, one engine:** an independent perfect-gas re-derivation in the test (closed-form gas, its own
   speed-line and split bisections, damped substitution instead of the secant) — 10 points over two shape pairs,
   6 with the core nozzle choked and 4 below choke: worst 9.0e−11 against 1e−8.
6. **One `π` per chart:** the stall reading at the operating `(n, φ)` reproduces `πf` and `πcH` — 540 points, worst
   3.3e−11 (fan), 1.1e−11 (HP). **MISS of the anchor's bar, re-barred in the open:** the anchor wrote 1e−12, below the
   solve it repeats — both efficiency loops stop at `|Δη| ≤ 1e−11` (rung 32's tolerance), and a reading at the operating
   point carries that residue into `π`. The bar is the loops' own, 1e−10; the test says so beside it.
7. **Continuity:** `α` 1e−9 within 1e−6 of `α` 0 on shaped charts, flying and standing — 81 points (refused pairs are
   printed, not skipped).
8. **Example 8-8** (rung 110's gate 5): unchanged and green.
9. **The edge is named** — on rung 110's `probe_dry` lines (3 gases × 2 loss sets × 7 designs built at cruise
   and standing × 5 flights = 420 lines; flat charts, as rung 110): **the 169 lines whose edge said "did not settle"
   all name a reason now; 0 left** (anchor: expected 0). Unchanged: 201 edges that already named a reason, 30 lines
   that fly to 400 K, 20 that do not fly at their design (rung 110's four). The rule found every
   reason exactly 1 K down. **What the 169 name:** 155 rung 97's (the nozzle cannot pass the LP turbine's flow); 13 rung 104's
   "the turbine flow law does not bracket" — the same physical stop (no LP-turbine expansion passes the flow) in a
   solver's words; **1 a chart wall** — the HP compressor's speed line has no root above the chart's floor (a tenth of
   design speed), on a lossless thermally perfect engine at 559 K, far below the page's throttles. Census frozen
   (`probe_edge_census`, ignored, ~18 min); four recorded lines, one per kind of reason plus one on the page's gas
   and losses, re-walked on every gate run (`gate9_recorded_edges_name_their_reason`).
10. **Refusals in words** — through the page's own request, each naming its reason
   (`tests/sandbox_two_shaft.rs` `gate10_two_shaft_refusals_in_words`, 5 cases): the afterburner on a turbofan, on the
   equilibrium gas, and fitted-unlit with the throat opened; the HP vane law with a fan; a fan stall line past the
   fan's chart. The slam on a turbofan (rung 114's) is refused in words while its bypass-0 twin slams two shafts
   (`tests/sandbox_two_slam.rs`). A fan past its stall line is a word, never a number (`a_fan_past_its_stall_line_is_a_word`).
11. **The page** — *Fly it* opens on the Design run's point (`gate11_two_shafts_open_on_the_design_point`: 3 gases ×
   3 designs, thrust, TSFC, every station, both charts at speed and flow 1, within 1e−6). The browser check flies the
   opening design on two shafts and compares to native (the tiles read the reply; throttling back slows both shafts and
   draws the running line on both charts; the two-shaft slam and the lit afterburner), and still flies the one-shaft
   engine at a fan pressure ratio of 1 (`check_one_shaft_copies`). The guide's experiments 9–11
   (`docs/sandbox/EXPERIMENTS.md`) were re-read on the two-shaft engine and are held to the model by
   `tests/sandbox_experiments.rs`.

## Scored (anchor § 3) — 4 642 HIT of 5 872; 378 of the misses are points that do not run

Grid: 2 gases × 5 designs × 9 (fan, HP) shape pairs × 3 flights × 7 throttles (900–1500 K), stall lines 0.65 —
1 890 points, **1 817 run, 73 refused.** Counts frozen at the first run (`assert_eq!`); a refused point scores as a
MISS of every claim that needed it (the anchor's rule), so each claim's misses are split below by CAUSE, and the split
is asserted too (the second run).

| | claim | HIT | MISS | of which refused | physics misses |
|---|---|---|---|---|---|
| P1 | a 0.01 weaker fan lowers `πcH` by ≥ 1e−4 at fixed `(Tt2, pt2, Tt4, f, pt4)` (fan designs) | 1 385 | 127 | 73 | 54, all LOWERED, under the bar |
| P1 | … and at bypass 0 a weaker LP compressor leaves `πcH` bit for bit | 0 | 378 | 0 | 378, all ≤ 2.4e−7 |
| P2a | cruise, fan nozzle choked: `φ_fan` does not fall per 100 K down | 226 | 108 | 0 | 108, all design (2, 3.46) |
| P2b | standing: `φ_fan` strictly falls per 100 K down | 359 | 73 | 73 | 0 |
| P3 | ≤ 1200 K, α ≥ 6: HP margin smaller in cruise, fan's standing | 179 | 253 | 37 | 216, the whole cruise half |
| P3 | bypass 0: the LP's margin smaller (rung 41) | 216 | 0 | 0 | 0 |
| P4 | 1500 → 900 K: the fan's corrected SPEED falls more than the HP's | 161 | 55 | 55 | 0 |
| P4 | … and its corrected FLOW | 89 | 127 | 55 | 72 |
| P5 | flat charts: the fan's chart speed within 0.005 of rung 110's similarity speed | 162 | 6 | 6 (flat) | 0 (worst 0.0019) |
| P5 | … the HP compressor's | 138 | 30 | 6 (flat) | 24 (worst 0.0071) |
| P6 | TSFC on shaped charts ≥ on flat charts | 1 727 | 73 | 73 | 0 |

Vacuity guards (P2a, P2b and both of P3's flights score cells): passed.

* **The refusals.** All 73 are STANDING at 900–1000 K, all in rung 97's words (the core nozzle cannot pass the LP
  turbine's flow against 101 325 Pa); none is the edge rule's (D7). **54 of them the flat-chart engine refuses too** —
  rung 110's own standing edge: (2, 3.46) at 1000 and 900 K, (6, 1.81) at 900 K, both gases, every shape pair. **The
  other 19 only the shaped charts refuse:** (10, 1.48) at 900 K (on the thermally perfect gas the 6 pairs whose HP
  chart is pressure- or tilt-shaped, on the equilibrium gas all 9) and (6, 1.6) at 900 K on the equilibrium gas (the 4 pairs with a pressure or tilted shape on both
  charts). So a chart that loses efficiency off its design moves the standing low-throttle edge UP. And on the three
  (10, 1.48) pairs that still run there, the fan is PAST its stall line (`φ_fan` 0.63–0.65 against 0.65): standing at
  high bypass, the fan reaches its stall line where the engine stops running.
* **P1 — the second arrow is real, in sign at EVERY fan point that runs (1 439 of 1 439).** A 0.01 weaker fan lowers
  the HP compressor's pressure ratio by 6.3e−5 to 1.45e−3 of itself (the anchor estimated 1e−3 at α 6 in cruise;
  (6, 1.81) measures 8.1e−4 at 1500 K). The 54 under the 1e−4 bar are (10, 1.48) and (6, 1.6) in cruise at the lowest
  throttles. **Its bypass-0 half MISSED on the anchor's own oversight:** the changes (1e−8 to 2.4e−7) come through
  the TURBINE charts' efficiency slope — rung 39's spec already says its one-way street is exact only with flat turbine
  charts. A test (`p1_at_bypass_zero_the_arrow_is_the_turbine_chart`, 72 points) sets that slope to 0 and the change is
  exactly 0.0; with it, worst 2.4e−7 — against the fan's 6.3e−5 to 1.45e−3 (different designs; at least
  two decades apart).
* **P2a's 108 are all design (2, 3.46):** its fan's `φ` falls in cruise even with its nozzle choked — the fan face
  carries the core air too, and at bypass 2 the core's falling flow outweighs the bypass's held flow (the fan behaves
  like a booster; rung 110's P6 met the same design). At α ≥ 6 the fan's `φ` RISES in cruise (to 1.14–1.30 at 900 K),
  as predicted.
* **P3's cruise half is a coordinate trap, not a finding about the engine.** In cruise the FAN always has the smaller
  margin; the HP compressor never binds. But the two margins sit on different charts: the same 0.65 stall line gives the
  fan 0.076–0.113 at design and the HP compressor 0.31–0.34 (the flow-shaped charts). Comparing a margin LEVEL across
  two compressors compares the knob settings (rung 53: a margin is a distance in a coordinate). Inside the fan's chart
  there is a TREND, and it is **the chart's form, not the fan's doing:** at every α ≥ 6 design, in cruise the fan's `φ`
  moves AWAY from its stall line (1.0 → 1.14–1.30 at 900 K, on all 54 lines: 2 gases × 3 designs × 9 pairs) while its
  margin FALLS (e.g. (6, 1.81): 0.113 → 0.068). The chart's whole rise scales with `ψ(φ)·n²` (rung 32), so at a held
  `φ` the pressure headroom to the stall line shrinks with `n²`: held at design `φ`, the 900 K margin is within 0.03 of
  `n²` times the design margin on every line. The fan's move in `φ` then wins back 27–66 % of what slowing alone costs
  (`p3_the_cruise_margin_fall_is_the_speed_lines_n_squared`, 54 lines; the advisor's check). So moving away from stall
  DOES buy margin; the speed line's flattening costs more. On a measured map the race could go either way.
  Standing, the fan has the smaller margin at every
  point that runs (179 of 179). At bypass 0 the LP binds everywhere (216 of 216), as rung 41.
* **P4's 72 flow misses** are (10, 1.48) and (6, 1.6) in cruise and climb, every shape pair and gas: the fan's
  corrected flow falls only to 0.74–0.76 (cruise) while the HP's falls to 0.64–0.69 — the choked fan nozzle holds the
  bypass air up (P2's mechanism). The anchor named exactly this risk. The speed half hits wherever the engine runs.
* **P5:** the fan's chart speed matches rung 110's similarity speed to 0.0019 everywhere it runs; the HP compressor's
  is off by more than 0.005 at 24 points (worst 0.0071) — always the CHART's speed above the similarity's, on both gases alike, at (2, 3.46) (14), (6, 1.81) (8) and (6, 1.6)
  (2), at 900–1200 K. A flat chart's speed reads the TEMPERATURE rise (`τ − 1 ∝ n²` at the corrected speed, so
  `N² ∝ ΔT`), the similarity the ENTHALPY rise (`N² ∝ cp̄·ΔT` at a held efficiency): `n_chart²/n_sim² = cp̄_design/cp̄`,
  above 1 where the HP compressor runs cooler than at design (the sign every miss shows; the size per design is not
  derived here). The fan's temperature rise is small, so its drift stays under 0.002.
* **P6:** wherever both engines run, a shaped chart never lowers the fuel per thrust (1 727 of 1 727).

## *Fly it* on two shafts (D6, D8, D9) — the page half

**Code:** `rust/src/sandbox_two_shaft.rs` (the steady point, its reply, the refusals), `rust/src/sandbox_two_slam.rs`
(the slam and the afterburner), the page `docs/sandbox/template.html`. **Gates:** `rust/tests/sandbox_two_slam.rs`
and the browser check (`rust/sandbox-wasm/browser.mjs`).

* **Speed.** A bypass-0 point first took seconds: the free-LP re-solve of rung 39's joint loop crawled at rounding noise
  up to its pass cap. `TwoSpoolCore::fast_joint` (off by default, so the oracle and rungs 38–111 stay bit for bit) is
  turned on only in the page's engine. Census on against off: no point changed class, thrust within 9e−8 relative.
  A point now takes 20–170 ms at bypass 0, 0.1–0.7 s with a fan (native). A refusal at the very edge of running still
  walks ~50 passes (~1.7 s): a genuine search for a root that is not there, kept because a faster stop would give
  other words.
* **The slam on two shafts (D8)** is the *Controls* view's march — rung 40 for the temperature-commanded run, rung 43
  for the fuel-metered one — on a plant built from *Fly it*'s own engine (the same split, maps, stall lines, vane law
  and switches). Both shafts get the same response time (`ρ = 1`; the model has no rotor inertias), so time is in the
  HP shaft's `τ`. Stops are classified by the Controls view's rules (lean, rich, low speed, flame-out). **Gates:** the
  slam's two endpoints ARE *Fly it*'s steady points (≤ 1.4e−10, both gases, cruise and standing, other chart shapes and
  the vane law); every recorded point re-read, and the replay, bit for bit. A turbofan's slam is refused in words
  (rung 114).
* **The afterburner on two shafts (D8)** is rung 102 Part C's plant held lit (`w = 1`) or fitted unlit, at a steady
  point; the station table is rebuilt from the solve (rung 39's rebuild and the plant's own nozzle relation) and
  gated against it (station 7 and the thrust to 1e−8). **Gates:** lit, the nozzle opened by the rule, at its own design
  point IS the Design view's lit run (perfect gas 4e−16, thermally perfect 5e−11); matched, the shafts stay where the
  dry engine runs (1e−9); held at the dry throat, lighting lowers thrust and slows both shafts (at cruise, 1500 K,
  perfect gas: 13.9 → 11.1 kN, speeds 100/100 → 78/81 %). Standing at 1200 K on the perfect gas, the held lit engine
  has no running point and is refused in the afterburner's own words.
* **Refused in words:** the afterburner on the equilibrium gas (its second burn needs a gas the model builds only for
  the one-shaft engine), and fitted-unlit with the throat opened (on two shafts the throat opens with the light-off).
* **A crash found:** rung 40's compressor closure inverted enthalpy with the PANICKING table lookup; a trial far off the
  line (the lit afterburner at Mach 1.4) left the tables and killed the request. It now uses the fallible twin, as rung
  43's closure already did — identical wherever it succeeds.

## Concessions

* **Representative charts only** — no measured map (roadmap B4). Each stall line is a knob; § 3 sets both at 0.65.
* **D1–D2 are conventions:** one island for both fan streams; the speed line on the mass-averaged work.
* **Stall margins are not comparable across the two compressors** (§ 3, P3): the same stall-line setting sits at a
  different distance on each chart, so "which compressor is nearest stall" reads the settings.
* **A margin's trend with the throttle is mostly the chart family's `n²`** (§ 3, P3): rung 32's speed line makes the
  pressure headroom scale with the speed squared, so on these charts every margin falls as the throttle comes back,
  whatever the flow does. The "which way it moves" readings are representative, not the engine's.
* **No turbofan slam** (BUILT BY RUNG 114, 2026-12-29); no afterburner with a fan; separate exhausts only (mixed and flown, with an afterburner: BUILT BY RUNG 116, 2026-12-30).
* **The two shafts share one response time** in the slam (`ρ = 1`): the model has no rotor inertias, so which shaft
  lags more is not something it can say.
* **No afterburner on two shafts on the equilibrium gas** (refused, see above).
* **The edge rule names the next refusal down, in that refusal's own words** — 14 of the 169 are solver words for a
  stop (13 the LP turbine's flow law, 1 the chart's speed floor). A page reading them must word them plainly.
* **Gate 9 ran on flat charts** (rung 110's census, as the anchor wrote it). On shaped charts the edge moves (§ 3's
  19 chart-only refusals); the rule is the same code path, not separately censused.
* **§ 3's P5 explanation is derived in sign, not in size** (the flat chart's temperature rise against the similarity's
  enthalpy rise).
