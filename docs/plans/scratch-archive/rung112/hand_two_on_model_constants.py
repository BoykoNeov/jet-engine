"""Rung 112 part 3 — the two-shaft hand route (`hand_two_shafts.py`) on the MODEL's perfect-gas constants (cp 1004 J/kg/K
and gamma 1.4 in both sections, 42.8 MJ/kg), design flight: the figures `rust/tests/rung112_two.rs` compares with."""
import hand_estimates as h

h.CPC = h.CPT = 1004.0
h.GC = h.GT = 1.4
h.HPR = 42.8e6
h.RC = h.RT = 1004.0 * 0.4 / 1.4
import hand_two_shafts as t  # noqa: E402 - it copies the constants when imported

for tt4, alpha, pi_f, n, k in [(1500, 0., 1.6, 3, .5), (1500, 6., 1.6, 3, .5), (1800, 0., 1.6, 3, 0.), (1800, 6., 1.6, 4, .5),
                               (1500, 2., 2.5, 3, .5), (2100, 0., 1.6, 2, .5)]:
    c = t.run2(tt4=tt4, alpha=alpha, pi_f=pi_f, n=n, k=k, lp_taps=False)
    print(f"({tt4}.0, {alpha}, {pi_f}, {n}, {k}, {c['F']:.3f}, {c['tsfc']:.4f}, {100 * c['sum_eps']:.4f}, {c['U_h']:.2f}, "
          f"{c['U_l']:.2f})  coolants {[round(x, 1) for x in c['coolant']]} stages {c['k_l']}+{c['k_h']} vane pt {[round(x, 3) for x in c['row_p']]}")
