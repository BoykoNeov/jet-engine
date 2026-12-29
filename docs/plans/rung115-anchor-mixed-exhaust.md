# Rung 115 anchor — THE MIXED EXHAUST: the fan's air and the core's gas share one nozzle

Written 2026-12-29, before any rung-115 code. Roadmap B1's last open half: *"a mixed exhaust (and with it an afterburning
turbofan)"*; rung 109's concession *"Separate exhausts only"* and its refusal of the afterburner.

**The user's words (2026-12-29):** *"start the mixed exhaust"*. **My calls, stated and open to overruling:**
* **The design point only**, on the *Design* and *Engine* views. Flying the fixed mixed engine (two streams meeting in a pipe of
  fixed areas) and slamming it are later rungs, refused in words until then.
* **Four parts, each green before the next:** (1) the uncooled mixer; (2) the engine charged for its cooling air — the page opens
  charged; (3) the afterburner behind the mixer; (4) the page and the close-out.
* **Both fan knobs stay knobs.** Textbooks fix the fan pressure ratio by asking the two streams for equal total pressure. Here
  it is free wherever the two can meet, and the ratio that matches them is a readout.
* **Complete mixing only.** Real mixers reach 60 to 85 % (S2, S3).

## 0. Sources — what was read, and how

* **S1 — NASA TM X-3568** (TF30-P-1, a mixed low-bypass turbofan, with and without a forced mixer; NTRS 19770021179), read in the
  scan's text layer. Bypass 1, fan ratio 2.1, overall ratio 17; at the mixer the two total pressures are *"approximately 1"*
  to each other, the temperatures 2 to 1. **Measured:** the mixer cut fuel per thrust by **2.5 %** at a temperature ratio of
  2.0 and **4.0 %** at 2.5; it cost 0.8 to 1.2 % of total pressure. **Its own computer deck:** 4.3 % for complete mixing with a 1 %
  loss. The comparison engine has the two streams side by side in ONE nozzle, not two nozzles.
* **S2 — NASA CR-174799** (Energy Efficient Engine, mixer models; NTRS 19900019240), text layer: 2.55 % less fuel per thrust than an
  optimised SEPARATE-flow exhaust, at 82 % mixing and 0.27 % excess pressure loss; the goal was 3.1 %.
* **S3 — NASA CR-2000-210035** (NTRS 20000057336), Appendix A: mixing effectiveness as the share of the ideal gain; streams of equal
  static pressure; *"a total pressure difference of 50 % can be accepted"* by the entry Mach numbers; effectiveness ~80 % for forced
  mixers, ~40 % for plain ones.
* **No worked mixed-flow cycle was found that could be read in full** (Mattingly's is not on the open web). The anchor is an
  independent control-volume calculation, S1 as a stream-level check, and the predictions. **No number here is quoted from memory.**

**G1 — S1 at stream level** (the probe, `scratch-archive/rung115/`; two streams at equal total pressure, nozzle ratio 2.3, Mach 0.8, bypass 1,
complete mixing, 1 % loss, thrust per fuel against the two side by side):

| | temperature ratio 2.0 | 2.5 |
|---|---|---|
| measured (S1) | 2.5 % | 4.0 % |
| this model, three gas and nozzle variants, inlet 247 and 289 K | 2.2–2.5 % | 4.1–4.7 % |

S1's own deck gives 4.3 % at 2.0: **not reproduced, and not tuned to.** It is a whole engine re-matched at a fan speed; this is two streams.

**G2 — the page's cruise design** (`π_c` 10, 1500 K, 250 K, 50 kPa, Mach 0.85; thermally perfect; each exhaust at its own best fan):

| bypass | separate: `π_f`, g/(kN·s) | mixed: `π_f`, g/(kN·s) | saving | `pt16/pt5` | mixed fan ratios that run |
|---|---|---|---|---|---|
| 1 | above 4, 28.90 | 2.98, 27.71 | 4.1 % | 1.05 | 2.68–4.14 |
| 2 | 3.46, 26.35 | 2.34, 25.21 | 4.3 % | 1.02 | 2.20–3.07 |
| 4 | 2.23, 24.19 | 1.82, 23.14 | 4.4 % | 1.00 | 1.76–2.20 |
| 8 | 1.60, 22.82 | 1.46, 22.11 | 3.1 % | 0.99 | 1.43–1.64 |

Standing at sea level the saving is 2.2 % at bypass 1 and 2, 1.1 % at 4, and **−1.2 % at 8: mixing costs fuel there.** The equilibrium
gas ran at every mixed temperature met (390 to 1050 K).

## 1. The device — derived before coding

Stations: 13 → **16** (bypass duct's end) and 5 = 6 (turbine exit) meet; **6A** is the mixed gas; then 7 (afterburner) and 9.

```
duct       pt16 = π_bd·pt13,  Tt16 = Tt13                                   the bypass air meets walls only
core in    M6 given:  h(Tt5) − h(T6) = ½M6²γRT6,  p6 from the isentrope      the designer chooses the core's pipe area
meeting    p16 = p6                                                         at the lip nothing holds a pressure step
bypass in  T16 from the isentrope to p6,  V16² = 2(h(Tt16) − h(T16)),  M16  AN OUTPUT, and with it A16/A6
mass       ρ·V·A = ṁ5 + ṁ16,   A = A6 + A16                                 a pipe of constant area
momentum   p·A + (ṁ5+ṁ16)·V = p6·A + ṁ5·V6 + ṁ16·V16                       no wall friction; no wall faces the flow
energy     (ṁ5+ṁ16)·h(Tt6A) = ṁ5·h(Tt5) + ṁ16·h(Tt16)                       no heat, no work
friction   pt6A = π_mf·pt(mixed)                                            the lobes' own loss, S1's 1 %
```
Three laws, three unknowns; the SUBSONIC exit (both streams enter below Mach 1). The loss of mixing is thus derived, not given.

* **The mixed gas.** Fuel over ALL the air: `f6A = f5/(1+α)` with the core's fuel. On the reacting gas that is exact. On the two gases with fixed
  properties the mixed stream's are the mass average of the two sections' (`cp`, `R`, and `R/cp`-weighted so a consistent gas stays consistent);
  rung 91's mixer put a few percent of air on the hot section, but here most of the stream is air. On the equilibrium gas the chemistry
  re-balances at `(f6A, Tt6A, pt5)` and freezes (rung 112's D18).
* **One nozzle, one jet,** in the core nozzle's mode, on `π_n`. Thrust per TOTAL air, one jet's scoring (rung 1's) at `f6A`.
* **The bookkeeping of losses.** Separate: the bypass pays `π_fn` 0.98, duct AND nozzle. Mixed: it pays `π_bd` 0.99 (duct), the mixing, `π_mf` 0.99, then
  `π_n` 0.98 with the core. The mixed engine carries MORE loss on both streams; its saving is net of that.
* **Knobs:** exhaust separate (default) or mixed; `M6` 0.40 (0.1–0.8); `π_bd` 0.99; `π_mf` 0.99.
* **Afterburner:** rung 102's on station 6A and on ALL the air; the bypass air's oxygen burns too.
* **Refused in words:** the bypass air arrives below the core's static pressure (it would be pushed back); it would enter at Mach 1 or above; the pipe
  chokes; the turbine cannot pay; a mixed exhaust with no bypass air is the turbojet (the switch does nothing); *Fly it*.

**The matched fan:** the `π_f` with `pt16 = pt5`, by bisection (`pt16` rises and `pt5` falls with `π_f`: one root). **The best fan:** searched outward from
the matched one, since the ratios that run are a narrow window with a wall on each side.

## 2. Gates

1. **Separate is rung 109, bit for bit** (its suites and goldens, unedited); mixed at bypass 0 is the turbojet, bit for bit.
2. **Two identical streams mix to themselves:** `pt6A = pt5` to 1e−12 with `π_mf` 1.
3. **THE GATE — an independent control volume:** perfect gas, bare math, from the closed-form momentum relation `φ(M,γ)` (no solver shared):
   `Tt6A`, `pt6A`, `M6A`, `M16`, `A16/A6` to 1e−10.
4. **Continuity:** bypass 1e−7 with `π_mf` 1 is the turbojet to 1e−6, on every gas.
5. **Conservation every run** (assertions): mass, momentum, energy; and entropy does not fall, the entropy of mixing two gases included.
6. **The matched fan** has `pt16 = pt5` to 1e−9, and there the bypass enters near the core's Mach number.
7. **The search finds what a fine scan finds,** at every cell.
8. **Cooled with no row needing air is the uncooled mixed engine,** bit for bit; energy closes on the whole cooled engine.
9. **Afterburner:** unlit with a loss-free duct is the mixed engine bit for bit; the energy of the whole engine closes on the total fuel.
10. **S1:** the two gains of G1 stay between 0.7 and 1.3 times the measured ones.

## 3. Predictions — frozen now

**Cells** (none probed): rung 109's: standing sea level, 3 km Mach 0.5, 11 km Mach 0.8; `π_c` 15, 40; 1400, 1700 K; thermally perfect, reacting, equilibrium: 36.
Real losses, fully expanded, each exhaust at its own best fan (range up to 4). A separate best at the range's top counts as 4. A cell with no
runnable mixed fan is VACUOUS and said so.

| | claim | cells |
|---|---|---|
| P1 | the mixed engine's best fan is weaker than the separate one's, bypass 1, 2, 4, 8 | 144 |
| P2 | at that best fan the two streams nearly match: `pt16/pt5` in 0.95–1.08, same bypasses | 144 |
| P3 | 11 km: mixing saves 2 to 6 % at bypass 1, 2, 4 | 36 |
| P4 | standing, bypass 8: mixing COSTS fuel | 12 |
| P5 | 11 km, bypass 2 and 4: the hotter engine (1700 K) saves more than the cooler one | 12 |
| P6 | flying: the afterburner (2000 K, matched fan) multiplies thrust by more at each step of bypass 0, 0.5, 1, 2 | 24 |
| P7 | `M6` from 0.3 to 0.5 moves the best mixed fuel per thrust by under 1 %, bypass 2 | 36 |
| P8 | the page's cruise design, bypass 1, 2, 4, 8: the cooling air's charge makes mixing save LESS | 12 |

*Reasoning, so a miss can be read.* **P1:** at the separate optimum the fan jet runs at ~0.75 of the core's speed but at under half its temperature, so its
total pressure is the higher one; the mixer wants them level. **P2:** a pressure step between the streams is lost in the mixing, and away from the match the
cost grows as the square. **P3:** G2. **P4:** standing, the gain in thrust is only the gain in jet momentum (no ram drag to magnify it), while two extra
percent of pressure loss weigh more on a slow jet. **P5:** mixing pays for a temperature difference (S1's trend). **P6:** more unburnt air per kg of core, and a colder stream to heat.
**P7:** the loss goes as `M²`, but part of it is only a pressure step. **P8:** cooled turbine gas is colder, and there is less to share.

## 4. Concessions (named now)

Complete mixing; no swirl, no wall friction but `π_mf`; the mixer's length and weight free; the two fixed-property gases keep the mixed stream's `cp` after an afterburner
has heated it; design point only.

## 5. Build record

**2026-12-29. Built in the four parts; the scores and the readings are in `docs/rung115-spec.md`.** What departed from this file:
* **Gate 4 missed as written** on the equilibrium gas (6.7e−5): the mixer re-balances the chemistry and the turbojet does not (0.13 K). The gate now compares with a
  turbojet re-balanced the same way. What is left, −3.1e−6 at Mach 0.4 and −2.5e−7 at 0.1, is the pressure a moving gas loses as it is heated.
* **Predictions missed:** P1 6 of 135, P2 3 of 135, P3 3 of 30 (6.83 %, above the band), P4 2 of 12. None was re-read; the causes are in the spec.
* **P6 is weakly tested:** only 2 of 8 cells per gas run at all four bypass ratios.
* **The ideal twin** of a mixed design can be refused with the same fan, as the window moves up without losses. *Engine* then says why, with the button off.
* **Found on the way:** *Engine* claimed a smaller hub "always" makes a fan narrower. At bypass 1, fan ratio 2.8, cooled, it is 0.22 % wider. Reworded; rung 85's sizing is unchanged.
* **The browser and native builds place the best mixed fan up to 2.6e−5 apart** on 6 of 727 check requests: the search stops on a bracket 1e−4 wide and the last digit decides which half it
  keeps. The check holds that one number to 1e−4 and the fuel and thrust there to the old 1e−9; planted errors of 0.1 % and 1e−8 in them are still caught.
