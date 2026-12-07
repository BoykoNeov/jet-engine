# Hollow-shell metal area of the E3 HPT blade (CR-165608 Fig. 7.2.2-4 walls on the Appendix A
# outlines), then the root and mean stresses it implies vs Table 7.2.2-I (325.434 / 230.286 MPa).
# Usage: py -3 -I e3_shell.py <rho kg/m3>
import math, sys
import numpy as np
sys.path.insert(0, __file__.rsplit("\\", 1)[0].rsplit("/", 1)[0])
import e3_blade as B   # prints its own table on import

IN = 2.54
# Fig. 7.2.2-4 nominal walls, cm: (leading edge, suction, pressure); TE wall 0.0445 everywhere.
WALLS = {"root": (0.216, 0.091, 0.122), "mean": (0.178, 0.071, 0.117), "tip": (0.086, 0.081, 0.084)}
# internal ribs drawn in Fig. 7.2.2-4 (counted from the figure; disclosed as a reading of a drawing)
RIBS = {"root": 4, "mean": 4, "tip": 2}
LE_ZONE = 0.12          # x/Bx below which the leading-edge wall applies

def seg_dist(P, pts):
    """min distance from points P (N,2) to the polyline pts (M,2)."""
    a, b = pts[:-1], pts[1:]
    d = b - a
    L2 = (d ** 2).sum(1)
    out = np.full(len(P), np.inf)
    for i in range(len(a)):
        t = np.clip(((P - a[i]) @ d[i]) / L2[i], 0, 1) if L2[i] > 0 else np.zeros(len(P))
        q = a[i] + t[:, None] * d[i]
        out = np.minimum(out, np.hypot(*(P - q).T))
    return out

def inside(P, poly):
    x, y = P[:, 0], P[:, 1]
    res = np.zeros(len(P), bool)
    j = len(poly) - 1
    for i in range(len(poly)):
        xi, yi = poly[i]; xj, yj = poly[j]
        c = ((yi > y) != (yj > y)) & (x < (xj - xi) * (y - yi) / (yj - yi + 1e-300) + xi)
        res ^= c
        j = i
    return res

def metal(name, s, h=0.004):
    rows = B.parse(s)
    suc = np.array([(x, ys) for x, ys, yp in rows]) * IN
    pre = np.array([(x, yp) for x, ys, yp in rows]) * IN
    poly = np.vstack([suc, pre[::-1]])
    x0, x1 = poly[:, 0].min(), poly[:, 0].max()
    gx = np.arange(x0, x1, h); gy = np.arange(poly[:, 1].min(), poly[:, 1].max(), h)
    X, Y = np.meshgrid(gx, gy); P = np.column_stack([X.ravel(), Y.ravel()])
    P = P[inside(P, poly)]
    xr = (P[:, 0] - x0) / (x1 - x0)
    wle, ws, wp = WALLS[name]
    ds, dp = seg_dist(P, suc), seg_dist(P, pre)
    w_s = np.where(xr < LE_ZONE, wle, ws); w_p = np.where(xr < LE_ZONE, wle, wp)
    shell = (ds < w_s) | (dp < w_p)
    A_prof = len(P) * h * h
    A_shell = shell.sum() * h * h
    # ribs: n straight ribs across the cavity, thickness = mean side wall, at evenly spaced x/Bx in 0.15..0.6
    rib_t = 0.5 * (ws + wp)
    A_rib = 0.0
    for xc in np.linspace(0.15, 0.6, RIBS[name]):
        band = (~shell) & (np.abs(xr - xc) < 0.5 * h / (x1 - x0) + 1e-12)
        # cavity height at this x ~ count of non-shell cells in a one-cell-wide column
        A_rib += band.sum() * h * rib_t
    return A_prof, A_shell, A_shell + A_rib

areas = {}
for name, s in (("root", B.ROOT), ("mean", B.MEAN), ("tip", B.TIP)):
    Ap, As, Ar = metal(name, s)
    areas[name] = (Ap, As, Ar)
    print(f"{name}: profile {Ap:5.3f} cm2 | shell {As:5.3f} ({As/Ap:4.2f}) | shell+ribs {Ar:5.3f} ({Ar/Ap:4.2f})")

rho = float(sys.argv[1]) if len(sys.argv) > 1 else 8700.0
w = 14045 * math.pi / 30
r = [0.34742, 0.37879, 0.41018]
def stresses(A):
    def Af(x):
        return sum(A[i] * math.prod((x - r[j]) / (r[i] - r[j]) for j in range(3) if j != i) for i in range(3))
    def sig(r0, n=2000):
        hh = (r[2] - r0) / n
        F = sum(Af(r0 + (k + .5) * hh) * (r0 + (k + .5) * hh) * hh for k in range(n)) * rho * w * w
        return F / Af(r0) / 1e6
    return sig(r[0]), sig(r[1])
for label, k in (("solid profile", 0), ("shell", 1), ("shell+ribs", 2)):
    A = [areas[n][k] * 1e-4 for n in ("root", "mean", "tip")]
    sr, sm = stresses(A)
    print(f"{label:13s}: root {sr:6.1f} MPa (pub 325.4, {sr/325.434-1:+.1%}) | mean {sm:6.1f} MPa (pub 230.3, {sm/230.286-1:+.1%})")
