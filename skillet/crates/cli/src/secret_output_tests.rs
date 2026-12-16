use super::*;

#[test]
fn check_output_lists_entry_names_without_values() {
    let report = CheckReport {
        checked: 1,
        present: vec!["skillet/environments/prod/hosts/donbot/airtrail/aerodatabox-api-key".into()],
        missing: Vec::new(),
        optional_absent: vec!["skillet/dreeve/garmin/secondary".into()],
        notices: vec!["Dreeve uses Garmin Username for google-login.".into()],
    };
    let rendered = render(&report, &[], false);
    assert!(rendered.contains("Present entries (names only)"));
    assert!(
        rendered.contains("skillet/environments/prod/hosts/donbot/airtrail/aerodatabox-api-key")
    );
    assert!(rendered.contains("INFO: Optional entry not present: skillet/dreeve/garmin/secondary"));
    assert!(rendered.contains("INFO: Dreeve uses Garmin Username for google-login."));
    assert!(!rendered.contains("provider-key-value"));
}
