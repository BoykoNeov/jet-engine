"""Rung 112 part 1 — the hand route (`hand_estimates.py`) on the MODEL's perfect-gas constants (cp 1004 J/kg/K and
gamma 1.4 in both sections, 42.8 MJ/kg), one shaft, design flight: the figures `rust/tests/rung112.rs` compares with."""
import hand_estimates as h

h.CPC = h.CPT = 1004.0
h.GC = h.GT = 1.4
h.HPR = 42.8e6
h.RC = h.RT = 1004.0 * 0.4 / 1.4
for tt4, n, k in [(1500, 3, .5), (1500, 1, 1.), (1500, 3, 0.), (1800, 3, .5), (1800, 5, .5), (2100, 2, .5)]:
    c = h.run(tt4=tt4, n=n, k=k)
    print(f"{tt4} K, n {n}, k {k}: thrust {c['F']:.3f}  TSFC {c['tsfc']:.4f}  air {100 * c['sum_eps']:.4f} %  "
          f"U {c['U']:.2f} m/s")
