# Rung 116 — THE MIXED EXHAUST FLOWN

**Code.** `rust/src/flown_mixed.rs` (the pipe, the outer search, the lit engine), with the cooled engine in `flown_two_cooling.rs` and `flown_two_cooling/mixed.rs`; the fan's opening
into the mixer is `mixer::bypass_flux`, met in `two_spool.rs`. The page: `sandbox_mixed_fly.rs`. **Gates and scoring:** `rust/tests/rung116.rs`, `rust/tests/sandbox_mixed_fly.rs`, the
browser check. **No panel** (as rungs 112 to 115).
**Anchor:** `docs/plans/rung116-anchor-mixed-flown.md`: sources, derivation, every prediction frozen before any code, § 5 the build record.

Rung 115 designed an engine whose bypass air joins the core's gas before one nozzle. Here that engine is built, its openings frozen, and throttled, flown elsewhere, cooled and lit.

> **THE HEADLINE — throttled back, the bypass air takes the room the core leaves.** The two streams share one pipe. When the core sends less gas, it needs less of the pipe, and the
> bypass air flows in; with two nozzles neither can use the other's opening. So the bypass ratio climbs one and a half to three times as far as with two nozzles (at 70 % throttle in cruise, bypass 2:
> +0.98 against +0.41). In cruise the stall danger then **moves from the fan to the HP compressor**, and the mixer's fuel saving **shrinks and can turn into a cost**.
> **DISCHARGES 115's "design point only". BOUNDS 31's pin: the LP turbine's pressure ratio moves with the nozzle choked, because the room behind the turbine does. CONFIRMS 104: its flow law decides the HP compressor's sign.**

**The surprise.** *Near idle the engine has two ways to run.* A slow core stream can also balance, with the bypass air taking nearly the whole pipe. Coming down in throttle the two balances
approach each other and meet, and there the engine stops running. The anchor said there was one.

## The device

**Frozen from the design run** (cooled: the cooled design's): `A6`, `A16` where the streams meet, and the nozzle's throat `A8` sized on the mixed gas.

* **At a held core Mach number into the pipe (`M6`)** the engine is rung 110's and 111's: the pipe's entry is the LP turbine's exit throat, and the fan blows through `A16` against the pressure there.
* **`M6` is one search outside it,** closed by the nozzle: what the throat passes must equal what arrives. Rung 115's mixer runs unchanged in between, and its two areas must come back.
* **The running balance is the faster one.** "Passes less arrives" falls through zero there and rises through zero at the slow, choked-down one. Where the top between them drops to zero the engine stops.
* **A trial that cannot run has a side, and is not an error.** Too slow: the turbine cannot drive its fan. Too fast: the bypass air at the speed of sound, or a choked pipe. Only the answer is judged.
* **Lit,** the throat reads the gas behind the afterburner. Opened by the rule, nothing ahead of the duct moves.
* **Refused in words:** below idle, the bypass air faster than sound, the afterburner's own limits, and the throttle slam (since built: rung 117).

## Reduce, and gates

| | gate | measured |
|---|---|---|
| 1 | at its design the flown engine is rung 115's, to 1e−7; cooled too | 4e−10; cooled 3.2e−9 |
| 2 | no mixer: rungs 110 to 114 unchanged | their suites pass; of the page's 724 older check requests one answers differently, the one that asked to fly a mixed exhaust (re-run on `main`, 2026-12-30) |
| 3 | **the equations written out again by hand**, perfect gas, to 1e−6 | 2.8e−9 (40 points) |
| 4 | the five openings and the one pressure, from the answer's own stations | 4e−10 |
| 5 | one running point, by a scan of `M6` | 48 points: 2 below idle, 11 with the second balance, one running point in the rest |
| 6 | bypass → 0 is the turbojet with the pipe's losses | falls in step with the bypass ratio, on four gases |
| 7 | NASA's printed mixed turbofan (TN D-6552), design and Mach 2.5: openings and pressure | within 3.8e−3 |
| 8, 9 | refusals in words; the whole engine's energy | reached by real points; 1.5e−11 of the fuel |

## Scored — frozen before the code

Sixteen engines at 11 km, Mach 0.8; two of the sixteen have no fan that runs (1700 K, bypass 1) and count as vacuous.

| | claim | hit / miss |
|---|---|---|
| P1 | cruise, 100 → 70 %: the bypass ratio rises at every step | 14 / 0 |
| P2 | by more than twice what two nozzles give | 5 / **9** |
| P3 | at 80 % the fan's pressure ratio is lower and its stall margin larger than with two nozzles | 14 / 0 |
| P4 | `pt16/pt5` rises in cruise; standing it has a top inside | 11 / 0 |
| P5 | two nozzles hold the LP turbine's ratio within 0.5 %, mixed it rises 5 % or more | 2 / **10** |
| P6 | the saving at the same thrust is smaller at 70 % than at 100 % | 14 / 0 |
| P7 | standing, bypass 8, 80 %: mixing costs fuel | 4 / 0 (3.5 to 7.5 %) |
| P8 | the TF30's measured bypass ratio (TM X-3568) within 0.08 at 88, 82 and 76 %, two nozzles under a third of the rise | **missed** |
| P9 | lit with the throat 5 % short: the bypass ratio falls and the fan nears stall | 11 / 0 (3 cannot light) |
| P10 | P1 on the cooled engine | 14 / 0 |

* **P2:** the larger the bypass ratio, the more a two-nozzle engine's climbs too. The factor runs from about 1.5 at bypass 8 to 3 at bypass 1.
* **P5:** the half about the mixed engine held everywhere (5.8 to 34 %). The half about two nozzles did not: their turbine drifts 0.3 to 1.3 %, and by up to 8 % once a nozzle unchokes.
* **P8, the check on a real engine, missed.** At 95, 88, 82, 76 and 71 % fan speed NASA measured 1.10, 1.18, 1.27, 1.36, 1.53. The mixed engine gives 1.107, 1.214, 1.322, 1.447, 1.569: 0.087 off at 76 %.
  Two nozzles give 1.099, 1.175, 1.249, 1.333, 1.403. The measured curve runs between the two, so **it does not tell them apart**, and the headline has no measurement behind it. The anchor's script, with constant gas properties and no charts, had fitted better.

## Readings

* **The saving fades:** at the same thrust, 2 to 10 % at full throttle in cruise becomes −5 to +3.6 % at 70 %.
* **The stall danger moves to the HP compressor** (found after the predictions; `the_stall_danger_moves_to_the_hp_compressor`). `π_c` 15, 1400 K, bypass 2, at 70 % in cruise: the fan's margin is 9.8 % against 8.1 %
  with two nozzles, the HP compressor's 17.9 % against 20.1 %. The weaker fan asks the LP turbine for a smaller expansion, so by rung 104's law its throat passes less, and that backs up on the HP shaft (as rung 91's air
  did). With the old pin the HP compressor would gain instead: 21.8 % against 20.6 %.
* **The fan's gain is a cruise result, well throttled back.** On the page's engine (`π_c` 10, 1500 K, thermally perfect, uncooled) within 200 K of full throttle the two engines' fans are level to about half a point.
  Standing still the fan gains nothing worth the name at bypass 1 and 2, and at 4 and 8 it is always a little nearer stall. The HP compressor is nearer in nearly every case.
* **Lit at bypass 2 in cruise:** 2.1 times the thrust with a throat 1.86 times as big at full throttle; 2.6 and 2.1 at 1250 K. Behind a throat held at its dry size the bypass ratio falls from 2 to about 0.9.

## Concessions

* **Steady throttles only.** The slam: BUILT BY RUNG 117, 2026-12-30. It also repaired the search here, which had missed running points within 4 K of idle.
* **Complete mixing at every throttle,** and the duct's and mixer's loss ratios held at their design values. NASA's program scales them with the flow.
* **The comparison with two nozzles** on the page is at the same throttle, which is not the same thrust; the scores above are at the same thrust.
* **No measurement checks the mixer's own part** in the rise of the bypass ratio (P8).
* **No variable mixer.** Real engines have used one to hold the streams level. The charts are representative shapes, not data.

## The page

*Fly it* takes a mixed design. Tiles: the bypass ratio, the two streams' pressure ratio, fuel per thrust and the fan's stall margin beside the same engine with two nozzles. Rows for each; stations 13, 16 and 6A in
the table and on the T–s diagram; the afterburner as on two shafts, here also on the equilibrium gas, which two nozzles' engine cannot light.
