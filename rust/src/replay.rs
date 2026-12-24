//! THE REPLAYED BISECTION — a speed-up that moves no bit (2026-12-24, `docs/plans/todo-test-runtime.md` § 8).
//!
//! Rungs 30, 31 and 38 find their roots by halving a bracket ~44 times down to an absolute width, and one of those
//! searches (the turbine's) holds another (the sonic throat's) inside it: that pair was 60–75 % of the slow tests' time.
//! Their answers are gated bit for bit, so a quicker search cannot simply take their place: it would stop on another
//! last digit. But a halving reads only the SIGN of each residual, and with one root the sign at a midpoint clear of
//! that root needs no evaluation. So: find the root quickly (secant), PROVE a narrow window around it by evaluating both
//! its edges, then run the same halving, evaluating only the midpoints inside the window. The midpoints, the branch
//! taken at each and the count are the old ones, so the result is too.
//!
//! The window must be wider than the residual's rounding noise (inside it every midpoint is evaluated, as before) and
//! the residual must have ONE root in the bracket (both rungs' own claim). Where the quick search fails, or either edge
//! has the wrong sign, or the caller distrusts the place, every midpoint is evaluated: the old loop, literally.

/// Halve `[lo, hi]` until it is `width` wide (at most `max` times). `flo` is the residual at `lo`; the root is above
/// a midpoint whose residual has `flo`'s sign. `window` is a proven-to-be-checked pair of edges around the root, if the
/// caller has one. Returns the last bracket's middle and the number of halvings.
pub(crate) fn halve<E>(
    mut f: impl FnMut(f64) -> Result<f64, E>, mut lo: f64, mut hi: f64, mut flo: f64, width: f64, max: usize,
    window: Option<(f64, f64)>,
) -> Result<(f64, u64), E> {
    // An edge is believed only if its own residual says so (strictly: a zero or a NaN is not believed).
    let (left, right) = match window {
        Some((l, r)) if lo < l && l < r && r < hi => match (f(l), f(r)) {
            (Ok(a), Ok(b)) if flo * a > 0.0 && flo * b < 0.0 => (l, r),
            _ => (lo, hi),
        },
        _ => (lo, hi),   // no window: every midpoint lies strictly inside
    };
    let mut n = 0;
    for _ in 0..max {
        let mid = 0.5 * (lo + hi);
        n += 1;
        if mid <= left {
            lo = mid;
        } else if mid >= right {
            hi = mid;
        } else {
            let fm = f(mid)?;
            if flo * fm <= 0.0 {
                hi = mid;
            } else {
                lo = mid;
                flo = fm;
            }
        }
        if hi - lo <= width {
            break;
        }
    }
    Ok((0.5 * (lo + hi), n))
}

/// The quick search: secant steps from `(x0, f0)` and `x1` until a step is under `close`. `None` where it leaves
/// `(lo, hi)`, fails or does not settle — the caller then halves in full.
pub(crate) fn secant<E>(
    mut f: impl FnMut(f64) -> Result<f64, E>, mut x0: f64, mut f0: f64, mut x1: f64, lo: f64, hi: f64, close: f64,
) -> Option<f64> {
    for _ in 0..12 {
        if !(lo < x1 && x1 < hi) {
            return None;
        }
        if (x1 - x0).abs() <= close {
            return Some(x1);
        }
        let f1 = f(x1).ok()?;
        if f1 == 0.0 {
            return Some(x1);
        }
        let x2 = x1 - f1 * (x1 - x0) / (f1 - f0);
        (x0, f0, x1) = (x1, f1, x2);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn both(root: f64, noise: f64) -> (u64, usize) {
        let calls = std::cell::Cell::new(0);
        // A curved increasing residual with a rounding-like jitter.
        let f = |x: f64| -> Result<f64, ()> {
            calls.set(calls.get() + 1);
            let j = ((x.to_bits().wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 60) as f64 - 7.5) / 7.5 * noise;
            Ok((x - root) * (1.0 + 0.3 * x) + j)
        };
        let (lo, hi) = (0.02, 0.999);
        let flo = f(lo).unwrap();
        let old = halve(f, lo, hi, flo, 1e-13, 200, None).unwrap();
        calls.set(0);
        let near = root - 5e-3;
        let x = secant(f, near, f(near).unwrap(), root + 3e-3, lo, hi, 1e-13).unwrap();
        let new = halve(f, lo, hi, flo, 1e-13, 200, Some((x - 1e-12, x + 1e-12))).unwrap();
        assert_eq!((old.0.to_bits(), old.1), (new.0.to_bits(), new.1), "root {root}");
        (new.1, calls.get())
    }

    #[test]
    fn the_replay_lands_on_the_halvings_own_bits() {
        for k in 1..2000 {
            let (halvings, calls) = both(0.03 + 0.96 * k as f64 / 2000.0, 1e-15);
            assert_eq!(halvings, 44);
            assert!(calls < 25, "{calls} evaluations");
        }
    }

    #[test]
    fn a_wrong_window_is_not_believed() {
        let f = |x: f64| -> Result<f64, ()> { Ok(x - 0.4) };
        let old = halve(f, 0.0, 1.0, -0.4, 1e-13, 200, None).unwrap();
        for w in [(0.5, 0.6), (0.1, 0.2), (0.6, 0.5), (-1.0, 0.7), (0.4, 0.5)] {
            assert_eq!(halve(f, 0.0, 1.0, -0.4, 1e-13, 200, Some(w)).unwrap().0.to_bits(), old.0.to_bits());
        }
    }
}
