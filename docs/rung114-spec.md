# Rung 114 — THE THROTTLE SLAM ON A TURBOFAN

**Code.** `rust/src/fan_transient.rs` (how the air splits at one instant, the plant's constructor), called from rung 40's and rung 43's closures, thrust tail and
shaft powers. Cooled: `flown_two_cooling.rs`. The fan's weight: `rotor_inertia::try_two_shaft`. The page: `sandbox_two_slam.rs`, `sandbox_cooled_slam.rs`,
`sandbox_seconds.rs`. **Gates and scoring:** `rust/tests/rung114.rs`, the browser check. **No panel** (as rungs 112 and 113).
**Anchor:** `docs/plans/rung114-anchor-turbofan-slam.md`: sources, derivation, every prediction frozen before any code, § 5 the build record.

Rung 111 flies a turbofan at steady points on two shafts. Rungs 40 and 43 march two shafts in time, with no fan. This rung puts them together.

> **THE HEADLINE — a fan is slammed by its shaft, and its shaft is slow.** Beside the core compressor the fan's own stall danger shrinks, and in cruise it changes
> direction: against its steady line, opening the throttle moves the fan AWAY from stall and closing it moves it toward. The price is time. The fan makes most of the push and answers with the LP
> shaft, so by its rotors' weights (`ρ` 4.79 at bypass 6, `π_f` 1.81) the thrust takes **1.49 s** to come 90 % of the way, against **0.41 s** for the opening
> engine, which has no fan (fuel metered, 1100 → 1500 K in 0.5 τ, cruise; each shaft at its own weight).
> **EXTENDS 40, 43 and 111; BOUNDS 44's "the LP takes most of the excursion"; CONFIRMS 45 on a fan.**

**The surprise.** *The fan engine overshoots by MORE, not less.* The same 1100 → 1500 K is a bigger move on it: in cruise its core air has to grow 1.56 times, against 1.38
without a fan, so more fuel meets air that has not arrived (peak 1849 K against 1738). I had predicted the opposite, and it missed in all six cells.

## The device

* **One more unknown, inside the old one.** The outer search still runs over the CORE's air: the burner, the HP vane and rung 43's mixture walls all read it. At each
  trial, the bypass ratio is the one at which the fan nozzle, a fixed hole, passes the bypass air the fan has just compressed. The shaft speed is a STATE, so the
  fan's chart runs FORWARD (rung 111 ran it backward from the turbine's work).
* **One root.** More bypass air loads the fan less, so its nozzle passes less while more is asked of it. Censused on 540 cells: exactly one sign change in each.
* **The fan's load is the LP shaft's:** `η_mL(1+f)(h45 − h5) − (h25 − h2) − α(h13 − h2)` per kg of core air, and the shaft's reference power counts both streams.
* **Two jets** in the thrust, per kg of core air. An equilibrium is judged on both: the core's alone can be a drag on an engine that still pushes.
* **Cooled** (rung 112): none of the cooling air passes through the bypass, so only the LP balance and the thrust change.
* **The fan's weight** (rung 113): every row lets ALL the air through, sized on the work an average kilogram takes; the LP turbine turns at the fan's speed.
* **Refused in words:** an instant whose fan blows nothing (air drawn back in is not modelled); an afterburner with a fan; the equilibrium gas.

## Reduce, and gates

| | gate | measured |
|---|---|---|
| 1 | no fan is the old code, bit for bit | 168 existing tests: the same verdicts and the same printed bits on both trees |
| 2 | bypass 1e−9 is bypass 0, at unbalanced speeds, to 1e−6 | 3.4e−10 (48 instants) |
| 3 | the plant's equilibrium is rung 111's point, to 1e−8 | 3.9e−10 (108 points, fan nozzle choked at 60) |
| 4 | fuel metered is the same instant, to 1e−9 | 7.1e−11 |
| 5 | an unbalanced instant by hand on a perfect gas, to 1e−8 | 1.9e−13 (45; core nozzle subsonic at 39) |
| 6 | one split | 540 of 540 |
| 7 | half the step moves no extreme by 1e−4 | 1.0e−9 at equal shafts; 6.4e−5 at `ρ` 10 |
| 8 | rung 43's own constructor still refuses a fan | yes |

The cooled plant's rates vanish at rung 112's own steady points, and with no air needed it is the uncooled instant.

## Scored — frozen before the code

96 runs: four designs, two flights, three chart shapes, up and down, both throttles, equal shafts.

| | claim | score |
|---|---|---|
| Q1 | the fan's excursion is smaller than the HP compressor's at bypass 6 and 10, larger at 0 | 18 of 18 |
| Q2 | in cruise, up moves the fan away from stall and down toward it | 12 of 12 |
| Q3 | standing, the old direction | 12 of 12 |
| Q4 | the HP compressor keeps its direction on every fan design | 36 of 36 |
| Q5 | the bypass ratio lags high going up, low going down | 36 of 36 |
| Q6 | metered fuel passes 1500 K; **by less at bypass 6 than at 0** | 24 of 24; **0 of 6, MISS** |
| Q7 | `ρ` from 0.5 to 2 moves the lowest fan `φ` under 2 % | 6 of 6 (at most 0.65 %) |
| Q8 | a heavier LP shaft delays the thrust more on a fan engine | 6 of 6 (about 1.5 times, against 1.12) |
| Q9 | the fan engine's own `ρ` is above 1.75 | 4.79 |

At bypass 2 (`π_f` 3.46) the fan still takes the larger excursion (1.10 to 1.57 times the HP's): the shield grows with the bypass.

## Readings (three turbine stages, uncooled, the page's design flight)

`ρ` is 1.75 without a fan, 3.29 at (2, 3.46), 4.79 at (6, 1.81) and 4.92 at (10, 1.48). More stages do not always make the LP rotor lighter: at (6, 1.81) five stages give 5.70.
With `ρ` at the rotors' own, metered, the peak is 1905 K at bypass 6 (1849 at equal shafts).

## Concessions

* **One efficiency island for both fan streams, representative charts** (rung 111's). The stall lines are the user's.
* **No air is stored** anywhere, the bypass duct least of all (a real fan engine's model has one there).
* **The fan's rotor** has rung 85's hub-to-tip ratio, a compressor's, and turns with its turbine: no gearbox, no splitter. The seconds are the rotors' share only (rung 113).
* **No fuel limiter** on *Fly it*'s slam. The *Controls* engine has no fan.
* **Cost:** about three times the bypass-0 slam. Most of it is rung 104's turbine search below choke, where a fan engine's core nozzle mostly is.

## The page

*Fly it* slams any design with bypass air, cooled or not: a bypass-ratio chart, the time to 90 % of the thrust, and a note when the run ends before a slow fan shaft has arrived.
**Shaft weights** at each its own runs up to `ρ` 10 (*Controls* keeps 5). *Engine* weighs the fan's shaft.
