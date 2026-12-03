# A11 — the turbofan and the afterburner on the Engine view (plan, 2026-12-03)

**Status: DONE 2026-12-03.** All of § 4 landed. Two things found on the way, beyond § 1: the equilibrium gas's
`Clone` is a FRESH gas (no frozen mixture), so the run's gas is MOVED out of the run, never cloned — a clone panicked
on 207 survey designs; and a fan's hub at the compressor's 0.5 (§ 2) makes it 2–8 % wider than at a fan's 0.35, but
moves its speed EITHER way (−2 % to +20 %: rung 85 re-picks the blade speed with the hub). The page states THIS design's
two numbers (the reply sizes the fan again at hub 0.35), and words the fan's shaft "slower" or "faster" than the
compressor's by this design's own speeds — the final review caught both sentences quoting a range measured on other
designs. The screenshots found the front's station names colliding (0, 2, 13 within a short length): with a fan,
0, 13 and 19 are named below the engine, and the engine sits on the canvas's middle.

Roadmap A11 (`docs/plans/roadmap.md`), under the rule at its top (user, 2026-11-25): every engine hardware change
reaches the Engine view. The A9 view (`docs/plans/a9-cutaway-view-plan.md`) refused a fan (rung 109) and a lit
afterburner (rung 102) in words. This task draws both from the model's numbers.

## 1. Measured first (a throwaway probe, 2026-12-03)

- With a fan, the core's stations 0–4 are the turbojet's **bit for bit** on every gas (the fan joins at the turbine).
  So the front-zone flame (`flame()`, the Burner view's design run on the turbojet core) stays right for a turbofan.
  It becomes a native test.
- **A silent fault to fix first:** `throat()` rebuilt `build_turbojet` and read ITS station 9. Lit at 1800–2100 K it
  would have drawn the throat of the UNLIT gas (1201 K at the defaults); with a fan, the turbojet's hotter turbine exit.
  The browser check compares the drawing with the reply, so both would agree and pass. The only guard was a
  `debug_assert` (the gate runs `--release`). Fix: the throat is taken on the run's OWN station 9 and the run's own gas
  (`sandbox::run_with_gas` hands it out; the equilibrium gas carries the mixtures its burners froze).
- Rung 85's sizing works on the fan's duty (face `Tt2`, work `h(Tt13) − h(Tt2)`, default blade knobs): 1 stage at
  π_f 1.6, 2 at 2.5, 3 at 4 — realistic. With continuity at the fan face it gives a fan of about 0.35–0.6 m radius
  turning near 6 000–10 000 rpm, against the core compressor's 16 800.
- The lit nozzle throat over the unlit one (`a8_ratio`, already in the reply) moves: 1.26–1.39 over the cases tried.
- The fan nozzle chokes at the defaults (M19 ≈ 1.2): its throat is the cold sonic throat.

## 2. The user's choices (2026-12-03)

1. **The fan is computed, on its own shaft.** Its stage count, blade speed and front-row axial speed are rung 85's
   sizing on the fan's duty; its tip radius is continuity at its face for `(1+α)·ṁ` (the core air passes the fan
   root too) at the fan's own design Mach and rung 85's hub-to-tip ratio; its speed is tip speed over tip radius.
   That is a second shaft, usually slower — how real turbofans are built and how rung 110 flies one (on 215 of 3 040
   survey designs, small bypass ratios over low-pressure-ratio cores, it comes out FASTER: the page words it per design). The model lumps one
   turbine, so which turbine stage drives which shaft is DRAWN and listed.
2. **The fan at its true proportion.** The fan's tip radius over the compressor's is the model's; the whole engine
   shrinks radially to fit (at α = 15 the core is about a quarter of the fan).

## 3. What is computed, and from where

| Drawn | Source |
|---|---|
| Fan stage count, tip speed, face axial speed | `blade_speed::size` on the fan's duty, `BladeKnobs::default()` |
| Fan tip radius → its size over the core's | `tip_radius((1+α)·ṁ, Tt2, pt2, M_fan, γ, R, h)` / the compressor's |
| Fan shaft speed | `rpm(u_tip_fan, r_fan)`, slowed by the same stated factor |
| Share of parcels into the duct | `α/(1+α)` |
| Bypass colours | `Tt13` (fan exit), the fan throat, `T19` (the reply's stations 13, 19) |
| Bypass jet speed | `V19` |
| Fan nozzle throat temperature | `turbofan::try_cold_sonic_throat` on station 19's totals, sonic iff `p* ≥ p19` |
| The afterburner's burning zone colour | `Tt7` (the reply's station 7) |
| The lit nozzle's throat radius | the drawn dry throat × `√a8_ratio` |
| The lit nozzle throat temperature | the sonic throat on the lit station 9, on the lit gas (§ 1's fix) |

**Drawn, and listed:** the duct, cowls, splitter and every length; the fan's blade count and lean; which turbine
stage drives the fan; the flame holders and the afterburner flame's shape and flicker; speeds between the computed
points, in the duct and the afterburner.

**"Every loss at ideal"** also sets the fan's efficiencies and duct, and the afterburner's efficiency and holder
loss, to 1 — only when the fan or the afterburner is on, so every earlier ideal reply is unchanged. The afterburner's
heat-addition pressure loss stays (it is physics, not a knob), as the inlet's shock loss does.

## 4. Gates (A9's § 6, extended)

1. Native (`tests/sandbox_cutaway.rs`): every new number is the model's own call; the throat reads the reply's
   station 9 on the run's gas (a lit and a fan case, against an engine built in the test); the fan core's stations
   0–4 equal the turbojet's; the fan + afterburner design is refused by the Design run's own words; fan and
   afterburner check designs move every new number; the survey covers fans and afterburners (no panic).
2. Browser (`browser.mjs` § 17f): the page's replies are the native ones (the matching key gains α, π_f, the
   afterburner switch and Tt7); what the drawing USED equals the reply on two fan and two afterburner designs, and
   moves between them; tile and table counts per design; the two "refused" checks replaced.
3. Template (`tests/sandbox_page.rs`): the "Drawn, not computed" list names every new drawn item.
4. Screenshots: a fan at π_c 25 (crowded labels), a high bypass ratio (small core), the lit afterburner; desktop and
   phone.
