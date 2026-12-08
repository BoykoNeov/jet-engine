"""Rung 112 § 4 — HAND ESTIMATES behind the predictions (written 2026-12-08, before any rung-112 code).

An INDEPENDENT route, by the advisor's rule: a closed-form calorically perfect two-gas turbojet written
from the anchor's equations (§ 3.4, § 3.5) and Gauntner's PUBLISHED correlation (rung 93 spec § 1),
never calling the Rust model, never reading its outputs. Its numbers size the bars; they are never bars.

Approximations, stated: cold air cp 1004.5 / gamma 1.4, hot gas cp 1239 / gamma 1.3 (Mattingly's pair),
every mixer outlet booked as hot gas; fuel 43 MJ/kg; real losses of the CLI's REAL_LOSSES; full expansion;
the turbine's polytropic efficiency taken once from eta_t on the uncooled turbine; the compressor stage
count fixed at 5 (rung 85's count at the default design, anchor D34) with equal temperature rise per stage.
"""
import math
import sys

CPC, GC = 1004.5, 1.4
CPT, GT = 1239.0, 1.3
RC, RT = CPC * (GC - 1) / GC, CPT * (GT - 1) / GT
HPR = 43.0e6
PI_D, ETA_C, ETA_B, PI_B, ETA_T, ETA_M, PI_N = 0.97, 0.88, 0.99, 0.96, 0.90, 0.99, 0.98
S = 150.0 / 1.8                     # Gauntner's safety, 150 degR in K
FACTORS = {"convection": 2.0, "coated": 1.5, "film": 1.0, "transpiration": 0.8}


def limits(year=1985, life=10000.0):
    vane_r = (10 * year - 17640) - (100 * math.log10(life) - 400)
    return vane_r / 1.8, (vane_r - 100) / 1.8


def need(t_row, pattern, t_lim, t_c, factor):
    """Gauntner inverted: the stream (over the gas entering the row) that puts the hot spot AT t_lim."""
    t_hot = t_row + pattern * (t_row - t_c)
    if t_hot <= t_lim:
        return 0.0
    phi = (t_hot - t_lim) / (t_hot - t_c)
    return (4.0 / 3.0) * 0.022 * factor * (phi / (1 - phi)) ** 1.25


def flight(t0=250.0, p0=50e3, m0=0.85):
    a0 = math.sqrt(GC * RC * t0)
    v0 = m0 * a0
    tt2 = t0 * (1 + (GC - 1) / 2 * m0 ** 2)
    pt2 = p0 * (1 + (GC - 1) / 2 * m0 ** 2) ** (GC / (GC - 1)) * PI_D
    return t0, p0, v0, tt2, pt2


def compressor(tt2, pi_c):
    tt3 = tt2 * (1 + (pi_c ** ((GC - 1) / GC) - 1) / ETA_C)
    e_c = math.log(pi_c ** ((GC - 1) / GC)) / math.log(tt3 / tt2)      # polytropic, same ratio + work
    return tt3, e_c


def run(tt4=1500.0, pi_c=10.0, n=3, psi=2.0, k=0.5, tech="film", charge=True, taps=True,
        shares=None, fl=None, ab_tt7=None, year=1985, life=10000.0, nstages_c=5, spin_heat=True, alpha=0.0, pi_f=1.6):
    """One design point. shares=None + charge: re-set (held at the limits); shares given: frozen."""
    t0, p0, v0, tt2, pt2 = fl or flight()
    tt3, e_c = compressor(tt2, pi_c)
    pt3 = pt2 * pi_c
    pt4 = pt3 * PI_B
    v_lim, b_lim = limits(year, life)
    fac = FACTORS[tech]
    f = (CPT * tt4 - CPC * tt3) / (ETA_B * HPR - CPT * tt4)          # per kg burner air
    # the uncooled turbine's polytropic efficiency (one block at eta_t), reused for every rotor
    wc0 = CPC * (tt3 - tt2)
    dtt0 = wc0 / (ETA_M * (1 + f) * CPT)
    tt5_0 = tt4 - dtt0
    tau_s = 1 - dtt0 / (ETA_T * tt4)
    pr0 = tau_s ** (GT / (GT - 1))
    e_t = math.log(tt5_0 / tt4) / ((GT - 1) / GT * math.log(pr0))
    # compressor stage exits (equal temperature rise), their pressures by e_c
    st_T = [tt2 + (tt3 - tt2) * (i + 1) / nstages_c for i in range(nstages_c)]
    st_p = [pt2 * (T / tt2) ** (GC * e_c / (GC - 1)) for T in st_T]

    rows = 2 * n                                   # V1, B1, V2, B2, ...
    w = [0.0] * rows if shares is None else list(shares)
    coolant = [tt3] * rows
    for _ in range(400):
        # flows per kg face air
        A = 1 + f
        P = 1.0
        for x in w:
            P *= 1 + x
        G = A / (1 + A * (P - 1))                  # c = 0
        sum_eps = (P - 1) * G
        burner_air = 1 - sum_eps
        eps, ent = [], G
        for x in w:
            eps.append(x * ent)
            ent *= 1 + x
        # compressor power, tapped vanes paying only to their tap
        wc = CPC * (tt3 - tt2)
        for r in range(2, rows, 2):
            wc -= eps[r] * CPC * (tt3 - coolant[r])
        tt13 = tt2 * (1 + (pi_f ** ((GC - 1) / GC) - 1) / 0.88)
        wc += alpha * CPC * (tt13 - tt2)            # the fan on the same lumped turbine (rung 109), per kg core air
        # stage work: dh * sum R_j = wc/eta_m + (1-k) U^2 sum eps_b ; U^2 = dh/psi
        R = []
        M = G
        for j in range(n):
            R.append(M + eps[2 * j])
            M = R[-1] + eps[2 * j + 1]
        sum_eb = sum(eps[2 * j + 1] for j in range(n))
        dh = (wc / ETA_M) / (sum(R) - (1 - k) * sum_eb / psi)
        U2 = dh / psi
        # the march (CPG, hot cp for the gas, cold cp for the coolant)
        T = tt4
        p = pt4
        M = G
        row_T, row_p = [], []
        for j in range(n):
            row_T.append(T + S)                     # vane j sees the stage inlet (vane 1: Tt4 + S)
            row_p.append(p)
            T1 = (M * CPT * T + eps[2 * j] * CPC * coolant[2 * j]) / (R[j] * CPT)
            row_T.append(0.92 * T1 + S)             # blade j: relative frame, after its vane's air
            T2 = T1 - dh / CPT
            p = p * (T2 / T1) ** (GT / ((GT - 1) * e_t))
            hc = CPC * coolant[2 * j + 1] + ((1 - k) * U2 if spin_heat else 0.0)
            T = (R[j] * CPT * T2 + eps[2 * j + 1] * hc) / ((R[j] + eps[2 * j + 1]) * CPT)
            M = R[j] + eps[2 * j + 1]
        tt5, pt5 = T, p
        # taps (D30-D33): later vanes, the lowest stage exit with p >= 1.02 * the row's inlet pressure
        new_cool = [tt3] * rows
        if taps:
            for j in range(1, n):
                need_p = 1.02 * row_p[j]
                for Ti, pi in zip(st_T, st_p):
                    if pi >= need_p:
                        new_cool[2 * j] = Ti
                        break
        if shares is not None or not charge:
            coolant = new_cool
            if shares is not None and _ > 3:
                break
            if not charge:
                break
            continue
        pats = [0.30 if r == 0 else 0.13 for r in range(rows)]
        w_new = [need(row_T[r], pats[r], v_lim if r % 2 == 0 else b_lim, new_cool[r], fac) for r in range(rows)]
        if max(abs(a - b) for a, b in zip(w_new, w)) < 1e-12 and new_cool == coolant:
            break
        w, coolant = w_new, new_cool
    # metal readings (frozen mode) — over-limit if the frozen shares are short
    metal = []
    for r in range(rows):
        pat = 0.30 if r == 0 else 0.13
        t_hot = row_T[r] + pat * (row_T[r] - coolant[r])
        x = w[r] * 0.75 / (0.022 * fac)
        phi = 0 if x <= 0 else (x ** 0.8) / (1 + x ** 0.8)
        metal.append(t_hot - phi * (t_hot - coolant[r]))
    fuel = f * burner_air                           # per kg face air
    mass9 = 1 + fuel
    tt9, pt9 = tt5, pt5 * PI_N
    if ab_tt7:
        f_ab = (CPT * ab_tt7 - CPT * tt5) / (0.95 * HPR - CPT * ab_tt7) * mass9
        fuel += f_ab
        mass9 += f_ab
        tt9, pt9 = ab_tt7, pt5 * 0.97 * PI_N
    t9 = tt9 * (p0 / pt9) ** ((GT - 1) / GT)
    v9 = math.sqrt(max(0.0, 2 * CPT * (tt9 - t9)))
    F = mass9 * v9 - v0
    if alpha:
        tt13 = tt2 * (1 + (pi_f ** ((GC - 1) / GC) - 1) / 0.88)
        pt19 = pt2 * pi_f * 0.98
        t19 = tt13 * (p0 / pt19) ** ((GC - 1) / GC)
        F += alpha * (math.sqrt(2 * CPC * (tt13 - t19)) - v0)
        F /= (1 + alpha)                            # per kg of ALL the air
        fuel /= (1 + alpha)
    return dict(F=F, tsfc=fuel / F * 1e6, fuel=fuel, w=w, sum_eps=1 - burner_air if charge or shares else 0.0,
                tt5=tt5, pt5=pt5, U=math.sqrt(U2), dh=dh, tt3=tt3, coolant=coolant, metal=metal,
                spin_power=(1 - k) * U2 * sum_eb, wc=wc)


def pct(a, b):
    return 100 * (a / b - 1)


def main():
    out = []
    p = out.append
    v_lim, b_lim = limits()
    p(f"limits vane {v_lim:.1f} K, blade {b_lim:.1f} K (1985, 10 000 h)")
    # E1: the default design
    u = run(charge=False)
    c = run()
    p("\nE1 default design (1500 K, pi 10, cruise, film, n 3, psi 2, k 0.5, taps):")
    p(f"  uncooled F/m {u['F']:.2f} N.s/kg  TSFC {u['tsfc']:.3f} mg/N.s  Tt5 {u['tt5']:.1f}")
    p(f"  charged  F/m {c['F']:.2f}  TSFC {c['tsfc']:.3f}  Tt5 {c['tt5']:.1f}  total air {100*c['sum_eps']:.3f} %"
      f"  rows % {[round(100*x,3) for x in c['w']]}  U {c['U']:.1f} m/s  coolants {[round(x,1) for x in c['coolant']]}")
    p(f"  dF {pct(c['F'],u['F']):+.2f} %  dTSFC {pct(c['tsfc'],u['tsfc']):+.2f} %  dfuel {pct(c['fuel'],u['fuel']):+.2f} %")
    # E2: Tt4 sweep
    p("\nE2 Tt4 sweep, design point (film; charged vs uncooled):")
    p("  Tt4   air%    F_u     F_c    dF%    TSFC_u  TSFC_c  dTSFC%")
    best = None
    for tt4 in range(1000, 2450, 100):
        u = run(tt4=tt4, charge=False)
        try:
            c = run(tt4=tt4)
        except (ValueError, ZeroDivisionError) as e:
            p(f"  {tt4} failed {e}")
            continue
        p(f"  {tt4} {100*c['sum_eps']:6.2f} {u['F']:7.1f} {c['F']:7.1f} {pct(c['F'],u['F']):+6.2f} "
          f"{u['tsfc']:7.3f} {c['tsfc']:7.3f} {pct(c['tsfc'],u['tsfc']):+6.2f}  max row {100*max(c['w']):.1f}%")
        if best is None or c['F'] > best[1]:
            best = (tt4, c['F'])
    p(f"  charged F/m largest on this grid at {best[0]} K")
    for tech in FACTORS:
        p(f"  tech {tech}:" + " ".join(f"{tt4}:{100*run(tt4=tt4, tech=tech)['sum_eps']:.1f}%/{pct(run(tt4=tt4, tech=tech)['F'], run(tt4=tt4, charge=False)['F']):+.1f}"
                                       for tt4 in (1300, 1500, 1800, 2100, 2400)))
    # E3: stage count
    p("\nE3 stage count (1500 K and 1800 K, film):")
    for tt4 in (1500, 1800):
        for n in (1, 2, 3, 4, 5):
            c = run(tt4=tt4, n=n)
            u = run(tt4=tt4, n=n, charge=False)
            p(f"  Tt4 {tt4} n {n}: air {100*c['sum_eps']:.3f} %  F {c['F']:.2f} ({pct(c['F'],u['F']):+.2f} %)  "
              f"TSFC {c['tsfc']:.3f} ({pct(c['tsfc'],u['tsfc']):+.2f} %)  U {c['U']:.0f}")
    # E4: spin-up, k sweep, psi sweep
    p("\nE4 spin-up (1500 K, n 3): k and psi")
    for psi in (1.0, 2.0):
        for k in (0.0, 0.5, 1.0):
            c = run(k=k, psi=psi)
            p(f"  psi {psi} k {k}: F {c['F']:.3f}  TSFC {c['tsfc']:.4f}  air {100*c['sum_eps']:.3f} %  "
              f"U {c['U']:.0f}  spin power {c['spin_power']:.0f} J/kg ({100*c['spin_power']/c['wc']:.2f} % of Wc)")
    # net vs gross: gross = lose spin power from the jet entirely (charged as lost); net = model
    c1 = run(k=1.0)
    c0 = run(k=0.0)
    gross_kE = c0['spin_power']                       # J per kg face air taken off the shaft
    # jet kinetic energy per kg face air: 0.5*(m9 v9^2 - v0^2); a gross loss lowers it by gross_kE*eta_th_jet
    p(f"  thrust cost of the spin-up (k 0 vs 1): {c1['F']-c0['F']:.3f} N.s/kg = {pct(c0['F'],c1['F']):+.3f} %")
    # the 'gross' counterfactual: the shaft debit with NO enthalpy given to the air
    g0 = run(k=0.0, spin_heat=False)
    p(f"  gross counterfactual (shaft debit, NO enthalpy to the air): {pct(g0['F'],c1['F']):+.3f} %; "
      f"net/gross {(c0['F']-c1['F'])/(g0['F']-c1['F']):.3f}")
    # E5: frozen vs re-set off design, approximated at the DESIGN point (slopes borrowed)
    p("\nE5 re-set vs frozen-at-design shares at the design point of each Tt4 (borrowed slopes):")
    d = run(tt4=1500)
    for tt4 in (1300, 1400, 1600, 1700, 1800):
        r = run(tt4=tt4)
        fz = run(tt4=tt4, shares=d['w'])
        p(f"  Tt4 {tt4}: air re-set {100*r['sum_eps']:.2f} % vs frozen {100*fz['sum_eps']:.2f} %; "
          f"F re-set - frozen {r['F']-fz['F']:+.2f} N.s/kg ({pct(r['F'],fz['F']):+.2f} %); "
          f"TSFC {pct(r['tsfc'],fz['tsfc']):+.2f} %; frozen metal max over limit "
          f"{max(m - (v_lim if i%2==0 else b_lim) for i,m in enumerate(fz['metal'])):+.1f} K")
    # E6: afterburner lit (Tt7 2000 K)
    p("\nE6 afterburner lit at Tt7 2000 K (1500 K core):")
    u = run(charge=False, ab_tt7=2000.0)
    c = run(ab_tt7=2000.0)
    ud, cd = run(charge=False), run()
    p(f"  dry: dF {pct(cd['F'],ud['F']):+.2f} %  dTSFC {pct(cd['tsfc'],ud['tsfc']):+.2f} %")
    p(f"  lit: dF {pct(c['F'],u['F']):+.2f} %  dTSFC {pct(c['tsfc'],u['tsfc']):+.2f} %  ratio lit/dry dF "
      f"{pct(c['F'],u['F'])/pct(cd['F'],ud['F']):.3f}")
    # E7: taps on/off at the default and at the near-rule design pi 10.25
    p("\nE7 the taps:")
    for pi in (10.0, 10.25, 12.25):
        a, b = run(pi_c=pi), run(pi_c=pi, taps=False)
        p(f"  pi {pi}: coolants {[round(x,1) for x in a['coolant']]}  F taps-off -> on {pct(a['F'],b['F']):+.3f} %  "
          f"air {100*b['sum_eps']:.3f} -> {100*a['sum_eps']:.3f} %")
    p("\nE8 the turbofan design (alpha 6, pi_f 1.6, one lumped 3-stage turbine), per kg of all air:")
    for tt4 in (1300, 1500, 1800):
        u, c = run(tt4=tt4, alpha=6.0, charge=False), run(tt4=tt4, alpha=6.0)
        uj, cj = run(tt4=tt4, charge=False), run(tt4=tt4)
        p(f"  Tt4 {tt4}: fan dF {pct(c['F'],u['F']):+.2f} %  dTSFC {pct(c['tsfc'],u['tsfc']):+.2f} %  air {100*c['sum_eps']:.2f} %"
          f"   | jet dF {pct(cj['F'],uj['F']):+.2f} %  dTSFC {pct(cj['tsfc'],uj['tsfc']):+.2f} %")
    p("\nE9 the largest single row at 2400 K per technology (cap 25 %), total (cap 50 %):")
    for tech in FACTORS:
        c = run(tt4=2400, tech=tech)
        p(f"  {tech}: max row {100*max(c['w']):.1f} %  total {100*c['sum_eps']:.1f} %")
    p("\nE10 how far E1's TSFC sign holds (film, n 3): dTSFC % at pi x Tt4, cruise / standing")
    stand = flight(288.15, 101325.0, 0.0)
    for pi in (5.0, 10.0, 20.0):
        row = []
        for tt4 in (1100, 1300, 1500, 1800, 2100):
            for nm, fl in (("c", None), ("s", stand)):
                u, c = run(tt4=tt4, pi_c=pi, fl=fl, charge=False), run(tt4=tt4, pi_c=pi, fl=fl)
                row.append(f"{tt4}{nm}:{pct(c['tsfc'],u['tsfc']):+.2f}")
        p(f"  pi {pi}: " + " ".join(row))
    p("\nE11 the afterburner's sign over Tt4 x Tt7 (lit dTSFC %, lit/dry dF ratio):")
    for tt4 in (1300, 1500, 1800):
        for tt7 in (1900, 2000, 2200):
            u, c = run(tt4=tt4, charge=False, ab_tt7=tt7), run(tt4=tt4, ab_tt7=tt7)
            ud, cd = run(tt4=tt4, charge=False), run(tt4=tt4)
            p(f"  Tt4 {tt4} Tt7 {tt7}: lit dTSFC {pct(c['tsfc'],u['tsfc']):+.2f}  dF lit {pct(c['F'],u['F']):+.2f} "
              f"dry {pct(cd['F'],ud['F']):+.2f}  ratio {pct(c['F'],u['F'])/pct(cd['F'],ud['F']):.3f}")
    p("\nE12 the turbofan's TSFC sign over Tt4 (alpha 6, pi_f 1.6) and alpha (1500 K):")
    p("  " + " ".join(f"{tt4}:{pct(run(tt4=tt4, alpha=6.0)['tsfc'], run(tt4=tt4, alpha=6.0, charge=False)['tsfc']):+.2f}"
                      for tt4 in (1200, 1300, 1350, 1400, 1450, 1500, 1800)))
    p("  " + " ".join(f"a{a}:{pct(run(alpha=a)['tsfc'], run(alpha=a, charge=False)['tsfc']):+.2f}"
                      for a in (0.0, 1.0, 2.0, 4.0, 6.0, 8.0)))
    text = "\n".join(out)
    print(text)
    with open(sys.argv[1] if len(sys.argv) > 1 else "hand_estimates.txt", "w", encoding="utf-8", newline="\n") as fh:
        fh.write(text + "\n")


if __name__ == "__main__":
    main()
