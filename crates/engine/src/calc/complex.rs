//! Complex arithmetic for per-unit calculations (owned by the transformer kernel).
//!
//! A small complex number type over `f64`, written for the calculated
//! voltages of sections 8.5 and 8.6 of `docs/architecture.md` (complex power,
//! complex impedance, voltage phasors). It has no dependency outside the
//! standard library.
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
//! - Every function uses `+`, `-`, `*`, `/` and `sqrt` only, which IEEE 754
//!   rounds identically on every platform. No function of the platform
//!   mathematics library is called: its last bit differs between platforms,
//!   and section 2 of `docs/architecture.md` requires the same evaluation,
//!   byte for byte, on every platform. The angle is therefore computed by
//!   the series written out in this file.

use std::ops::{Add, Mul, Sub};

/// Sum of two squares below which [`Complex::abs`] rescales its operands:
/// under this value a square may have lost bits to underflow.
const ABS_DIRECT_MIN: f64 = f64::MIN_POSITIVE / f64::EPSILON;

/// `tan(22.5 degrees) = sqrt(2) - 1`: above this value the angle is taken
/// from 45 degrees downward, which keeps the argument of the series small.
const TAN_22_5_DEG: f64 = 0.414_213_562_373_095_03;

/// Number of terms of the arctangent series. The argument is at most
/// `tan(22.5 degrees)`, its square at most 0.1716: the first term left out
/// is below `0.1716^24 / 49 = 1e-20` of the result, far below the last bit.
const ATAN_TERMS: u32 = 24;

/// Degrees in one radian, `180 / pi`.
const DEGREES_PER_RADIAN: f64 = 180.0 / std::f64::consts::PI;

/// `atan(u)` in radians for `0 <= u <= tan(22.5 degrees)`, by the series
/// `u (1 - u^2/3 + u^4/5 - ...)`. Written out, and not taken from the
/// platform, so that every platform returns the same bits.
fn atan_series(u: f64) -> f64 {
    let square = u * u;
    let mut sum = 0.0;
    let mut k = ATAN_TERMS;
    while k > 0 {
        k -= 1;
        sum = 1.0 / f64::from(2 * k + 1) - square * sum;
    }
    u * sum
}

/// `atan(t)` in degrees for `0 <= t <= 1`: 0 to 45 degrees. For `t = 1` the
/// result is exactly 45.
fn first_octant_deg(t: f64) -> f64 {
    if t > TAN_22_5_DEG {
        // atan(t) = 45 degrees - atan((1 - t) / (1 + t))
        45.0 - atan_series((1.0 - t) / (1.0 + t)) * DEGREES_PER_RADIAN
    } else {
        atan_series(t) * DEGREES_PER_RADIAN
    }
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
    /// The same bits on every platform (section 2): the quadrant is found
    /// from the signs and the larger part, the angle within the first 45
    /// degrees from a series, and the quadrant is added in degrees, so that
    /// 0, 45, 90, 135 and 180 degrees are returned exactly. The result is
    /// within three units in the last place of the true angle. A non-finite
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
    fn magnitude_agrees_with_the_library_hypotenuse() {
        // The direct and the rescaled branch against f64::hypot on a spread
        // of exponents. The library function is the reference of this test
        // only; the comparison allows for its last bits.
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
        // (re, im, bits of the angle, the angle). The bits were found
        // outside this code, by carrying out the operations documented at
        // `arg_deg` one by one in IEEE doubles; the angle in the last
        // column is atan2 in degrees computed with 70-digit decimals,
        // written to the digits an f64 holds. The platform `atan2`
        // returned ...3dfd for the fourth line on x86-64 Linux.
        let expected: [(f64, f64, u64, f64); 18] = [
            // angle of the Option 1b load, atan(1151.325 / 700)
            (700.0, 1151.325, 0x404d59ad54acb206, 58.700_602_135_013_505),
            (3.0, 4.0, 0x404a90a731a61dc4, 53.130_102_354_155_979),
            (-3.0, 4.0, 0x405fb7ac672cf11e, 126.869_897_645_844_02),
            // V_ls of the Option 1b example (section 8.5)
            (
                0.993_464_586_695_392_4,
                0.110_715_914_272_685_82,
                0x40196fa9a9a63dfe,
                6.359_045_649_310_699,
            ),
            (-3.0, -4.0, 0xc05fb7ac672cf11e, -126.869_897_645_844_02),
            (4.0, -3.0, 0xc0426f58ce59e23c, -36.869_897_645_844_02),
            (1.0, 1.732_050_807_568_877_2, 0x404e000000000000, 60.0),
            (1.732_050_807_568_877_2, 1.0, 0x403e000000000000, 30.0),
            (1.0, 0.414_213_562_373_095_03, 0x4036800000000000, 22.5),
            (0.85, 1e-12, 0x3dd28754f2771446, 6.740_679_942_715_567e-11),
            (-0.85, 1e-12, 0x40667ffffffff6bc, 179.999_999_999_932_59),
            // winding voltage of a three-winding case
            (
                0.939_562_068_351_005_3,
                0.062_723_466_319_126_88,
                0x400e8deae7063e56,
                3.819_295_697_095_905_6,
            ),
            // Five phasors on which the last place depends on the order in
            // which the series is summed: the same value summed as
            // (1 - (2k + 1) u^2 sum) / (2k + 1) gives ...9aec, ...d09b,
            // ...5422, ...3a13 and ...abde.
            (18.0, 7.0, 0x4035402121009aed, 21.250_505_507_133_239),
            (24.0, 5.0, 0x4027895d2ab9d09c, 11.768_288_932_020_645),
            (26.0, 21.0, 0x404376b9bf9a5421, 38.927_543_592_792_3),
            (-5.0, 24.0, 0x4059712ba5573a14, 101.768_288_932_020_64),
            (21.0, -26.0, 0xc04989464065abdf, -51.072_456_407_207_7),
            // Just below 22.5 degrees, where the series has its largest
            // argument: the last of its 24 terms decides the last place
            // (23 terms give ...9358). On the first line of this group the
            // conversion to degrees shows too: dividing by pi / 180 in
            // place of multiplying by 180 / pi gives ...9aec.
            (213.0, 88.0, 0x4036729fa79d9357, 22.447_748_638_125_03),
        ];
        for (re, im, bits, exact) in expected {
            let angle = Complex::new(re, im).arg_deg();
            assert_eq!(angle.to_bits(), bits, "{re} {im}: {angle}");
            assert!(
                (angle - exact).abs() <= 3.0 * f64::EPSILON * exact.abs(),
                "{re} {im}"
            );
        }
    }

    #[test]
    fn angle_agrees_with_the_library_arctangent() {
        // Around the circle in steps of a tenth of a degree, at three
        // magnitudes, against atan2 of the platform. The library function
        // is the reference of this test only; the comparison allows for its
        // last bits and for those of sin and cos.
        let mut worst: f64 = 0.0;
        for step in -1799..=1800 {
            let angle = f64::from(step) / 10.0;
            let (sin, cos) = angle.to_radians().sin_cos();
            for magnitude in [0.85, 1e-150, 1e150] {
                let z = Complex::new(magnitude * cos, magnitude * sin);
                let ours = z.arg_deg();
                let reference = z.im.atan2(z.re).to_degrees();
                assert!((-180.0..=180.0).contains(&ours), "{angle}");
                worst = worst.max((ours - reference).abs());
                assert!((ours - angle).abs() < 1e-12, "{angle}: {ours}");
            }
        }
        // 180 degrees is held to 2.8e-14; both sides are a few of these steps
        // from the true angle.
        assert!(worst < 2e-13, "{worst:e}");
        // The result never decreases as the phasor turns from -180 to 180.
        let mut previous = -180.0;
        for step in -179_999..=180_000 {
            let angle = (f64::from(step) / 1000.0).to_radians();
            let ours = Complex::new(angle.cos(), angle.sin()).arg_deg();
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
