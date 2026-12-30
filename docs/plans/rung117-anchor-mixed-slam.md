# Rung 117 anchor — THE MIXED EXHAUST SLAMMED (pre-registered 2026-12-30 — § 3)

**Seam:** rung 116's concession "steady throttles only", roadmap B1's last open line, the page's `NO_SLAM`. **User (2026-12-30):** *"Build the mixed slam"*.

**My calls, stated:** the plant is rung 114's (rungs 40 and 43's marches, 112's when cooled) with rung 116's pipe behind it: no new march, step or limiter. Uncooled, cooled and weighed
are all in; an afterburner in the slam and the equilibrium gas stay refused in words, as on every *Fly it* slam. Shipped as KNOBS: a miss below is a finding.

**Staging, each green and pushed:** this anchor → uncooled, its gates → cooled and weighed → the scores → the page → close-out.

**Status:** no rung-117 code exists and nothing below was probed. § 3 is reasoned from rungs 114 and 116.

## 0. GIVENS

* **Rung 114:** with two nozzles, the shaft speeds are states and the outer unknown is the core's flow; the fan's split of the air is solved inside each trial, against the outside pressure.
* **Rung 116:** both streams meet at one static pressure, in fixed shares `A6` and `A16` of one pipe; one throat `A8` passes everything. Steady, a second and slower balance exists near idle.
* **No published trace is matched.** NASA TM X-3261 (rung 114's S1) models an engine of this kind with air stored in its duct, and gives no cycle this model could be set to.

## 1. THE DEVICE

**The search runs over the pressure the streams meet at, `p6`, not over `M6`.** At held shaft speeds:

```text
core, fan     rung 114's closure, the fan blowing through A16 into p6           a duct cannot tell a room from a mixer: it feels a pressure
LP turbine    W45(x) = A6·ρV(pt5 → p6)                                          the core's gas leaves into the same room: M6 is an OUTPUT
the pipe      rung 115's mixer at that M6; its own meeting pressure must be p6  mass, momentum, energy
the nozzle    what A8 passes = what arrives                                     closes p6
shafts        rung 114's two rates, unbalanced                                  what the turbines give less what the compressors take drives them
the thrust    the one jet, per kg of core air: (1+f)(1+α)-stream less (1+α)V0   rung 116's
```

*Why it closes.* **At a held `p6` the engine ahead of the pipe is rung 114's, with both of its nozzles blowing into a room at `p6`.** Rung 116 held `M6` because its steady loop finds `pt5` last; with the speeds given,
holding `M6` would put the fan's back-pressure behind the turbine it depends on, a loop inside each trial. Holding `p6` there is none.

* **D1 — the residual,** "passes over arrives, less one", rises with `p6`: a higher pressure holds the bypass air back, slows the core's gas (less arrives) and pushes harder on the throat. One root, to be censused.
* **D2 — a trial that cannot run has a SIDE** (rung 116's D2): the fan blows nothing, or the core's gas cannot get out: `p6` too high. Either stream at sound speed, the pipe choked, nothing left for the nozzle: too low.
  Every other failure (a burner wall, a chart's end) is the closure's own and passes through unchanged.
* **D3 — one opening, one law** (rung 116's build record 4): both openings read the mixer's own flux, held at its sonic value past it.
* **D4 — the ends of the move are rung 116's steady points.** Each instant's search starts from the last one's answer; the answer may not depend on where it started.
* **D5 — cooled:** rung 112's instant inside the same search; none of the cooling air passes through the bypass. **Weighed:** rung 113's rotors, which stand ahead of the pipe.
* **D6 — a new way to stop:** the bypass air pushed back or at sound speed, named as the mixer's.

## 2. Gates

1. **The steady end is rung 116's point:** both rates vanish there (≤ 1e-8), and the instant's bypass, pressures, `M6` and thrust are the point's; cruise and standing, nozzle choked and not, four gases less equilibrium.
2. **Off is off.** Two nozzles: rungs 111, 112, 114's suites, same verdicts as the parent commit.
3. **By hand at UNBALANCED speeds:** the equations of § 1 written out again on a consistent perfect gas, sharing no code: both rates, bypass, `p6`, thrust ≤ 1e-6. (Gate 1 cannot see a wrong reference power.)
4. **One root:** a scan of `p6` at unbalanced speeds, on every chart shape.
5. **Fuel metered is the same instant** as temperature commanded, ≤ 1e-8.
6. **A cold start and a warm one give one answer** ≤ 1e-9; half the step moves no extreme by 1e-4.
7. **Cooled:** the rates vanish at rung 116's cooled points; with no air needed it is the uncooled instant.
8. **Every refusal in words;** the whole engine's energy on every instant.

## 3. Predictions — frozen now

**Grid.** Thermally perfect gas, the page's losses, designed in cruise (250 K, 50 kPa, Mach 0.85) at 1500 K, `π_c` 10; bypass 1, 2, 4, 8, each with rung 115's best fan; flights cruise and standing (288.15 K,
101 325 Pa); rung 114's three chart shapes; UP 1100 → 1500 K and DOWN back; ramp 0.5 τ, run to 6 τ, step 0.02 τ; equal shafts; temperature commanded, and UP also with the fuel metered.
**M** is the mixed engine, **S** the same engine and fan with two nozzles. A cell where either does not run is VACUOUS and said so.
**Excursion** `e` = the signed extreme (largest in size) of `φ(s) − φ_steady(Tt4(s))`, rung 44's. Temperature commanded unless said.

| | claim | cells |
|---|---|---|
| Q1 | **The mixer hands the core's heat to the fan:** in cruise, UP, the fan's `e` is lower (nearer stall) in M than in S | 12 |
| Q2 | and DOWN it is higher | 12 |
| Q3 | **Rung 114's turned direction survives only behind a weak fan:** cruise, UP, M: `e_fan > 0` at bypass 8, `< 0` at bypass 1 and 2 | 9 |
| Q4 | the HP compressor keeps its direction in M: UP `e < 0`, DOWN `> 0`, both flights | 48 |
| Q5 | and in cruise, UP, its excursion is larger than in S | 12 |
| Q6 | **the bypass ratio still lags high going up,** low going down, both flights; and in cruise by more than in S | 48; 24 |
| Q7 | metered, UP: the peak `Tt4` is within 30 K of S's | 24 |
| Q8 | metered, UP: the time to 90 % of the thrust change is within 15 % of S's | 24 |
| Q9 | metered, UP, cruise: `ρ` from 0.5 to 2 moves the lowest fan `φ` by under 2 % (rung 45) | 12 |
| Q10 | no run on the grid is stopped by the mixer | 72 |
| Q11 | **the second, slow balance near idle is one the shafts run away from** (one eigenvalue positive); the running one is held | every one found |

*Why.* **Q1, Q2:** one throat passes everything, so its flow goes as `pt6/√Tt6`. At a given `Tt4` the lagging engine has the hotter mixed gas (cooler air into the burner, so more fuel). The throat then passes less, and the fan's air is most of what waits. With two nozzles the bypass air never meets the heat.
**Q3:** behind a choked throat the fan's `φ` goes as `π_f/ν`: a strong fan loses pressure faster than speed when it lags, a weak one does not. **Q4, Q5:** the core sees its vane as before, but the bypass air has the room the lagging core
has not taken up, so the LP turbine expands less and by rung 104's law backs up on the HP shaft. **Q6:** core flow falls with two compressors' pressure, bypass air with one; the shared pipe then trades room (rung 116's P1).
**Q7, Q8:** the shafts and the burner are the same; the least certain of the list. **Q11:** two balances that merge and vanish as the throttle falls cannot both be stable: the determinant of the rates changes sign between them.

## 4. Concessions (named now)

No air is stored, in the duct least of all: here the duct couples the fan to the core, so its filling time would soften the first instants (about 0.8 kg behind 40 kg/s, some 20 ms: an estimate). Mixing is complete at every instant.
Loss ratios held. The seconds are the rotors' share only. No limiter on *Fly it*'s slam. Charts are representative shapes.

## 5. Build record

**2026-12-30.** Built as derived: the search over the meeting pressure, one root in all 216 scans. What the build taught:

* **False refusals at real idle points in cruise.** A trial pressure can ask the fan for more air than its chart holds, and that failed the whole instant. Such a trial now stands the fan at its chart's end and is
  told apart by its flow, which does not fill the bypass opening: a side of the search, never an answer.
* **The same check misread rounding.** With the bypass air almost at rest (Mach 5e−5) the opening's area carries a 1 % error, and the search was turned round. Met on the scored grid, on a run going down. The tolerance now grows as 1/M².
  Everything was rerun after it: no score moved.
* **Rung 116's steady search had a hole within 4 K of idle** (spec, "A repair in rung 116"), found by Q11.
* **The cooled slam's openings** had to come from the cooled design's own components, which carry the bypass duct's loss: 2.5 % off otherwise.
* **Bypass 8 in cruise, Q11:** the steady scan's second crossing (Mach 0.08 to 0.09) is no instant the shafts reach. Reported, not counted.
* **Scores:** the spec. Q1 and Q2 missed: the free room in the pipe outweighs the hot gas. Q7 missed; half of Q9 missed.
* **Linux:** `rung104`'s `r1b`, `two_spool_oracle` and `two_spool_transient_oracle` compare bits against Windows records and fail here on the parent commit too. The Windows gate judges them.
