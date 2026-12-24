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
- `cost_probe.rs` → `cost_probe.txt` — the cost of re-setting the cooling shares (D15), asked early by a side note
  (2026-12-08). Existing code only, two-shaft perfect-gas rig A, native release build (`W:\temp\claude\rung112-cost-probe`,
  deleted after the run; its own release profile, no LTO). Part A: *Cool the turbine*'s fixed engine, one fixed-share point
  vs rung 93's `try_limited` (passes). Parts B/C: the default *Controls* slam per map shape, uncooled and at 5 % / 3 %,
  then at every recorded point the share fixed point assembled from rung 93's public pieces (`of_shares`, `try_need`,
  `shares_for` copied), by setting the core's `cooling` field and re-reading the point — passes from zero and from the
  previous point, the passes to 1e−6 / 1e−9 / 1e−12, the peak shares against rung 91's caps. The slam ESTIMATE is the
  fixed-share march × the mean passes on the fixed-share trajectory (a proxy: the re-set march's own trajectory differs).
- `hand_estimates.py` → `hand_estimates.txt` — anchor § 4: the HAND ESTIMATES behind the predictions, by an
  independent route (the advisor's rule): a closed-form two-gas perfect-gas turbojet written from § 3.4/§ 3.5's
  equations and Gauntner's published correlation, never calling the Rust model or reading the probes above. Plain
  Python, no dependencies: `py hand_estimates.py hand_estimates.txt`. E1 the default design, E2 the `Tt4` sweep and
  the technologies, E3 the stage count, E4 the spin-up, E5 re-set vs frozen (design-point slopes), E6/E11 the
  afterburner, E7 the taps, E8/E12 the turbofan, E9 the caps at 2400 K, E10 P1's sign over `π_c` × `Tt4` × flight.
- `cellcheck.rs` → `cellcheck.txt` — anchor § 4 (the advisor's check before freezing the bars): does every prediction
  cell RUN today, uncooled, on the page's own entry points (`sandbox::run`, `sandbox::fly`)? Existing code, no predicted
  quantity read. Scratch crate `W:\temp\claude\rung112-cellcheck` (deleted after use), each cell under `catch_unwind`
  (the page turns a model panic into words). 293 cells; the six refused are Fork B at 2100 K (the page's
  burner-overreach words), left out of P1.
- `hand_on_model_constants.py` — anchor § 8: `hand_estimates.py` run on the model's own perfect-gas constants, the
  independent figures `rust/tests/rung112.rs` holds the code to. Run from this folder: `py hand_on_model_constants.py`.
- `p8_scan.rs` → `p8_scan.txt`, `p8_scan_1240.txt` — anchor § 9: P8's whole grid, both readings of its row. Run as a test
  of the `turbojet` crate (copy to `rust/tests/`); nine and eleven minutes on four cores. `p8_scan.txt` is the file as it
  stands (three ratios on 1500 K designs, plus `π_c` 10 on a 1240 K one); `p8_scan_1240.txt` is it with the designs changed
  to the three ratios at 1240 K and the edges bisected to 0.01 K. In `p8_scan.txt` one point (`π_c` 19.5, 11 km, Mach 0.6,
  1655 K) is refused as an unbalanced shaft: it is inside the zone, and the solver now names the valve there. Its "net of
  slope" column uses a slope from a 1 K step below the switch.
- `hand_two_on_model_constants.py` — anchor § 11: `hand_two_shafts.py` on the model's own perfect-gas constants, its pressures
  re-marched on § 3.3's two held efficiencies, each case checked to have converged: the figures
  `rust/tests/rung112_two_shaft.rs` holds the code to. Run from this folder.
