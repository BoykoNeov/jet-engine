# Rung 113 — scratch scripts and their outputs

Run from a scratch crate depending on `turbojet` by path (one `[dependencies] turbojet = { path = ... }` line).

- `which_engine.rs` → `which_engine.txt` — anchor § 8, written and run BEFORE any rung-113 code: which engine each registered
  prediction reaches on rung 112's page, and where § 3.2's two turbine walls really lie. Existing code plus § 3.2's formulas.
  No inertia, time constant or turbine share is computed, and P2's shaft speed is not printed. Blade density 8221 kg/m³ is
  INCONEL 718's, standing in for B-1900's (not sourced yet); the taper factor 0.727 is CR-165608's (§ 7 O3).
- `p1.rs` → `p1.txt` — anchor § 8.5: P1 and P1b on the cell § 8.4 pinned (commit `adad4bf`, pushed before the run), with its sensitivities.
- `p1_why.rs` → `p1_why.txt` — why P1 misses: the compressor's and turbine's power slopes with speed at held fuel. `1/rate` is an
  independent route to the marched time (0.4538 against 0.4525).
