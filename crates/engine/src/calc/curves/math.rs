//! Logarithm and exponential of the curves kernel, written with addition,
//! subtraction, multiplication, division and square root alone.
//!
//! Architecture section 2 requires the same evaluation byte for byte on
//! every platform. The five operations above are correctly rounded
//! everywhere; the logarithm and the exponential of a system library are
//! not, and the native and the WebAssembly builds differed in the last
//! places with them. Every use in this kernel goes through this module.
//!
//! The methods are the classical ones of the freely distributable
//! mathematics library of Sun Microsystems (fdlibm, `e_log.c` and
//! `e_exp.c`): reduction of the argument and a polynomial fitted to the
//! reduced range. Both stay below one unit in the last place of the true
//! value (checked against 60-digit decimals by `math_ref.py` of the
//! review scratch: 0.71 for `ln`, 0.82 for `exp`, 2.2 for `exp_m1`).

/// `ln 2`, upper part: its last 21 bits are zero, so that the product with
/// an exponent is exact.
const LN2_HI: f64 = f64::from_bits(0x3FE6_2E42_FEE0_0000);
/// `ln 2`, the rest.
const LN2_LO: f64 = f64::from_bits(0x3DEA_39EF_3579_3C76);
/// `1 / ln 2`.
const INV_LN2: f64 = f64::from_bits(0x3FF7_1547_652B_82FE);
/// Polynomial of `ln` in `s^2`, `s = f / (2 + f)`.
const LG: [f64; 7] = [
    f64::from_bits(0x3FE5_5555_5555_5593),
    f64::from_bits(0x3FD9_9999_9997_FA04),
    f64::from_bits(0x3FD2_4924_9422_9359),
    f64::from_bits(0x3FCC_71C5_1D8E_78AF),
    f64::from_bits(0x3FC7_4664_96CB_03DE),
    f64::from_bits(0x3FC3_9A09_D078_C69F),
    f64::from_bits(0x3FC2_F112_DF3E_5244),
];
/// Polynomial of `exp` in `r^2`.
const P: [f64; 5] = [
    f64::from_bits(0x3FC5_5555_5555_553E),
    f64::from_bits(0xBF66_C16C_16BE_BD93),
    f64::from_bits(0x3F11_566A_AF25_DE2C),
    f64::from_bits(0xBEBB_BD41_C5D2_6BF1),
    f64::from_bits(0x3E66_3769_72BE_A4D0),
];
/// `2^54`, to bring a subnormal number into the normal range.
const TWO_54: f64 = 18_014_398_509_481_984.0;
/// `2^1023`.
const TWO_1023: f64 = f64::from_bits(0x7FE0_0000_0000_0000);
/// `2^-969 = 2^-1022 x 2^53`: a factor that keeps a product normal while
/// the exponent is brought into range.
const TWO_M969: f64 = f64::from_bits(0x0360_0000_0000_0000);
/// Above this `exp` is not representable.
const EXP_OVERFLOW: f64 = 709.782_712_893_384;
/// Below this `exp` rounds to zero.
const EXP_UNDERFLOW: f64 = -745.133_219_101_941_2;
/// `ln(2) / 2`: below it no reduction is needed.
const HALF_LN2: f64 = 0.346_573_590_279_972_64;
/// `2^-28`: below it `exp(x)` is `1 + x` to the last place.
const TWO_M28: f64 = 3.725_290_298_461_914e-9;

/// Natural logarithm. NaN for a negative argument, negative infinity
/// for 0.
pub(super) fn ln(x: f64) -> f64 {
    if x.is_nan() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    if x == f64::INFINITY {
        return x;
    }
    // x = 2^k x m with m between sqrt(2)/2 and sqrt(2).
    let (x, mut k) = if x < f64::MIN_POSITIVE {
        (x * TWO_54, -54_i32)
    } else {
        (x, 0_i32)
    };
    let bits = x.to_bits();
    // The exponent field has 11 bits, so the conversion cannot fail.
    k += i32::try_from((bits >> 52) & 0x7FF).unwrap_or(0) - 1023;
    let mut m = f64::from_bits((bits & 0x000F_FFFF_FFFF_FFFF) | 0x3FF0_0000_0000_0000);
    if m > std::f64::consts::SQRT_2 {
        m *= 0.5;
        k += 1;
    }
    let f = m - 1.0;
    let s = f / (2.0 + f);
    let z = s * s;
    let w = z * z;
    let t1 = w * (LG[1] + w * (LG[3] + w * LG[5]));
    let t2 = z * (LG[0] + w * (LG[2] + w * (LG[4] + w * LG[6])));
    let r = t2 + t1;
    let hfsq = 0.5 * f * f;
    let dk = f64::from(k);
    dk * LN2_HI - ((hfsq - (s * (hfsq + r) + dk * LN2_LO)) - f)
}

/// `e^x`. Positive infinity where the result is not representable, 0
/// where it is smaller than the smallest number.
pub(super) fn exp(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x > EXP_OVERFLOW {
        return f64::INFINITY;
    }
    if x < EXP_UNDERFLOW {
        return 0.0;
    }
    // x = k ln 2 + r with |r| <= ln(2) / 2; hi - lo is r with its rounding
    // kept apart.
    let (k, hi, lo) = if x.abs() > HALF_LN2 {
        let nearest = INV_LN2 * x + if x > 0.0 { 0.5 } else { -0.5 };
        // |nearest| is below 1100 here: the conversion truncates toward
        // zero and cannot leave the range.
        let k = nearest as i32;
        let dk = f64::from(k);
        (k, x - dk * LN2_HI, dk * LN2_LO)
    } else if x.abs() > TWO_M28 {
        (0, x, 0.0)
    } else {
        return 1.0 + x;
    };
    let r = hi - lo;
    let rr = r * r;
    let c = r - rr * (P[0] + rr * (P[1] + rr * (P[2] + rr * (P[3] + rr * P[4]))));
    let y = 1.0 + (r * c / (2.0 - c) - lo + hi);
    if k == 0 {
        y
    } else {
        scale(y, k)
    }
}

/// `e^x - 1`, accurate for small `x`: with `u = exp(x)` the value is
/// `(u - 1) x / ln(u)`, in which the rounding of `u` cancels (W. Kahan).
pub(super) fn exp_m1(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    let u = exp(x);
    if u == 1.0 {
        return x;
    }
    if u == f64::INFINITY {
        return u;
    }
    let um1 = u - 1.0;
    if um1 == -1.0 {
        return -1.0;
    }
    um1 * x / ln(u)
}

/// `y x 2^n`. The exponent is brought into range by factors that keep the
/// product normal, so that only the last multiplication can round.
fn scale(y: f64, n: i32) -> f64 {
    let (mut y, mut n) = (y, n);
    if n > 1023 {
        y *= TWO_1023;
        n -= 1023;
        if n > 1023 {
            y *= TWO_1023;
            n = (n - 1023).min(1023);
        }
    } else if n < -1022 {
        y *= TWO_M969;
        n += 969;
        if n < -1022 {
            y *= TWO_M969;
            n = (n + 969).max(-1022);
        }
    }
    // 1 <= 1023 + n <= 2046 here.
    let exponent = u64::try_from(1023 + n).unwrap_or(1023);
    y * f64::from_bits(exponent << 52)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Inputs and the correctly rounded values of the functions, as bit
    // patterns. The values come from a 60-digit decimal calculation (Python
    // `decimal`, script `math_ref.py table` of the review scratch), not from
    // these functions; the inputs are ones at which the functions attain the
    // correctly rounded value. The table pins the functions bit for bit: any
    // platform on which a pattern differs does not evaluate like the others.
    const LN: &[(u64, u64)] = &[
        (0x4000000000000000, 0x3FE62E42FEFA39EF), // 2 -> 0.6931471805599453
        (0x4024000000000000, 0x40026BB1BBB55516), // 10 -> 2.302585092994046
        (0x3FF07AE147AE147B, 0x3F9E44A9A3BED66B), // 1.03 -> 0.02955880224154443
        (0x4044000000000000, 0x400D82D33B32720D), // 40 -> 3.6888794541139363
        (0x3FF8000000000000, 0x3FD9F323ECBF984C), // 1.5 -> 0.4054651081081644
        (0x3FF199999999999A, 0x3FB8663F793C46CC), // 1.1 -> 0.09531017980432493
        (0x3FE0000000000000, 0xBFE62E42FEFA39EF), // 0.5 -> -0.6931471805599453
        (0x7E37E43C8800759C, 0x4085963447F87FB5), // 1e300 -> 690.7755278982137
        (0x01A56E1FC2F8F359, 0xC085963447F87FB5), // 1e-300 -> -690.7755278982137
        (0x0000000000000001, 0xC0874385446D71C3), // 5e-324 -> -744.4400719213812
        (0x3FF0000000000001, 0x3CAFFFFFFFFFFFFF), // 1 + 2^-52 -> 2.2204460492503128e-16
        (0x3FF000001AD7F29B, 0x3E7AD7F2847B6492), // 1.0000001 -> 9.999999505838704e-8
    ];
    const EXP: &[(u64, u64)] = &[
        (0xBFF0000000000000, 0x3FD78B56362CEF38), // -1 -> 0.36787944117144233
        (0x3FE0000000000000, 0x3FFA61298E1E069C), // 0.5 -> 1.6487212707001282
        (0x3F947AE147AE147B, 0x3FF052BEA3EC0132), // 0.02 -> 1.0202013400267558
        (0x3FA47AE147AE147B, 0x3FF0A72932C7B125), // 0.04 -> 1.0408107741923882
        (0x4000000000000000, 0x401D8E64B8D4DDAE), // 2 -> 7.38905609893065
        (0x4024000000000000, 0x40D5829DCF950560), // 10 -> 22026.465794806718
        (0x4059000000000000, 0x48F3494A9B171BF5), // 100 -> 2.6881171418161356e43
        (0xC059000000000000, 0x36EA8C1F14E2AF5D), // -100 -> 3.720075976020836e-44
        (0x4085E00000000000, 0x7F0D945DF4F8EC8E), // 700 -> 1.0142320547350045e304
        (0xC085E00000000000, 0x00D14F2B0FB9307F), // -700 -> 9.85967654375977e-305
        (0x3EE4F8B588E368F1, 0x3FF0000A7C5E340E), // 1e-5 -> 1.00001000005
        (0xBEE4F8B588E368F1, 0x3FEFFFEB07515653), // -1e-5 -> 0.9999900000499998
    ];
    const EXP_M1: &[(u64, u64)] = &[
        (0x3DDB7CDFD9D7BDBB, 0x3DDB7CDFD9DDA4E3), // 1e-10 -> 1.00000000005e-10
        (0x3F50624DD2F1A9FC, 0x3F506466DFB8CF3A), // 0.001 -> 0.0010005001667083417
        (0x3F947AE147AE147B, 0x3F94AFA8FB004C8A), // 0.02 -> 0.02020134002675581
        (0x3FA47AE147AE147B, 0x3FA4E52658F624A2), // 0.04 -> 0.040810774192388224
        (0x3FB999999999999A, 0x3FBAEC7B35A00D3A), // 0.1 -> 0.10517091807564763
        (0x3FE0000000000000, 0x3FE4C2531C3C0D38), // 0.5 -> 0.6487212707001282
        (0x4000000000000000, 0x40198E64B8D4DDAE), // 2 -> 6.38905609893065
        (0x4014000000000000, 0x40626D389970338F), // 5 -> 147.4131591025766
        (0x3CD203AF9EE75616, 0x3CD203AF9EE75619), // 1e-15 -> 1.0000000000000007e-15
        (0x3E9421F5F40D8376, 0x3E9421F626B7E1BA), // 3e-7 -> 3.000000450000045e-7
    ];

    fn check_table(name: &str, table: &[(u64, u64)], function: fn(f64) -> f64) {
        for &(input, expected) in table {
            let x = f64::from_bits(input);
            let got = function(x);
            assert_eq!(
                got.to_bits(),
                expected,
                "{name}({x}) = {got}, expected {}",
                f64::from_bits(expected)
            );
        }
    }

    #[test]
    fn bit_patterns_are_those_of_the_decimal_calculation() {
        check_table("ln", LN, ln);
        check_table("exp", EXP, exp);
        check_table("exp_m1", EXP_M1, exp_m1);
    }

    /// Distance between two numbers of the same sign in units of the last
    /// place.
    fn ulps_apart(a: f64, b: f64) -> u64 {
        a.to_bits().abs_diff(b.to_bits())
    }

    #[test]
    fn close_to_the_library_functions_over_the_range_used() {
        // The system library is within one unit in the last place of the
        // true value; so are `ln` and `exp` here, and `exp_m1` within three.
        let mut x = 1e-12_f64;
        while x < 1e12 {
            assert!(ulps_apart(ln(x), x.ln()) <= 2, "ln({x})");
            let small = x.ln() * 0.37;
            assert!(ulps_apart(exp(small), small.exp()) <= 2, "exp({small})");
            if small != 0.0 {
                assert!(
                    ulps_apart(exp_m1(small), small.exp_m1()) <= 4,
                    "exp_m1({small})"
                );
            }
            x *= 1.000_931;
        }
    }

    #[test]
    fn ends_of_the_range() {
        assert_eq!(ln(1.0), 0.0);
        assert_eq!(ln(0.0), f64::NEG_INFINITY);
        assert!(ln(-1.0).is_nan());
        assert!(ln(f64::NAN).is_nan());
        assert_eq!(ln(f64::INFINITY), f64::INFINITY);
        assert_eq!(exp(0.0), 1.0);
        assert_eq!(exp(710.0), f64::INFINITY);
        assert_eq!(exp(f64::INFINITY), f64::INFINITY);
        assert_eq!(exp(-746.0), 0.0);
        assert_eq!(exp(f64::NEG_INFINITY), 0.0);
        assert!(exp(f64::NAN).is_nan());
        // The smallest number: e^-745 lies between 0 and 2^-1074 and rounds
        // to the latter.
        assert_eq!(exp(-745.0), 5e-324);
        assert!(exp(709.78).is_finite());
        assert_eq!(exp_m1(0.0), 0.0);
        assert_eq!(exp_m1(1e-300), 1e-300);
        assert_eq!(exp_m1(-800.0), -1.0);
        assert_eq!(exp_m1(800.0), f64::INFINITY);
        assert!(exp_m1(f64::NAN).is_nan());
    }
}
