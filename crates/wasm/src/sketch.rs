//! The outline of a distance characteristic as it is entered, for the sketch
//! in the dialog of a distance element.
//!
//! Nothing is calculated here: the shape is built and drawn by the kernel
//! of the engine (`calc::distance::characteristic` and
//! `Characteristic::plot`, architecture 12.1 and 17.5), and this file only
//! hands the result over as JSON. It holds no `wasm-bindgen` item, so that
//! the desktop shell includes the same file and both platforms answer with
//! the same text.

use prc025_engine::calc::distance::{characteristic, CharacteristicPlot, DistanceError, Polyline};
use prc025_engine::model::DistanceSettings;
use prc025_engine::result::{RxPoint, RxRole, RxShape};

/// The outline of the characteristic of `DistanceSettings` (JSON, as stored
/// in `function` of a distance element), in the element's own forward
/// direction and in the unit of its settings: the lengths are not
/// converted (factor 1).
///
/// Answers a JSON object with three lists:
///
/// - `shapes`: the lines of the engine's plot as `RxShape` (roles
///   `characteristic`, `operatingRegion`, `blinder`, `loadEncroachment`,
///   `mtaLine`), empty while the characteristic cannot be built;
/// - `missing`: the field paths (architecture 19.1, relative to the
///   element) of the settings that are not entered;
/// - `invalid`: the field paths of the settings that cannot be used.
///
/// It is a picture of the input only: no limit, no load point and no
/// verdict. Fails when the text is not a `DistanceSettings`.
pub fn distance_outline_json(settings_json: &str) -> Result<String, String> {
    let settings: DistanceSettings =
        serde_json::from_str(settings_json).map_err(|error| error.to_string())?;
    let (shapes, missing, invalid) = match outline(&settings) {
        Ok(shapes) => (shapes, Vec::new(), Vec::new()),
        Err(DistanceError::Settings(problems)) => (
            Vec::new(),
            problems.missing.iter().map(|field| field.path()).collect(),
            problems
                .invalid
                .iter()
                .map(|setting| setting.field.path())
                .collect(),
        ),
        Err(other) => return Err(other.to_string()),
    };
    serde_json::to_string(&serde_json::json!({
        "shapes": shapes,
        "missing": missing,
        "invalid": invalid,
    }))
    .map_err(|error| error.to_string())
}

fn outline(settings: &DistanceSettings) -> Result<Vec<RxShape>, DistanceError> {
    let built = characteristic(settings, 1.0)?;
    let plot = built.plot(built.plot_clip_radius(&[])?)?;
    Ok(shapes(&plot))
}

fn shapes(plot: &CharacteristicPlot) -> Vec<RxShape> {
    let mut shapes = Vec::new();
    let mut add = |name: &str, role: RxRole, lines: &[Polyline]| {
        for (index, line) in lines.iter().enumerate() {
            shapes.push(RxShape {
                id: format!("{name}-{index}"),
                role,
                option: None,
                closed: line.closed,
                open_ended: line.open_ended,
                points: line
                    .points
                    .iter()
                    .map(|point| RxPoint {
                        r: point.r,
                        x: point.x,
                    })
                    .collect(),
            });
        }
    };
    add("characteristic", RxRole::Characteristic, &plot.characteristic);
    add(
        "operatingRegion",
        RxRole::OperatingRegion,
        &plot.operating_region,
    );
    add("blinder", RxRole::Blinder, &plot.blinders);
    add(
        "loadEncroachment",
        RxRole::LoadEncroachment,
        &plot.load_encroachment,
    );
    add("mtaLine", RxRole::MtaLine, plot.mta_line.as_slice());
    shapes
}
