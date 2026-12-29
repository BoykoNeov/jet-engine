# Rung 112 — THE COOLING AIR CHARGED: every engine on the sandbox page pays for the air that cools its turbine

**Code.** The model: `rust/src/charged_cooling.rs` (one-shaft design point; the mixers, the stages, the shares),
`charged_two_shaft.rs` (two-shaft design point and the turbofan), `flown_cooling.rs` and `flown_two_cooling.rs` (off design
and in a slam), `cooled_afterburner.rs`, `charged_rig.rs` / `charged_steady.rs` / `charged_fixed.rs` (the engines of
*Controls*, *Size the blades* and *Cool the turbine*). The page: `sandbox_cooled_design.rs`, `sandbox_cooled_fly.rs`,
`sandbox_cooled_slam.rs`, and the switch in each view's own module. **Gates and scoring:** `rust/tests/rung112*.rs` (ten
files), `sandbox_cooled_*.rs`, `sandbox_*_charged.rs`, `sandbox_cooling.rs`. **No panel:** D12 keeps the command line where it
was, so this rung is the exception to "one panel per rung". **Anchor:** `docs/plans/rung112-anchor-cooling-charged.md` — the
decisions D7–D46, the derivation (§ 3) and the bars (§ 4), committed before any rung-112 code; its §§ 8–21 are the
build record with every measurement. "§" below means the anchor's.

Since rung 91 the model could bleed air to cool the turbine and since rung 93 it knew how much the metal needs, but only
one view paid for it. Everywhere else the turbine ran uncooled at temperatures its metal could not survive: the *Design*
view's first vanes need air from about 997 K, and the page opens at 1500 K.

> **THE HEADLINE — an engine cut for its cooling air is not an engine that has it added.** The same 3.55 + 2.12 % of air on
> the *Controls* engine (§ 16's slam): with the throats cut for it the flow coefficients are the uncooled engine's
> (0.736 / 0.862 against 0.736 / 0.861) and thrust falls from 615.1 to 587.8 N per kg/s; on throats cut without it (rung 91)
> they fall to 0.700 / 0.851 and thrust to 546.3. So rung 91's "dear in surge margin" and rung 93's crossing
> temperatures belong to an engine cooled afterwards. **BOUNDS 91 and 93.**

**The other two results.** *Dry, the charge costs thrust but saves fuel per thrust; with the afterburner lit it costs
both* (P1, P6): the air skipped the burner, and the afterburner must reheat it. *And air re-set to the metal's need helps
part throttle:* the cooled engine gives more thrust there than the same engine cooled for free (§ 13), because its throats were
cut with that air going round the burner; hand the air back and both shafts run faster.

## The device

* **How much air (D7, D10, D15, D27).** Every row of every stage takes the air that holds its metal at Gauntner's limit (rung
  93), found together because each row's air cools the gas the next one meets. A row below its limit takes none.
* **Two ways to hold it (D20):** *re-set* at every throttle and every instant (the default), or *fixed* at the design's
  shares, when the metal becomes a reading that can pass its limit.
* **Where it rejoins (D9, D18).** Through rung 91's two mixers per stage, now on all five gases. On the equilibrium gas the chemistry
  re-balances at each mixer, then freezes.
* **The spin-up (D22–D25).** The rotor brings its blades' air up to wheel speed: `q = (1 − k)·U²` per kg, `U² = Δh_stage/ψ`.
  Knobs: turbine stages (3), loading `ψ` (2), pre-swirl `k` (0.5).
* **The taps (D29–D36, D45).** Later vanes are fed from the lowest compressor stage 2 % above their pressure, on the HP
  compressor only; first vanes and every blade from the compressor's exit. Off design a tap that loses its 2 % switches
  to exit air. In a slam that valve is a state (it closes again at 2.5 %); a steady point is read as if arriving from design.
* **Two shafts (D42).** Bypass air or a fan ratio above 1 makes one HP stage and `n − 1` LP stages, all cooled as needed. The
  *Controls* family keeps rung 93's engine: one cooled HP stage.
* **The throats (D38)** are cut on the COOLED design, so *Fly it* returns to the *Design* view. Every pin gains the
  mass that joined in front of it (§ 3.5). *Cool the turbine* can still cut them uncooled (D40).
* **What the burner sees (D17)** does not change; its flows are `1 − Σε` of the compressor's.

**The page opens charged (D14); the model does not.** A request with no `cooling` key means off, a shared link always
names its switch, and one without it opens off (§ 21).

## Reduce

* **Switch off ⇒ the page before this rung**: native replies byte-identical at each part (§§ 13–19; the last part's 18 exceptions
  are uncooled runs that were wrong, § 19.3).
* **`build_turbojet(…).run` is untouched** (D12): rung 6 bit for bit; the command line, oracles and charts data stay.
* **No row needs air ⇒ the uncooled body, by dispatch** — on today's throats only if the design needs none either.
* **One stage, `k` = 1 ⇒ rung 91's one-block turbine**; on rung 91's own throats and shares the *Controls* plant is rung 91.
* **Uncooled throats, `k` = 1 ⇒ rung 93's *Cool the turbine* view**, byte for byte (574 replies).

## Gates (§ 4.1) and where each is held

| | gate | test |
|---|---|---|
| 1 | the reacting gas burning nothing is air | `rung112` `unburnt_products_are_air` |
| 2 | one stage's shares are rung 93's | `rung112` `one_stage_is_rung_93` |
| 3 | each shaft keeps work after its spin-up | checked at every design-point march, which refuses in words and then asserts that the shaft closes (`charged_cooling.rs`, `charged_two_shaft.rs`); no test drives that refusal |
| 4 | every mixer and the whole engine close in mass and energy | asserted in the mixers; `the_engines_energy_closes_on_every_gas` (`rung112`, `rung112_two_shaft`) |
| 5 | every dispatch path is reached | `no_air_is_todays_engine_and_every_path_is_reached`, and its two-shaft twin |
| 6 | the reduces above | `one_stage_without_spin_up_is_rung_91s_turbine`; `no_spin_up_on_rung_91s_engine_is_rung_91` (`_rig`, `_steady_rig`); `with_no_spin_up_and_rung93s_throats_it_is_rung93`; `off_the_charge_and_its_knobs_change_nothing` |
| 7 | flown at its design point it is the design | `flown_at_its_design_point_it_is_the_design`, `the_engine_returns_to_its_cooled_design`, `the_plant_returns_its_cooled_design`, `every_machine_returns_to_its_cooled_design` |
| 8 | a design needing no air flies as today | `a_cold_engine_is_todays_engine`, `no_air_is_todays_engine` |
| 9 | no step where a row's air begins | `air_begins_without_a_step` (one shaft and two), `nothing_jumps_where_the_first_row_starts_to_need_air` |
| 10 | the metal cap with re-set air is refused before any model call | `the_metal_knobs_mean_what_the_anchor_says` (the counter reads 0) |
| 11 | a point does not depend on its starting shares | `a_point_does_not_depend_on_where_its_shares_start`, `one_answer_from_every_start_and_refusals_in_words` |
| 12 | re-set metal sits at its limit | `every_row_is_held_and_every_tap_can_flow` and its twins |
| 13 | refusals in words | a refusal test in every `rung112*` family that refuses, `the_whole_zone_is_refused_as_the_valve` |
| 14 | the page is the model, and draws every stream | the browser check (`rust/sandbox-wasm/browser.mjs`), `the_cutaway_draws_the_charged_designs_own_stages` |

**A second route.** A hand-written perfect-gas engine that never calls the model agrees on the model's constants: air to
0.0001 points on one shaft and 3e−4 on two, thrust to 0.015 % and 0.025 % (§§ 8, 11).

## Scored — the bars as frozen; a miss is never re-barred

| | claim | score |
|---|---|---|
| P1 | dry: less thrust, less fuel per thrust | 116 of 116 |
| P2 | more turbine stages make cooling dearer | 16 of 16 |
| P3 | the spin-up is a small bill (`k` 0.5 → 1: +0.083 % thrust) | 9 of 9 |
| P4 | re-set against fixed: thrust sign flips at the design throttle | 6 of 6 |
| P4 | … and fuel per thrust the opposite way | **0 of 6** |
| P4 | … thrust 1 to 5 % lower at 1600 K | **miss**: 6.8 % |
| P4 | … fixed metal 40 to 160 K over per 100 K | 3 of 3 |
| P5 | *Cool the turbine* cut cooled: which way each technology leaves 1500 K | **21 of 24** |
| P6 | lit: the charge raises fuel per thrust, and costs under half the dry thrust | 36 of 36 |
| P7 | two shafts: a fan flips P1's sign at low temperature; the split turbine is cheaper to cool | 18 of 18 |
| P8 (a) | the exit-air valve steps the thrust by at most 0.3 % | **0 of 45** on the row as written; 9 of 45 on its other reading |
| P8 (b) | the zone with no steady state is at most 10 K wide | **36 of 45** as written; 45 of 45 on the other reading |
| P9 | the *Controls* slam's peak air: 7.47 to 7.65 % on four maps | 4 of 4 |
| P10 | charged thrust still rises to 2400 K, every technology | 52 of 52 |
| P11 (a) | the re-set slam takes at most 8× the fixed one (measured 4.9 to 5.7×) | 4 of 4 |
| Q1–Q5 | *Size the blades* (§ 17.2) | 5 of 5 |
| S1–S2 | *Cool the turbine*'s hottest burner (§ 18.2) | 2 of 2 |
| B1–B5 | the afterburner flown (§ 19.2) | 46 of 48: **B3 4 of 6** |
| N1–N5 | the *Burner* view's nozzle (§ 20.4) | 4 of 5: **N2 misses at 1900 K** |

P9 and P11 (a) were scored in the anchor; their tests print the numbers and hold looser bars.

**A full score is not a proof.** The hand route shares § 3's modelling choices, so a HIT says the code is the derivation,
not that the derivation is an engine.

**Why the misses missed.**
* **P4 and P8: a design-point slope carried to a flown engine.** A design holds its pressure ratio; a flown engine that sends
  more air round the burner loses some (10.35 against 11.22 at 1600 K). That outweighs the saving, so below the design
  throttle re-setting gives more thrust AND burns less per newton; and the switched row, on hotter air, needs up to 40 % more.
* **P5: a slope read on one sizing, used on another.** The crossings are where the engine's `Tt3` equals a fresh
  design's. Cut cooled, every technology starts level at 1500 K, so convection goes the way film does; cut uncooled, coated crosses at
  1931 K, not 1875.
* **B3: thrust read off the airflow.** Thrust is the jet's push less the drag of the air taken in, and losing air sheds drag.
* **N2: the moles were waved away.** Burning adds half a mole of gas per carbon; with that in, the size is right.

## What the engines show

Each row is its own view, nozzle and gas, against the SAME engine cooled for free. The three "opening design" bills differ
because the settings do; they are not to be merged.

| engine | air | thrust | fuel per thrust |
|---|---|---|---|
| *Design*, opening (two shafts), equilibrium gas | 6.72 % | −4.90 % | −1.91 % |
| *Design*, one shaft, equilibrium gas | 8.42 % | −6.03 % | −2.54 % |
| *Design*, bypass 6, equilibrium gas | 5.98 % | −4.84 % | −1.20 % |
| *Design*, opening, afterburner lit, equilibrium gas | 6.72 % | −1.56 % | +1.77 % |
| *Fly it*, opening at 1500 K, equilibrium gas | 6.72 % | −4.5 % | −2.4 % |
| … at 1100 K, re-set | 0.44 % | **+8.3 %** | −3.6 % |
| … at 1100 K, fixed | 6.72 % | −5.7 % | −1.2 % |
| … at 1700 K, re-set | 12.0 % | −16.9 % | −2.4 % |
| … at 1700 K, fixed (metal 157 K over) | 6.72 % | −4.1 % | −2.7 % |
| *Fly it*, opening, afterburner fitted, unlit, thermally perfect gas | — | −4.6 % | −2.2 % |

* **In a slam** (1100 → 1500 K in 0.5 τ, fuel metered, § 15) re-set air holds the metal through the overshoot, lowers the peak
  (two shafts 1738 → 1698 K, one shaft 1756 → 1698 K) and keeps the engine further from stall. Fixed air leaves the slam's shape
  alone and the metal 175 to 177 K over.
* **At the ends of the range.** Flying fast heats the coolant: the opening design takes 6.7 % of the air at Mach 0.85 and 23.1 % at
  Mach 2.5, where overall efficiency has turned down (`docs/sandbox/EXPERIMENTS.md`, experiment 5).
* **A turbofan can lose by it:** at bypass 6 and 1200 K the charge raises fuel per thrust by 1.5 to 1.7 % (P7).
* **Behind the turbine** the exhaust's nitric oxide is diluted, yet usually sits further above its equilibrium, because the
  jet is colder; 5 of 245 random engines go the other way (§ 20.5).

**Older faults found and fixed on the way** (§§ 15, 18–21): slams that crashed at a solver's trial point; a slam that could
start on the balance the shafts run away from; two-shaft afterburner runs refused as "a non-finite entropy"; the
*Burner* view reading a turbofan's jet as the turbojet's; a shared *Design* link that set the knobs and never ran them.

## Where it touches earlier rungs

* **91 — BOUNDED**: its stall-margin price is the price of adding air to a finished engine. Its identity (`k` = 1) stands.
* **93 — BOUNDED**: its crossings (1624 / 1672 / 1875 K) are its uncooled sizing's. The spin-up alone, on that sizing, moves
  coated's to 1931 K and leaves the others within 25 K. "Hotter still pays" is confirmed to 2400 K, on one shaft with real gases (P10).
* **31 — bounded a second time**: "`τ_t` is constant on the perfect gas" fails whenever a share moves (rung 91 found it on two shafts).
* **83, 84** — a tap on a whole compressor stage and a valve at its threshold are both steps inside a solve; a one-way
  rule and a named gap stand where a root may not exist.
* **102** — its lit engine at the rule's nozzle now pays more fuel per thrust for cooling, not less.

## Concessions

* **The cycle itself is still uncharged** (D12): `build_turbojet(…).run`, the command line and the charts page cool for free.
* **Gauntner as published (D26):** the blade's coolant is read at the extraction temperature, without the rotor-frame heating of
  unswirled air. The stage loading and pre-swirl are knobs, not derived; equal work per stage is assumed.
* **The metal answers at once.** Its own warm-up time is rung 37's clock, so a short overheating reads worse than it is.
* **The flow laws do not see air that joins between rows** (D39, D44): exact at the design point, and off by however much that
  air moves with the throttle when it is re-set.
* **The compressor's map does not see the taps:** the rear stages' unloading is not modelled.
* **Re-balancing at each mixer (D18) is an assumption**, and part of what the exhaust readings show.
* **Steps by design:** a tap moves by a whole stage as a design knob moves; the exit-air valve steps the thrust by up to 1.94 %
  on the near-rule designs; and it leaves throttles with no steady state, refused in words (near 1740 K on the opening design).
* **The two-shaft efficiency rule is chosen** (§ 3.3: two held efficiencies, not one): worth 0.05 % of the turbine-exit pressure on
  the opening design, 0.2 % at bypass 6.
* **Below choke, rung 102's dry-throat rule** leaves a standing engine with an afterburner about 5 % off its design speed.
* **Refused in words:** the slam of a turbofan (since built: rung 114), on the equilibrium gas, or with an afterburner fitted; the
  afterburner beside a fan or the vane law, and on two shafts on the equilibrium gas; the two-shaft vane law with a fan.
* **Open:** two random slams near 500 K, about half speed, with the HP vane's reaction law on, are refused where *Fly it* runs
  (§ 15); and on one shaft with re-set air a few settings take 10 to 40 s to say the cooling did not settle.
