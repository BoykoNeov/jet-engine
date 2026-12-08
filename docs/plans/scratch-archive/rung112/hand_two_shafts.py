"""Rung 112 § 3.3 (D42) — the HAND ROUTE on TWO SHAFTS (written 2026-12-08, before any rung-112 code).

The same independent route as hand_estimates.py (imported from it: the gas pair, the losses, Gauntner, the flight),
re-split by D42: stage 1 is the HP turbine (its work = the HP compressor's), stages 2..n the LP turbine (their work =
the LP compressor's + the fan's bypass work, shared equally per kg of the gas passing each stage). Never calls the Rust
model, never reads its outputs.

Approximations beyond hand_estimates.py's, stated:
- the LP compressor (the fan's core side) and the HP compressor both on the lumped compressor's polytropic e_c
  (split_rung109's rule); the fan's bypass side at the hand route's 0.88 isentropic;
- each compressor's stage count is rung 85's FORMULA re-typed here (airflow wall at M_rel 1.4, strength wall of
  Ti-6Al-4V, h 0.5, phi_d 0.537, the Engine view's chart slope l = 0.7 (MapShape::Flow), the face's cold-gas gamma/cp), equal temperature rise per stage within it;
- one polytropic e_t for every rotor, from the uncooled lumped block at eta_t (as hand_estimates.py).

Question 1 (the advisor's check): can D31's tap rule ("the lowest stage exit, in flow order, with >= 2 % over the
row's inlet") ever pick an LP-compressor stage? An LP stage wins iff some LP vane's inlet total pressure x 1.02 is at
or below the LP compressor's exit pressure pt25 — independent of the LP stage count.
Question 2: the opening design's bill (pi_c 10, pi_f 1.6, bypass 0, n 3) against the one-shaft n 3 bill.
Question 3: P7's re-estimate (bypass 6, pi_f 1.6) on the split turbine.
"""
import math
import sys

from hand_estimates import (CPC, GC, CPT, GT, RC, HPR, PI_D, ETA_C, ETA_B, PI_B, ETA_T, ETA_M, PI_N, S, FACTORS,
                            limits, need, flight, run as run_one)

SIGMA_RHO = 827.4e6 / 4429.0


def stage_count(tt_face, dh, h=0.5, m_rel=1.4, phi_d=0.537, overspeed=1.2, l=0.7):
    """Rung 85's integer stage count, its formula re-typed (cold-gas gamma/cp at the face)."""
    kt = 2.0 / (1.0 + h)
    a2 = m_rel * m_rel * GC * RC
    u_air = math.sqrt(a2 * tt_face / (phi_d * phi_d + kt * kt + a2 * phi_d * phi_d / (2.0 * CPC)))
    u_str = math.sqrt(2.0 * SIGMA_RHO / (1.0 - h * h)) / overspeed / kt
    u = min(u_air, u_str)
    return max(1, math.ceil(dh * (1.0 + l) / (u * u) - 1e-12))


def run2(tt4=1500.0, pi_c=10.0, pi_f=1.6, alpha=0.0, n=3, psi=2.0, k=0.5, tech="film", charge=True, taps=True,
         fl=None, year=1985, life=10000.0, lp_taps=True):
    assert n >= 2, "two shafts need one HP + at least one LP stage (D42)"
    t0, p0, v0, tt2, pt2 = fl or flight()
    tt3 = tt2 * (1 + (pi_c ** ((GC - 1) / GC) - 1) / ETA_C)
    e_c = math.log(pi_c ** ((GC - 1) / GC)) / math.log(tt3 / tt2)
    tt25 = tt2 * pi_f ** ((GC - 1) / (GC * e_c))
    pt25, pt3 = pt2 * pi_f, pt2 * pi_c
    pt4 = pt3 * PI_B
    v_lim, b_lim = limits(year, life)
    fac = FACTORS[tech]
    f = (CPT * tt4 - CPC * tt3) / (ETA_B * HPR - CPT * tt4)
    tt13 = tt2 * (1 + (pi_f ** ((GC - 1) / GC) - 1) / 0.88)
    # the uncooled lumped turbine's polytropic efficiency (as hand_estimates.py)
    wc0 = CPC * (tt3 - tt2) + alpha * CPC * (tt13 - tt2)
    dtt0 = wc0 / (ETA_M * (1 + f) * CPT)
    tau_s = 1 - dtt0 / (ETA_T * tt4)
    if not (tau_s > 0 and dtt0 < tt4):
        raise ValueError("the turbine cannot drive this compressor and fan")
    e_t = math.log((tt4 - dtt0) / tt4) / ((GT - 1) / GT * math.log(tau_s ** (GT / (GT - 1))))
    # compressor stage exits in flow order: LP then HP (equal temperature rise within each), pressures by e_c
    k_l = stage_count(tt2, CPC * (tt25 - tt2)) if pi_f > 1 else 0
    k_h = stage_count(tt25, CPC * (tt3 - tt25))
    st = [(tt2 + (tt25 - tt2) * (i + 1) / k_l, "LP") for i in range(k_l)]
    st += [(tt25 + (tt3 - tt25) * (i + 1) / k_h, "HP") for i in range(k_h)]
    st = [(T, pt2 * (T / tt2) ** (GC * e_c / (GC - 1)), where) for T, where in st]
    if not lp_taps:
        st = [x for x in st if x[2] == "HP"]

    rows = 2 * n
    w = [0.0] * rows
    coolant = [tt3] * rows
    src = ["exit"] * rows
    for it in range(400):
        A = 1 + f
        P = 1.0
        for x in w:
            P *= 1 + x
        G = A / (1 + A * (P - 1))
        sum_eps = (P - 1) * G
        eps, ent = [], G
        for x in w:
            eps.append(x * ent)
            ent *= 1 + x
        # compressor powers per kg FACE air; a tap pays only up to its stage (LP tap: no HP work either)
        w_lp = CPC * (tt25 - tt2) + alpha * CPC * (tt13 - tt2)
        w_hp = CPC * (tt3 - tt25)
        for r in range(2, rows, 2):
            if src[r] == "LP":
                w_lp -= eps[r] * CPC * (tt25 - coolant[r])
                w_hp -= eps[r] * CPC * (tt3 - tt25)
            elif src[r] == "HP":
                w_hp -= eps[r] * CPC * (tt3 - coolant[r])
        R, M = [], G
        for j in range(n):
            R.append(M + eps[2 * j])
            M = R[-1] + eps[2 * j + 1]
        dh_h = (w_hp / ETA_M) / (R[0] - (1 - k) * eps[1] / psi)
        sum_eb_l = sum(eps[2 * j + 1] for j in range(1, n))
        dh_l = (w_lp / ETA_M) / (sum(R[1:]) - (1 - k) * sum_eb_l / psi)
        dhs = [dh_h] + [dh_l] * (n - 1)
        T, p, M = tt4, pt4, G
        row_T, row_p = [], []
        for j in range(n):
            row_T.append(T + S)
            row_p.append(p)
            T1 = (M * CPT * T + eps[2 * j] * CPC * coolant[2 * j]) / (R[j] * CPT)
            row_T.append(0.92 * T1 + S)
            T2 = T1 - dhs[j] / CPT
            if not (T2 > 0 and dhs[j] > 0):
                raise ValueError("the turbine cannot drive this compressor and fan")
            p = p * (T2 / T1) ** (GT / ((GT - 1) * e_t))
            U2 = dhs[j] / psi
            hc = CPC * coolant[2 * j + 1] + (1 - k) * U2
            T = (R[j] * CPT * T2 + eps[2 * j + 1] * hc) / ((R[j] + eps[2 * j + 1]) * CPT)
            M = R[j] + eps[2 * j + 1]
        tt5, pt5 = T, p
        new_cool, new_src = [tt3] * rows, ["exit"] * rows
        if taps:
            for j in range(1, n):
                for T_s, p_s, where in st:
                    if p_s >= 1.02 * row_p[j]:
                        new_cool[2 * j], new_src[2 * j] = T_s, where
                        break
        if not charge:
            coolant, src = new_cool, new_src
            break
        pats = [0.30 if r == 0 else 0.13 for r in range(rows)]
        w_new = [need(row_T[r], pats[r], v_lim if r % 2 == 0 else b_lim, new_cool[r], fac) for r in range(rows)]
        if max(abs(a - b) for a, b in zip(w_new, w)) < 1e-12 and new_cool == coolant:
            break
        w, coolant, src = w_new, new_cool, new_src
    if not (pt5 * PI_N > p0):
        raise ValueError("the core nozzle cannot exhaust against the outside air (the page refuses this)")
    fuel = f * (1 - sum_eps)
    t9 = tt5 * (p0 / (pt5 * PI_N)) ** ((GT - 1) / GT)
    F = (1 + fuel) * math.sqrt(max(0.0, 2 * CPT * (tt5 - t9))) - v0
    if alpha:
        t19 = tt13 * (p0 / (pt2 * pi_f * 0.98)) ** ((GC - 1) / GC)
        F += alpha * (math.sqrt(2 * CPC * (tt13 - t19)) - v0)
    F /= (1 + alpha)
    fuel /= (1 + alpha)
    # the smallest LP-vane margin over the LP compressor's exit (LP wins iff >= 0)
    lp_win = max((pt25 / (1.02 * row_p[j]) - 1 for j in range(1, n)), default=float("-inf"))
    return dict(F=F, tsfc=fuel / F * 1e6, fuel=fuel, sum_eps=sum_eps if charge else 0.0, w=w, src=src,
                coolant=coolant, row_p=[x / pt2 for x in row_p], pt25=pi_f, pt5=pt5 / pt2, k_l=k_l, k_h=k_h,
                U_h=math.sqrt(dhs[0] / psi), U_l=math.sqrt(dhs[1] / psi), dh_h=dhs[0], dh_l=dhs[1], tt5=tt5,
                row_T=row_T, lp_win=lp_win, spin_hp=(1 - k) * dhs[0] / psi * eps[1])


def pct(a, b):
    return 100 * (a / b - 1)


def main():
    out = []
    p = out.append
    stand = flight(288.15, 101325.0, 0.0)
    # Q1: can an LP stage win? Uncooled-geometry pressures are enough to place the taps; read on the CHARGED march.
    t0_, p0_, v0_, tt2_, pt2_ = flight()
    tt3_ = tt2_ * (1 + (10.0 ** ((GC - 1) / GC) - 1) / ETA_C)
    p(f"Q0 the re-typed rung-85 count at the one-shaft default (pi_c 10, cruise): {stage_count(tt2_, CPC * (tt3_ - tt2_))} "
      f"(the Engine view's real count: 5)")
    p("Q1 can D31's rule pick an LP-compressor stage? (LP wins iff some LP vane's pt x 1.02 <= pt25)")
    p("   margin = max over LP vanes of pt25/(1.02 pt_vane) - 1  (>= 0: an LP stage wins)")
    worst = None
    cells = 0
    wins = []
    for fl_name, fl in (("cruise", None), ("standing", stand)):
        for pi_c in (5.0, 10.0, 20.0, 40.0):
            for pi_f in (1.2, 1.6, 2.0, 3.0, 4.0):
                if pi_f >= pi_c:
                    continue
                for alpha in (0.0, 1.0, 3.0, 6.0, 10.0, 15.0):
                    for n in (2, 3, 4, 5):
                        for tt4 in (1300.0, 1500.0, 1800.0, 2100.0):
                            try:
                                c = run2(tt4=tt4, pi_c=pi_c, pi_f=pi_f, alpha=alpha, n=n, fl=fl)
                            except (ValueError, ZeroDivisionError, AssertionError):
                                continue
                            if not (c["F"] > 0):
                                continue
                            cells += 1
                            if worst is None or c["lp_win"] > worst[0]:
                                worst = (c["lp_win"], fl_name, pi_c, pi_f, alpha, n, tt4)
                            if any(s == "LP" for s in c["src"]):
                                wins.append((fl_name, pi_c, pi_f, alpha, n, tt4, round(100 * c["lp_win"], 2)))
    p(f"   cells run (thrust > 0): {cells}; closest to an LP win: margin {100*worst[0]:+.2f} % at "
      f"{worst[1]} pi_c {worst[2]} pi_f {worst[3]} alpha {worst[4]} n {worst[5]} Tt4 {worst[6]}")
    p(f"   cells where an LP stage feeds a vane: {len(wins)}")
    from collections import Counter
    by = Counter((w_[0], w_[1], w_[2], w_[3]) for w_ in wins)
    tot = Counter()
    for fl_name, fl in (("cruise", None), ("standing", stand)):
        pass
    p("   LP-win cells by (flight, pi_c, pi_f, alpha): count of (n, Tt4) cells out of 16")
    for key in sorted(by):
        p(f"     {key}: {by[key]}")
    small = [w_ for w_ in wins if w_[1] >= 10.0 and w_[3] <= 6.0]
    p(f"   of them at pi_c >= 10 and alpha <= 6: {len(small)}")
    for w_ in small[:30]:
        p(f"     {w_}")
    # Q1b: what "HP stages only" costs on the cells where an LP stage would win
    p("   'HP stages only' on those cells: thrust and TSFC change against the rule with LP taps allowed")
    dF, dT, refused = [], [], []
    for w_ in wins:
        fl = None if w_[0] == "cruise" else stand
        kw = dict(pi_c=w_[1], pi_f=w_[2], alpha=w_[3], n=w_[4], tt4=w_[5], fl=fl)
        a = run2(**kw)
        try:
            b = run2(lp_taps=False, **kw)
        except ValueError:
            refused.append(w_)
            continue
        dF.append(pct(b["F"], a["F"]))
        dT.append(pct(b["tsfc"], a["tsfc"]))
    p(f"     thrust {min(dF):+.3f} … {max(dF):+.3f} %, TSFC {min(dT):+.3f} … {max(dT):+.3f} % (median thrust "
      f"{sorted(dF)[len(dF)//2]:+.3f} %)")
    p(f"     refused under 'HP stages only' (core nozzle cannot exhaust): {len(refused)} — {refused[:8]}")
    # Q2: the opening design vs one shaft
    p("\nQ2 the opening design (pi_c 10, pi_f 1.6, bypass 0, n 3, 1500 K, cruise, film) vs the one-shaft n 3 bill:")
    c, u = run2(), run2(charge=False)
    o, ou = run_one(), run_one(charge=False)
    p(f"   two shafts: air {100*c['sum_eps']:.3f} %  rows {[round(100*x,3) for x in c['w']]}  dF {pct(c['F'],u['F']):+.2f} %"
      f"  dTSFC {pct(c['tsfc'],u['tsfc']):+.2f} %")
    p(f"     U_HP {c['U_h']:.0f} m/s, U_LP {c['U_l']:.0f} m/s; stage work HP {c['dh_h']/1e3:.1f} kJ/kg, LP {c['dh_l']/1e3:.1f} "
      f"kJ/kg each; HP share of the turbine work {c['dh_h']/(c['dh_h']+2*c['dh_l']):.3f}; compressor stages LP {c['k_l']}, HP {c['k_h']}")
    p(f"     row gas T (V1,B1,V2,B2,V3,B3) {[round(x,0) for x in c['row_T']]}; vane inlet pt/pt2 {[round(x,3) for x in c['row_p']]}; "
      f"pt25/pt2 {c['pt25']}; taps {c['src']} coolants {[round(x,1) for x in c['coolant']]}")
    p(f"     HP blade spin-up {c['spin_hp']:.0f} J/kg face air")
    p(f"   one shaft:  air {100*o['sum_eps']:.3f} %  rows {[round(100*x,3) for x in o['w']]}  dF {pct(o['F'],ou['F']):+.2f} %"
      f"  dTSFC {pct(o['tsfc'],ou['tsfc']):+.2f} %  U {o['U']:.0f} m/s")
    # Q3: P7 on the split turbine
    p("\nQ3 P7 re-estimated on the split turbine (pi_c 10, film, cruise): dTSFC % charged vs uncooled")
    for a in (0.0, 6.0):
        line = []
        for tt4 in (1200, 1250, 1300, 1350, 1400, 1450, 1500, 1550, 1600, 1650, 1800):
            c, u = run2(tt4=tt4, alpha=a), run2(tt4=tt4, alpha=a, charge=False)
            line.append(f"{tt4}:{pct(c['tsfc'],u['tsfc']):+.2f}")
        p(f"   alpha {a} pi_f 1.6: " + " ".join(line))
    for a in (0.0, 6.0):
        c, u = run2(alpha=a), run2(alpha=a, charge=False)
        lc, lu = run_one(alpha=a), run_one(alpha=a, charge=False)
        p(f"   1500 K alpha {a}: split dF {pct(c['F'],u['F']):+.2f} % dTSFC {pct(c['tsfc'],u['tsfc']):+.2f} % air "
          f"{100*c['sum_eps']:.2f} %  | lumped (hand_estimates) dF {pct(lc['F'],lu['F']):+.2f} % dTSFC "
          f"{pct(lc['tsfc'],lu['tsfc']):+.2f} %; taps {c['src']}; U_LP {c['U_l']:.0f}")
    def sweep_a(a):
        try:
            return f"a{a}:{pct(run2(alpha=a)['tsfc'], run2(alpha=a, charge=False)['tsfc']):+.2f}"
        except ValueError:
            return f"a{a}:refused"
    p("   alpha sweep at 1500 K (split): " + " ".join(sweep_a(a) for a in (0.0, 1.0, 2.0, 4.0, 6.0, 8.0, 10.0)))
    p("   opening design over Tt4 (alpha 0, pi_f 1.6), dF / dTSFC: " + " ".join(
        f"{t}:{pct(run2(tt4=t)['F'], run2(tt4=t, charge=False)['F']):+.2f}/{pct(run2(tt4=t)['tsfc'], run2(tt4=t, charge=False)['tsfc']):+.2f}"
        for t in (1300, 1500, 1800, 2100)))
    text = "\n".join(out)
    print(text)
    with open(sys.argv[1] if len(sys.argv) > 1 else "hand_two_shafts.txt", "w", encoding="utf-8", newline="\n") as fh:
        fh.write(text + "\n")


if __name__ == "__main__":
    main()
