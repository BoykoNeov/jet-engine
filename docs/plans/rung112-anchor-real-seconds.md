# Rung 112 anchor — REAL SECONDS (the rotors get a weight)

**Status: SKELETON, 2026-12-07.** The sources, the time-scale definition and the pre-registered predictions (§ 4)
are written BEFORE any code. Open design choices are listed in § 7; none is settled by measuring.

Roadmap direction **B2** (`docs/plans/roadmap.md` Part 3). The user's scope decisions (2026-12-07):

| decision | the user's choice |
|---|---|
| D1 turbine | **SIZE IT PROPERLY** — its blade speed from a hot-strength wall, its stage count from a loading limit (§ 3.2) |
| D2 discs | **FROM BLADE PULL** — a uniform-stress disc carrying its blades, material strength + a safety-factor knob (§ 3.3); NOT a thickness factor tuned to a published engine |
| D3 two shafts | **A SWITCH "shaft weights: equal / from the rotor sizes", OFF by default** — no current result moves |
| D4 number | **RUNG 112**; the turbofan slam (formerly "rung 112") becomes **rung 113** |
| D5 disc sizing (O4) | **1.2 × DESIGN speed, minimum yield, safety factor 1** — delegated by the user to my recommendation (2026-12-07), § 3.3 |

## 0. What it adds, in one paragraph

Every time on the page is in **spool time constants** `τ` (rung 34): the model has no rotor weight. This rung
estimates each rotor's polar moment of inertia `I` from the blades rung 85 already sizes, a turbine sized here for
the first time, and discs sized to hold their blades — and so turns `τ` into **seconds**. On one shaft that is a pure
relabel of the time axis (§ 1). On two shafts it also gives each shaft its OWN time constant, so the ratio
`ρ = τ_L/τ_H` (fixed at 1 on *Fly it*, a knob on *Controls*) becomes an OUTPUT — used only when the D3 switch is on.

## 1. The time scale — pinned in the CODE (not the spec)

The march integrates `dν/ds = P_net / (P_ref · ν)`, `s = t/τ`, `ν = N/N_d`:
- `rust/src/spool.rs:978` — `phi_dot = (mdot_air * p_net_spec) / (self.p_ref * nu)`;
- `P_ref` = the **design COMPRESSOR power at the design flight**, fixed when the transient is built
  (`spool.rs:518`, `p_ref = mdot_air_design * (h_c(Tt3) − h_c(Tt2))`); two shafts: one per spool, the LP and HP
  compressor powers (`two_spool_transient.rs:1355–1356`).

From `I·ω·dω/dt = P_net` (no ½ — the energy balance, not a kinetic-energy ratio):
`dν/dt = P_net / (I·ω_d²·ν)` ⇒ **`τ = I·ω_d² / P_ref`**, the definition rung 34 states. So:

- **seconds `t = τ·s`, with ONE `τ` per engine (per shaft)**, at every flight: `P_ref` is never re-read at the run's
  flight, so a slam at altitude keeps the design flight's `τ` (sandbox README "time stays in the design flight's
  spool time constant") and the seconds factor is the same number.
- `I·ω² = Σ mᵢ·Uᵢ²` (each rotating mass at its own blade/disc speed), so **`τ = Σ mᵢ·Uᵢ² / P_ref`** — the rotor's
  mass weighted by speed², over the air's power. No radius or rpm appears on its own.
- **Geometric similarity** (every sizing rule here is a Mach / stress / ratio rule, scale-free): `r ∝ √ṁ`,
  `m ∝ r³`, `U` fixed, `P ∝ ṁ` ⇒ **`τ ∝ √ṁ`** — bigger engines spool slower (P3).

## 2. SOURCES — read first-hand, with what each does and does NOT supply

- **NACA RM E51K21** (Gold & Rosenzweig, *A Method for Estimating Speed Response of Gas-Turbine Engines*, Lewis,
  Jan 1952; NTRS 19930087901), read first-hand (page images). **p. 9 table**, three turbojets, unnamed:

  | engine | `I` (lb-ft sec²) | max `N` (rpm) | `Q` at max (lb-ft) | `IN/Q` | measured τ (s) | computed τ (s) |
  |---|---|---|---|---|---|---|
  | A | 16.30 | 7 794 | 8 955 | 14.16 | 1.9 | 1.4 |
  | B | 2.40 | 12 500 | 2 192 | 13.68 | 1.5 | 1.6 |
  | C | 5.42 | 11 500 | 4 410 | 14.15 | 1.2 | 1.5 |

  Its method: `τ = I / (K_q·N_f)` with `Q = K_q·N²` (eq. 12, `n = 1` "consistent with all available data", p. 6),
  i.e. **`τ = I·N/Q` — exactly this project's `τ = I·ω²/P`** (`P = Q·ω`). p. 8: measured data spread "approximately
  ±20 percent"; computed-vs-measured "between 25 and 30 percent" at worst; p. 8–9: the three time constants are
  "nearly equal at maximum engine speed … in the face of substantial differences in the inertia, the torque, and the
  speed range". Summary/p. 3: the time constant "varies inversely with the equilibrium speed". Symbols (p. 11): `I`
  "polar moment of inertia of **entire engine (related to engine speed)**, lb-ft sec²"; `c_p` 0.243 Btu/lb °F.
  *Supplies:* `I`, `N`, `Q` ⇒ `P` and `τ` for three real engines; measured small-step time constants.
  *Does NOT supply:* airflow, pressure ratio, compressor type, stage counts, radii, the engines' names.
- **The unit reading, CHECKED (2026-12-07, arithmetic only):** `I` is a true moment in slug·ft² (= lb-ft sec²) and
  `N` in rpm, so `τ = I·(N·π/30)/Q`: A **1.486 s**, B **1.433 s**, C **1.480 s** — reproducing the "computed τ"
  column (1.4 / 1.6 / 1.5; B's 1.6 was read off the report's fitted curve, not `IN/Q`). The `IN/Q` column itself
  reproduces to 0.03. The OTHER reading (`I` already per rpm, `τ = IN/Q`) gives ~14 s against a measured
  1.2–1.9 s: **REFUTED**. In SI: `I` = 22.10 / 3.25 / 7.35 kg·m², compressor power `P = Q·ω` = **9.91 / 3.89 /
  7.20 MW**.
- **NACA Report 1011** (Otto & Taylor 1951) and **NASA TN D-6610** (Seldner, Mihaloew & Blaha 1972, the J85-13
  simulation) — read first-hand where checked (TN D-6610 pp. 2, 24–25, 54–60): the rotor equation is the same
  (`dN/dt = (30/π)²·(J/NI)·ΣẆΔh`, eq. 47), but **no inertia VALUE was found**. Report 1011 adds: altitude raises
  the time constant by `√θ₂/δ₂` (eq. 11) — the same statement as § 1's fixed design-flight `τ`. Not a source of
  numbers here.
- **Special Metals, INCONEL alloy 718**, Publication SMC-045 (Sept 2007), read first-hand: density **0.297 lb/in³**
  annealed and aged (Table 2) = 8221 kg/m³; **AMS 5662 and 5663 (bars, forgings & rings), 1700–1850 °F anneal and
  age, specified MINIMA**: 0.2 % yield **150 ksi** room temperature, **125 ksi at 1200 °F**; tensile 185/180 ksi RT,
  145/140 ksi at 1200 °F; stress rupture **100 ksi, 23 h, at 1200 °F**. *Supplies:* the turbine DISC material.
  *Does NOT supply:* a blade alloy (blades run hotter than 718's 1300 °F service limit), a long-life creep limit.
- **Ti-6Al-4V** (rung 85's source, Rolled Alloys 1052USe): 827.4 MPa min yield, 4429 kg/m³ — the compressor's blades
  AND discs.
- **NASA SP-290 Vol. 1** (Glassman ed., *Turbine Design and Application*, 1972; NTRS 19720019035), read first-hand
  pp. 44–48: speed-work parameter `λ = U²/(gJΔh′)` (2-66), loading coefficient `ψ = 1/λ = gJΔh′/U²` (2-67), axial
  stage `Δh′ = UΔVu/gJ` (2-68). *Supplies:* the definitions. *Still to read:* Ch. 3 (Whitney & Stewart,
  velocity diagrams, p. 69 ff.) for the stage-loading values a designer uses — the default of the `ψ` knob (§ 7 O2).
- **NASA TP 1659** (rung 85's): Rotor 37 — the compressor's constant-mean-line parent design (§ 3.1) and blade
  aspect ratio 1.19; still to read first-hand for solidity and thickness/chord (§ 7 O3).

## 3. The physics to build (derivations; each line says why it holds)

### 3.1 The compressor rotor — every row, not the front row K times

Rung 85 sizes the FRONT row only (`U_m`, `U_tip`, `h`, `K`); the Engine view adds the front row's tip radius by
continuity (`sandbox_cutaway::tip_radius`). **Build trap (registered):** `I` needs EVERY row's radii. Each row `i`
of the `K` gets its annulus from continuity at that row, `Aᵢ = ṁ / (ρᵢ·Vx)`, `ρᵢ` the row-inlet static density from
the stage stack's own per-row split (rungs 55/56), `Vx = Φ_d·U_m` held constant through the machine (disclosed).
The radius law is a knob — **constant mean radius (default: NASA TP 1659's parent design, "constant meanline
diameter")**, constant tip, constant hub — because it moves `I` (rear rows at a constant tip carry more metal far
out).

### 3.2 The turbine — sized for the first time (D1)

On the SAME shaft the turbine turns at the compressor's `ω`. Its free choice is its radius:
- **Strength wall.** An untapered blade's root stress `σ = ρ_b·U_tip²(1 − h²)/2` (rung 85's formula) is
  `ρ_b·ω²·A/(2π)` since `U_tip²(1−h²) = ω²(r_t² − r_h²) = ω²A/π` — **the turbine designer's `AN²` limit IS this
  formula**. With `ω` fixed and the exit annulus `A` fixed by continuity (exit axial Mach, a knob), the wall sets
  how far out the blades may sit; a taper factor (knob, disclosed) relieves it.
- **Continuity** at the turbine EXIT (its largest annulus): `A = ṁ₄·√Tt/(pt·MFP(M_x))`.
- **Stage count** from the loading limit: `K_t = ceil(Δh_t / (ψ_max·U_m²))`, `ψ_max` from SP-290 Ch. 3 (§ 7 O2).
- **The design rule (disclosed):** the turbine sits AT its strength wall (largest mean speed ⇒ fewest stages) — the
  same "the wall sizes the design" role rung 85 gives the compressor's airflow level.
- **Blade material:** a hot-strength allowable at the blade's metal temperature — a knob; its sourced default is
  § 7 O1's open question (718 stops at 1300 °F).

### 3.3 Discs from blade pull (D2) — the uniform-stress disc

A disc at uniform radial = hoop stress `σ_d` (Stodola's constant-strength disc) has the thickness profile
`t(r) = t_h·exp(a·(r_h² − r²))`, `a = ρ_d·ω²/(2σ_d)`, from the equilibrium of an element with `σ_r = σ_θ = σ_d`:
`d(t·r·σ_d)/dr − t·σ_d + ρ_d·ω²·r²·t = 0` ⇒ `dt/dr = −2a·r·t`. **The rim carries the blades:**
`σ_d·t_h·2π·r_h = F_blades`, the total centrifugal pull of the row's blades (untapered:
`F = ρ_b·A_b·ω²·(r_t² − r_h²)/2`, `A_b` the row's total blade cross-section). Closed forms (verified by the limit
`a → 0`, where `I_d → π·ρ_d·t·r_h⁴/2`, the flat disc):
- `I_d = 2π·ρ_d·t_h·e^{a r_h²} · [1 − e^{−a r_h²}(1 + a r_h²)] / (2a²)`;
- the blades: `I_b = ρ_b·A_b·(r_t³ − r_h³)/3`.
`σ_d = σ_y/SF` — the D2 safety-factor knob, at the disc's material temperature (Ti-6Al-4V compressor; IN 718 turbine,
its 1200 °F minimum). **Sizing speed (D5, settled 2026-12-07 before any number):** the disc body AND the blade pull on
its rim at the SAME `ω_s = k·ω_d`, `k` = rung 85's `overspeed` knob (1.2), with `σ_y` the specified MINIMUM and SF = 1.
14 CFR 33.27(b)(1) (read 2026-12-07 via the Cornell LII mirror of the eCFR, Amdt. 33-31, 76 FR 42023; eCFR itself refused
the fetch): no burst for 5 min at **120 % of the maximum permissible rotor speed** for any rating but a sub-2½-min OEI one;
(b)(3)'s 105 % of a failure-case speed needs a failure analysis the model has not got. Three disclosures: (i) 33.27 is a
BURST and growth rule; minimum YIELD at the overspeed is my conservative reading of it. (ii) The "maximum permissible
speed" is taken as the DESIGN speed `N_d`, not rung 85's redline `R`: `R` is the front blade's strength CAPABILITY
(1.395 at the default LP cell, rung 85 anchor § 6.2, because the airflow wall binds), not a declared operating limit, and
a real certified limit sits a few percent above full-power speed; sizing to `R` would load a disc ×(1.2·R)² ≈ 2.8 vs
1.44. The `R` variant is run once and reported as a SENSITIVITY, never a bar; a disc's margin at a physical speed `ν > 1`
(another flight) is `k/ν` and is reported where it is read. (iii) Equivalence: the sizing speed enters only through
`ω²`, so `k` at SF 1 ≡ design speed at SF `k²` — the knob is one number either way. Blades and discs fail DIFFERENTLY
and are kept apart: a turbine BLADE by creep at design speed (§ 3.2, O1), a disc by burst at the overspeed. `τ` still
uses `ω_d`. A solid disc (no bore), no rim
dovetail mass, no shaft, no stators (they do not turn) — every omission makes `I` LOWER (P2's one-sided bar).

### 3.4 Two shafts

Each spool's own rows and turbine; `τ_L`, `τ_H` from its own `I`, `ω` and `P_ref`; `ρ = τ_L/τ_H` an output. With the
D3 switch on, the two-shaft slam reads that `ρ`; off, `ρ = 1` (*Fly it*) / the knob (*Controls*), bit for bit
today's runs.

## 4. PREDICTIONS — registered before any code; bars FROZEN

A miss is a finding and ships as one; no bar moves after its number is seen.

- **P1 — the dynamics already in the model (no inertia model needed).** The model's small fuel-step time constant at
  design — fuel metered (rung 35's mode, as the RM stepped fuel), a +1 % fuel step, the 63 % time of `ν` — divided
  by `τ`. The RM's measured/`τ` ratios are 1.28 / 1.05 / 0.81. **Bar: in [0.7, 1.4].** P1b: the RM's "inversely
  with equilibrium speed" — `τ_small(ν)·ν` constant within **±25 %** over `ν` ∈ [0.75, 1] on the same engine.
- **P2 — rebuilding the RM's engines A, B, C.** Inputs DISCLOSED NOW, before running: each engine's `P_ref` from the
  table (9.91 / 3.89 / 7.20 MW); era cycle **`π_c` 5, `Tt4` 1100 K, sea-level static**, an era airflow level
  **`M_rel,lim` 1.0** (subsonic tips), ṁ from `P/Δh_c`. The model then predicts the max rpm and `I`; NO engine is
  sorted by a guessed identity (the RM names none and no compressor type). **Bars:** rpm within **±30 %** of the
  table's; **`I_model/I_pub` ∈ [0.3, 1.0]** — one-sided above, because the published `I` is the "entire engine
  (related to engine speed)", accessories and gearing included, and § 3.3's omissions all lighten the model; τ within
  **[0.7, 2.2] s**. Also run at `π_c` 4 and 6 and report how far the answers move (a sensitivity, not a bar).
- **P3 — `τ ∝ √ṁ`** (§ 1): **settled by construction, no credit**; gated (`τ(4ṁ)/τ(ṁ) = 2` to round-off).
- **P4 — the RM's "nearly equal" (spread 1.04).** Predicted: the model's three rebuilt `τ` spread (max/min) is
  **≥ 1.2**, because its engines differ in power by 2.5× and it scales as `√ṁ`. If it lands near the RM's, that is
  a finding about what the scaling hides.
- **P5 — the page's default engine** (`π_c` 10, `Tt4` 1500 K, ṁ 20 kg/s, the panels' flight): **`τ` in
  [0.4, 2.0] s.**
- **P6 — the turbine's share.** At the default engine the turbine (blades + disc) carries **40–70 %** of the
  rotor's `I`.
- **P7 — two shafts.** On *Fly it*'s default two-shaft design, the derived **`ρ = τ_L/τ_H` ∈ [1, 3]** (the LP spool
  is larger and slower-bladed for its power).

## 5. Reduce

The rung adds a READING (seconds) and, behind the D3 switch, an input. With the switch off, every march is today's,
bit for bit, at every knob; the seconds axis is `τ·s`, a multiplication after the march (gate: every shipped
trajectory's `s` column unchanged). With the switch on and the derived `ρ` forced to 1, the slam is today's.

## 6. The page (sketch — the plan, not this anchor, settles it)

The time axis of every transient view in seconds beside `τ`; the Engine view lists each rotor's mass, inertia and
`τ` (rows, turbine, discs — the turbine is no longer "drawn": its stage count becomes computed, roadmap rule
"engine changes reach the cutaway"); the D3 switch on *Fly it*'s slam; *Controls*' `ρ` knob gains "from the rotor
sizes".

## 7. OPEN — to settle before code (none by measuring the answer)

- **O1** The turbine BLADE allowable and its source (718's sheet stops at 1300 °F; a cast blade alloy's 1000 h
  rupture stress at a stated metal temperature, or rung 93's metal temperature feeding a sourced curve).
  **Still OPEN (2026-12-07), what is known:** ONE allowable cannot serve P2 (era engines, `Tt4` 1100 K, uncooled) and
  P5 (1500 K) — it must be a rupture-stress-vs-TEMPERATURE curve read at each engine's own blade metal temperature
  (rung 93's: `0.92·Tt41` + 150 °R hot spot, cooled or not). **Gauntner (NASA TM-81453, 1980, read first-hand p. 4)
  states NO stress**: his `TMBLAD = (10·YEAR − 17740) − (100·log ELIFE − 400)` °R is a "state-of-the-art bulk metal
  temperature" vs year and life (10 000 h default, p. 6), from his ref. 5 fig. 8 (2110 °R blade, 1985) — a temperature
  limit, not a strength, so it cannot size the turbine. **Tried and refused:** Nickel Institute pubs 337 (Alloy 713C)
  and 393 (cast alloys' rupture table) — HTTP 403 to automated fetches; TMS "Typical Cast Superalloys" — a
  bibliography, no numbers. **Next to read:** a NASA report with a cast-alloy rupture TABLE (stress, temperature,
  life) to fit a Larson–Miller line — candidates NTRS 19700029018 (cast IN-100), 19810010746 (B-1900),
  19790015950 (DS MAR-M 247). No temperature is picked to make P2/P5 fit.
- **O2** `ψ_max` and the turbine exit axial Mach — SP-290 Ch. 3 values, read first-hand.
- **O3** Blade cross-section `A_b`: aspect ratio, solidity, thickness/chord — Rotor 37 (TP 1659) for the compressor,
  an SP-290 example for the turbine.
- **O4 — SETTLED 2026-12-07 (D5, § 3.3):** 1.2 × design speed, minimum yield, SF 1; the redline variant a sensitivity.
  (First chosen as 1.2 × the redline; changed the same day, before any number, once the redline was read at 1.395.)
  **O4b (disclosed, not open):** the compressor discs use Ti-6Al-4V's ROOM-temperature minimum (rung 85's), though rear
  discs run near `Tt3`; a hotter, weaker disc would be heavier, so this omission too makes `I` LOWER (P2's one-sided bar).
- **O5 — DONE 2026-12-07.** The renumbering edits for the turbofan slam → rung 113: `docs/plans/roadmap.md`, `docs/rung111-spec.md`,
  memory, the page's "comes with the next rung" refusal and its gate (`rust/tests/sandbox_two_slam.rs`).
