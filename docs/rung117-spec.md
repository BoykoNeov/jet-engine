# Rung 117 — THE MIXED EXHAUST SLAMMED

**Code.** `rust/src/mixed_slam.rs` (the pipe met at held shaft speeds, the plant), called from rung 40's and rung 43's instants through `TwoSpoolCore::exhaust`; the split of the air against a held pressure is in
`fan_transient.rs`, the two shafts' balance in `unchoked_lp.rs`. Cooled: `flown_two_cooling.rs`, `flown_two_cooling/mixed.rs`. The page: `sandbox_two_slam.rs`, `sandbox_cooled_slam.rs`, `sandbox_seconds.rs`,
`sandbox_mixed_fly.rs`. **Gates and scoring:** `rust/tests/rung117.rs`, `rust/tests/rung117_grid_{1,2,4,8}.rs` and `rust/tests/rung117_near_idle_{1,2,4,8}.rs` (one per bypass ratio, on `common/grid.rs` and `common/near_idle.rs`), `rust/tests/sandbox_mixed_fly.rs`, the browser check. **No panel** (as rungs 112 to 116).
**Anchor:** `docs/plans/rung117-anchor-mixed-slam.md`: derivation, every prediction frozen before any code, § 5 the build record.

Rung 116 flies the mixed engine at steady throttles; rung 114 slams a turbofan with two nozzles. This rung puts the shared pipe inside the march.

> **THE HEADLINE — slammed, the bypass air takes the room the lagging core has not filled, so the fan is spared and the core's compressor pays.** Opening the throttle in cruise at bypass 2, the bypass ratio runs 0.75 above its
> steady value, against 0.39 with two nozzles. The fan strays half as far toward stall (flow coefficient −0.028 against −0.057), and the HP compressor 27 to 39 % further (−0.120 against −0.087).
> The HP half held in all 12 cruise cells; the fan's relief is a cruise result, from bypass 2 up.
> **DISCHARGES 116's "steady throttles only". EXTENDS 116's headline to the slam; CONFIRMS 104 (its flow law is what charges the HP compressor) and 114's turned direction. BOUNDS 45: the lowest fan flow coefficient does feel the shafts' weights at bypass 1 and 2.**

**The surprise.** *The mixed engine overshoots hotter, by 12 to 154 K.* I had predicted the same peak within 30 K. As in rung 114, the same two temperatures are a bigger move on it.

## The device

* **The shaft speeds are held, so the search is over the pressure the two streams meet at.** At a trial pressure the engine ahead of the pipe is rung 114's, with both its openings blowing into a room at that pressure.
  Rung 116's search ran over the core's Mach number into the pipe; here that is an output.
* **The nozzle closes it:** what the throat passes over what arrives, less one, rises with the pressure and crosses zero once.
* **A trial that cannot run has a side.** Pressure too high: nothing gets into the pipe. Too low: a stream at the speed of sound, a choked pipe, or a fan asked for more air than its chart holds. Any other failure is the engine's own and is reported.
* **Rungs 40 and 43's marches run on it unchanged,** temperature commanded or fuel metered, equal shafts or each at its own weight (rung 113), cooled (rung 112) or not.
* **Refused in words:** a slam with an afterburner fitted, and on the equilibrium gas, as with two nozzles.

## Reduce, and gates

| | gate | measured |
|---|---|---|
| 1 | at a steady point's speeds the instant is rung 116's point, four gases and bypass 1 to 8, temperature given or fuel metered, to 1e−8 | 144 points, 1.5e−9; metered 1.5e−10 |
| 2 | no mixer: rungs 40 to 116 unchanged | their suites pass |
| 3 | **the equations written out again by hand**, perfect gas, shafts out of balance | 63 instants, 1.1e−10; the nozzle unchoked in 27 |
| 4 | one root, by a scan of the pressure | 216 scans, one crossing each |
| 5 | refusals in words | reached by real points |
| 6 | half the time step; a search started cold or warm | 4.9e−5 at worst (`ρ` 10, fuel); 5.5e−11 |
| 7 | the cooled instant: steady points, started cold or warm, and with no air the uncooled one | 7.4e−10; 1.7e−10; exactly 0 |
| 8 | the whole engine's energy, shafts out of balance | 7.8e−9; cooled 1.7e−11 |

## Scored — frozen before the code

`π_c` 10, 1500 K in cruise (Mach 0.85), bypass 1, 2, 4, 8 with rung 115's best fan, three chart shapes, 1100 → 1500 K in 0.5 `τ` and back, equal shafts; beside the same engine and fan with two nozzles. No cell was vacuous.

| | claim | hit / miss |
|---|---|---|
| Q1 | cruise, opening: the fan strays further toward stall than with two nozzles | 1 / **11** |
| Q2 | and closing, further from it | 0 / **12** |
| Q3 | cruise, opening: the fan strays away from stall at bypass 8, toward it at 1 and 2 | 9 / 0 |
| Q4 | the HP compressor strays toward stall opening, away closing, both flights | 48 / 0 |
| Q5 | in cruise, opening, further than with two nozzles | 12 / 0 |
| Q6 | the bypass ratio lags high opening, low closing; in cruise by more than with two nozzles | 48 / 0; 24 / 0 |
| Q7 | fuel metered: the peak temperature within 30 K of two nozzles' | 3 / **21** |
| Q8 | and the time to 90 % of the thrust change within 15 % | 24 / 0 (from 0.9 % sooner to 7.2 % later) |
| Q9 | fuel metered, cruise: `ρ` from 0.5 to 2 moves the lowest fan flow coefficient by under 2 % | 6 / **6** |
| Q10 | no run is stopped by the mixer | 72 / 0 |
| Q11 | the second, slow balance near idle is one the shafts run away from | 24 found, all so |

* **Q1, Q2 had the wrong term winning.** The derivation let the hot gas crowd the fan's air out of the shared nozzle. It does; the room the lagging core leaves in the pipe is worth more. At bypass 1 the two about cancel (−0.0941 against −0.0969).
* **Q7:** matched on how far the *fuel* has to rise, 62 to 64 % of the extra heat is still there; matched on how far the *core air* has to rise, the two-nozzle engine is the hotter one. The bigger move
  brackets the difference; neither measure alone explains it.
* **Q9:** rung 45's rule holds at bypass 4 and 8 and fails at 1 and 2, by up to 4.3 %: a heavier LP shaft there costs the fan margin.

## Readings

* **Why the HP compressor pays.** With rung 104's flow law swapped for the old pin (the LP turbine's throat always choked), its excess over two nozzles falls from 0.024 to 0.004 at bypass 1 and from 0.033 to nothing at bypass 2, while the
  fan keeps its relief. The room fills with bypass air, the LP turbine expands less, and by the law its throat passes less.
* **Standing still the fan is not spared** at bypass 4 and 8: it strays further than with two nozzles (−0.061 against −0.050; −0.082 against −0.057).
* **The second balance** of rung 116 is a point to fall from: one of the two rates there grows. Behind the bypass 8 fan in cruise the steady scan also crosses at Mach 0.08 to 0.09, and there the shafts reach no instant, because the fan would run past
  the end of its chart. It is listed, not counted.

## A repair in rung 116

Checking Q11 found throttles just above idle where rung 116's steady search said the engine does not run, and it does (bypass 4, standing, 921 K; it ran at 920 and 922.5). The stretch of core speeds
at which it runs is narrower there than the search's step, which passed over it. The search now looks back when its reading's climb slows to under half. Gate: `no_hole_above_idle_*`, every 0.75 K for 12 K above idle, and nothing just below it; it fails with the repair taken out.

## Concessions

* **No air is stored,** in the bypass duct least of all. Here the duct couples the fan to the core, so its filling (some 20 ms, an estimate) would soften the first instants.
* **Mixing is complete at every instant,** and the duct's and mixer's loss ratios are held.
* **A trial fan past the end of its chart stands at that end** to give the search a side; no answer is taken from there.
* **No measurement** of a mixed engine's slam was found to check against. No fuel limiter on *Fly it*'s slam. The seconds are the rotors' share only (rung 113). The charts are representative shapes.
* **Cost:** about seven times the two-nozzle slam uncooled; cooled, about 35 ms a time step.

## The page

*Fly it*'s throttle slam runs for a mixed design, cooled or not. The chart gains *Fan air against core gas* (the two streams' total pressures where they meet), the table that ratio's range and the bypass air's fastest entry. A run the pipe ends says so.
