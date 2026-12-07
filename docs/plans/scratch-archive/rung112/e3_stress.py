# Root/mean stress of the E3 HPT blade from its own profile areas vs Table 7.2.2-I (CR-165608 p. 63).
import math
r = [0.34742, 0.37879, 0.41018]          # m, root/mean/tip (Appendix A)
A = [3.931e-4, 2.744e-4, 1.895e-4]       # m^2, profile areas (e3_blade.py)
rho = float(__import__("sys").argv[1])   # kg/m^3, blade alloy
w = 14045 * math.pi / 30                 # rad/s, SLTO
# quadratic A(r) through the three points (Lagrange), integrate A*r from r0 to tip
def Af(x):
    s = 0.0
    for i in range(3):
        L = 1.0
        for j in range(3):
            if j != i: L *= (x - r[j]) / (r[i] - r[j])
        s += A[i] * L
    return s
def pull(r0, n=2000):
    h = (r[2] - r0) / n
    return sum(Af(r0 + (k + .5) * h) * (r0 + (k + .5) * h) * h for k in range(n)) * rho * w * w
for name, r0, pub in (("root", r[0], 325.434), ("mean", r[1], 230.286)):
    s_tap = pull(r0) / Af(r0) / 1e6
    s_unt = rho * w * w * (r[2]**2 - r0**2) / 2 / 1e6
    print(f"{name}: tapered (uniform hollow share) {s_tap:6.1f} MPa | untapered {s_unt:6.1f} | published {pub} | taper factor pub/untapered {pub/s_unt:5.3f}")
print(f"profile-area taper A_tip/A_root = {A[2]/A[0]:.3f}")
