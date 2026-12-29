# Rung 114 anchor — THE THROTTLE SLAM ON A TURBOFAN

Written 2026-12-29, before any rung-114 code. Roadmap B1's open half; the refusals of rungs 111 (D9), 112 (`NO_FAN_SLAM`)
and 113 ("its fan is not weighed").

**The user's decision (2026-12-29):** build the turbofan slam next. **My calls, stated and open to overruling:**
* **Three parts, each green before the next:** (1) the uncooled model; (2) the slam with the cooling air charged — the page
  opens charged, so without it the ordinary turbofan request would still be refused; (3) the fan weighed, so that seconds
  and the *shaft weights* switch work on a turbofan. Then the page and the close-out.
* The slam is the plant's own (rungs 40, 43, 112): no new march, no new time step, no limiter.

## 0. Sources — what was read, and how

* **S1 — NASA TM X-3261** (F100-PW-100, a two-shaft turbofan; NTRS 19750019996), Table I, read in the scan's text layer:
  rotor inertias **high 515.2, low 610.0 N·cm·s²** (5.152 and 6.100 kg·m²), a ratio of 1.18. Its speeds and flows are in
  plots the text layer does not give, so no `τ` is computed from it here.
* **S2 — NASA CR-135337** (QCSEE over-the-wing, General Electric; NTRS 19800006833) § 4.5.3, text layer: predicted 62 to 95 %
  net thrust in **0.73 s**; a lower-inertia composite fan in place of the titanium one is predicted to save **0.2 s**. That
  engine resets its core stators and has a fuel schedule; this one has neither.
* **S3 — US patent 8 601 786**, background section: in a DEceleration *"the high spool pressurizes the low pressure
  compressor while the turbofan and low pressure compressor depressurize ... raises the low pressure compressor operating
  line and reduces stability margin until the high spool decelerates."* A trend, about a booster behind a fan.
* **S4 — rungs 44, 45, 111, 113** (this project): the acceleration drives both spools toward surge, the LP the more; the
  excursion does not care about `ρ`; in cruise a fan's `φ` RISES as the throttle comes back, standing it falls.
* **No published trace is matched.** None of S1–S3 gives inertias AND a trace AND this engine's cycle. The anchor is the
  reduce gates, an independent re-derivation, and the trends as scored predictions. Every chart is a representative shape.

## 1. The device

Stations as rung 110. States `ν_L`, `ν_H` (over design). Everything is per kg of CORE air unless said.

**The closure at given speeds.** Rungs 40/43 have one unknown, the LP face flow. A fan adds a second: how the air splits.
Keep the CORE flow `m` as the outer unknown — the burner, the vane throat (A4) and rung 43's mixture walls all read core
air, so rungs 40/43 carry over line for line — and solve the split inside each trial:

```
m_fan  = (1+α)·ṁ·√Tt2/pt2 / design       all the air crosses the fan's face
φ_fan  = m_fan / n_fan                    n_fan = ν_L·√(Tt2_d/Tt2): the speed is a STATE, so the chart runs forward
τ_fan  = 1 + (τ_fan,d − 1)·ψ(φ)·n²        the blade speed sets the mass-averaged work (rung 111 D1)
δη     = the island's drop at (φ, n)      taken by root and tip alike (rung 111 D2)
π_f    : Δh_s = η_avg·Δh_fan,  1/η_avg = (1/η_root + α/η_tip)/(1+α)      one ratio, both streams
Tt25   = T(h2 + Δh_s/η_root),  Tt13 = T(h2 + Δh_s/η_tip)
α·ṁ    = A18·ρ19·V19(Tt13, π_fn·π_f·pt2; p0)                             the fan nozzle is a fixed hole
```

* *Why one root:* more bypass air loads the fan less (`ψ` falls with `φ`), so `π_f` and the nozzle's flow fall while the air
  asked of it grows. Where a chart's `ψ` RISES with `φ` (deep on the stall side) this can fail: censused, gate 6.
* The inner solve uses the cold gas only: no extra burner solve. It must close to rounding, or the equilibrium's 1e-6 finite
  differences and 1e-12 stop would see it.
* Where no `α > 0` is passed, the instant is refused in words (`rung-114: the fan cannot push its air out`).

**The shafts.**
```
HP:  P_ref,H·dν_H/ds·ν_H   = ṁ[η_mH(1+f)(h4 − h45) − (h3 − h25)]
LP:  ρ·P_ref,L·dν_L/ds·ν_L = ṁ[η_mL(1+f)(h45 − h5) − (h25 − h2) − α(h13 − h2)]
P_ref,L = ṁ_d[(h25 − h2) + α_d(h13 − h2)]_design
```
*Why:* the LP turbine drives both streams' air through one wheel. `P_ref,L` counts both, and is the `P_ref` the rotor's `τ_L` divides by.

**The thrust** is both jets', over core air: `F/ṁ = F_core + α·F_fan` (rung 109's scoring); below idle is judged on it, for
the core jet alone may be negative on a running engine.

**Cooled (part 2):** rung 112's instant already calls rung 40/43's closure for its compressors; the LP balance gains
`α(h13 − h2)`, the thrust the fan jet. **The fan's weight (part 3):** rung 113's compressor rotor on ALL the air and the
mass-averaged work, at rung 85's sizing; the LP turbine sized at that shaft speed. `ρ` is computed before the switch is
promised: outside 0.2–5 it is refused as now.

## 2. Gates

1. **No fan IS today's plant:** `α` 0 goes down the old code, bit for bit (existing suites, unedited).
2. **Continuity:** `α_d` 1e-9 within 1e-6 of none, at unbalanced speeds.
3. **THE GATE — the steady end is rung 111's point,** found without calling the matcher: `α, π_f, π_cH, ν_L, ν_H, φ_fan,
   φ_HP, f`, thrust within 1e-8, shaped charts, cruise and standing, nozzles choked and not.
4. **Fuel-metered = temperature-commanded** at one instant (`f` handed across), 1e-9.
5. **Independent re-derivation at UNBALANCED speeds:** perfect gas, bare math, its own bisections: both shaft rates and the
   thrust to 1e-8. (Gate 3 cannot see an error that vanishes at balance, a wrong `P_ref` first of all.)
6. **One root:** the split's residual changes sign once on a fine `α` scan, on every shape, `ν_L` 0.4–1.15.
7. **The march:** halving the step moves the extremes by under 1e-4; recorded points re-read bit for bit.
8. **Every other two-shaft solver still refuses a fan.**

## 3. Predictions — frozen now

**Grid.** Thermally perfect gas, the page's losses, designed in cruise (250 K, 50 kPa, Mach 0.85) at 1500 K, `π_c` 10; designs `(α, πf)`:
(0, 1.6), (2, 3.46), (6, 1.81), (10, 1.48); flights cruise and standing (288.15 K, 101 325 Pa); three same-shape chart
pairs; UP 1100 → 1500 K and DOWN 1500 → 1100 K; ramp 0.5 τ, run to 6 τ, step 0.02 τ; temperature commanded and fuel
metered. 4 × 2 × 3 × 2 × 2 = 96 runs at `ρ` 1. A run that stops scores a MISS of every claim that needs it.
**Excursion** `e` = the signed extreme of `φ(s) − φ_steady(Tt4(s))` (rung 44's; on metered fuel, at the instant's own `Tt4`).

| | claim | cells |
|---|---|---|
| Q1 | **A bypass stream shields the fan.** Temperature commanded, UP: `|e_LP|/|e_HP|` at `α` 6 and 10 is below 1; at `α` 0 above 1 (rung 44) | 18 |
| Q2 | **In cruise the fan's slam danger changes direction.** Temperature commanded, `α` 6 and 10: UP moves the fan AWAY from stall (`e_LP > 0`), DOWN toward it (`e_LP < 0`) | 12 |
| Q3 | **Standing, the old direction:** same runs, UP `e_LP < 0`, DOWN `e_LP > 0` | 12 |
| Q4 | **The HP compressor does not notice the fan's direction:** UP `e_HP < 0`, DOWN `> 0`, every fan design, both flights, temperature commanded | 36 |
| Q5 | **The bypass ratio lags high going up:** `α(s) − α_steady(Tt4(s))` has a positive extreme UP, negative DOWN, every fan design, both flights, temperature commanded | 36 |
| Q6 | **Metered fuel overshoots:** the peak `Tt4` UP passes 1500 K on every design and flight, by LESS at `α` 6 than at `α` 0 (same flight and charts) | 24 + 6 |
| Q7 | **`ρ` leaves the lowest `φ_fan` alone** (rung 45): UP, metered, `α` 6: between `ρ` 0.5 and 2 it moves under 2 % | 6 |
| Q8 | **On a fan engine the heavy shaft is the one that pushes:** UP, metered, time to 90 % of the thrust change grows by a larger factor from `ρ` 1 to 2 at `α` 6 than at `α` 0 | 6 |
| Q9 | **The fan's weight** (part 3): `ρ` from the rotors at (6, 1.81), 3 turbine stages, exceeds the opening engine's 1.75 | 1 |

*Reasoning, so a miss can be read.* **Q1:** at frozen speeds a hotter `Tt4` chokes the vane, so the CORE flow drops; that is
all of the HP face but only `1/(1+α)` of the fan's. **Q2/Q3:** the shafts lag, so the fan stays near its old `φ` while the
steady `φ` moves on; in cruise steady `φ_fan` FALLS as the throttle opens (its choked nozzle, rung 111 P2a), so the lagging
fan sits above it; standing it rises, so the fan sits below. S3's trend is Q2's DOWN half. Risk: the core's dip (Q1) works
against Q2 going up. **Q5:** the fan nozzle holds the bypass flow while the core's drops, and steady `α` falls with throttle.
**Q6:** less of the HP shaft's supercharging hangs on the slow shaft. The weakest claim here. **Q7:** rung 45's finding on a new
engine. **Q8:** the fan nozzle makes most of the thrust and turns on the LP shaft. **Q9:** a fan carries most of its mass far from the axis.

## 4. Concessions (named now)

Representative charts; one island for both fan streams; no volume filling, in the bypass duct least of all (S1 models one); no
limiter on *Fly it*'s slam; separate exhausts; the seconds are the rotors' share only (rung 113's headline).

## 5. Build record

Built 2026-12-29 in the order planned: uncooled, cooled, weighed, page. Results and scores: `docs/rung114-spec.md`. What the plan did not foresee:

* **Gate 1** was run as two trees side by side (this commit's parent and this code): 168 tests of 14 programs, same verdicts, same printed bits.
  29 of them fail on both, on the Linux box only (last-bit differences of its math library from the pinned Windows one).
* **Gate 5's hand calculation** first disagreed on the thrust alone, by 2.6e−4: the model finds a CHOKED throat from the energy balance and a subsonic exit
  from the Mach relation (rungs 30 and 1), and this perfect gas rounds `cp` and `R` apart. The hand calculation now writes each branch as its rung does.
  It was also widened: a fan engine's core nozzle is mostly unchoked, and only 6 of 45 cells had counted while it was required choked.
* **A trial flow whose fan blows nothing** cannot be a refusal inside the search (the search's far wall sits there): it reads "no bypass air", and only a CLOSED
  instant like that is refused.
* **Q6's second half missed 6 of 6.** Probed: the steady core air grows 1.56 times over the move at bypass 6 against 1.38 at 0, the fuel 2.47 against 2.25.
* **Q9** holds at every stage count tried; five stages reach `ρ` 5.7, so *Fly it*'s limit went from 5 to 10, after gate 7 passed there.
* **The split's cost** was the fan nozzle's sonic throat (~45 halvings a trial): found by Newton inside the search, the flux being stationary there.
