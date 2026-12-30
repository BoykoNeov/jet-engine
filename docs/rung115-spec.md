# Rung 115 — THE MIXED EXHAUST

**Code.** `rust/src/mixer.rs` (the mixer, the mixed engine, the matched and the best fan), called from `turbofan.rs` and, cooled, `charged_two_shaft.rs`;
the burner behind it is `afterburner.rs`'s own. The page: `sandbox_mixed.rs`. **Gates and scoring:** `rust/tests/rung115.rs`, `rust/tests/sandbox_mixed.rs`, the
browser check. **No panel** (as rungs 112 to 114).
**Anchor:** `docs/plans/rung115-anchor-mixed-exhaust.md`: sources, derivation, every prediction frozen before any code, § 5 the build record.

Rung 109's turbofan blows two jets from two nozzles. Here the bypass air is led back into the core's gas behind the turbine, and one nozzle takes both. An
afterburner can then burn on all of the air. The design point only.

> **THE HEADLINE — a mixer wants its two streams level, so it wants a weaker fan than two nozzles do.** Evening out a pressure difference where
> they meet costs pressure, and the cost grows as its square; so the best fan sits near the matched one, not on it (the page's opening engine at bypass 2, cooled: 2.244 and 2.220). On the page's cruise design (thermally perfect, cooling free) at bypass 2, each exhaust at its own best fan, mixing saves **4.3 %** of the fuel per thrust with a fan ratio of 2.34 in place of
> 3.46. Standing still at bypass 8 it mostly COSTS fuel: nothing magnifies the gain there, and the extra pressure loss stays.
> **EXTENDS 109; BOUNDS its "the best fan does not make the two jets equally fast": with a mixer the fan is set by pressure, not speed. LIFTS its refusal of the afterburner.**

**The surprise.** *The fan is hardly a free choice any more.* The two streams must meet at one static pressure, and that holds only in a window: at bypass 2 the fan ratio runs
from 2.20 to 3.07, at bypass 8 from 1.43 to 1.64. Below it the core's gas would push the bypass air back up its duct; above it that air would arrive faster than sound.

## The device

Stations: 13 → **16** (the bypass duct's end) meets 5; **6A** is the mixed gas; then 7 (if lit) and 9.

* **One static pressure where they meet** (`p16 = p6`): nothing at a lip holds a pressure step. The core's Mach number there is a knob, because the designer chooses that area. The bypass
  air's Mach number and the two areas' ratio are OUTPUTS.
* **Mass, momentum and energy over a pipe of constant area** give the mixed gas, on the subsonic root. So the pressure lost by mixing is derived, not given. A knob adds the lobes' friction.
* **The mixed gas** carries the core's fuel over all the air. Fixed-property gases are mass-averaged; the reacting gas is exact; the equilibrium gas re-balances and freezes.
* **The bills.** Two nozzles: the bypass pays 0.98 for duct and nozzle. Mixed: it pays 0.99 for its duct, the mixing, 0.99 for friction, then the nozzle's 0.98 with the core.
* **Knobs:** mixed or not; core Mach 0.40 (0.1 to 0.8); duct 0.99; friction 0.99. **Readouts:** the fan ratio at which the streams match, the best one, the window that runs.
* **Refused in words:** either side of the window, a pipe that chokes, a turbine that cannot pay, *Fly it*. With no bypass air the switch does nothing.

## Reduce, and gates

| | gate | measured |
|---|---|---|
| 1 | separate is rung 109, bit for bit; mixed at bypass 0 is the turbojet | rungs 102, 109, 110, 112: the same printed output on both trees; bypass 0 equal in every bit |
| 2 | identical streams mix to themselves, to 1e−12 | 4.5e−13 |
| 3 | **an independent control volume**, closed form, perfect gas, to 1e−10 | 3.5e−14 (48 mixers) |
| 4 | bypass 1e−7 is the turbojet, to 1e−6 | see below: **as written it missed on the equilibrium gas** |
| 5 | mass, momentum, energy, entropy, asserted on every run | energy 1e−14 |
| 6–9 | the matched fan; the search against a scan; cooled with no air needed; the unlit afterburner | pass |
| 10 | NASA's TF30 gains (TM X-3568), within 0.7 to 1.3 times | 2.19–2.54 % at a temperature ratio of 2 (measured 2.5); 4.19–4.69 % at 2.5 (measured 4.0) |

**Gate 4's miss.** The equilibrium gas missed by 6.7e−5. The mixer re-balances the chemistry at the turbine's exit, which the turbojet does not, and the gas comes out 0.13 K warmer. The
gate now compares with a turbojet re-balanced the same way: −3.1e−6 at a core Mach of 0.4, −2.5e−7 at 0.1. That remainder is the pressure a moving gas loses when its chemistry
heats it, so it fades with the Mach number. It is a change of gate after the fact, made for a cause that was found.

## Scored — frozen before the code

Standing, 3 km at Mach 0.5, 11 km at Mach 0.8; `π_c` 15 and 40; 1400 and 1700 K; three gases. "Vacuous" means no mixed fan runs there.

| | claim | hit / miss / vacuous |
|---|---|---|
| P1 | the mixed best fan is weaker than the separate one | 129 / **6** / 9 |
| P2 | at it the streams nearly match, `pt16/pt5` 0.95 to 1.08 | 132 / **3** / 9 |
| P3 | 11 km: mixing saves 2 to 6 % at bypass 1, 2, 4 | 27 / **3** / 6 |
| P4 | standing, bypass 8: mixing costs fuel | 10 / **2** |
| P5 | the hotter engine saves more | 12 / 0 |
| P6 | the afterburner multiplies thrust by more at each step of bypass | 21 / 0 / 3 |
| P7 | the core's Mach number, 0.3 to 0.5, moves the best fuel by under 1 % | 36 / 0 (0.33 to 0.69 %) |
| P8 | charging the cooling air makes mixing save less | 12 / 0 |

* **P1, P2:** at `π_c` 40 and 1700 K with little bypass both best fans want more than the knob's top, 4. A tie at the top is counted as a miss, and there `pt16/pt5` is only 0.914.
* **P3:** 6.83 % at `π_c` 15, 1700 K, bypass 2: ABOVE the band. The least efficient core leaves the hottest gas to share.
* **P4:** a saving of 0.03 % at `π_c` 15, 1700 K, on two of the gases.
* **P6** is thinner than it looks: only two of eight cells per gas ran all four bypass ratios.

## Readings (the page's design, cruise)

* **Cooled for free → charged,** the saving at bypass 1, 2, 4, 8 (thermally perfect): 4.11, 4.31, 4.36, 3.12 % → 3.57, 4.13, 4.12, 2.82 %. Cooled turbine gas is colder: less to share.
* **Lit at bypass 2** (2000 K): 2.45 times the thrust (thermally perfect), 2.40 (equilibrium), with a throat about twice as big. As the page opens, cooled, at bypass 1: 2.04 times,
  against 1.44 on the turbojet.

## Concessions

* **Complete mixing.** Real mixers reach 60 to 85 % of the gain (NASA CR-174799, CR-2000-210035), so the real saving is smaller.
* **No worked mixed-flow engine was found that could be read in full.** The check on real hardware is gate 10, two streams and not a whole engine; that report's own computer deck gives 4.3 %
  where this gives about 2.4 and the test 2.5.
* **The mixer's length, weight and drag are free.** They are why many engines keep two nozzles.
* **A fixed-property gas keeps the mixed stream's heat capacity** after an afterburner has heated it.
* **The design point only.** Flown, the pipe's two areas are fixed and the bypass ratio settles on them: BUILT BY RUNG 116, 2026-12-30. The slam is still open.

## The page

*Design → Fan (turbofan) → Mix the bypass air into the core's jet:* its three knobs, a button that sets the matching fan, tiles, the fuel chart against two nozzles, stations 16 and 6A in the table and on the T–s
diagram. The afterburner lights behind it. *Engine* draws the cowl ending behind the turbine, at the model's area ratio, and one nozzle. An ideal twin whose streams cannot meet says so.
