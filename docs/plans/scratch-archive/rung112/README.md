# Rung 112 — scratch scripts and their outputs

Run from a scratch crate depending on `turbojet` by path (`W:\temp\claude\jet-probe112`, deleted after use).

- `onset_step.rs` → `onset_step.txt` — anchor § 3.1: the step D18 (re-equilibrate at each mixer) brings at the onset of
  blade air on the equilibrium gas. The rotor-exit gas, frozen since station 4, re-equilibrated with ZERO air added
  (absolute scale-B enthalpy and pressure held, T solved), on the page's default design (`Settings::defaults()`,
  `build_turbojet`), at two mixer places: after the whole turbine (station 5) and after one third of its temperature
  drop (D21's three stages; interstage pressure from the frozen isentropic relation — sizing only).
- `e3_*.py` (+ `e3_shell_output.txt`) — earlier, from commit `7bc67f5`: the turbine blade thickness sourced from NASA
  CR-165608 (the E3 HP turbine) for the anchor's O7 cooling-air choices.
- `later_rows.rs` → `later_rows.txt` — anchor § 7 O13: do the later turbine stages need cooling by the model's own
  correlation (Gauntner's 0.13 pattern factor for every row after the first stator)? Uncooled default engine,
  three stages of equal temperature drop, the page's default limits (full-coverage film, 1985, 10 000 h). Yes:
  stage 2 from about 1200 K, stage 3 from about 1300 K; at 1500 K they need more air than stage 1.
- `onset_stages.rs` → `onset_stages.txt` — anchor § 3.4 (D27, every stage cooled): `onset_step.rs` again, with the
  TWO-THIRDS place added (after one third / two thirds / all of the turbine's temperature drop, in that order per
  `Tt4`) and the `Tt4`s where the later rows' air begins (1111–1350 K, from `later_rows.txt`). Every later onset's
  step is under 0.02 K.
- `e3_cooling_sources.txt` — anchor § 7 O15 (no script): excerpts, with page numbers, from NASA CR-168069 (the GE E3
  core report) on where each turbine row's cooling air is taken from — the stage-2 VANES from a casing port at
  compressor stage 7 of 10, the rotor (every BLADE row) from compressor-exit air, pressure-boosted for backflow margin.
