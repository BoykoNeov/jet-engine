"""Rung 112 part 3 — the two-shaft hand route (`hand_two_shafts.py`) on the MODEL's perfect-gas constants (cp 1004 J/kg/K
and gamma 1.4 in both sections, 42.8 MJ/kg), design flight, taps on HP-compressor stages only (D45): the figures
`rust/tests/rung112_two_shaft.rs` compares with. Thrust per TOTAL air. Each case is
checked to have CONVERGED: run2 stops silently after 400 passes, and a tap on a compressor-stage step alternates for ever
(1500 K, n 2, k 1 does). Run from this folder.

run2 expands every rotor at one e_t. The anchor (3.3) holds two efficiencies instead, eta_HPT and eta_LPT, split from the
page's eta_t on the uncooled design. `exit_pressure` re-marches the pressures that way (the shares, temperatures and blade
speeds do not see it); the thrust is then taken from that pressure."""
import math

import hand_estimates as h
import hand_two_shafts as t

for m in (h, t):
    m.CPC = m.CPT = 1004.0
    m.GC = m.GT = 1.4
    m.HPR = 42.8e6
    m.RC = h.RT = 1004.0 * 0.4 / 1.4

fl = h.flight()
t0, p0, v0, tt2, pt2 = fl
X = 1.4 / 0.4


def exit_pressure(c, tt4, n, k, alpha, pi_f):
    """pt5/pt2 on eta_HPT and eta_LPT."""
    e_c = math.log(10.0 ** (1 / X)) / math.log(1 + (10.0 ** (1 / X) - 1) / h.ETA_C)
    tt3 = tt2 * 10.0 ** (1 / (X * e_c))
    tt25 = tt2 * pi_f ** (1 / (X * e_c))
    tt13 = tt2 * (1 + (pi_f ** (1 / X) - 1) / 0.88)
    f = (tt4 - tt3) / (h.ETA_B * h.HPR / 1004.0 - tt4)
    # the uncooled design: the lumped turbine at eta_t, split at the HP work on its polytropic path
    dh, dl = ((tt3 - tt25) / (h.ETA_M * (1 + f)), ((tt25 - tt2) + alpha * (tt13 - tt2)) / (h.ETA_M * (1 + f)))
    t45, t5 = tt4 - dh, tt4 - dh - dl
    e_t = math.log(t5 / tt4) / math.log(1 - (dh + dl) / (h.ETA_T * tt4))
    eta = lambda a, b: (a - b) / (a - a * (b / a) ** (1 / e_t))
    eta_h, eta_l = eta(tt4, t45), eta(t45, t5)
    # the charged march's temperatures, from run2's own shares and works
    A = 1 + f
    P = math.prod(1 + w for w in c["w"])
    M, T, p, e_l = A / (1 + A * (P - 1)), tt4, 10.0 * h.PI_B, None
    for j in range(n):
        R = M * (1 + c["w"][2 * j])
        T1 = (M * T + (R - M) * c["coolant"][2 * j]) / R
        d = (c["dh_l"] if j else c["dh_h"]) / 1004.0
        if j == 0:
            p *= (1 - d / (eta_h * T1)) ** X
        else:
            if j == 1:
                whole = (n - 1) * d
                e_l = math.log(1 - whole / T1) / math.log(1 - whole / (eta_l * T1))
            p *= ((T1 - d) / T1) ** (X / e_l)
        air = R * c["w"][2 * j + 1]
        spin = (1 - k) * (c["U_l"] if j else c["U_h"]) ** 2 / 1004.0
        T, M = (R * (T1 - d) + air * (c["coolant"][2 * j + 1] + spin)) / (R + air), R + air
    assert abs(T - c["tt5"]) < 1e-6
    return p


for tt4, n, k, a, pf in [(1500, 3, .5, 0, 1.6), (1600, 2, 1., 0, 1.6), (1800, 3, .0, 0, 1.6), (1500, 3, .5, 6, 1.6),
                         (1800, 4, .5, 3, 2.0), (2100, 2, .5, 1, 3.0)]:
    c = t.run2(tt4=float(tt4), n=n, k=k, alpha=float(a), pi_f=pf, fl=fl, lp_taps=False)
    vane, blade = h.limits(1985, 10000.0)
    for r, w in enumerate(c["w"]):
        again = h.need(c["row_T"][r], 0.30 if r == 0 else 0.13, blade if r % 2 else vane, c["coolant"][r], h.FACTORS["film"])
        assert abs(again - w) < 1e-9, f"{tt4} K, n {n}: did not converge"
    # thrust again, on that pressure (the core jet alone moves)
    pt5 = exit_pressure(c, tt4, n, k, a, pf)
    v9 = lambda p: math.sqrt(2 * 1004.0 * c["tt5"] * (1 - (p0 / (p * pt2 * h.PI_N)) ** (1 / X)))
    F = c["F"] + (1 + c["fuel"] * (1 + a)) * (v9(pt5) - v9(c["pt5"])) / (1 + a)
    c["tsfc"] *= c["F"] / F
    c["F"] = F
    print(f"({tt4}.0, {n}, {k}, {a}.0, {pf}, {c['F']:.3f}, {c['tsfc']:.4f}, {pt5:.6f}, {100 * c['sum_eps']:.4f}, {c['U_h']:.2f}, "
          f"{c['U_l']:.2f}),  # stages {c['k_l']}+{c['k_h']}, sources {c['src']}, taps {[round(x, 1) for x in c['coolant']]}")
