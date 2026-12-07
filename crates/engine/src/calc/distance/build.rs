//! Building the operating region from the settings (architecture 12.1) and
//! checking every setting on the way (architecture 10.1, 19.3).

use super::geom::{distance_to_segment, edges, twice_area, unit, Disc, Strip};
use super::{
    Argument, ArgumentProblem, BlinderGeometry, Characteristic, DistanceError, DistanceField,
    InvalidReason, InvalidSetting, LensKind, LoadRegionGeometry, Point, SettingsProblems,
    ShapeGeometry, MAX_OHMS, MIN_COMPARATOR_ANGLE_DEG, MIN_LINE_ANGLE_DEG, MIN_OHMS, REL_TOL,
};
use crate::model::{
    BlinderMeasure, DistanceSettings, DistanceShape, ImpedancePoint, LoadEncroachment, OffsetForm,
};

/// The shape as set, as the primitive regions the tests work on.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Shape {
    /// `mho` (one disc), lens (inside every disc) or tomato (inside any
    /// disc).
    Discs { discs: Vec<Disc>, all: bool },
    /// `quadrilateral`: inside both strips.
    Strips { reactance: Strip, sides: Strip },
    /// `polygon`: corners without consecutive repetitions.
    Polygon(Vec<Point>),
}

/// The blinders as a strip, with the values a report prints.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct BlinderPair {
    pub strip: Strip,
    pub geometry: BlinderGeometry,
}

/// What a value must satisfy to be used.
#[derive(Clone, Copy)]
enum Rule {
    /// A length greater than zero.
    PositiveLength,
    /// A length greater than or equal to zero.
    NonNegativeLength,
    /// A length of either sign.
    SignedLength,
    /// An angle in degrees between two bounds.
    Angle {
        min: f64,
        min_inclusive: bool,
        max: f64,
        max_inclusive: bool,
    },
}

/// Hard range of `function.mtaDeg` and `function.blinders.angleDeg`
/// (architecture 19.3, `catalog().fields`): greater than 0, at most 90.
const ANGLE_0_TO_90_INCLUSIVE: Rule = Rule::Angle {
    min: 0.0,
    min_inclusive: false,
    max: 90.0,
    max_inclusive: true,
};

/// Hard range of the positive angle limits of the load region
/// (architecture 19.3): greater than 0, less than 90.
const ANGLE_0_TO_90_EXCLUSIVE: Rule = Rule::Angle {
    min: 0.0,
    min_inclusive: false,
    max: 90.0,
    max_inclusive: false,
};

/// Hard range of `function.comparatorAngleDeg` (architecture 19.3):
/// greater than 0, less than 180.
const COMPARATOR_ANGLE: Rule = Rule::Angle {
    min: 0.0,
    min_inclusive: false,
    max: 180.0,
    max_inclusive: false,
};

/// Range of `function.loadEncroachment.negativeAngleDeg`.
///
/// RULE-GAP (architecture 19.3): the catalogue gives this field an upper
/// bound of 0 and no lower bound. An angle below -90 degrees would put the
/// load region behind the X axis, where no load of Table 1 lies and where
/// the relation `negativeAngleDeg <= arg(Z)` of architecture 12.1 wraps
/// around at -180 degrees. The kernel accepts -90 to 0 (the setting range
/// of relays that have this setting) and refuses anything below as not
/// usable, which can never make a setting pass.
const NEGATIVE_LOAD_ANGLE: Rule = Rule::Angle {
    min: -90.0,
    min_inclusive: true,
    max: 0.0,
    max_inclusive: true,
};

#[derive(Default)]
struct Problems {
    missing: Vec<DistanceField>,
    invalid: Vec<InvalidSetting>,
}

impl Problems {
    fn invalid(&mut self, field: DistanceField, reason: InvalidReason) {
        self.invalid.push(InvalidSetting { field, reason });
    }

    /// The value when it is entered and usable; otherwise the problem is
    /// recorded and `None` returned.
    fn value(&mut self, value: Option<f64>, field: DistanceField, rule: Rule) -> Option<f64> {
        let Some(v) = value else {
            self.missing.push(field);
            return None;
        };
        if !v.is_finite() {
            self.invalid(field, InvalidReason::NotFinite);
            return None;
        }
        let reason = match rule {
            Rule::PositiveLength => {
                if v <= 0.0 {
                    Some(InvalidReason::OutOfRange {
                        min: Some(0.0),
                        min_inclusive: false,
                        max: None,
                        max_inclusive: false,
                    })
                } else if !(MIN_OHMS..=MAX_OHMS).contains(&v) {
                    Some(InvalidReason::OutOfSupportedRange)
                } else {
                    None
                }
            }
            Rule::NonNegativeLength => {
                if v < 0.0 {
                    Some(InvalidReason::OutOfRange {
                        min: Some(0.0),
                        min_inclusive: true,
                        max: None,
                        max_inclusive: false,
                    })
                } else if v > MAX_OHMS {
                    Some(InvalidReason::OutOfSupportedRange)
                } else {
                    None
                }
            }
            Rule::SignedLength => (v.abs() > MAX_OHMS).then_some(InvalidReason::OutOfSupportedRange),
            Rule::Angle {
                min,
                min_inclusive,
                max,
                max_inclusive,
            } => {
                let above = v > min || (min_inclusive && v == min);
                let below = v < max || (max_inclusive && v == max);
                (!(above && below)).then_some(InvalidReason::OutOfRange {
                    min: Some(min),
                    min_inclusive,
                    max: Some(max),
                    max_inclusive,
                })
            }
        };
        match reason {
            Some(reason) => {
                self.invalid(field, reason);
                None
            }
            None => Some(v),
        }
    }

    fn into_result(mut self) -> Result<(), DistanceError> {
        if self.missing.is_empty() && self.invalid.is_empty() {
            return Ok(());
        }
        self.missing.sort();
        self.missing.dedup();
        self.invalid.sort_by_key(|i| i.field);
        Err(DistanceError::Settings(SettingsProblems {
            missing: self.missing,
            invalid: self.invalid,
        }))
    }
}

/// Builds the operating region of a distance element (architecture 12.1).
///
/// `settings` holds every length already in relay ohms (secondary ohms at
/// the relay terminals, architecture 11.2 step 1); its `unit` field is not
/// read. Angles are in degrees from the +R axis. The region is built in the
/// element's own forward direction; see the module documentation for the
/// reversed orientation.
///
/// What is read, by shape:
///
/// | Shape | Required | Range |
/// | --- | --- | --- |
/// | `mho` | `reach`, `offset`, `mtaDeg` | `reach > 0`; `offset >= 0` in the form `forwardReachAndReverseOffset`, any sign in the form `diameterAndOffset`; `0 < mtaDeg <= 90` |
/// | `lens` | the same and `comparatorAngleDeg` | `0 < comparatorAngleDeg < 180` |
/// | `quadrilateral` | `reach`, `offset`, `resistiveReach`, `mtaDeg` | `reach > 0`, `offset >= 0`, `resistiveReach > 0`, `0 < mtaDeg <= 90` |
/// | `polygon` | `polygon` | at least three different corners, no edge crossing or touching another, an area greater than zero |
/// | blinders, when present | `resistiveReach`, `angleDeg` | `resistiveReach > 0`, `0 < angleDeg <= 90` |
/// | `impedanceArc`, when present | `reach`, `positiveAngleDeg`, `negativeAngleDeg` | `reach > 0`, `0 < positiveAngleDeg < 90`, `-90 <= negativeAngleDeg <= 0` |
/// | `resistiveReach`, when present | `resistiveReach`, `angleDeg` | `resistiveReach > 0`, `0 < angleDeg < 90` |
///
/// An `offset` that is not entered is a missing input and is never read as
/// 0 (architecture 12.1). An empty `polygon` is a missing input. Settings
/// the shape does not use are not read and not checked.
///
/// Inside these ranges the kernel evaluates (and otherwise refuses with
/// [`InvalidReason::OutOfSupportedRange`]): lengths greater than zero from
/// [`MIN_OHMS`] to [`MAX_OHMS`], other lengths and polygon coordinates up
/// to [`MAX_OHMS`] in magnitude; `comparatorAngleDeg` from
/// [`MIN_COMPARATOR_ANGLE_DEG`] to 180 degrees less that value; `mtaDeg` of
/// a quadrilateral and `angleDeg` of blinders from [`MIN_LINE_ANGLE_DEG`].
///
/// Errors: [`DistanceError::Settings`] with every setting that is not
/// entered and every setting that cannot be used.
pub fn characteristic(settings: &DistanceSettings) -> Result<Characteristic, DistanceError> {
    let mut problems = Problems::default();
    let shape = match settings.shape {
        DistanceShape::Mho => circular(settings, false, &mut problems),
        DistanceShape::Lens => circular(settings, true, &mut problems),
        DistanceShape::Quadrilateral => quadrilateral(settings, &mut problems),
        DistanceShape::Polygon => polygon(&settings.polygon, &mut problems),
    };
    let blinders = blinders(settings, &mut problems);
    let load = load_region(settings, &mut problems);
    problems.into_result()?;
    // Every part is present when no problem was recorded; the fallback only
    // keeps the function total.
    let Some((shape, geometry, extent)) = shape else {
        return Err(DistanceError::Settings(SettingsProblems {
            missing: Vec::new(),
            invalid: vec![InvalidSetting {
                field: DistanceField::Reach,
                reason: InvalidReason::OutOfSupportedRange,
            }],
        }));
    };
    Ok(Characteristic {
        shape,
        blinders: blinders.flatten(),
        load: load.flatten(),
        extent,
        geometry,
    })
}

type BuiltShape = (Shape, ShapeGeometry, f64);

/// `mho` and `lens` (architecture 12.1).
fn circular(settings: &DistanceSettings, lens: bool, problems: &mut Problems) -> Option<BuiltShape> {
    let reach = problems.value(settings.reach, DistanceField::Reach, Rule::PositiveLength);
    let offset_rule = match settings.offset_form {
        OffsetForm::ForwardReachAndReverseOffset => Rule::NonNegativeLength,
        OffsetForm::DiameterAndOffset => Rule::SignedLength,
    };
    let offset = problems.value(settings.offset, DistanceField::Offset, offset_rule);
    let mta = problems.value(
        settings.mta_deg,
        DistanceField::MtaDeg,
        ANGLE_0_TO_90_INCLUSIVE,
    );
    let comparator = if lens {
        let angle = problems.value(
            settings.comparator_angle_deg,
            DistanceField::ComparatorAngleDeg,
            COMPARATOR_ANGLE,
        );
        match angle {
            Some(a)
                if !(MIN_COMPARATOR_ANGLE_DEG..=180.0 - MIN_COMPARATOR_ANGLE_DEG).contains(&a) =>
            {
                problems.invalid(
                    DistanceField::ComparatorAngleDeg,
                    InvalidReason::OutOfSupportedRange,
                );
                None
            }
            other => other,
        }
    } else {
        Some(90.0)
    };
    let (reach, offset, mta_deg, comparator_angle_deg) = (reach?, offset?, mta?, comparator?);

    // Signed positions of Z_R and Z_F along the line at MTA, and the length
    // of the diameter between them. The length is taken from the entered
    // values without a detour through a difference, so that it is exact
    // when the diameter itself is entered.
    let (zr, zf, chord) = match settings.offset_form {
        OffsetForm::ForwardReachAndReverseOffset => (-offset, reach, reach + offset),
        OffsetForm::DiameterAndOffset => (offset, offset + reach, reach),
    };
    let e = unit(mta_deg);
    let sum = zf + zr;
    // Q(P) = (P - Z_F) . (P - Z_R) = |P|^2 - (zf + zr) (e . P) + zf zr is
    // negative inside the circle on the diameter Z_R Z_F. The product zf zr
    // is exactly 0 for a characteristic through the origin.
    //
    // Lens and tomato: with a = Z_F - P and b = P - Z_R,
    // tan(arg(a / b)) = (b x a) / (b . a), b . a = -Q(P) and
    // b x a = P x (Z_F - Z_R) = chord (P . w), w = (e.x, -e.r). The boundary
    // |arg| = alpha is the pair of circles
    //   F+-(P) = sin(alpha) Q(P) +- cos(alpha) chord (P . w) = 0,
    // the region is F+ < 0 and F- < 0 below 90 degrees (lens) and
    // F+ < 0 or F- < 0 above (tomato).
    let (cos_a, sin_a) = {
        let c = unit(comparator_angle_deg);
        (c.r, c.x)
    };
    let w = Point::new(e.x, -e.r);
    let kind = if comparator_angle_deg == 90.0 {
        LensKind::Circle
    } else if comparator_angle_deg < 90.0 {
        LensKind::Lens
    } else {
        LensKind::Tomato
    };
    // |b|^2 - 4ac = chord^2 for both circles at every comparator angle.
    let disc = |sign: f64| {
        Disc::new(
            sin_a,
            e.scaled(-sum * sin_a).plus(w.scaled(sign * cos_a * chord)),
            sin_a * zf * zr,
            chord,
        )
    };
    let discs: Option<Vec<Disc>> = match kind {
        LensKind::Circle => disc(0.0).map(|d| vec![d]),
        _ => disc(1.0).zip(disc(-1.0)).map(|(p, m)| vec![p, m]),
    };
    let Some(discs) = discs else {
        problems.invalid(DistanceField::Reach, InvalidReason::OutOfSupportedRange);
        return None;
    };
    // The circle on the diameter reaches max(|zf|, |zr|) from the origin and
    // contains the lens; the two circles of a tomato reach farther.
    let extent = match kind {
        LensKind::Tomato => discs
            .iter()
            .map(|d| d.center().norm() + d.radius())
            .fold(0.0, f64::max),
        _ => zf.abs().max(zr.abs()),
    };
    if !(extent.is_finite() && extent > 0.0) {
        problems.invalid(DistanceField::Reach, InvalidReason::OutOfSupportedRange);
        return None;
    }
    let geometry = if lens {
        let first = discs.first().copied()?;
        let second = discs.get(1).copied().unwrap_or(first);
        ShapeGeometry::Lens {
            mta_deg,
            forward_reach: zf,
            reverse_reach: -zr,
            comparator_angle_deg,
            kind,
            arc_centers: [first.center(), second.center()],
            arc_radius: first.radius(),
        }
    } else {
        ShapeGeometry::Mho {
            mta_deg,
            forward_reach: zf,
            reverse_reach: -zr,
            center: e.scaled(0.5 * sum),
            radius: 0.5 * chord,
            contains_origin: zr <= 0.0 && zf >= 0.0,
        }
    };
    Some((
        Shape::Discs {
            discs,
            all: kind != LensKind::Tomato,
        },
        geometry,
        extent,
    ))
}

/// `quadrilateral` (architecture 12.1).
fn quadrilateral(settings: &DistanceSettings, problems: &mut Problems) -> Option<BuiltShape> {
    let reach = problems.value(settings.reach, DistanceField::Reach, Rule::PositiveLength);
    let offset = problems.value(
        settings.offset,
        DistanceField::Offset,
        Rule::NonNegativeLength,
    );
    let resistive = problems.value(
        settings.resistive_reach,
        DistanceField::ResistiveReach,
        Rule::PositiveLength,
    );
    let mta = problems.value(
        settings.mta_deg,
        DistanceField::MtaDeg,
        ANGLE_0_TO_90_INCLUSIVE,
    );
    let (reach, offset, resistive, mta_deg) = (reach?, offset?, resistive?, mta?);
    if mta_deg < MIN_LINE_ANGLE_DEG {
        // The sides are too flat to be told from the reactance lines.
        problems.invalid(DistanceField::MtaDeg, InvalidReason::OutOfSupportedRange);
        return None;
    }
    let e = unit(mta_deg);
    // A line inclined at MTA through (r, 0) is n . P = r sin(MTA) with
    // n = (sin(MTA), -cos(MTA)); at height X it lies at R = r + X cot(MTA).
    let n = Point::new(e.x, -e.r);
    let half_width = resistive * e.x;
    let cot = e.r / e.x;
    let corners = [
        Point::new(resistive - offset * cot, -offset),
        Point::new(resistive + reach * cot, reach),
        Point::new(-resistive + reach * cot, reach),
        Point::new(-resistive - offset * cot, -offset),
    ];
    let extent = corners.iter().map(|c| c.norm()).fold(0.0, f64::max);
    if !(half_width > 0.0 && extent.is_finite() && corners.iter().all(|c| c.is_finite())) {
        // The sides are too flat to give a width in double precision.
        problems.invalid(DistanceField::MtaDeg, InvalidReason::OutOfSupportedRange);
        return None;
    }
    Some((
        Shape::Strips {
            reactance: Strip {
                n: Point::new(0.0, 1.0),
                lo: -offset,
                hi: reach,
            },
            sides: Strip {
                n,
                lo: -half_width,
                hi: half_width,
            },
        },
        ShapeGeometry::Quadrilateral {
            mta_deg,
            reactive_reach: reach,
            reverse_reactive_reach: offset,
            resistive_reach: resistive,
            corners,
        },
        extent,
    ))
}

/// `polygon` (architecture 12.1; rules of architecture 19.3).
fn polygon(entered: &[ImpedancePoint], problems: &mut Problems) -> Option<BuiltShape> {
    let field = DistanceField::Polygon;
    if entered.is_empty() {
        problems.missing.push(field);
        return None;
    }
    let mut usable = true;
    let mut pts: Vec<Point> = Vec::with_capacity(entered.len());
    for (index, p) in entered.iter().enumerate() {
        let ok = p.r.is_finite() && p.x.is_finite() && p.r.abs() <= MAX_OHMS && p.x.abs() <= MAX_OHMS;
        if !ok {
            problems.invalid(field, InvalidReason::PolygonPointInvalid { index });
            usable = false;
            continue;
        }
        let point = Point::new(p.r, p.x);
        // A corner entered twice in a row, or the first corner repeated at
        // the end to close the polygon, describes the same polygon.
        if pts.last() != Some(&point) {
            pts.push(point);
        }
    }
    if !usable {
        return None;
    }
    if pts.len() > 1 && pts.first() == pts.last() {
        pts.pop();
    }
    if pts.len() < 3 {
        problems.invalid(
            field,
            InvalidReason::PolygonTooFewPoints {
                distinct: pts.len(),
            },
        );
        return None;
    }
    let extent = pts.iter().map(|p| p.norm()).fold(0.0, f64::max);
    if !(extent.is_finite() && extent >= MIN_OHMS) {
        problems.invalid(field, InvalidReason::OutOfSupportedRange);
        return None;
    }
    let tol = REL_TOL * extent;
    if let Some((first_edge, second_edge)) = crossing_edges(&pts, tol) {
        problems.invalid(
            field,
            InvalidReason::PolygonEdgesCross {
                first_edge,
                second_edge,
            },
        );
        return None;
    }
    if twice_area(&pts).abs() <= tol * extent {
        problems.invalid(field, InvalidReason::PolygonHasNoArea);
        return None;
    }
    Some((
        Shape::Polygon(pts.clone()),
        ShapeGeometry::Polygon { corners: pts },
        extent,
    ))
}

/// The first pair of edges that cross, touch or overlap, by the index of
/// the corner each edge starts at. Edges that follow each other share one
/// corner by construction; they are refused only when one folds back onto
/// the other.
fn crossing_edges(pts: &[Point], tol: f64) -> Option<(usize, usize)> {
    let n = pts.len();
    let all: Vec<(Point, Point)> = edges(pts).collect();
    for (i, (a, b)) in all.iter().copied().enumerate() {
        for (j, (c, d)) in all.iter().copied().enumerate().skip(i + 1) {
            let follows = j == i + 1;
            let wraps = i == 0 && j + 1 == n;
            let bad = if follows {
                // Shared corner b == c: the far end of either edge must not
                // lie on the other edge.
                distance_to_segment(d, a, b) <= tol || distance_to_segment(a, c, d) <= tol
            } else if wraps {
                // Shared corner d == a.
                distance_to_segment(c, a, b) <= tol || distance_to_segment(b, c, d) <= tol
            } else {
                segments_meet(a, b, c, d, tol)
            };
            if bad {
                return Some((i, j));
            }
        }
    }
    None
}

/// True when the segments `a`-`b` and `c`-`d` cross or come within `tol` of
/// each other.
fn segments_meet(a: Point, b: Point, c: Point, d: Point, tol: f64) -> bool {
    if distance_to_segment(a, c, d) <= tol
        || distance_to_segment(b, c, d) <= tol
        || distance_to_segment(c, a, b) <= tol
        || distance_to_segment(d, a, b) <= tol
    {
        return true;
    }
    // No end point lies on the other segment: they meet only by crossing,
    // each with its end points strictly on either side of the other.
    let ab = b.minus(a);
    let cd = d.minus(c);
    let s1 = ab.cross(c.minus(a));
    let s2 = ab.cross(d.minus(a));
    let s3 = cd.cross(a.minus(c));
    let s4 = cd.cross(b.minus(c));
    (s1 > 0.0) != (s2 > 0.0) && (s3 > 0.0) != (s4 > 0.0)
}

/// Blinders (architecture 12.1 step 1). Outer `None`: a problem was
/// recorded; inner `None`: the element has no blinders.
fn blinders(settings: &DistanceSettings, problems: &mut Problems) -> Option<Option<BlinderPair>> {
    let Some(b) = &settings.blinders else {
        return Some(None);
    };
    let reach = problems.value(
        b.resistive_reach,
        DistanceField::BlindersResistiveReach,
        Rule::PositiveLength,
    );
    let angle = problems.value(
        b.angle_deg,
        DistanceField::BlindersAngleDeg,
        ANGLE_0_TO_90_INCLUSIVE,
    );
    let (reach, angle_deg) = (reach?, angle?);
    if angle_deg < MIN_LINE_ANGLE_DEG {
        problems.invalid(
            DistanceField::BlindersAngleDeg,
            InvalidReason::OutOfSupportedRange,
        );
        return None;
    }
    let e = unit(angle_deg);
    // r = resistiveReach (rAxisIntercept) or resistiveReach / sin(angle)
    // (perpendicular); the perpendicular distance is r sin(angle).
    let (r_axis_intercept, perpendicular_distance) = match b.measure {
        BlinderMeasure::RAxisIntercept => (reach, reach * e.x),
        BlinderMeasure::Perpendicular => (reach / e.x, reach),
    };
    if !(r_axis_intercept.is_finite() && perpendicular_distance > 0.0) {
        // The blinders are too flat to cross the R axis in double precision.
        problems.invalid(
            DistanceField::BlindersAngleDeg,
            InvalidReason::OutOfSupportedRange,
        );
        return None;
    }
    Some(Some(BlinderPair {
        strip: Strip {
            n: Point::new(e.x, -e.r),
            lo: -perpendicular_distance,
            hi: perpendicular_distance,
        },
        geometry: BlinderGeometry {
            angle_deg,
            r_axis_intercept,
            perpendicular_distance,
        },
    }))
}

/// Load encroachment (architecture 12.1 step 2). Outer `None`: a problem
/// was recorded; inner `None`: the element has no load encroachment.
fn load_region(
    settings: &DistanceSettings,
    problems: &mut Problems,
) -> Option<Option<LoadRegionGeometry>> {
    match &settings.load_encroachment {
        None => Some(None),
        Some(LoadEncroachment::ImpedanceArc {
            reach,
            positive_angle_deg,
            negative_angle_deg,
        }) => {
            let reach = problems.value(
                *reach,
                DistanceField::LoadEncroachmentReach,
                Rule::PositiveLength,
            );
            let positive = problems.value(
                *positive_angle_deg,
                DistanceField::LoadEncroachmentPositiveAngleDeg,
                ANGLE_0_TO_90_EXCLUSIVE,
            );
            let negative = problems.value(
                *negative_angle_deg,
                DistanceField::LoadEncroachmentNegativeAngleDeg,
                NEGATIVE_LOAD_ANGLE,
            );
            Some(Some(LoadRegionGeometry::ImpedanceArc {
                reach: reach?,
                positive_angle_deg: positive?,
                negative_angle_deg: negative?,
            }))
        }
        Some(LoadEncroachment::ResistiveReach {
            resistive_reach,
            angle_deg,
        }) => {
            let reach = problems.value(
                *resistive_reach,
                DistanceField::LoadEncroachmentResistiveReach,
                Rule::PositiveLength,
            );
            let angle = problems.value(
                *angle_deg,
                DistanceField::LoadEncroachmentAngleDeg,
                ANGLE_0_TO_90_EXCLUSIVE,
            );
            Some(Some(LoadRegionGeometry::ResistiveReach {
                resistive_reach: reach?,
                angle_deg: angle?,
            }))
        }
    }
}

/// A copy of `settings` with every length multiplied by `factor`: `reach`,
/// `offset`, `resistive_reach`, the coordinates of `polygon`, the reach of
/// the blinders and the reach of the load region. Angles and choices are
/// copied unchanged, and so is the `unit` field, which the kernel never
/// reads.
///
/// This is the arithmetic of architecture 11.2 for a distance element once
/// the caller has determined the factor from the unit of the setting and
/// the ratios (for example `CTR_p / VTR_p` for `primaryOhms`); the kernel
/// does not know units.
///
/// Errors: [`DistanceError::Argument`] with [`Argument::Factor`] when
/// `factor` is not finite or not greater than zero. Lengths that are not
/// entered stay not entered.
pub fn scaled_settings(
    settings: &DistanceSettings,
    factor: f64,
) -> Result<DistanceSettings, DistanceError> {
    if !factor.is_finite() {
        return Err(DistanceError::Argument {
            argument: Argument::Factor,
            problem: ArgumentProblem::NotFinite,
        });
    }
    if factor <= 0.0 {
        return Err(DistanceError::Argument {
            argument: Argument::Factor,
            problem: ArgumentProblem::NotPositive,
        });
    }
    let scale = |v: Option<f64>| v.map(|v| v * factor);
    let mut out = settings.clone();
    out.reach = scale(settings.reach);
    out.offset = scale(settings.offset);
    out.resistive_reach = scale(settings.resistive_reach);
    for p in &mut out.polygon {
        p.r *= factor;
        p.x *= factor;
    }
    if let Some(b) = &mut out.blinders {
        b.resistive_reach = scale(b.resistive_reach);
    }
    match &mut out.load_encroachment {
        Some(LoadEncroachment::ImpedanceArc { reach, .. }) => *reach = scale(*reach),
        Some(LoadEncroachment::ResistiveReach {
            resistive_reach, ..
        }) => *resistive_reach = scale(*resistive_reach),
        None => {}
    }
    Ok(out)
}
