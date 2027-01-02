//! Tests of the content of the two documents.
use crate::samples::cases;

#[test]
fn the_samples_build() {
    for case in cases() {
        let model = crate::build_report(&case.project, &case.evaluation, &crate::ReportAssets::default()).unwrap();
        assert!(!model.sections.is_empty(), "{}", case.name);
        crate::build_recommendations(&case.project, &case.evaluation).unwrap();
    }
    let _ = crate::samples::plant_with(3);
}
