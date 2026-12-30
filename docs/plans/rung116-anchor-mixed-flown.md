# Rung 116 anchor — THE MIXED ENGINE FLOWN: rung 115's engine off its design point (pre-registered 2026-12-30 — § 3)

**Seam:** rung 115's concession "design point only"; roadmap B1's open line. **User (2026-12-30):** *"Go with your recommendation"*, to
"flying the mixed engine off its design point, where the pipe's areas are fixed and the bypass ratio has to settle on them".

**My calls, stated:** one engine for every design (the user's rule, 2026-11-20): the flown turbofan of rungs 110–112 with a mixer behind it, not a new
solver. Uncooled, cooled and lit are all in; the throttle slam is a later rung and stays refused in words. Shipped as KNOBS: a miss below is a finding.

**Staging, each green and pushed:** this anchor → uncooled on flat charts, home and hand gates → charts and stall margins → cooled → afterburner → the page → close-out.

**Status:** § 0 was measured with throwaway scripts (Python, a perfect gas with two sets of constants, both turbine throats choked, no charts). No rung-116 code exists.

## 0. GIVENS

**G1 — a measured engine: NASA TM X-3568, figure 7** (TF30-P-1, a mixed turbofan; bypass 1, fan ratio 2.1, overall 17; altitude chamber, Mach 0.8, 10 670 m, inlet 247 K).
Bypass ratio against corrected fan speed, read off the plotted curve by eye (±0.02; the points scatter ±0.05 at the low end):

| fan speed, % of rated | 97 | 95 | 88 | 82 | 76 | 71 |
|---|---|---|---|---|---|---|
| measured bypass ratio | 1.08 | 1.10 | 1.18 | 1.27 | 1.36 | 1.53 |
| the script, 22 designs that run | 1.08 (set) | 1.10–1.11 | 1.19–1.20 | 1.26–1.30 | 1.35–1.40 | 1.42–1.50 |

The report does not give the turbine temperature or the mixer's areas, so the script tried fan ratios 2.1–2.5, 1000–1300 K and `M6` 0.25–0.55 (every loss the page's own): the
curve hardly depends on them. **Low at the slow end by 0.03–0.11.** The report's core-to-fan temperature ratio over that range is 1.92–2.19.

**G2 — NASA TN D-6552 (GENENG), pp. 40–42:** a mixed turbofan's printed design (sea level, standing, bypass 0.505) and off-design point (Mach 2.5, 50 000 ft, bypass 1.461). From its printed
totals, flows and entry Mach numbers this rung's laws give back:

| | `A55` | `A25` | the two static pressures | mixed Mach | mixed total pressure |
|---|---|---|---|---|---|
| design: printed | 8.760 | 10.494 | equal | 0.1434 | 4.2143 atm |
| design: these laws | 8.759 | 10.493 | 4.1213, 4.1210 | 0.1429 | 4.2138 |
| off design: printed | fixed | fixed | equal | 0.1431 | 2.3060 |
| off design: these laws | 8.745 | 10.461 | 2.2756, 2.2796 | 0.1434 | 2.3057 |

So a published solver holds the same areas and the same one pressure, at a point where the bypass ratio has nearly tripled. Its component maps are not in the report's example, so the ENGINE cannot be re-flown from it.

**G3 — the engine has one point, and its bypass ratio does the levelling** (script; `π_c` 10, 1500 K, designed at 250 K, 50 kPa, Mach 0.85, each at rung 115's best fan):

| design bypass, fan | cruise, 1500 → 1000 K: bypass | `pt16/pt5` | `M6` | standing, 1500 → 800 K: bypass |
|---|---|---|---|---|
| 1, 2.98 | 1.00 → 1.32 | 1.06 → 1.21 | 0.40 → 0.36 | 1.00 → 1.24 (1000 K) → 1.13 |
| 2, 2.34 | 2.00 → 2.73 | 1.03 → 1.14 | 0.40 → 0.33 | 2.01 → 2.35 (1100 K) → 2.02 |
| 4, 1.82 | 4.00 → 5.61 | 1.01 → 1.10 | 0.40 → 0.30 | 3.97 → 4.25 (1200 K) → 3.41 |
| 8, 1.46 | 8.00 → 11.4 | 1.00 → 1.08 | 0.40 → 0.27 | 7.28 → 7.42 (1300 K) → 5.33 |

At every one of ~100 points a scan of `M6` from 0.02 to 0.98 found one root or none. The one point without: bypass 0.5 at 800 K in cruise, where the bypass air reaches the speed of sound first.

**G4 — against the same engine with two nozzles** (script; fuel at the SAME THRUST). The comparison must be named, for the two disagree:
* the same fan in both, bypass 2, cruise: the mixer saves 7.9 % at 1500 K and 2.5 % at 900 K; standing it turns to a cost near 1000 K;
* each engine with its own best fan: 6.2 % at 1500 K and 10.4 % at 900 K.
With the same fan the throttled mixed engine runs a LOWER fan pressure ratio at nearly the same airflow (1000 K: 1.47 against 1.69, flows within 1 %): further from stall, on a chart.

## 1. THE DEVICE

**The hardware, frozen from rung 115's design run** (cooled: rung 112's with the mixer): `A6`, `A16` where the streams meet, and the one nozzle's throat `A8` on the mixed gas at its actual exit.
Not from the two-nozzle run the flown engine captures today, whose nozzle passes the core's gas alone and whose fan nozzle may not even flow.

```text
LP turbine    ṁ5 = A45's flow law (rung 104) = A6·(ρV)(M6; Tt5, pt5)              the pipe's entry is the turbine's exit throat
one pressure  p6 = pt5·(p/pt)(M6)                                                 two parallel streams push on each other until level
bypass air    α·ṁ = A16·(ρV)(p6; Tt13, π_bd·pt13)                                 it takes the speed that pressure gives it
LP shaft      W_LPT = Δh_s(π_f)·(1/η_root + α/η_f)                                rung 110's: one shaft, two streams
the pipe      rung 115's mixer, unchanged                                         mass, momentum, energy
the nozzle    ṁ6A = A8·(ρV)_9(π_n·pt6A, Tt6A; p0)                                 the one throat passes everything, choked or not
```

*Why it closes.* Two more unknowns than rung 110 (`M6` and the meeting pressure), two more equations. **At a held `M6` the first five lines are rung 110's engine**: a turbine with a throat behind it and a
fan blowing through a convergent opening against a known pressure. So the solver stays, and `M6` is one search outside it, closed by the nozzle.

* **D1 — the outer search.** On `M6`, the residual "what the nozzle passes over what arrives, less one". A faster entry takes more work from the turbine, drives a stronger fan, brings more air and loses more pressure: the residual falls. One root (G3).
* **D2 — a trial that cannot run has a SIDE, it is not an error.** No turbine or fan solution: `M6` is too low. The bypass air at sound speed, the pipe choked, no pressure left for the nozzle: too high. If the search ends on such an edge and not on a root, that edge is the refusal, in words about the throttle and the flight, not the design.
* **D3 — the bypass opening saturates at sound speed inside the search;** only the answer is judged.
* **D4 — the mixer runs once per outer step,** on rung 115's own function at `m_core = M6`; its `A6` and `A16` must come back as the frozen ones (asserted).
* **D5 — idle is judged on the one jet.** The two streams at the lip are slower than the flight; no rung-110 score may see them.
* **D6 — the afterburner touches the outer residual alone:** the throat reads station 7. *Match* opens it so that nothing ahead moves; *Held* does not.
* **What stays rung 111's:** the charts, both stall margins, rung 104's law, the below-idle rule. The HP vane's law stays refused with a fan.

## 2. Gates

1. **Home.** Flown at its design the engine is rung 115's run, every station, thrust and fuel: ≤ 1e-7, four gases, cooled and not, bypass 1, 2, 4, 8.
2. **Off is off.** No mixer: rungs 110, 111, 112, 114 bit for bit (their own suites, and the page's replies byte for byte).
3. **By hand.** The equations of § 1 written out again on the perfect gas, sharing no code, against the model on flat charts with choked turbine throats: ≤ 1e-6 in bypass, fan ratio, `M6`, thrust.
4. **From the answer's own stations:** the five areas and `p6 = p16` recomputed: ≤ 1e-8.
5. **One root:** a scan of `M6` with the page's charts and flow law, on engines the script never saw.
6. **Bypass → 0** tends to the two-shaft turbojet with the pipe's losses on its nozzle.
7. **G1 and G2** as tests.
8. **Every refusal in words**, each reached by a real point; the slam refused.
9. **Conservation, every run:** rung 115's assertions and the whole engine's energy.

## 3. Predictions — frozen now

**Cells** (none probed): designed at 216.65 K, 22 632 Pa, Mach 0.8; `π_c` 15 and 40; 1400 and 1700 K; bypass 1, 2, 4, 8; the page's losses; thermally perfect gas; the page's default charts; uncooled; rung 115's best fan: 16 engines.
Flown there ("cruise") and standing at sea level. "S": the same engine and fan with two nozzles. Throttle as a share of the design `Tt4`. A cell where either does not run is VACUOUS and said so.

| | claim | cells |
|---|---|---|
| P1 | cruise, 100 → 70 % in steps of 5: the bypass ratio rises at every step | 16 |
| P2 | at 70 % it has risen by more than twice what S's has | 16 |
| P3 | cruise, 80 %: the fan's pressure ratio is lower than S's AND its stall margin larger | 16 |
| P4 | `pt16/pt5` rises at every step in cruise; standing, 100 → 60 %, it has a highest point inside | 16; bypass 2, 4, 8: 12 |
| P5 | cruise, the nozzle choked at 100 and 80 %: S's LP turbine keeps its pressure ratio within 0.5 %, the mixed engine's rises by 5 % or more | 16 |
| P6 | fuel at the same thrust against S: the saving at 70 % is smaller than at 100 %, cruise | 16 |
| P7 | standing, bypass 8, 80 %: mixing costs fuel against S | 4 |
| P8 | G1's engine (fan 2.3, 1050 K, `M6` 0.4) on the model's thermally perfect gas and default charts: within 0.08 of the measured bypass ratio at 88, 82 and 76 %, and S's rise is under a third of the measured one | 4 |
| P9 | lit at design in cruise with the throat 5 % short of the rule: the bypass ratio falls and the fan moves toward stall | 16 |
| P10 | P1 holds on the engine charged for its cooling air (page limits), at the same fan ratio where it runs | 16 |

*Why.* **P1, P2:** throttled back, the core sends less gas through its share of the pipe and the bypass air takes the room; two nozzles cannot trade area. **P3:** more air through at less pressure. **P4:** in cruise the nozzle stays choked and the pipe's
own Mach number is held; standing it unchokes, everything slows and the streams level out. **P5:** rung 31's pin needs a fixed throat behind the turbine; here the bypass air changes how much of the pipe is open. **P6:** less heat to share as the core cools.
**P7:** rung 115's P4. **P9:** hot gas needs room; with too little the pipe backs up into the duct (the known way an afterburner stalls a fan). **P10:** the charge changes the core, not the pipe.

## 4. Concessions (named now)

Steady points only. Complete mixing at every throttle (a real mixer's share changes with it). The bypass duct's and the mixer's loss ratios are held at their design values (GENENG scales them with the flow). The core's entry to the mixer is subsonic. No variable mixer. Charts are representative shapes.

## 5. Build record

1. **Uncooled** (`flown_mixed.rs`), then **cooled, lit, refusals and the scores**, then **the page**: three commits, 2026-12-30.
2. **D1's "one root" was wrong.** Near idle a second, slow balance exists and the two merge at the edge of running. The search now takes the fast one and finds the top between them; gate 5 looks for both.
3. **D2's sides needed care.** A core pressure met on the way to an answer can have no fan solution where the answer has one; the inner loops now back away from it and do not name it as the reason.
4. **One opening, one law.** The fan's split used the nozzle's sonic law while the mixer used its own, so cooled and perfect-gas engines "did not settle" where their twins ran. Both now use `mixer::bypass_flux`.
   On a scan of 720 points the runs went from 381 to 568, no earlier answer lost or changed.
5. **The equilibrium gas forgets a frozen mixture when it is cloned** (roadmap A11's trap): the cooled turbine's gas is moved and the jet's is shared.
6. **Scores:** `docs/rung116-spec.md`. P2, P5 and P8 missed; none re-read. P1, P3, P4, P6, P7, P9, P10 held on every cell that ran.
7. **Not as planned:** rung 111's refusal of the afterburner on the equilibrium gas does not apply here; it runs.
