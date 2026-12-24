//! The elementary functions of the engine, in one place.
//!
//! Rules, sections 2 and 9.4 (`docs/architecture.md`): `evaluate` gives the
//! same evaluation, byte for byte, on every platform. The four operations
//! and the square root are those of IEEE 754, which every platform rounds
//! in the same way, and they are written with the operators and `sqrt` of
//! `f64`. Every other function is taken from the crate `libm` at the
//! version pinned in `Cargo.lock`: it is written in Rust and is the same
//! code on every target. Nothing comes from the mathematics library of
//! the platform, whose last places differ between the native build and the
//! WebAssembly build.
//!
//! Each function here is a call of `libm` and nothing else. The kernels and
//! every other part of the engine call these functions; no source file of
//! the engine calls a method of `f64` that goes to the platform library
//! (`powf`, `powi`, `ln`, `log10`, `exp`, `sin`, `cos`, `tan`, `atan`,
//! `atan2`, `asin`, `acos`, `hypot`, `cbrt`, `mul_add` and their
//! relatives). The test `no_function_of_the_platform_library_is_called`
//! reads the sources and fails when one comes back. A power with a
//! whole-number exponent is written as a product.
//!
//! Accuracy, measured against a calculation with 60-digit decimals over the
//! ranges the kernels use: every function is within one unit in the last
//! place of the true value, `atan2` within two. None is correctly rounded
//! in every case. The tests below hold, for each function, the bit pattern
//! that `libm` returns at a list of arguments beside the correctly rounded
//! one: a change of the implementation shows there before it shows in a
//! result.

/// Natural logarithm of `x`. Negative infinity for 0, NaN for a negative
/// argument.
pub fn ln(x: f64) -> f64 {
    libm::log(x)
}

/// `ln(1 + x)`, accurate also where `x` is small and `1 + x` would lose
/// its digits.
pub fn ln_1p(x: f64) -> f64 {
    libm::log1p(x)
}

/// `e^x`. Positive infinity where the result is not representable.
pub fn exp(x: f64) -> f64 {
    libm::exp(x)
}

/// `e^x - 1`, accurate also where `x` is small and `e^x` is close to 1.
pub fn exp_m1(x: f64) -> f64 {
    libm::expm1(x)
}

/// Sine of `x`, `x` in radians.
pub fn sin(x: f64) -> f64 {
    libm::sin(x)
}

/// Cosine of `x`, `x` in radians.
pub fn cos(x: f64) -> f64 {
    libm::cos(x)
}

/// The angle of the point `(x, y)` in radians, from -pi to pi: the
/// arctangent of `y / x` in the quadrant the two signs give.
pub fn atan2(y: f64, x: f64) -> f64 {
    libm::atan2(y, x)
}

/// `sqrt(x^2 + y^2)` without overflow or underflow of the squares.
pub fn hypot(x: f64, y: f64) -> f64 {
    libm::hypot(x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The tables. Each row: the bit patterns of the argument or arguments,
    // the bit pattern libm 0.2.16 returns, the bit pattern of the correctly
    // rounded value, and in the comment the argument and the correctly
    // rounded value in decimal. The correctly rounded values come from a
    // calculation with 60-digit decimals (the logarithm and exponential of
    // Python's `decimal`, the series of sine, cosine and arctangent summed
    // in it); no mathematics library of a machine enters them. The
    // arguments are ones the kernels meet, and the last four of each table
    // are arguments at which libm is not correctly rounded.
    // 24 rows; libm differs from the correctly rounded value in 6; largest error 0.550 ulp.
    #[rustfmt::skip]
    const LN: &[(u64, u64, u64)] = &[
        (0x4000000000000000, 0x3fe62e42fefa39ef, 0x3fe62e42fefa39ef), // 2.0 -> 0.6931471805599453
        (0x4024000000000000, 0x40026bb1bbb55516, 0x40026bb1bbb55516), // 10.0 -> 2.302585092994046
        (0x3ff07ae147ae147b, 0x3f9e44a9a3bed66b, 0x3f9e44a9a3bed66b), // 1.03 -> 0.02955880224154443
        (0x4044000000000000, 0x400d82d33b32720d, 0x400d82d33b32720d), // 40.0 -> 3.6888794541139363
        (0x40436adfb0774d0c, 0x400d4649e7eaf460, 0x400d4649e7eaf460), // 38.83495145631068 -> 3.6593206518723917
        (0x3ff8000000000000, 0x3fd9f323ecbf984c, 0x3fd9f323ecbf984c), // 1.5 -> 0.4054651081081644
        (0x3ff199999999999a, 0x3fb8663f793c46cc, 0x3fb8663f793c46cc), // 1.1 -> 0.09531017980432493
        (0x3fe0000000000000, 0xbfe62e42fefa39ef, 0xbfe62e42fefa39ef), // 0.5 -> -0.6931471805599453
        (0x3ff5555555555555, 0x3fd269621134db92, 0x3fd269621134db91), // 1.3333333333333333 -> 0.28768207245178085
        (0x4004000000000000, 0x3fed5240f0e0e078, 0x3fed5240f0e0e078), // 2.5 -> 0.9162907318741551
        (0x3f847ae147ae147b, 0xc0126bb1bbb55516, 0xc0126bb1bbb55515), // 0.01 -> -4.605170185988091
        (0x408c200000000000, 0x401b35a6f90bd69b, 0x401b35a6f90bd69b), // 900.0 -> 6.802394763324311
        (0x40f86a0000000000, 0x4027069e2aa2aa5b, 0x4027069e2aa2aa5b), // 100000.0 -> 11.512925464970229
        (0x403e000000000000, 0x400b35a6f90bd69b, 0x400b35a6f90bd69b), // 30.0 -> 3.4011973816621555
        (0x3ff000001ad7f29b, 0x3e7ad7f2847b6492, 0x3e7ad7f2847b6492), // 1.0000001 -> 9.999999505838704e-08
        (0x3ff0000000000001, 0x3cafffffffffffff, 0x3cafffffffffffff), // 1.0000000000000002 -> 2.2204460492503128e-16
        (0x3d719799812dea11, 0xc03ba18a998fffa0, 0xc03ba18a998fffa0), // 1e-12 -> -27.631021115928547
        (0x426d1a94a2000000, 0x403ba18a998fffa0, 0x403ba18a998fffa0), // 1000000000000.0 -> 27.631021115928547
        (0x0000000000000001, 0xc0874385446d71c3, 0xc0874385446d71c3), // 5e-324 -> -744.4400719213812
        (0x7fefffffffffffff, 0x40862e42fefa39ef, 0x40862e42fefa39ef), // 1.7976931348623157e+308 -> 709.782712893384
        (0x4042fb8e0861cf7c, 0x400d17e768c98696, 0x400d17e768c98697), // 37.96527199531462 -> 3.636671847009733
        (0x40246ae9857f9592, 0x40029604ce6ba7d6, 0x40029604ce6ba7d7), // 10.208812877487421 -> 2.3232513548473253
        (0x4038a315075b69c3, 0x4009a24e5751ffde, 0x4009a24e5751ffdf), // 24.637039623086604 -> 3.2042509862803707
        (0x40242209a375d02e, 0x40027943a7744d4a, 0x40027943a7744d4b), // 10.066479786044592 -> 2.3092110712401896
    ];
    // 16 rows; libm differs from the correctly rounded value in 5; largest error 0.594 ulp.
    #[rustfmt::skip]
    const LN_1P: &[(u64, u64, u64)] = &[
        (0x3fd5555555555555, 0x3fd269621134db92, 0x3fd269621134db92), // 0.3333333333333333 -> 0.2876820724517809
        (0x3fd0000000000000, 0x3fcc8ff7c79a9a22, 0x3fcc8ff7c79a9a22), // 0.25 -> 0.22314355131420976
        (0x3fc999999999999a, 0x3fc7565011e49676, 0x3fc7565011e49677), // 0.2 -> 0.18232155679395465
        (0x3fb999999999999a, 0x3fb8663f793c46c7, 0x3fb8663f793c46c7), // 0.1 -> 0.09531017980432487
        (0x3fc5555555555555, 0x3fc3bb35a041d2a9, 0x3fc3bb35a041d2a9), // 0.16666666666666666 -> 0.1541506798272583
        (0x3f60624dd2f1a99a, 0x3f605e1d82fdf6e3, 0x3f605e1d82fdf6e3), // 0.0019999999999999575 -> 0.0019980026626730137
        (0x3f50624dd2f1a9fc, 0x3f5060354f8c3ebf, 0x3f5060354f8c3ebf), // 0.001 -> 0.0009995003330835331
        (0x3e112e0be826d695, 0x3e112e0be801f1d9, 0x3e112e0be801f1d9), // 1e-09 -> 9.999999995e-10
        (0x3cd203af9ee75616, 0x3cd203af9ee75613, 0x3cd203af9ee75613), // 1e-15 -> 9.999999999999995e-16
        (0x3fc0000000000000, 0x3fbe27076e2af2e6, 0x3fbe27076e2af2e6), // 0.125 -> 0.11778303565638346
        (0x3ff0000000000000, 0x3fe62e42fefa39ef, 0x3fe62e42fefa39ef), // 1.0 -> 0.6931471805599453
        (0x3cb0000000000000, 0x3cafffffffffffff, 0x3cafffffffffffff), // 2.220446049250313e-16 -> 2.2204460492503128e-16
        (0x3fd3f576e9af8b35, 0x3fd15f553e54e11e, 0x3fd15f553e54e11d), // 0.3118569643103684 -> 0.27144366347376253
        (0x3fd09d4e360ef566, 0x3fcd8ab1ed5b0616, 0x3fcd8ab1ed5b0615), // 0.259601166526258 -> 0.23079513635279683
        (0x3fc91688d2b8e75d, 0x3fc6e8e8b84c8fa0, 0x3fc6e8e8b84c8fa1), // 0.19600019730733723 -> 0.17898282050111639
        (0x3fc6faccb8e0d6fc, 0x3fc5227d50182edc, 0x3fc5227d50182edb), // 0.1795287993169764 -> 0.1651150361143355
    ];
    // 21 rows; libm differs from the correctly rounded value in 5; largest error 0.651 ulp.
    #[rustfmt::skip]
    const EXP: &[(u64, u64, u64)] = &[
        (0xbff0000000000000, 0x3fd78b56362cef38, 0x3fd78b56362cef38), // -1.0 -> 0.36787944117144233
        (0x3fe0000000000000, 0x3ffa61298e1e069c, 0x3ffa61298e1e069c), // 0.5 -> 1.6487212707001282
        (0x3f947ae147ae147b, 0x3ff052bea3ec0132, 0x3ff052bea3ec0132), // 0.02 -> 1.0202013400267558
        (0x3fa47ae147ae147b, 0x3ff0a72932c7b125, 0x3ff0a72932c7b125), // 0.04 -> 1.0408107741923882
        (0x4000000000000000, 0x401d8e64b8d4ddae, 0x401d8e64b8d4ddae), // 2.0 -> 7.38905609893065
        (0x4024000000000000, 0x40d5829dcf950560, 0x40d5829dcf950560), // 10.0 -> 22026.465794806718
        (0x4059000000000000, 0x48f3494a9b171bf5, 0x48f3494a9b171bf5), // 100.0 -> 2.6881171418161356e+43
        (0xc059000000000000, 0x36ea8c1f14e2af5d, 0x36ea8c1f14e2af5d), // -100.0 -> 3.720075976020836e-44
        (0x4085e00000000000, 0x7f0d945df4f8ec8e, 0x7f0d945df4f8ec8e), // 700.0 -> 1.0142320547350045e+304
        (0xc085e00000000000, 0x00d14f2b0fb9307f, 0x00d14f2b0fb9307f), // -700.0 -> 9.85967654375977e-305
        (0x3ee4f8b588e368f1, 0x3ff0000a7c5e340e, 0x3ff0000a7c5e340e), // 1e-05 -> 1.00001000005
        (0xbee4f8b588e368f1, 0x3fefffeb07515653, 0x3fefffeb07515653), // -1e-05 -> 0.9999900000499998
        (0x400d82d33b32720d, 0x4044000000000000, 0x4044000000000000), // 3.6888794541139363 -> 40.0
        (0x401b35a6f90bd69b, 0x408c200000000001, 0x408c200000000001), // 6.802394763324311 -> 900.0000000000001
        (0xc0126bb1bbb55515, 0x3f847ae147ae147e, 0x3f847ae147ae147d), // -4.605170185988091 -> 0.010000000000000004
        (0x40862e3d70a3d70a, 0x7fefe9ce5c4c52b4, 0x7fefe9ce5c4c52b4), // 709.78 -> 1.7928227943945155e+308
        (0xc087480000000000, 0x0000000000000001, 0x0000000000000001), // -745.0 -> 5e-324
        (0x401abcd1cd0e7e48, 0x4088fe9b70c1d9da, 0x4088fe9b70c1d9db), // 6.684394077310181 -> 799.8258986610994
        (0xc009d3540b2707ce, 0x3fa44a492d799f78, 0x3fa44a492d799f77), // -3.2281876441274795 -> 0.03962925605884398
        (0xbff883950f542588, 0x3fcba861c6ffd344, 0x3fcba861c6ffd343), // -1.5321245764519933 -> 0.21607610909236472
        (0x40026e8abc8c788c, 0x4024071fc69ec048, 0x4024071fc69ec047), // 2.303975556408721 -> 10.01391430557136
    ];
    // 20 rows; libm differs from the correctly rounded value in 4; largest error 0.665 ulp.
    #[rustfmt::skip]
    const EXP_M1: &[(u64, u64, u64)] = &[
        (0x3ddb7cdfd9d7bdbb, 0x3ddb7cdfd9dda4e3, 0x3ddb7cdfd9dda4e3), // 1e-10 -> 1.00000000005e-10
        (0x3f50624dd2f1a9fc, 0x3f506466dfb8cf3a, 0x3f506466dfb8cf3a), // 0.001 -> 0.0010005001667083417
        (0x3f947ae147ae147b, 0x3f94afa8fb004c8a, 0x3f94afa8fb004c8a), // 0.02 -> 0.02020134002675581
        (0x3fa47ae147ae147b, 0x3fa4e52658f624a2, 0x3fa4e52658f624a2), // 0.04 -> 0.040810774192388224
        (0x3fb999999999999a, 0x3fbaec7b35a00d3a, 0x3fbaec7b35a00d3a), // 0.1 -> 0.10517091807564763
        (0x3fe0000000000000, 0x3fe4c2531c3c0d38, 0x3fe4c2531c3c0d38), // 0.5 -> 0.6487212707001282
        (0x4000000000000000, 0x40198e64b8d4ddae, 0x40198e64b8d4ddae), // 2.0 -> 6.38905609893065
        (0x4014000000000000, 0x40626d389970338f, 0x40626d389970338f), // 5.0 -> 147.4131591025766
        (0x3cd203af9ee75616, 0x3cd203af9ee75619, 0x3cd203af9ee75619), // 1e-15 -> 1.0000000000000007e-15
        (0x3e9421f5f40d8376, 0x3e9421f626b7e1ba, 0x3e9421f626b7e1ba), // 3e-07 -> 3.000000450000045e-07
        (0x3f435f24e3ad5607, 0x3f43609c3972889e, 0x3f43609c3972889e), // 0.0005911760448308886 -> 0.0005913508238289016
        (0x3fb2e3168c493ec1, 0x3fb399eac6f5c187, 0x3fb399eac6f5c187), // 0.07377758908227873 -> 0.07656733853742113
        (0x3fc8663f793c46cc, 0x3fcae147ae147ae8, 0x3fcae147ae147ae8), // 0.19062035960864987 -> 0.2100000000000002
        (0xbfe0000000000000, 0xbfd92e9a0720d3ec, 0xbfd92e9a0720d3ec), // -0.5 -> -0.3934693402873666
        (0xc03e000000000000, 0xbfeffffffffffcb5, 0xbfeffffffffffcb5), // -30.0 -> -0.9999999999999064
        (0x4085e00000000000, 0x7f0d945df4f8ec8e, 0x7f0d945df4f8ec8e), // 700.0 -> 1.0142320547350045e+304
        (0x40076e6759b635ba, 0x4031b50a8d51cc60, 0x4031b50a8d51cc5f), // 2.928908062813858 -> 17.707192261190695
        (0x4014ddcd7a439ad9, 0x4066e9d4e8d6f216, 0x4066e9d4e8d6f217), // 5.21660414731624 -> 183.3072399328382
        (0x4012def53151ba39, 0x405bba81b5fd65a8, 0x405bba81b5fd65a7), // 4.717732210744139 -> 110.91416692491349
        (0x401cc3de1119edf8, 0x4094bb3099f91222, 0x4094bb3099f91223), // 7.191276805122008 -> 1326.7974623601265
    ];
    // 20 rows; libm differs from the correctly rounded value in 4; largest error 0.511 ulp.
    #[rustfmt::skip]
    const SIN: &[(u64, u64, u64)] = &[
        (0x3f91df46a2529d39, 0x3f91df0b2b89dd1e, 0x3f91df0b2b89dd1e), // 0.017453292519943295 -> 0.01745240643728351
        (0x3fb657184ae74487, 0x3fb64fd6b8c28102, 0x3fb64fd6b8c28102), // 0.08726646259971647 -> 0.08715574274765817
        (0x3fdd6070069bf8cc, 0x3fdc5b1fc06e60db, 0x3fdc5b1fc06e60db), // 0.45901108403621715 -> 0.44306176941019054
        (0x3fe0c152382d7365, 0x3fdfffffffffffff, 0x3fdfffffffffffff), // 0.5235987755982988 -> 0.49999999999999994
        (0x3fe17b1b0caae4f7, 0x3fe09fd3b66f55ae, 0x3fe09fd3b66f55ae), // 0.5462775466359336 -> 0.5195101321393645
        (0x3fe921fb54442d17, 0x3fe6a09e667f3bcc, 0x3fe6a09e667f3bcc), // 0.7853981633974482 -> 0.7071067811865475
        (0x3ef24d1521193474, 0x3ef24d15211536db, 0x3ef24d15211536db), // 1.7453292519943296e-05 -> 1.7453292519057202e-05
        (0x3e52bd8646c1beed, 0x3e52bd8646c1beed, 0x3e52bd8646c1beed), // 1.7453292519943295e-08 -> 1.7453292519943295e-08
        (0x3fd0c152382d7365, 0x3fd0907dc1930690, 0x3fd0907dc1930690), // 0.2617993877991494 -> 0.25881904510252074
        (0x3fd921fb54442d18, 0x3fd87de2a6aea963, 0x3fd87de2a6aea963), // 0.39269908169872414 -> 0.3826834323650898
        (0x3fe657184ae74487, 0x3fe491b7523c161c, 0x3fe491b7523c161c), // 0.6981317007977318 -> 0.6427876096865393
        (0x3fb53923e0c21ab4, 0x3fb532eb2f1af4e3, 0x3fb532eb2f1af4e3), // 0.08290313946973066 -> 0.08280820751220434
        (0x3ff0000000000000, 0x3feaed548f090cee, 0x3feaed548f090cee), // 1.0 -> 0.8414709848078965
        (0xbff0000000000000, 0xbfeaed548f090cee, 0xbfeaed548f090cee), // -1.0 -> -0.8414709848078965
        (0x4008000000000000, 0x3fc210386db6d55b, 0x3fc210386db6d55b), // 3.0 -> 0.1411200080598672
        (0x4018000000000000, 0xbfd1e1f18ab0a2c0, 0xbfd1e1f18ab0a2c0), // 6.0 -> -0.27941549819892586
        (0x3fc3aab25b4e8c2f, 0x3fc396e929763fe0, 0x3fc396e929763fdf), // 0.15364675005284442 -> 0.1530429317904227
        (0x3fda9b763d4b9b9c, 0x3fd9d8efc77cd81c, 0x3fd9d8efc77cd81b), // 0.4157386396968208 -> 0.40386576157777804
        (0x3fe237c550b7bbb0, 0x3fe13fe449a5f095, 0x3fe13fe449a5f094), // 0.5693079544561126 -> 0.5390492857400369
        (0x3fbde64a05428000, 0x3fbdd4e61a10effb, 0x3fbdd4e61a10effa), // 0.116795183452723 -> 0.11652982841854956
    ];
    // 20 rows; libm differs from the correctly rounded value in 6; largest error 0.611 ulp.
    #[rustfmt::skip]
    const COS: &[(u64, u64, u64)] = &[
        (0x3f91df46a2529d39, 0x3feffec097f5af8a, 0x3feffec097f5af8a), // 0.017453292519943295 -> 0.9998476951563913
        (0x3fb657184ae74487, 0x3fefe0d3b41815a2, 0x3fefe0d3b41815a2), // 0.08726646259971647 -> 0.9961946980917455
        (0x3fdd6070069bf8cc, 0x3fecb00e134d8a8b, 0x3fecb00e134d8a8c), // 0.45901108403621715 -> 0.8964910866746592
        (0x3fe0c152382d7365, 0x3febb67ae8584cab, 0x3febb67ae8584cab), // 0.5235987755982988 -> 0.8660254037844387
        (0x3fe17b1b0caae4f7, 0x3feb57c57e8e392f, 0x3feb57c57e8e392f), // 0.5462775466359336 -> 0.854464289835766
        (0x3fe921fb54442d17, 0x3fe6a09e667f3bce, 0x3fe6a09e667f3bcd), // 0.7853981633974482 -> 0.7071067811865476
        (0x3ef24d1521193474, 0x3fefffffffeb111d, 0x3fefffffffeb111d), // 1.7453292519943296e-05 -> 0.9999999998476913
        (0x3e52bd8646c1beed, 0x3fefffffffffffff, 0x3fefffffffffffff), // 1.7453292519943295e-08 -> 0.9999999999999999
        (0x3fd0c152382d7365, 0x3feee8dd4748bf15, 0x3feee8dd4748bf15), // 0.2617993877991494 -> 0.9659258262890683
        (0x3fd921fb54442d18, 0x3fed906bcf328d46, 0x3fed906bcf328d46), // 0.39269908169872414 -> 0.9238795325112867
        (0x3fe657184ae74487, 0x3fe8836fa2cf5039, 0x3fe8836fa2cf5039), // 0.6981317007977318 -> 0.766044443118978
        (0x3fb53923e0c21ab4, 0x3fefe3dd56319713, 0x3fefe3dd56319713), // 0.08290313946973066 -> 0.9965655024977614
        (0x3ff0000000000000, 0x3fe14a280fb5068c, 0x3fe14a280fb5068c), // 1.0 -> 0.5403023058681398
        (0xbff0000000000000, 0x3fe14a280fb5068c, 0x3fe14a280fb5068c), // -1.0 -> 0.5403023058681398
        (0x4008000000000000, 0xbfefae04be85e5d2, 0xbfefae04be85e5d2), // 3.0 -> -0.9899924966004454
        (0x4018000000000000, 0x3feeb9b7097822f5, 0x3feeb9b7097822f5), // 6.0 -> 0.960170286650366
        (0x3fe83f3aa10d761a, 0x3fe73eb7be7b408a, 0x3fe73eb7be7b4089), // 0.7577183862264889 -> 0.7264059753743065
        (0x3fe620bc584d6a62, 0x3fe8a63d3350c11c, 0x3fe8a63d3350c11d), // 0.6914960598617876 -> 0.7702928545241182
        (0x3fe6c7861b3c30cb, 0x3fe83a94542cdfe3, 0x3fe83a94542cdfe2), // 0.7118559390960625 -> 0.7571508068131119
        (0x3fe1aa3a87f558e4, 0x3feb3f2cc7fb16d4, 0x3feb3f2cc7fb16d3), // 0.552029862922407 -> 0.8514617830157597
    ];
    // 23 rows; libm differs from the correctly rounded value in 5; largest error 0.670 ulp.
    #[rustfmt::skip]
    const ATAN2: &[(u64, u64, u64, u64)] = &[
        (0x3ff0000000000000, 0x3ff0000000000000, 0x3fe921fb54442d18, 0x3fe921fb54442d18), // 1.0, 1.0 -> 0.7853981633974483
        (0x4085e00000000000, 0x4091fd4ccccccccd, 0x3fe17b1b0caadcac, 0x3fe17b1b0caadcac), // 700.0, 1151.325 -> 0.5462775466356979
        (0x4008000000000000, 0x4010000000000000, 0x3fe4978fa3269ee1, 0x3fe4978fa3269ee1), // 3.0, 4.0 -> 0.6435011087932844
        (0x3fbc57e0cef2ab3a, 0x3fefca763eb2e862, 0x3fbc6998db815122, 0x3fbc6998db815122), // 0.11071591427268582, 0.9934645866953924 -> 0.11098628386509238
        (0x3ff0000000000000, 0x3ffbb67ae8584caa, 0x3fe0c152382d7366, 0x3fe0c152382d7366), // 1.0, 1.7320508075688772 -> 0.5235987755982989
        (0x3fda827999fcef32, 0x3ff0000000000000, 0x3fd921fb54442d18, 0x3fd921fb54442d18), // 0.41421356237309503, 1.0 -> 0.39269908169872414
        (0x3d719799812dea11, 0x3feb333333333333, 0x3d74b25a3d9f6dba, 0x3d74b25a3d9f6dba), // 1e-12, 0.85 -> 1.1764705882352942e-12
        (0x3fb00ea524884bdb, 0x3fee10e478842660, 0x3fb11095392474f8, 0x3fb11095392474f8), // 0.06272346631912688, 0.9395620683510053 -> 0.06665928502157559
        (0x401c000000000000, 0x4032000000000000, 0x3fd7bcaed0f49655, 0x3fd7bcaed0f49655), // 7.0, 18.0 -> 0.37089128881266237
        (0x4014000000000000, 0x4038000000000000, 0x3fca4a6567a8dcf4, 0x3fca4a6567a8dcf3), // 5.0, 24.0 -> 0.20539538918976738
        (0x4035000000000000, 0x403a000000000000, 0x3fe5bdc20555af0a, 0x3fe5bdc20555af0a), // 21.0, 26.0 -> 0.6794138054078485
        (0x4056000000000000, 0x406aa00000000000, 0x3fd9130a4c7e869b, 0x3fd9130a4c7e869b), // 88.0, 213.0 -> 0.3917871233953549
        (0x4010000000000000, 0xc008000000000000, 0x4001b6e192ebbe44, 0x4001b6e192ebbe44), // 4.0, -3.0 -> 2.214297435588181
        (0xc010000000000000, 0xc008000000000000, 0xc001b6e192ebbe44, 0xc001b6e192ebbe44), // -4.0, -3.0 -> -2.214297435588181
        (0xc008000000000000, 0x4010000000000000, 0xbfe4978fa3269ee1, 0xbfe4978fa3269ee1), // -3.0, 4.0 -> -0.6435011087932844
        (0x4091fd4ccccccccd, 0x4085e00000000000, 0x3ff0646dcdeebec2, 0x3ff0646dcdeebec2), // 1151.325, 700.0 -> 1.0245187801591986
        (0x01a56e1fc2f8f359, 0x7e37e43c8800759c, 0x0000000000000000, 0x0000000000000000), // 1e-300, 1e+300 -> 0.0
        (0x3ff0000000000000, 0x0000000000000000, 0x3ff921fb54442d18, 0x3ff921fb54442d18), // 1.0, 0.0 -> 1.5707963267948966
        (0x0000000000000000, 0xbff0000000000000, 0x400921fb54442d18, 0x400921fb54442d18), // 0.0, -1.0 -> 3.141592653589793
        (0x3fe106a0f4875108, 0x3ffe3ba6b7bb4fc1, 0x3fd190efd5fd8d73, 0x3fd190efd5fd8d72), // 0.5320591712902862, 1.8895632912653897 -> 0.27447124383453236
        (0x3fd91dfc4c6b528e, 0x3ffcdcb27872d7e7, 0x3fcb6baac5851dcc, 0x3fcb6baac5851dcd), // 0.39245517218413617, 1.803881140234347 -> 0.21422323841600957
        (0x3fe754c4549027ba, 0x3ffabdae165359c4, 0x3fda53a54833a1b3, 0x3fda53a54833a1b2), // 0.7290975238440673, 1.6713086006253528 -> 0.4113553242773619
        (0x3f705b3ce9e69b80, 0x3ff2705e42fdcac0, 0x3f6c62beee078de4, 0x3f6c62beee078de5), // 0.003993261283915639, 1.1524336449480614 -> 0.0034650544259748777
    ];
    // 16 rows; libm differs from the correctly rounded value in 6; largest error 0.619 ulp.
    #[rustfmt::skip]
    const HYPOT: &[(u64, u64, u64, u64)] = &[
        (0x4008000000000000, 0x4010000000000000, 0x4014000000000000, 0x4014000000000000), // 3.0, 4.0 -> 5.0
        (0x4047c00000000000, 0x402f333333333333, 0x4048ff8033271d75, 0x4048ff8033271d74), // 47.5, 15.6 -> 49.99609984788813
        (0x4085e00000000000, 0x4091fd4ccccccccd, 0x40950db158fac6c1, 0x40950db158fac6c0), // 700.0, 1151.325 -> 1347.4231909927184
        (0x6974e718d7d7625a, 0x6974e718d7d7625a, 0x697d8f9811335b57, 0x697d8f9811335b57), // 1e+200, 1e+200 -> 1.414213562373095e+200
        (0x16687e92154ef7ac, 0x16687e92154ef7ac, 0x167151f68876f410, 0x167151f68876f410), // 1e-200, 1e-200 -> 1.414213562373095e-200
        (0x4014000000000000, 0x4028000000000000, 0x402a000000000000, 0x402a000000000000), // 5.0, 12.0 -> 13.0
        (0x3feb333333333333, 0x3fe0db675df0c580, 0x3ff0000000000000, 0x3ff0000000000000), // 0.85, 0.5267826876426369 -> 1.0
        (0x4059000000000000, 0x40406f28136d0f84, 0x405a50d794363aed, 0x405a50d794363aed), // 100.0, 32.868410518886805 -> 105.26315789504925
        (0x3ff0000000000000, 0x3ff0000000000000, 0x3ff6a09e667f3bcd, 0x3ff6a09e667f3bcd), // 1.0, 1.0 -> 1.4142135623730951
        (0x7fe1ccf385ebc8a0, 0x7fe1ccf385ebc8a0, 0x7fe92c80954c51f5, 0x7fe92c80954c51f5), // 1e+308, 1e+308 -> 1.4142135623730951e+308
        (0x0000000000000000, 0x4004000000000000, 0x4004000000000000, 0x4004000000000000), // 0.0, 2.5 -> 2.5
        (0x3ff0000000000000, 0x3bc79ca10c924223, 0x3ff0000000000000, 0x3ff0000000000000), // 1.0, 1e-20 -> 1.0
        (0x4083ecdf4c04a19a, 0x407e3929b5efb6af, 0x408901f054bc96a7, 0x408901f054bc96a8), // 637.6090317117516, 483.57268327367905 -> 800.242349122379
        (0x4059a46955d902b7, 0x4052888b5cc263c3, 0x405fa384b9e6f05e, 0x405fa384b9e6f05f), // 102.56892915909235, 74.13350600226754 -> 126.55497596314079
        (0x407df3f914fa797c, 0x408bb06b7991dc14, 0x408f7adaf1dce5eb, 0x408f7adaf1dce5ec), // 479.24831102220173, 886.0524779696739 -> 1007.3569066293398
        (0x40828446b942f1e6, 0x4077f9b9ddb3238a, 0x40860ef55a6c06a1, 0x40860ef55a6c06a2), // 592.5345330457756, 383.60787744499305 -> 705.8698013724827
    ];

    /// Distance of two doubles of the same sign in units of the last place.
    fn units_apart(a: u64, b: u64) -> u64 {
        a.abs_diff(b)
    }

    fn check_one(name: &str, table: &[(u64, u64, u64)], function: fn(f64) -> f64, units: u64) {
        for &(argument, pinned, rounded) in table {
            let x = f64::from_bits(argument);
            let got = function(x);
            assert_eq!(
                got.to_bits(),
                pinned,
                "{name}({x}) = {got}, pinned {}",
                f64::from_bits(pinned)
            );
            assert!(units_apart(pinned, rounded) <= units, "{name}({x})");
        }
    }

    fn check_two(
        name: &str,
        table: &[(u64, u64, u64, u64)],
        function: fn(f64, f64) -> f64,
        units: u64,
    ) {
        for &(first, second, pinned, rounded) in table {
            let (a, b) = (f64::from_bits(first), f64::from_bits(second));
            let got = function(a, b);
            assert_eq!(
                got.to_bits(),
                pinned,
                "{name}({a}, {b}) = {got}, pinned {}",
                f64::from_bits(pinned)
            );
            assert!(units_apart(pinned, rounded) <= units, "{name}({a}, {b})");
        }
    }

    /// Rules, sections 2 and 9.4. The functions return the bit patterns of
    /// the pinned version of `libm`, on every platform, and each of them is
    /// the correctly rounded value or the double next to it.
    #[test]
    fn bit_patterns_are_those_of_the_pinned_library() {
        check_one("ln", LN, ln, 1);
        check_one("ln_1p", LN_1P, ln_1p, 1);
        check_one("exp", EXP, exp, 1);
        check_one("exp_m1", EXP_M1, exp_m1, 1);
        check_one("sin", SIN, sin, 1);
        check_one("cos", COS, cos, 1);
        check_two("atan2", ATAN2, atan2, 1);
        check_two("hypot", HYPOT, hypot, 1);
        // The tables tell this implementation from a correctly rounded one.
        let differ = |table: &[(u64, u64, u64)]| table.iter().filter(|row| row.1 != row.2).count();
        for table in [LN, LN_1P, EXP, EXP_M1, SIN, COS] {
            assert!(differ(table) >= 4);
        }
        for table in [ATAN2, HYPOT] {
            assert!(table.iter().filter(|row| row.2 != row.3).count() >= 4);
        }
    }

    #[test]
    fn ends_of_the_range() {
        assert_eq!(ln(1.0), 0.0);
        assert_eq!(ln(0.0), f64::NEG_INFINITY);
        assert!(ln(-1.0).is_nan());
        assert!(ln(f64::NAN).is_nan());
        assert_eq!(ln(f64::INFINITY), f64::INFINITY);
        assert_eq!(ln_1p(0.0), 0.0);
        assert_eq!(ln_1p(-1.0), f64::NEG_INFINITY);
        assert!(ln_1p(-2.0).is_nan());
        assert_eq!(ln_1p(1e-300), 1e-300);
        assert_eq!(exp(0.0), 1.0);
        assert_eq!(exp(710.0), f64::INFINITY);
        assert_eq!(exp(f64::INFINITY), f64::INFINITY);
        assert_eq!(exp(-746.0), 0.0);
        assert_eq!(exp(f64::NEG_INFINITY), 0.0);
        assert!(exp(f64::NAN).is_nan());
        assert_eq!(exp_m1(0.0), 0.0);
        assert_eq!(exp_m1(1e-300), 1e-300);
        assert_eq!(exp_m1(-800.0), -1.0);
        assert_eq!(exp_m1(800.0), f64::INFINITY);
        assert!(exp_m1(f64::NAN).is_nan());
        // Finite up to where `exp` is.
        for x in [703.3, 705.0, 709.78] {
            assert!(exp_m1(x).is_finite(), "exp_m1({x})");
        }
        assert_eq!(sin(0.0).to_bits(), 0.0_f64.to_bits());
        assert_eq!(cos(0.0), 1.0);
        assert!(sin(f64::INFINITY).is_nan());
        assert!(cos(f64::NAN).is_nan());
        assert_eq!(atan2(0.0, 1.0).to_bits(), 0.0_f64.to_bits());
        assert_eq!(atan2(1.0, 1.0), std::f64::consts::FRAC_PI_4);
        assert_eq!(atan2(1.0, 0.0), std::f64::consts::FRAC_PI_2);
        assert_eq!(atan2(0.0, -1.0), std::f64::consts::PI);
        assert_eq!(atan2(-1.0, 0.0), -std::f64::consts::FRAC_PI_2);
        assert!(atan2(f64::NAN, 1.0).is_nan());
        assert_eq!(hypot(3.0, 4.0), 5.0);
        assert_eq!(hypot(-3.0, 4.0), 5.0);
        assert_eq!(hypot(0.0, 0.0), 0.0);
        assert_eq!(hypot(0.0, -2.5), 2.5);
        assert!(hypot(1e308, 1e308).is_finite());
        assert!(hypot(f64::NAN, 1.0).is_nan());
    }

    /// The source files of the engine below `directory`, tests included.
    fn sources(directory: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                found.push(path);
            }
        }
    }

    /// Rules, sections 2 and 9.4: nothing comes from the mathematics
    /// library of the platform. Every source file of the engine is read,
    /// its tests included; a call of one of the methods of `f64` that go to
    /// that library, as `x.name(` or as `f64::name`, fails the test. What
    /// follows `//` on a line is a comment and is not read.
    #[test]
    fn no_function_of_the_platform_library_is_called() {
        const NAMES: [&str; 31] = [
            "powf", "powi", "ln", "ln_1p", "log", "log2", "log10", "exp", "exp2", "exp_m1", "sin",
            "cos", "tan", "sin_cos", "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh",
            "asinh", "acosh", "atanh", "hypot", "cbrt", "mul_add", "gamma", "ln_gamma", "erf",
            "erfc",
        ];
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        sources(&root, &mut files);
        assert!(files.len() > 30, "{} source files", files.len());
        let mut found = Vec::new();
        for path in &files {
            let source = std::fs::read_to_string(path).unwrap();
            for (number, line) in source.lines().enumerate() {
                let code = line.split("//").next().unwrap_or("");
                for name in NAMES {
                    let method = format!(".{name}(");
                    let on_f64 = format!("f64::{name}");
                    let on_f32 = format!("f32::{name}");
                    let path_form = |form: &str| {
                        code.match_indices(form).any(|(at, _)| {
                            // `f64::exp` and not `f64::exp_m1` or a constant.
                            !code[at + form.len()..]
                                .starts_with(|next: char| next.is_alphanumeric() || next == '_')
                        })
                    };
                    if code.contains(&method) || path_form(&on_f64) || path_form(&on_f32) {
                        found.push(format!(
                            "{}:{}: {name}",
                            path.strip_prefix(&root).unwrap_or(path).display(),
                            number + 1
                        ));
                    }
                }
            }
        }
        assert!(
            found.is_empty(),
            "functions of the platform library, to be replaced by calc::math: {found:#?}"
        );
        // The reading itself: it finds the forms it is written for.
        let finds = |code: &str| {
            NAMES.iter().any(|name| {
                code.contains(&format!(".{name}(")) || code.contains(&format!("f64::{name}"))
            })
        };
        assert!(finds(&["x", "powf(y)"].join(".")));
        assert!(finds(&["values.map(f64", "ln)"].join("::")));
        assert!(!finds("math::ln(x) + libm::log(x) + x.sqrt() + x.abs()"));
    }
}
