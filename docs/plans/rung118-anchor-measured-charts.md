# Rung 118 anchor — THE MEASURED CHARTS (pre-registered 2027-01-02 — § 4)

**Seam:** roadmap B4, rung 32's oldest concession ("a real map + surge line", doubled on two spools by rung 39, repeated by 111, 114, 116, 117). **User (2027-01-02):** *"Merge it, then b4 - your recommendation"*.

**My calls, stated:** two machines, not one (the roadmap said one): a fan for the fan's chart, a core compressor for the HP chart. Offered as a further **map shape** on each of *Fly it*'s two chart
knobs; the three invented shapes stay and stay the default. Shipped as KNOBS: a miss below is a finding.

**Staging, each green and pushed:** this anchor and the data → the chart alone, its gates → *Fly it* steady → the slam → the scores → the page (Windows build) → close-out.

**Status:** the chart (§ 5.1), *Fly it* steady (§ 5.2) and the slam (§ 5.3) are built, T1 to T10 scored; the page and the close-out are not. §§ 1 to 4 stand as frozen; § 5 corrects them where they were wrong. **Disclosed:** § 2's overlay was worked out before § 4 was written, so § 4 is informed by it; § 4 says what that arithmetic cannot know.

## 1. GIVENS

* **S1 — the fan.** Urasek, Gorrell, Cunnan, NASA TP-1493 (1979), NTRS 19790018972, tables IV–VIII (a): a two-stage fan, 21 readings at 50, 70, 80, 90 and 100 % speed, **tabulated**. → `rust/data/nasa_two_stage_fan.tsv`.
  Checked: each row's efficiency against its own pressure and temperature ratios (constant 1.4) agrees within 0.007.
* **S2 — the core compressor.** Steinke, NASA TP-2597 (1986), NTRS 19870008266, fig. 22: the first three stages of compressor 74A, 50 to 100 % speed in eight lines, **plotted only**; digitised here from a 400 dpi render.
  → `rust/data/nasa_74a_three_stage.tsv`. Checked: every reading drawn back on the scan falls inside its symbol.
* **Both print a stall line,** so the stall line stops being a number the user types.
* **Source:** the scans were read from the Internet Archive's copy of NTRS; NASA's own server did not answer. The PDFs are not committed.
* **The machines are not this engine's.** Fan: pressure ratio 2.4, transonic; the page's fan is 1.6. 74A: 4.36 at the reference reading against the page's 6.25, the front of a five-stage machine, and **its vanes are
  reset at every speed**, so its chart already holds a stator schedule. No published case flies either in an engine: nothing here is an engine-level check.
* **Passed over:** NASA stages 35 and 37 (tabulated, but one stage each, and at 70, 90 and 100 % only for most readings); fig. 18 and fig. 21 of S2 (the same compressor with fixed vanes: an option for later, a measured
  reading of rung 53's lever).

## 2. WHAT THE DATA SAYS BEFORE ANY ENGINE RUNS

In the model's own coordinates, `φ = m/n` and `ψ = (τ−1)/(τ−1)_d / n²`, each referred to a reading on the 100 % line (fan: 1426, pressure ratio 2.406; 74A: 29.36 kg/s, 4.36):

| speed | fan: stall `φ` | largest `φ` | best efficiency less the reference's | 74A: stall `φ` | largest `φ` | best efficiency less the reference's |
|---|---|---|---|---|---|---|
| 100 % | 0.981 | 1.008 | +0.005 | 0.927 | 1.035 | +0.010 |
| 90 % | 0.908 | 1.006 | +0.020 | 0.906 | 1.076 | +0.029 |
| 80 % | 0.827 | 0.993 | +0.030 | 0.860 | 1.025 | +0.041 |
| 70 % | 0.814 | 1.001 | +0.021 | 0.837 | 0.970 | +0.046 |
| 50 % | 0.769 | 0.967 | +0.034 | 0.692 | 0.941 | +0.006 |

Three things rung 32's form cannot say:

1. **The stall `φ` is not a constant.** It falls with speed on both machines, by about a quarter. Rung 36's one imposed number is a curve. And it is **high**: 0.93 to 0.98 at full speed where the page opens at 0.65.
2. **There is a largest flow.** The speed lines end almost vertical (choked blades), at `φ` about 1 on the fan at every speed. The invented line runs on to `φ` 2 and beyond.
3. **The efficiency is not best at the design point.** Both gain 2 to 5 points slowing down; the invented islands can only lose.

`ψ` at stall stays near 1.0 to 1.1 from 60 % up on both. That part of rung 32's form is right.

**Overlay, arithmetic only.** Rung 111's printed running line (bypass 6, fan 1.6, `π_c` 10; flow chart) has a corrected flow and a temperature rise at each throttle. Those two placed on the measured charts:

| | fan `n`, `φ`, stall `φ` | | HP `n`, `φ`, stall `φ` | |
|---|---|---|---|---|
| | cruise | standing | cruise | standing |
| 1500 K | 1.000, 1.000, 0.981 | 0.981, 0.979, 0.967 | 1.002, 0.999, 0.927 | 0.993, 0.993, 0.928 |
| 1300 K | 0.922, 0.987, 0.924 | 0.857, 0.934, 0.873 | 0.919, 0.981, 0.917 | 0.897, 0.961, 0.907 |
| 1100 K | 0.831, 0.990, 0.852 | 0.702, 0.873, 0.814 | 0.845, 0.944, 0.908 | 0.806, 0.880, 0.867 |
| 1000 K | 0.784, 0.994, 0.825 | 0.610, 0.829, 0.794 | 0.811, 0.915, 0.872 | past the stall line |
| 900 K | 0.741, 0.997, 0.819 | past the stall line | 0.770, 0.887, 0.853 | past the stall line |

In cruise the invented fan chart let `φ` climb to 1.175 at 900 K. The measured fan cannot pass that: it must turn faster instead (`n` 0.741 against 0.629).

## 3. THE DEVICE

```text
one line     (φ, ψ, δη) at each measured speed, from stall (β = 0) to the last reading (β = 1)      δη = η less the reference reading's: the engine keeps its own design efficiency
between      straight in n at equal β                                                               a line of equal β is a smooth curve across the chart; equal φ is not (one line may have ended)
rise         (τ−1)/(τ−1)_d = ψ n²                                                                   rung 32's own scaling: the machine's rise is stretched to the engine's
speed        given (m, τ): the n with φ(β,n) = m/n and ψ(β,n) n² = the rise                         rung 32's inversion; the falling part of a line is met from high φ to low
stall        φ_stall(n) = φ(0, n)                                                                   read, not typed
```

* **D1 — off is off.** An optional measured chart beside rung 32's coefficients; absent, every function returns on its first line what it returned before, bit for bit.
* **D2 — the design point sits at the reference reading** of § 2. On the fan that is 2 % of flow from stall: a real fan's best point is that close. It is a choice, and the full-throttle margin hangs on it.
* **D3 — nothing outside the tests.** Below 50 % speed, above the top line, or past a line's last reading the chart refuses, and the page says "outside NASA's test". No carrying on: the vertical end would make it a guess.
  A march's trial points may be clamped to the edge as rung 117 did, never an answer.
* **D4 — a line that rises from stall** (74A at 60 and 100 %; a real feature) gives two flows at one pressure. In `(φ, τ)` the inversion must still have one root; the census of gate 4 decides, and two roots are reported, not picked silently.
* **D5 — 74A's efficiency** comes from a second plot. The two are paired by length along the line. Gate 7 measures what that choice is worth.
* **D6 — the turbines keep rung 32's charts.** The stall knob greys out on a measured chart. Rungs 53 to 61's stators, 85's blade sizing and 113's rotors need a slope `ℓ`, which a table does not have: they keep the flow
  chart's, as they already do on the page, and a moved stator on a measured chart is refused in words.
* **D7 — the stall margin** is rung 41's at constant speed, with `φ_stall(n)`. The slam's reading is the distance `φ − φ_stall(n)` at the instant's own speed, since the wall now moves.

**Gates.** (1) Measured off: rungs 32 to 117's suites, same verdicts as the parent commit. (2) At design the engine is its design point, ≤ 1e-8. (3) Every table row read back at its own speed and flow: pressure ratio within the
report's last digit (fan), within the digitising error (74A). (4) One `(β, n)` per `(m, τ)`: a scan. (5) A chart sampled from rung 34's flow shape and flown through this device returns rung 111's points, and closes on them as the
sampling is refined: the table reader is tested on an answer known in advance. (6) Refusals in words. (7) D5's pairing swapped for pairing by flow: every score in § 4 that changes is named.

## 4. Predictions — frozen now

**Grid.** Thermally perfect gas, the page's losses, `π_c` 10, 1500 K, designed in cruise (250 K, 50 kPa, Mach 0.85). Designs: bypass 0, 2, 6 with fan ratio 1.6, and bypass 2 with 2.4. Flights: cruise, and standing at sea level
(288.15 K, 101 325 Pa). Throttles 1500 down to 900 K by 100. **R** = both charts measured, **V** = both on the flow shape with stall `φ` 0.65. A point only one side runs is listed and scores neither way.

| | claim | why |
|---|---|---|
| T1 | at full throttle in cruise each compressor's stall margin is smaller on R than on V, and the fan's is under 5 % | the stall readings; D2 |
| T2 | **standing, bypass 6, the HP margin shrinks as the throttle comes back and is gone at or above 900 K** | § 2's overlay; rungs 36 and 41's direction survives on measured charts |
| T3 | in cruise, bypass 6, **the fan's margin GROWS coming back from 1500 to 1100 K**, where V's falls | the stall `φ` falls faster than the running line moves. Rung 111 said its own fall was the chart's form |
| T4 | in cruise, bypass 6, the fan's `φ` never passes 1.01, and at 1000 K its speed is at least 0.05 higher than V's | the largest flow |
| T5 | at 1300 to 1200 K standing, fuel per thrust is LOWER on R than on V, bypass 6 | the fan gains 1.5 points slowing down; the HP compressor loses about 2. The smaller certainty |
| T6 | in cruise at 1000 K and under, bypass 6, it is HIGHER | the fan runs at its choked end, 5 to 7 points down |
| T7 | bypass 0: the fan's (LP) margin falls with the throttle in cruise and standing | no bypass nozzle to hold the flow up |
| T8 | rung 111's headline keeps its sign at every point that runs: a 0.01 weaker fan lowers the HP compressor's pressure ratio | it is the shared turbine's doing, not a chart's |
| T9 | slammed 1100 → 1500 K in 0.5 `τ`, cruise, bypass 2, two nozzles: on R at least one compressor crosses its stall line; on V none does | excursions of −0.057 (fan) and −0.087 (HP) in rung 117 against § 2's gaps of 0.02 to 0.14 |
| T10 | rung 117's headline keeps its sign on R at bypass 2 in cruise: mixed, the fan strays less toward stall than with two nozzles and the HP compressor more | the room in the pipe and rung 104's law, not the charts |

**What the overlay cannot know:** it holds the flow and the work at V's values. On R the efficiencies, hence the pressures, the bypass ratio and both shafts' balance, all re-settle. T1 to T4 lean on it; T5 to T10 do not follow from it.
**The one I most expect to miss is T5.**

## 5. Build record

### 5.1 The chart alone (2027-01-02)

`rust/src/measured_chart.rs`, gates in `rust/tests/rung118_chart.rs`. Nothing calls it yet, so gate 1 holds by construction.

| gate | result |
|---|---|
| 2, the chart's half | the reference reading comes back at `n` = `φ` = `ψ` = 1 on both, with room for rounding at the top edge |
| 3, fan | **missed as written, for the table's own reason.** All 21 rows come back to rounding in temperature ratio and efficiency. Pressure ratio made from those two is off by up to 0.6 %: the report's three columns disagree by that much (§ 1) |
| 3, 74A | 91 pressures back within 1.3e-5 (the temperature is made from the pressure, so this tests the reader, not the data) |
| 4 | **fan: one speed everywhere. 74A: two speeds in one corner,** 0.01 % of the chart: the last 6 % of its lines between 95 and 100 % speed, where digitised points step back by about the reading error. The two are at most 0.004 apart; the chart refuses there and names both (D4) |
| 5, the chart's half | rung 34's formula sampled as a test comes back; each halving of the spacing leaves about a quarter of the error |
| 6 | each of the four edges refuses by its own name |
| 7, the chart's half | it overturned D5: below |

**D5 amended, before any engine ran.** Pairing 74A's two plots by length along the line gave readings up to 1.4 kg/s apart (80 % line: the pressure at 23.22 kg/s took the efficiency at 21.86) and efficiencies up to 3 points wrong. Both
plots have the same flow axis, so the shipped pairing is by flow, in order along the line, with length deciding only on the vertical end. It also shrank the fold of gate 4 eightfold, which nothing in it aims at. By flow alone,
the vertical end moves by up to 3.5 points: there the data itself does not say. The reference efficiency becomes 0.854 (was 0.850).

**§ 2's first table, as built** (each `φ` now uses its reading's own speed, not its line's mean):

| speed | fan: stall `φ`, largest, best efficiency | | speed | 74A: stall `φ`, largest, best efficiency |
|---|---|---|---|---|
| 100 % | 0.982, 1.008, +0.005 | | 100 % | 0.927, 1.035, +0.006 |
| 90 % | 0.908, 1.006, +0.021 | | 90 % | 0.906, 1.076, +0.026 |
| 80 % | 0.828, 0.993, +0.030 | | 80 % | 0.860, 1.026, +0.038 |
| 70 % | 0.814, 0.998, +0.022 | | 70 % | 0.836, 0.970, +0.045 |
| 50 % | 0.770, 0.967, +0.034 | | 50 % | 0.692, 0.941, +0.006 |

**§ 2's overlay had an error.** In cruise at 1000 and 900 K it put the fan at `n` 0.784 and 0.741. Those two points are PAST the fan's last reading: the scratch search took the jump at the choked edge for an answer. Standing at
900 K the fan is slower than any speed tested, not past stall. The other fan points stand within 0.006, and the HP points within 0.005 in `n` and `φ`. What it means for § 4, which stays as frozen: T4's second half and T6 speak of cruise at 1000 K and
under, where the engine may now have no point to score.

### 5.2 *Fly it* steady (2027-01-02)

All the two-shaft steady engines: two nozzles, no bypass, one mixed exhaust (lit too), each with its cooling air charged or not. One reading, `ComponentMap::try_read`, in the three loops of `two_spool.rs` they share. Gates in
`rust/tests/rung118_steady.rs` and `rust/tests/sandbox_measured.rs`.

**How it is asked.** While the solve searches, a point off the chart gets a continuous stand-in (the line's end, or the end line's shape kept). The FINISHED point is asked of the chart itself and refused by the name of its edge (D3). A
route not built for a measured chart stops rather than fall back on a formula: one shaft, the slam, and the afterburner with no mixed exhaust are refused in words.

| gate | result |
|---|---|
| 1 | with the charts off the three loops ask the formulas in the same order. On Linux 54 older programs fail their last-digit comparisons, the same tests with the same numbers as on the parent commit; the Windows gate is the judge |
| 2 | the design point within 1e-8 on § 4's four designs; the cooled engine within 1e-5, its own loops' closure |
| 5 | rung 34's flow shape sampled as a test flies rung 111's engine (bypass 2; thrust, fuel, ratios, speeds, margins) within 5.0e-4, 9.1e-5, 3.1e-5 as the spacing halves |
| 6 | each edge, and each route not built, in plain words |
| 7 | 74A's plots paired by length or by flow: **no verdict below changes** |

**The scores.** 38 of the 56 grid points run.

| | verdict | measured charts | invented |
|---|---|---|---|
| T1 | **held** | full throttle: fan 1.7 % (3.0 % at fan ratio 2.4), HP 1.7 % (1.4 %) | 9 to 16 %, 26 to 33 % |
| T2 | **held, sooner than thought** | HP margin standing 2.0 % at 1500 K, nothing left at 1400 K (−0.15 %), past the line at 1200 K | 32 % to 5 % at 900 K |
| T3 | **held** | the fan's margin in cruise: 1.7, 3.0, 4.7, 6.2, 8.2 % from 1500 to 1100 K | 9.0 down to 7.0 % |
| T4 | **held; its second half cannot be scored** | the fan's `φ` never passes 1.000; at 1000 K no point | `φ` 1.17 at 900 K |
| T5 | **missed**, as expected | 0.5 % MORE fuel per thrust standing at 1300 K; at 1200 K no point | |
| T6 | **cannot be scored** | at 1000 K and under the fan's blades choke: no point | |
| T7 | **held, on two points each way** | the low-pressure compressor's margin 1.7 to 0.4 % by 1400 K, then past its line | |
| T8 | **held** | the arrow is negative at all 34 bypass points, −0.04 to −0.8 %; at bypass 0 it is rung 111's residue (1e-7) | |

**What the engines say that the overlay did not.** Bypass 6 runs in cruise only down to about 1075 K: then the HP compressor meets its stall line, and lower still the fan passes no more air. The engine with no bypass runs less than 200 K
below full throttle. The one that flies almost everywhere is bypass 2 with a fan ratio of 2.4: the ratio the fan was tested at. **These two machines do not suit the page's engine**, which is a finding about matching, not a fault of the charts:
74A has its vanes reset at every speed and no bleed, and still has nothing to spare.

**Three things to know when reading a point.**

1. **A margin can be a hair below zero on a compressor that is not past its stall line** (74A, −0.1 to −0.3 %). Its pressure peaks a little inside the line, not at the stall end, in NASA's own readings (90 %: 3.596, 3.596, 3.606): the
   efficiency is still climbing out of stall there. Rung 41's margin compares with the stall end. Shown as it is.
2. **The design point stands on a spike.** 74A's reference reading is a little above its neighbours, by about the reading error. So the engine steps 0.6 % in flow between full throttle and a few kelvin under it, and T8's arrow is largest there.
   At the design point itself the reading is taken as the answer.
3. **A gap can have running points on both sides.** Standing, bypass 2, 1000 K is past the stall line and 1100 and 900 K are not: the running line grazes it.

### 5.3 The throttle slam (2027-01-02)

Every two-shaft engine *Fly it* flies on these charts, slammed: two nozzles, no bypass, one mixed exhaust, cooled or not, temperature commanded or fuel metered. `rust/src/chart_forward.rs`; gates in `rust/tests/rung118_slam.rs`,
requests and words in `rust/tests/sandbox_measured.rs`. No new march: only the search inside one instant differs.

**The chart is read forward.** In a slam the speeds are known and the flow is not. Rung 40 tries core flows; on a measured line that is no unknown at all near choke, where one flow fits many pressures. So the unknown is the place along the line, `β`:

```text
HP      try β_H                                     outer search, on rung 40's own balance: the vane passes the air that came in
LP      the β_L whose delivery the HP face takes in φ_H(β_L) = φ(β_H, n_H)
fan     its chart gives all the air; its nozzle passes its part against the pressure it makes; the core gets the rest
```

**A run ends at the chart's edge** and names it: a stall line, the choked end, the fastest or the slowest speed. Trials may stand outside, by a stand-in with no step at the edge; a recorded point may not.

**D3 is loosened by 0.3 % at the top line alone.** Every design point sits on the fastest line (D2), so a throttle cut from full, which lifts the corrected HP speed by up to 0.12 % first, had no second point. Up to 0.3 % above the top line the line's
shape is kept: the spread of the speeds inside NASA's own "100 %" line (100.1 to 100.4 %). Beyond it the run stops. *Fly it* steady is not loosened.

| gate | result |
|---|---|
| 2 | the steady end, found forward, is *Fly it*'s point found backward: 6e-11 (two nozzles, none), 2.5e-10 (mixed), nine throttles |
| by hand | 24 unbalanced instants written out again with nothing but halvings: 6e-15; a scan of the whole HP line finds one root at each |
| 5 | rung 34's flow shape sampled as a test slams rung 114's engine (1100 → 1500 K, both throttle modes) within 5.6e-4, 1.3e-4, 3.4e-5 as the spacing halves |
| half the step | 2e-5, 4e-5 (fuel) |
| 7 | 74A's plots paired the two other ways: T9 and T10 keep their verdicts |

| | verdict | what ran |
|---|---|---|
| T9 | **held** | the HP compressor crosses its stall line 0.06 `τ` into the slam (fan ratio 1.6) or at 0.40 `τ` (2.4); metering fuel, at 0.02 and 0.14 `τ`. On the invented charts all four runs finish |
| T10 | **held, on part of the move** | from 1100 K (fan ratio 2.34) both engines stall the HP compressor: mixed at 0.12 `τ`, two nozzles at 0.36 `τ`. Over the 0.10 `τ` both run: fan −0.004 against −0.014, HP −0.051 against −0.016. On 1350 → 1450 K, which both finish: fan −0.0146 against −0.0151, HP −0.0163 against −0.0103 |

T10's fan half is thin where both finish: 3 % apart, against a factor of two on the invented charts (rung 117).

**What it takes to get through.** At bypass 2, fan ratio 1.6, in half a `τ`: to 1480 K from 1200 K stalls, from 1300 K does not. A real engine of this kind would need a limiter or bleed, which these runs do not have.

**Two things to know when reading a run.** (1) Metering fuel up to full throttle can end the run late (near 2.8 `τ`) with the HP compressor 0.3 % faster than NASA tested: the design point is a spike (§ 5.2, 2) and the engine
approaches it from beside. (2) The steady end at full throttle is the design point itself, as on *Fly it*; no search settles on the spike.

**Next:** the page's knob, then the close-out.
