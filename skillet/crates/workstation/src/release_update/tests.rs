use super::*;
#[test]
fn channel_rejects_prereleases_downgrades_and_minor_changes() {
    let installed = Version::parse("0.6.1").unwrap();
    assert!(installed.permits(Version::parse("0.6.2").unwrap()));
    for version in ["0.6.1", "0.6.0", "0.7.0", "1.6.2"] {
        assert!(!installed.permits(Version::parse(version).unwrap()));
    }
    for invalid in [
        "0.6.2-rc.1",
        "0.6.2+git.abc",
        "00.6.2",
        "0.6",
        "../0.6.2",
        "0.6.18446744073709551616",
    ] {
        assert!(Version::parse(invalid).is_err());
    }
}
