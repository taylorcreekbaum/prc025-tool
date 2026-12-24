//! Complex arithmetic for per-unit calculations (owned by the transformer kernel).
//!
//! A small complex number type over `f64`, written for the calculated
//! voltages of sections 8.5 and 8.6 of `docs/architecture.md` (complex power,
//! complex impedance, voltage phasors). Beyond the standard library it
//! uses the arctangent of `calc::math`.
//!
//! Conventions
//! - A [`Complex`] carries no unit and no base: the function that uses it
//!   states them.
//! - An angle leaves this module in degrees ([`Complex::arg_deg`]); no
//!   function takes an angle.
//! - The operators `+`, `-` and `*` follow IEEE 754 exactly as the operators
//!   of `f64` do: finite operands give a finite result unless the result is
//!   too large for `f64`. They never panic. There is one division,
//!   [`Complex::checked_div`], which returns no value instead of a
//!   non-finite one. A caller that must return a finite result tests
//!   [`Complex::is_finite`]; every kernel function does.
//! - Every function but the angle uses `+`, `-`, `*`, `/` and `sqrt` only,
//!   which IEEE 754 rounds identically on every platform. The angle takes
//!   its arctangent from `calc::math`, which the whole engine shares. No
//!   function of the platform mathematics library is called: its last bit
//!   differs between platforms, and sections 2 and 9.4 of
//!   `docs/architecture.md` require the same evaluation, byte for byte, on
//!   every platform.

use std::ops::{Add, Mul, Sub};

use crate::calc::math;

/// Sum of two squares below which [`Complex::abs`] rescales its operands:
/// under this value a square may have lost bits to underflow.
const ABS_DIRECT_MIN: f64 = f64::MIN_POSITIVE / f64::EPSILON;

/// Radians in one degree, `pi / 180`: the double nearest to it.
const RADIANS_PER_DEGREE: f64 = std::f64::consts::PI / 180.0;

/// `atan(t)` in degrees for `0 <= t <= 1`: 0 to 45 degrees. For `t = 1` the
/// result is exactly 45 (the test of the axes and the diagonals holds it).
fn first_octant_deg(t: f64) -> f64 {
    math::atan(t) / RADIANS_PER_DEGREE
}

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

    /// The complex conjugate `re - j im` (support of sections 8.5 and 8.6:
    /// `A = S x conj(Z)`, `I = conj(S / V)`; same unit as the operand).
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

    /// The angle of the number in degrees, `atan2(im, re)`, from -180 to 180
    /// (section 9.4 of `docs/architecture.md`: angles by `atan2`; section
    /// 17.4: an angle is reported in degrees). A number on the negative real
    /// axis has the angle 180; the angle of zero is 0, without a sign.
    ///
    /// The same bits on every platform (sections 2 and 9.4): the quadrant
    /// is found from the signs and the larger part, the angle within the
    /// first 45 degrees from the arctangent of `calc::math`, and the
    /// quadrant is added in degrees, so that 0, 45, 90, 135 and 180 degrees
    /// are returned exactly. The result is within three units in the last
    /// place of the true angle (largest error found in 30 000 numbers
    /// against a calculation with 60-digit decimals: 2.2). A non-finite
    /// operand gives NaN.
    pub fn arg_deg(self) -> f64 {
        if !self.is_finite() {
            return f64::NAN;
        }
        let x = self.re.abs();
        let y = self.im.abs();
        if x == 0.0 && y == 0.0 {
            return 0.0;
        }
        // Angle of |re| + j |im|, 0 to 90 degrees.
        let first_quadrant = if y <= x {
            first_octant_deg(y / x)
        } else {
            90.0 - first_octant_deg(x / y)
        };
        let upper_half = if self.re < 0.0 {
            180.0 - first_quadrant
        } else {
            first_quadrant
        };
        // An angle of zero keeps no sign: it would be printed as -0.
        if self.im < 0.0 && upper_half != 0.0 {
            -upper_half
        } else {
            upper_half
        }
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

    /// The quotient `self / divisor` (support of section 8.6:
    /// `I = conj(S / V)`; the unit is the unit of the dividend over the unit
    /// of the divisor), or `None` when it cannot be given as a finite
    /// number: the divisor is zero, an operand is not finite, the quotient
    /// is too large for `f64`, or a part of the divisor is so large (above
    /// about 9e307) that the division itself overflows.
    ///
    /// Computed by scaling with the larger part of the divisor (Smith's
    /// method), so that `c^2 + d^2` is never formed. A division by a real
    /// number divides both parts exactly as `f64` does. A dividend below
    /// the smallest normal number (2.2e-308) gives a quotient with as few
    /// digits as the dividend has.
    pub fn checked_div(self, divisor: Complex) -> Option<Complex> {
        let (a, b, c, d) = (self.re, self.im, divisor.re, divisor.im);
        let (re, im, denominator) = if c.abs() >= d.abs() {
            let ratio = d / c;
            (a + b * ratio, b - a * ratio, c + d * ratio)
        } else {
            let ratio = c / d;
            (a * ratio + b, b * ratio - a, c * ratio + d)
        };
        // A zero divisor gives 0 / 0 for the ratio and with it a denominator
        // that is not a number. An infinite denominator would turn the
        // quotient into a zero that is wrong.
        if !denominator.is_finite() {
            return None;
        }
        let quotient = Complex {
            re: re / denominator,
            im: im / denominator,
        };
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

#[cfg(test)]
#[allow(clippy::excessive_precision)]
mod tests {
    use super::*;

    /// Absolute difference of two complex numbers, part by part.
    fn close(a: Complex, b: Complex, tolerance: f64) -> bool {
        (a.re - b.re).abs() <= tolerance && (a.im - b.im).abs() <= tolerance
    }

    fn quotient(a: Complex, b: Complex) -> Complex {
        a.checked_div(b).expect("the quotient is finite")
    }

    #[test]
    fn constants_and_constructors() {
        assert_eq!(Complex::ZERO, Complex::new(0.0, 0.0));
        assert_eq!(Complex::from_real(0.85), Complex::new(0.85, 0.0));
        assert_eq!(Complex::default(), Complex::ZERO);
    }

    #[test]
    fn addition_subtraction_and_conjugate_are_exact_on_integers() {
        let a = Complex::new(3.0, -4.0);
        let b = Complex::new(-1.0, 2.0);
        assert_eq!(a + b, Complex::new(2.0, -2.0));
        assert_eq!(a - b, Complex::new(4.0, -6.0));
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
        // j x j = -1; multiplication by one and by zero
        let j = Complex::new(0.0, 1.0);
        assert_eq!(j * j, Complex::new(-1.0, 0.0));
        assert_eq!(a * Complex::from_real(1.0), a);
        assert_eq!(a * Complex::ZERO, Complex::ZERO);
    }

    #[test]
    fn division() {
        // (1 + 2j) / (3 - 4j) = (1 + 2j)(3 + 4j) / 25 = (-5 + 10j) / 25
        let q = quotient(Complex::new(1.0, 2.0), Complex::new(3.0, -4.0));
        assert!(close(q, Complex::new(-0.2, 0.4), 1e-15), "{q:?}");
        // the other branch of the method: |im| of the divisor larger than |re|
        // (1 + 2j) / (1 + 3j) = (1 + 2j)(1 - 3j) / 10 = (7 - j) / 10
        let q = quotient(Complex::new(1.0, 2.0), Complex::new(1.0, 3.0));
        assert!(close(q, Complex::new(0.7, -0.1), 1e-15), "{q:?}");
        // division by j rotates by -90 degrees
        assert_eq!(
            quotient(Complex::new(2.0, 5.0), Complex::new(0.0, 1.0)),
            Complex::new(5.0, -2.0)
        );
        // division by a real number is exact part by part
        let z = Complex::new(0.3, -0.7);
        assert_eq!(
            quotient(z, Complex::from_real(0.85)),
            Complex::new(0.3 / 0.85, -0.7 / 0.85)
        );
        // z / z = 1 and (a / b) x b = a within rounding
        let b = Complex::new(0.0031, 0.1214);
        assert!(close(quotient(b, b), Complex::from_real(1.0), 1e-15));
        let a = Complex::new(0.775, 1.275);
        assert!(close(quotient(a, b) * b, a, 1e-14));
        assert_eq!(quotient(Complex::ZERO, a), Complex::ZERO);
    }

    #[test]
    fn division_does_not_form_the_squared_magnitude_of_the_divisor() {
        // |divisor|^2 would overflow; the quotient is 0.5.
        let q = quotient(Complex::new(1e200, 1e200), Complex::new(2e200, 2e200));
        assert!(close(q, Complex::new(0.5, 0.0), 1e-15), "{q:?}");
        // |divisor|^2 would underflow to zero: (1e-200 j) / (5e-201) = 2j
        let q = quotient(Complex::new(0.0, 1e-200), Complex::new(5e-201, 0.0));
        assert!(close(q, Complex::new(0.0, 2.0), 1e-15), "{q:?}");
    }

    #[test]
    fn division_gives_no_value_instead_of_a_wrong_or_non_finite_one() {
        let a = Complex::new(1.0, 2.0);
        // zero divisor, with either sign of the zeros
        assert_eq!(a.checked_div(Complex::ZERO), None);
        assert_eq!(a.checked_div(Complex::new(-0.0, 0.0)), None);
        assert_eq!(a.checked_div(Complex::new(0.0, -0.0)), None);
        assert_eq!(Complex::ZERO.checked_div(Complex::ZERO), None);
        // quotient too large for f64
        assert_eq!(
            Complex::new(1e300, 0.0).checked_div(Complex::new(1e-300, 0.0)),
            None
        );
        // non-finite operands
        assert_eq!(Complex::new(f64::NAN, 0.0).checked_div(a), None);
        assert_eq!(Complex::new(f64::INFINITY, 0.0).checked_div(a), None);
        assert_eq!(a.checked_div(Complex::new(f64::NAN, 1.0)), None);
        assert_eq!(a.checked_div(Complex::new(f64::INFINITY, 1.0)), None);
        assert_eq!(a.checked_div(Complex::new(1.0, f64::NEG_INFINITY)), None);
        // 1 / (1e308 + j1e308) is 5e-309 - j5e-309. The scaled denominator,
        // 2e308, is not a finite f64, and dividing by it would give 0 - j0,
        // a quotient that looks valid and is wrong. No value is returned.
        let one = Complex::from_real(1.0);
        assert_eq!(one.checked_div(Complex::new(1e308, 1e308)), None);
        assert_eq!(one.checked_div(Complex::new(1e308, -1e308)), None);
        assert_eq!(one.checked_div(Complex::new(-1.2e308, 1.7e308)), None);
        // Just below that size the quotient is returned and is right:
        // 1 / (8e307 + j8e307) = 6.25e-309 - j6.25e-309.
        let q = quotient(one, Complex::new(8e307, 8e307));
        assert!((q.re / 6.25e-309 - 1.0).abs() < 1e-9, "{q:?}");
        assert!((q.im / -6.25e-309 - 1.0).abs() < 1e-9, "{q:?}");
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
    fn magnitude_agrees_with_the_hypotenuse_of_the_library() {
        // The direct and the rescaled branch against `calc::math::hypot`
        // on a spread of exponents. The two are written differently and
        // each is within a unit or two in the last place.
        let mut worst: f64 = 0.0;
        for i in -30..=30 {
            for j in -30..=30 {
                let power_of_ten = |k: i32| format!("1e{}", k * 10).parse::<f64>().unwrap();
                let re = 1.37 * power_of_ten(i);
                let im = -0.83 * power_of_ten(j);
                let ours = Complex::new(re, im).abs();
                let reference = math::hypot(re, im);
                assert!(ours.is_finite());
                worst = worst.max((ours / reference - 1.0).abs());
            }
        }
        assert!(worst < 4.0 * f64::EPSILON, "{worst:e}");
    }

    #[test]
    fn angle_at_the_axes_and_the_diagonals_is_exact() {
        let expected = [
            ((1.0, 0.0), 0.0),
            ((1.0, 1.0), 45.0),
            ((0.0, 1.0), 90.0),
            ((-1.0, 1.0), 135.0),
            ((-1.0, 0.0), 180.0),
            ((-1.0, -1.0), -135.0),
            ((0.0, -1.0), -90.0),
            ((1.0, -1.0), -45.0),
        ];
        for ((re, im), angle) in expected {
            // any magnitude, also where the squares would overflow or underflow
            for scale in [1.0, 0.85, 1e-300, 1e300] {
                assert_eq!(
                    Complex::new(re * scale, im * scale).arg_deg(),
                    angle,
                    "{re} {im} x {scale}"
                );
            }
        }
        // The angle of zero is 0 for every sign of the zeros, and a zero
        // angle has no sign.
        for (re, im) in [(0.0, 0.0), (-0.0, 0.0), (0.0, -0.0), (-0.0, -0.0)] {
            let angle = Complex::new(re, im).arg_deg();
            assert!(angle == 0.0 && angle.is_sign_positive(), "{re} {im}");
        }
        let angle = Complex::new(0.85, -0.0).arg_deg();
        assert!(angle == 0.0 && angle.is_sign_positive());
        let angle = Complex::new(1e300, -1e-300).arg_deg();
        assert!(angle == 0.0 && angle.is_sign_positive());
        // The negative real axis is 180, also with a negative zero.
        assert_eq!(Complex::new(-0.85, -0.0).arg_deg(), 180.0);
        // Just below it the angle rounds to -180.
        assert_eq!(Complex::new(-0.85, -1e-300).arg_deg(), -180.0);
        // A non-finite operand has no angle.
        assert!(Complex::new(f64::NAN, 1.0).arg_deg().is_nan());
        assert!(Complex::new(f64::INFINITY, 1.0).arg_deg().is_nan());
        assert!(Complex::new(1.0, f64::NEG_INFINITY).arg_deg().is_nan());
    }

    #[test]
    fn angle_has_the_same_bits_on_every_platform() {
        // (re, im, bits of the angle, bits of the correctly rounded angle).
        // The last column is atan2 in degrees computed with 60-digit
        // decimals and rounded to the nearest double; no mathematics
        // library of a machine enters it. The angle is that column or the
        // double next to it.
        //
        // Until the angle took its arctangent from `calc::math` it summed
        // a series of its own. Of these 24 rows seven differ from that
        // series by one unit in the last place. Four moved towards the
        // true angle: the first and the fourth to the correctly rounded
        // value, (18, 7) from 1.5 units away to 0.5 and (100, 1) from 1.0
        // to 0.04. Three moved from 0.4 units on one side of the true
        // angle to 0.6 on the other: (sqrt(3), 1), which was 30 exactly,
        // (26, 21) and (21, -26).
        #[rustfmt::skip]
        let expected: [(f64, f64, u64, u64); 24] = [
            // angle of the Option 1b load, atan(1151.325 / 700): 58.700602135013505
            (700.0, 1151.325, 0x404d59ad54acb205, 0x404d59ad54acb205),
            (3.0, 4.0, 0x404a90a731a61dc4, 0x404a90a731a61dc4),
            (-3.0, 4.0, 0x405fb7ac672cf11e, 0x405fb7ac672cf11e),
            // V_ls of the Option 1b example (section 8.5): 6.359045649310699
            (0.993_464_586_695_392_4, 0.110_715_914_272_685_82, 0x40196fa9a9a63dfd, 0x40196fa9a9a63dfd),
            (-3.0, -4.0, 0xc05fb7ac672cf11e, 0xc05fb7ac672cf11e),
            (4.0, -3.0, 0xc0426f58ce59e23c, 0xc0426f58ce59e23c),
            // sqrt(3) as a double: the true angles are 59.9999999999999986
            // and 30.0000000000000014
            (1.0, 1.732_050_807_568_877_2, 0x404e000000000000, 0x404e000000000000),
            (1.732_050_807_568_877_2, 1.0, 0x403e000000000001, 0x403e000000000000),
            (1.0, 0.414_213_562_373_095_03, 0x4036800000000000, 0x4036800000000000),
            (0.85, 1e-12, 0x3dd28754f2771446, 0x3dd28754f2771446),
            (-0.85, 1e-12, 0x40667ffffffff6bc, 0x40667ffffffff6bc),
            // winding voltage of a three-winding case: 3.8192956970959056
            (0.939_562_068_351_005_3, 0.062_723_466_319_126_88, 0x400e8deae7063e56, 0x400e8deae7063e56),
            (18.0, 7.0, 0x4035402121009aec, 0x4035402121009aeb),
            (24.0, 5.0, 0x4027895d2ab9d09c, 0x4027895d2ab9d09b),
            (26.0, 21.0, 0x404376b9bf9a5422, 0x404376b9bf9a5421),
            (-5.0, 24.0, 0x4059712ba5573a14, 0x4059712ba5573a13),
            (21.0, -26.0, 0xc04989464065abde, 0xc04989464065abdf),
            (213.0, 88.0, 0x4036729fa79d9357, 0x4036729fa79d9356),
            // 0.85 pu at power factor 0.85: 31.78833061705162
            (0.85, 0.526_782_687_642_636_9, 0x403fc9d0090aac16, 0x403fc9d0090aac16),
            (1.0, 2.0, 0x404fb7ac672cf11e, 0x404fb7ac672cf11e),
            (-12.0, 5.0, 0x4063ac2a10fc0759, 0x4063ac2a10fc0759),
            (0.9, -0.435_889_894_354_067_4, 0xc039d788e7d33bd7, 0xc039d788e7d33bd6),
            (100.0, 1.0, 0x3fe2558389253a99, 0x3fe2558389253a99),
            (1.0, 100.0, 0x40565b54f8edb58b, 0x40565b54f8edb58b),
        ];
        for (re, im, bits, rounded) in expected {
            let angle = Complex::new(re, im).arg_deg();
            assert_eq!(angle.to_bits(), bits, "{re} {im}: {angle}");
            assert!(bits.abs_diff(rounded) <= 1, "{re} {im}");
        }
    }

    #[test]
    fn angle_of_a_phasor_built_from_its_angle_comes_back() {
        // Around the circle in steps of a tenth of a degree, at three
        // magnitudes: the phasor is built with the sine and cosine of
        // `calc::math` and its angle is the angle it was built from. 180
        // degrees is held to 2.8e-14; the sine, the cosine and the angle
        // are each a few of these steps from the true value.
        for step in -1799..=1800 {
            let angle = f64::from(step) / 10.0;
            let (sin, cos) = (
                math::sin(angle.to_radians()),
                math::cos(angle.to_radians()),
            );
            for magnitude in [0.85, 1e-150, 1e150] {
                let ours = Complex::new(magnitude * cos, magnitude * sin).arg_deg();
                assert!((-180.0..=180.0).contains(&ours), "{angle}");
                assert!((ours - angle).abs() < 1e-12, "{angle}: {ours}");
            }
        }
        // The result never decreases as the phasor turns from -180 to 180.
        let mut previous = -180.0;
        for step in -179_999..=180_000 {
            let angle = (f64::from(step) / 1000.0).to_radians();
            let ours = Complex::new(math::cos(angle), math::sin(angle)).arg_deg();
            assert!(ours >= previous, "{step}");
            previous = ours;
        }
    }

    #[test]
    fn scaling() {
        let z = Complex::new(0.003, 0.12);
        assert_eq!(z.scale(1.0), z);
        assert_eq!(z.scale(2.0), Complex::new(0.006, 0.24));
        assert_eq!(z.scale(0.0), Complex::ZERO);
        assert_eq!(z.scale(-1.0), Complex::new(-0.003, -0.12));
    }

    #[test]
    fn finiteness() {
        assert!(Complex::new(1.0, -2.0).is_finite());
        assert!(!Complex::new(f64::NAN, 0.0).is_finite());
        assert!(!Complex::new(0.0, f64::INFINITY).is_finite());
        assert!(!Complex::new(f64::NEG_INFINITY, f64::NAN).is_finite());
    }
}
