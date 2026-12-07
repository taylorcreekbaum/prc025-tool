//! Complex arithmetic for per-unit calculations (owned by the transformer kernel).
//!
//! A small complex number type over `f64`, written for the calculated
//! voltages of sections 8.5 and 8.6 of `docs/architecture.md` (complex power,
//! complex impedance, voltage and current phasors). It has no dependency
//! outside the standard library.
//!
//! Conventions
//! - A [`Complex`] carries no unit and no base: the function that uses it
//!   states them.
//! - Angles are in radians in [`Complex::arg`] and [`Complex::from_polar`];
//!   the `_deg` variants take and return degrees for use at an interface.
//! - The operators `+`, `-`, `*`, `/` and unary `-` follow IEEE 754 exactly
//!   as the operators of `f64` do: finite operands give a finite result
//!   unless the result is too large for `f64`, and a division by zero gives a
//!   non-finite result. They never panic. A caller that must return a finite
//!   result uses [`Complex::checked_div`] and [`Complex::is_finite`]; every
//!   kernel function does.
//! - The arithmetic uses `+`, `-`, `*`, `/` and `sqrt` only, which IEEE 754
//!   rounds identically on every platform. [`Complex::arg`] and
//!   [`Complex::from_polar`] (and their `_deg` variants) call `atan2`, `sin`
//!   and `cos` of the platform mathematics library, whose last bit can differ
//!   between platforms.

use std::ops::{Add, Div, Mul, Neg, Sub};

/// Sum of two squares below which [`Complex::abs`] rescales its operands:
/// under this value a square may have lost bits to underflow.
const ABS_DIRECT_MIN: f64 = f64::MIN_POSITIVE / f64::EPSILON;

/// A complex number `re + j im` over `f64`.
///
/// Support type of the calculations of sections 8.5 and 8.6 of
/// `docs/architecture.md`. Dimensionless as a type: unit and base (per unit
/// on a stated MVA and voltage base, ohms, MVA) are those of the quantity it
/// holds.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Complex {
    /// Real part.
    pub re: f64,
    /// Imaginary part.
    pub im: f64,
}

impl Complex {
    /// The number `0 + j0` (support of sections 8.5 and 8.6; no unit).
    pub const ZERO: Complex = Complex { re: 0.0, im: 0.0 };

    /// The number `1 + j0` (support of sections 8.5 and 8.6; no unit).
    pub const ONE: Complex = Complex { re: 1.0, im: 0.0 };

    /// The imaginary unit `0 + j1` (support of sections 8.5 and 8.6; no
    /// unit).
    pub const J: Complex = Complex { re: 0.0, im: 1.0 };

    /// The complex number `re + j im` from its rectangular parts (support of
    /// sections 8.5 and 8.6; unit and base are the caller's).
    pub const fn new(re: f64, im: f64) -> Complex {
        Complex { re, im }
    }

    /// The real number `re` as a complex number, `re + j0` (support of
    /// sections 8.5 and 8.6; unit and base are the caller's).
    pub const fn from_real(re: f64) -> Complex {
        Complex { re, im: 0.0 }
    }

    /// The complex number of the given magnitude and angle,
    /// `magnitude x (cos(angle) + j sin(angle))`, the angle in radians
    /// (support of sections 8.5 and 8.6; the magnitude keeps its unit).
    pub fn from_polar(magnitude: f64, angle_rad: f64) -> Complex {
        Complex {
            re: magnitude * angle_rad.cos(),
            im: magnitude * angle_rad.sin(),
        }
    }

    /// As [`Complex::from_polar`] with the angle in degrees (support of
    /// sections 8.5 and 8.6; the magnitude keeps its unit).
    pub fn from_polar_deg(magnitude: f64, angle_deg: f64) -> Complex {
        Complex::from_polar(magnitude, angle_deg.to_radians())
    }

    /// The complex conjugate `re - j im` (support of sections 8.5 and 8.6:
    /// `I = conj(S / V)`; same unit as the operand).
    pub fn conj(self) -> Complex {
        Complex {
            re: self.re,
            im: -self.im,
        }
    }

    /// The magnitude `sqrt(re^2 + im^2)`, in the unit of the operand (support
    /// of sections 8.5 and 8.6).
    ///
    /// Computed without overflow or underflow of the intermediate squares:
    /// the result is finite whenever the true magnitude is representable. A
    /// non-finite operand gives a non-finite result.
    pub fn abs(self) -> f64 {
        let sum = self.re * self.re + self.im * self.im;
        if sum.is_finite() && sum >= ABS_DIRECT_MIN {
            return sum.sqrt();
        }
        // Rescale by the larger part: the squares of very large or very small
        // parts overflow or underflow although the magnitude is representable.
        let a = self.re.abs();
        let b = self.im.abs();
        let (large, small) = if a >= b { (a, b) } else { (b, a) };
        if large == 0.0 {
            return 0.0;
        }
        let ratio = small / large;
        large * (1.0 + ratio * ratio).sqrt()
    }

    /// The squared magnitude `re^2 + im^2`, in the square of the unit of the
    /// operand (support of section 8.5: `|A|^2` of the closed form).
    pub fn abs_sq(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    /// The angle `atan2(im, re)` in radians, in the range `(-pi, pi]`; the
    /// angle of zero is 0 (support of sections 8.5 and 8.6).
    pub fn arg(self) -> f64 {
        if self.re == 0.0 && self.im == 0.0 {
            return 0.0;
        }
        self.im.atan2(self.re)
    }

    /// As [`Complex::arg`] in degrees, in the range `(-180, 180]` (support of
    /// sections 8.5 and 8.6: angles at the interface are in degrees).
    pub fn arg_deg(self) -> f64 {
        self.arg().to_degrees()
    }

    /// Magnitude, in the unit of the operand, and angle in degrees: the polar
    /// form `(abs, arg_deg)` (support of sections 8.5 and 8.6).
    pub fn to_polar_deg(self) -> (f64, f64) {
        (self.abs(), self.arg_deg())
    }

    /// The number multiplied by the real factor `factor`: both parts are
    /// multiplied, so that a factor of exactly 1 returns the operand
    /// unchanged (support of sections 8.5 and 8.6: change of MVA base).
    pub fn scale(self, factor: f64) -> Complex {
        Complex {
            re: self.re * factor,
            im: self.im * factor,
        }
    }

    /// True when both parts are finite: neither NaN nor infinite (support of
    /// sections 8.5 and 8.6: no kernel function returns a non-finite value).
    pub fn is_finite(self) -> bool {
        self.re.is_finite() && self.im.is_finite()
    }

    /// The quotient `self / divisor`, or `None` when the divisor is zero or
    /// the quotient is not finite (support of sections 8.5 and 8.6:
    /// `I = conj(S / V)` without a non-finite result; the unit is the unit of
    /// the dividend over the unit of the divisor).
    pub fn checked_div(self, divisor: Complex) -> Option<Complex> {
        if divisor.re == 0.0 && divisor.im == 0.0 {
            return None;
        }
        let quotient = self / divisor;
        if quotient.is_finite() {
            Some(quotient)
        } else {
            None
        }
    }
}

impl Add for Complex {
    type Output = Complex;

    /// Sum of two complex numbers of the same unit (support of sections 8.5
    /// and 8.6).
    fn add(self, rhs: Complex) -> Complex {
        Complex {
            re: self.re + rhs.re,
            im: self.im + rhs.im,
        }
    }
}

impl Sub for Complex {
    type Output = Complex;

    /// Difference of two complex numbers of the same unit (support of
    /// sections 8.5 and 8.6).
    fn sub(self, rhs: Complex) -> Complex {
        Complex {
            re: self.re - rhs.re,
            im: self.im - rhs.im,
        }
    }
}

impl Mul for Complex {
    type Output = Complex;

    /// Product `(a + jb)(c + jd) = (ac - bd) + j(ad + bc)`; the unit is the
    /// product of the units (support of sections 8.5 and 8.6).
    fn mul(self, rhs: Complex) -> Complex {
        Complex {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }
}

impl Div for Complex {
    type Output = Complex;

    /// Quotient `(a + jb) / (c + jd)`; the unit is the unit of the dividend
    /// over the unit of the divisor (support of sections 8.5 and 8.6).
    ///
    /// Computed by scaling with the larger part of the divisor (Smith's
    /// method), so that `c^2 + d^2` is never formed and cannot overflow or
    /// underflow. A division by a real number divides both parts exactly as
    /// `f64` does. A zero divisor gives a non-finite result, as for `f64`;
    /// use [`Complex::checked_div`] where that must not happen.
    fn div(self, rhs: Complex) -> Complex {
        let (a, b, c, d) = (self.re, self.im, rhs.re, rhs.im);
        if c.abs() >= d.abs() {
            let ratio = d / c;
            let denominator = c + d * ratio;
            Complex {
                re: (a + b * ratio) / denominator,
                im: (b - a * ratio) / denominator,
            }
        } else {
            let ratio = c / d;
            let denominator = c * ratio + d;
            Complex {
                re: (a * ratio + b) / denominator,
                im: (b * ratio - a) / denominator,
            }
        }
    }
}

impl Neg for Complex {
    type Output = Complex;

    /// The opposite number `-re - j im`, same unit (support of sections 8.5
    /// and 8.6).
    fn neg(self) -> Complex {
        Complex {
            re: -self.re,
            im: -self.im,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Absolute difference of two complex numbers, part by part.
    fn close(a: Complex, b: Complex, tolerance: f64) -> bool {
        (a.re - b.re).abs() <= tolerance && (a.im - b.im).abs() <= tolerance
    }

    #[test]
    fn constants_and_constructors() {
        assert_eq!(Complex::ZERO, Complex::new(0.0, 0.0));
        assert_eq!(Complex::ONE, Complex::new(1.0, 0.0));
        assert_eq!(Complex::J, Complex::new(0.0, 1.0));
        assert_eq!(Complex::from_real(0.85), Complex::new(0.85, 0.0));
        assert_eq!(Complex::default(), Complex::ZERO);
        // j x j = -1
        assert_eq!(Complex::J * Complex::J, Complex::new(-1.0, 0.0));
    }

    #[test]
    fn addition_subtraction_negation_and_conjugate_are_exact_on_integers() {
        let a = Complex::new(3.0, -4.0);
        let b = Complex::new(-1.0, 2.0);
        assert_eq!(a + b, Complex::new(2.0, -2.0));
        assert_eq!(a - b, Complex::new(4.0, -6.0));
        assert_eq!(-a, Complex::new(-3.0, 4.0));
        assert_eq!(a.conj(), Complex::new(3.0, 4.0));
        assert_eq!(a.conj().conj(), a);
    }

    #[test]
    fn multiplication() {
        // (3 - 4j)(-1 + 2j) = -3 + 6j + 4j - 8 j^2 = 5 + 10j
        let a = Complex::new(3.0, -4.0);
        let b = Complex::new(-1.0, 2.0);
        assert_eq!(a * b, Complex::new(5.0, 10.0));
        assert_eq!(b * a, Complex::new(5.0, 10.0));
        // z x conj(z) = |z|^2
        assert_eq!(a * a.conj(), Complex::new(25.0, 0.0));
        assert_eq!(a.abs_sq(), 25.0);
        // multiplication by one and by zero
        assert_eq!(a * Complex::ONE, a);
        assert_eq!(a * Complex::ZERO, Complex::ZERO);
    }

    #[test]
    fn division() {
        // (1 + 2j) / (3 - 4j) = (1 + 2j)(3 + 4j) / 25 = (-5 + 10j) / 25
        let q = Complex::new(1.0, 2.0) / Complex::new(3.0, -4.0);
        assert!(close(q, Complex::new(-0.2, 0.4), 1e-15), "{q:?}");
        // the other branch of the method: |im| of the divisor larger than |re|
        // (1 + 2j) / (1 + 3j) = (1 + 2j)(1 - 3j) / 10 = (7 - j) / 10
        let q = Complex::new(1.0, 2.0) / Complex::new(1.0, 3.0);
        assert!(close(q, Complex::new(0.7, -0.1), 1e-15), "{q:?}");
        // division by j rotates by -90 degrees
        assert_eq!(Complex::new(2.0, 5.0) / Complex::J, Complex::new(5.0, -2.0));
        // division by a real number is exact part by part
        let z = Complex::new(0.3, -0.7);
        assert_eq!(
            z / Complex::from_real(0.85),
            Complex::new(0.3 / 0.85, -0.7 / 0.85)
        );
        // z / z = 1 and (a / b) x b = a within rounding
        let b = Complex::new(0.0031, 0.1214);
        assert!(close(b / b, Complex::ONE, 1e-15));
        let a = Complex::new(0.775, 1.275);
        assert!(close((a / b) * b, a, 1e-14));
    }

    #[test]
    fn division_does_not_overflow_or_underflow_inside() {
        // |divisor|^2 would overflow; the quotient is 0.5.
        let q = Complex::new(1e200, 1e200) / Complex::new(2e200, 2e200);
        assert!(close(q, Complex::new(0.5, 0.0), 1e-15), "{q:?}");
        // |divisor|^2 would underflow to zero: (1e-200 j) / (5e-201) = 2j
        let q = Complex::new(0.0, 1e-200) / Complex::new(5e-201, 0.0);
        assert!(close(q, Complex::new(0.0, 2.0), 1e-15), "{q:?}");
    }

    #[test]
    fn checked_division() {
        let a = Complex::new(1.0, 2.0);
        assert_eq!(a.checked_div(Complex::ZERO), None);
        assert_eq!(a.checked_div(Complex::new(-0.0, 0.0)), None);
        assert_eq!(Complex::ZERO.checked_div(Complex::ZERO), None);
        assert_eq!(
            a.checked_div(Complex::new(3.0, -4.0)),
            Some(a / Complex::new(3.0, -4.0))
        );
        assert_eq!(Complex::ZERO.checked_div(a), Some(Complex::ZERO));
        // quotient too large for f64
        assert_eq!(
            Complex::new(1e300, 0.0).checked_div(Complex::new(1e-300, 0.0)),
            None
        );
        // non-finite operands
        assert_eq!(Complex::new(f64::NAN, 0.0).checked_div(a), None);
        assert_eq!(a.checked_div(Complex::new(f64::NAN, 1.0)), None);
        // the plain operator follows IEEE 754: not finite, no panic
        assert!(!(a / Complex::ZERO).is_finite());
    }

    #[test]
    fn magnitude() {
        assert_eq!(Complex::new(3.0, 4.0).abs(), 5.0);
        assert_eq!(Complex::new(-3.0, 4.0).abs(), 5.0);
        assert_eq!(Complex::new(0.0, -2.5).abs(), 2.5);
        assert_eq!(Complex::new(-0.85, 0.0).abs(), 0.85);
        assert_eq!(Complex::ZERO.abs(), 0.0);
        assert_eq!(Complex::new(-0.0, 0.0).abs(), 0.0);
        // squares overflow, the magnitude does not
        let big = Complex::new(3e200, 4e200).abs();
        assert!((big / 5e200 - 1.0).abs() < 1e-15, "{big}");
        // squares underflow to zero, the magnitude does not
        let small = Complex::new(3e-200, 4e-200).abs();
        assert!((small / 5e-200 - 1.0).abs() < 1e-15, "{small}");
        // one part negligible against the other
        assert_eq!(Complex::new(1e200, 1.0).abs(), 1e200);
        // smallest numbers
        let tiny = Complex::new(f64::MIN_POSITIVE, f64::MIN_POSITIVE).abs();
        assert!((tiny / (f64::MIN_POSITIVE * 2f64.sqrt()) - 1.0).abs() < 1e-15);
        // a representable magnitude at the top of the range stays finite
        assert!(Complex::new(1e308, 1e308).abs().is_finite());
        // non-finite in, non-finite out
        assert!(!Complex::new(f64::NAN, 1.0).abs().is_finite());
        assert!(!Complex::new(1.0, f64::INFINITY).abs().is_finite());
    }

    #[test]
    fn magnitude_agrees_with_the_library_hypotenuse() {
        // The direct and the rescaled branch against f64::hypot on a spread
        // of exponents.
        let mut worst: f64 = 0.0;
        for i in -30..=30 {
            for j in -30..=30 {
                let re = 1.37 * 10f64.powi(i * 10);
                let im = -0.83 * 10f64.powi(j * 10);
                let ours = Complex::new(re, im).abs();
                let reference = re.hypot(im);
                assert!(ours.is_finite());
                worst = worst.max((ours / reference - 1.0).abs());
            }
        }
        assert!(worst < 4.0 * f64::EPSILON, "{worst:e}");
    }

    #[test]
    fn angle() {
        let quarter = std::f64::consts::FRAC_PI_2;
        assert_eq!(Complex::new(1.0, 0.0).arg(), 0.0);
        assert_eq!(Complex::new(0.0, 1.0).arg(), quarter);
        assert_eq!(Complex::new(-1.0, 0.0).arg(), std::f64::consts::PI);
        assert_eq!(Complex::new(0.0, -1.0).arg(), -quarter);
        assert_eq!(Complex::new(1.0, 1.0).arg_deg(), 45.0);
        assert_eq!(Complex::new(-1.0, -1.0).arg_deg(), -135.0);
        // the angle of zero is 0, also for negative zeros
        assert_eq!(Complex::ZERO.arg(), 0.0);
        assert_eq!(Complex::new(-0.0, -0.0).arg(), 0.0);
        assert_eq!(Complex::new(-0.0, 0.0).arg_deg(), 0.0);
        // angle of the Option 1b load: atan(1151.325 / 700) = 58.700602135 deg
        let s = Complex::new(700.0, 1151.325);
        assert!((s.arg_deg() - 58.700602135).abs() < 1e-9);
    }

    #[test]
    fn polar_and_rectangular_forms() {
        let z = Complex::from_polar_deg(2.0, 60.0);
        assert!(close(z, Complex::new(1.0, 3f64.sqrt()), 1e-15), "{z:?}");
        let (magnitude, angle_deg) = z.to_polar_deg();
        assert!((magnitude - 2.0).abs() < 1e-15);
        assert!((angle_deg - 60.0).abs() < 1e-13);
        assert_eq!(Complex::from_polar(5.0, 0.0), Complex::new(5.0, 0.0));
        assert_eq!(Complex::from_polar_deg(0.0, 123.0).abs(), 0.0);
        // round trip over the four quadrants
        for &(re, im) in &[(0.9935, 0.1107), (-0.3, 0.8), (-1.2, -0.4), (0.02, -3.0)] {
            let z = Complex::new(re, im);
            let (magnitude, angle_deg) = z.to_polar_deg();
            let back = Complex::from_polar_deg(magnitude, angle_deg);
            assert!(close(back, z, 1e-14), "{z:?} {back:?}");
            let back = Complex::from_polar(z.abs(), z.arg());
            assert!(close(back, z, 1e-14), "{z:?} {back:?}");
        }
    }

    #[test]
    fn scaling() {
        let z = Complex::new(0.003, 0.12);
        assert_eq!(z.scale(1.0), z);
        assert_eq!(z.scale(2.0), Complex::new(0.006, 0.24));
        assert_eq!(z.scale(0.0), Complex::ZERO);
        assert_eq!(z.scale(-1.0), -z);
    }

    #[test]
    fn finiteness() {
        assert!(Complex::new(1.0, -2.0).is_finite());
        assert!(!Complex::new(f64::NAN, 0.0).is_finite());
        assert!(!Complex::new(0.0, f64::INFINITY).is_finite());
        assert!(!Complex::new(f64::NEG_INFINITY, f64::NAN).is_finite());
    }
}
