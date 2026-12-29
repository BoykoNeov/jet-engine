# Rung 113 — REAL SECONDS: the rotors get a weight

**Code.** The model: `rust/src/rotor_inertia.rs` (each row's blades and disc, the sums, blade life). The page's request and the slam's switch:
`rust/src/sandbox_seconds.rs`, `SlamSettings::weights`, three knobs on `Settings`. **Gates and scoring:** `rust/tests/rung113.rs`,
`rust/tests/sandbox_seconds.rs`, the browser check. **No panel:** as rung 112, whose design it reads (D12 keeps the cooling charge off the command line).
**Anchor:** `docs/plans/rung113-anchor-real-seconds.md`: sources, derivation, every bar before its measurement, §§ 8–13 the build record. "§" below means the anchor's.

Since rung 34 every run in time has been counted in `τ`, the shaft's own response time, because the model had no rotor weight. The findings needed only the
ratio of a move to `τ`. A reader could not tell whether `0.5 τ` was a blink or a minute.

> **THE HEADLINE — one rotor's weight sets the UNIT; only the RATIO of two moves the answer.** `τ = I·ω²/P_ref` turns every run into seconds exactly, and by itself moves no result: at the
> opening settings one `τ` is **0.372 s**. But given a 1952 engine's own inertia, this model would answer a small fuel step **1.8 to 2.8 times faster** than
> that engine was measured to (§ 8.5). Its compressor's torque climbs more than twice as fast with speed as those engines' responses implied. So the
> seconds are the rotor's share only, and the page says so beside them. **DISCHARGES 34's "no inertia"; BOUNDS every number of seconds.**

**The second result.** *A heavy low-pressure shaft makes the high-pressure one quicker.* By their own weights the opening engine's shafts are 1.75 apart. Given that ratio, the
LP shaft lags, as expected; with the fuel metered the HP shaft reaches 90 % of its change **sooner** (1.46 → 1.38 τ) and the turbine peaks 15 K hotter. The slow LP delivers less air, the same
fuel burns hotter, and the hotter gas drives the HP turbine harder. I had predicted the opposite.

## The device

* **The time scale (§ 1).** `I·ω·dω/dt = P_net` against the march's `dν/ds = P_net/(P_ref·ν)` gives `τ = I·ω_d²/P_ref`, `P_ref` the shaft's design compressor power. One
  number per shaft, at every flight. For similar engines `τ ∝ √ṁ`.
* **One clock.** A two-shaft march counts the HP shaft's `τ`: `seconds = τ_H·s` for both shafts. The LP's own enters only as `ρ = τ_L/τ_H`.
* **The compressor (§ 9.2):** every row of rung 85's sizing, NASA Rotor 37's blade shape, titanium.
* **The turbine (D47, D48; § 9.1):** rung 112's stages. The gas leaves each rotor at axial Mach 0.35, which sets the blade length; the radius is the larger of what the loading needs and
  what a hub-to-tip ratio of 0.68 needs. The E3 blade's shape in cast B-1900, hollow when cooled.
* **The discs (D2, D5; § 9.3):** uniform-stress discs, sized to hold their blades at 1.2 × design speed at minimum yield.
* **Blade life (D47)** is a READING, from B-1900's rupture tests; outside their range it says so and never extrapolates.
* **The page.** *Engine*: masses, inertia, `τ`, each turbine blade's stress and life. *Fly it*'s slam: a second time scale in seconds, and seconds in the table and the stop notes. The engine
  weighed is the one that marches, on its gas. **Shaft weights** (D3): equal, the default, or each its own.
* **Knobs:** exit Mach, hub-to-tip ratio, disc safety factor; plus rung 112's stage count and loading. In the model only: the radius law (±3 % on `τ`), the blade aspect ratio, the overspeed.

## Reduce

* **Nothing in the cycle calls it.** Every earlier reply is byte-identical (642 of 642), and rung 6 is bit for bit.
* **Switch on at a ratio of 1 IS the equal run**, bit for bit; switch off writes no key.
* **The seconds divide by the marching plant's own `P_ref`**, to 1e−9 on four gases, cooled and not, one shaft and two.

## Scored — every bar was set before its measurement

| | bar | measured | score |
|---|---|---|---|
| P1 small-step time, 1952 cell | [0.7, 1.4] τ | 0.4525 τ | **MISS**: the headline |
| P1b its `·ν` over `ν` 0.75–1 | ±25 % | +92 % at 0.75 | **MISS**: the nozzle unchokes |
| P2 three 1952 engines: rpm; `I`; `τ` | ±30 %; [0.3, 1.0]; [0.7, 2.2] s | 3 of 3; **1 of 3**; 3 of 3 | inertia **MISSES**: a cooled blade's thick shape weighed solid |
| P5 opening design, one shaft, one stage | [0.4, 2.0] s | 0.441 s | hit, near the low end |
| P6 the turbine's share of `I` | 40–70 % | 76.0 % (three stages 68.3 %) | **MISS** |
| P7 `ρ`, opening design | [1, 3] | 1.75 | hit |
| W1 the marching engine's `ρ` | [1.70, 1.80] | 1.750 | hit |
| W2 each lowest `φ`, switch on | moves under 1 % | under 0.3 % | 4 of 4 |
| W3 peak temperature, fuel metered | +5 to +50 K | +15 K | hit |
| W4 time to 90 %: LP; HP | 1.2–1.75×; longer | 1.35× and 1.44×; **0.99× and 0.95×** | LP 2 of 2, HP **0 of 2** |

P4 (three published engines' spread) was settled by construction and gets no credit. P3 (`τ ∝ √ṁ`) is a gate.

## Readings

* **The opening engine:** HP rotor 19.8 kg, 0.406 kg·m², 20 760 rpm, 0.372 s; LP 9.18 kg, 0.285 kg·m², 13 799 rpm, 0.651 s. As one shaft: 23.9 kg, 16 796 rpm, 0.334 s.
* **Its HP turbine blade would last about 4 hours** in B-1900 (448 MPa at 1172 K); the LP's 512 and 330. A faster exit gas helps: 29 hours at Mach 0.5, on a smaller turbine. Stage loading hardly
  moves it, because the gas's volume sets the blade's pull, not its speed.

## Where it touches earlier rungs

* **34 — its concession DISCHARGED:** `τ` has a length. Its finding, the ratio, stands.
* **40, 43, 44, 45 — CONFIRMED** at a ratio an engine really has: the peak temperature rises with `ρ`, the lowest flow coefficients barely move.
* **39 — the HP shaft hears the LP mostly through the burner.** With the temperature held its time to 90 % barely moves (1.90 → 1.88 τ).
  The reason was probed on the uncooled plant, at one speed (§ 12); the times are the cooled engine's.
* **112 — its blade spin-up is charged at too low a speed** by up to 0.8 % of the LP shaft's work (§ 10): disclosed, not re-solved.

## Concessions

* **Not weighed:** shafts, drums, dovetails, seals, casings. A real rotor is heavier.
* **What makes real engines slower is not identified** (heat soaking into metal, the fuel system, a different chart). Rung 37's metal clock is not on two shafts.
* **The LP turbine's blades** are the HP's shape: too short for their chord, so somewhat heavy.
* **An uncooled engine is weighed as cooled for free:** its rows at the metal limit, hollow.
* **The drawing on *Engine* keeps its own shape;** the computed turbine sizes set the weights only.
* **Refused in words:** a turbofan (since weighed: rung 114); an uncooled design on *Engine*; with the switch on, `ρ` outside 0.2 to 5 (*Fly it*: 10 since rung 114).

## *Controls* (O28, settled by the user 2026-12-29; anchor § 14)

* **A stage knob**, 2 to 6, default 3: one HP stage, `n − 1` LP stages of equal work (rung 112's rule on rung 93's engine). Weighed for 20 kg/s at the design flight, because the rig marches per
  1 kg/s and `τ ∝ √ṁ`. Code: `rotor_inertia::try_rig`, `sandbox_seconds::controls_rotors`, `ControlsSettings::{stages, weights}`.
* **It moves the LP rotor only**: never the seconds (they are the HP shaft's), and a run only with **Shaft weights** at each its own; the march's LP turbine stays one block.
* **Readings, uncooled:** one `τ` is 0.183 s; `ρ` is 2.34 at 2 stages, 2.18 at 3, 2.09 at 6 (cooling charged: 0.188 s; 2.35, 2.18, 2.08).
* **Predictions:** `ρ` at 3 stages in [1.2, 3] hit; `τ_H` in [0.3, 1.2] s **MISSED**; `ρ` falling then rising again by 6 **MISSED**: it only falls.
