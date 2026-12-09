use super::*;

#[test]
fn legacy_thresholds_and_sensor_failure() {
    for (temperature, expected) in [(54_999, 0), (55_000, 10), (60_000, 55), (65_000, 100)] {
        control(Ok(temperature), |percent| {
            assert_eq!(percent, expected);
            Ok(())
        })
        .unwrap();
    }
    let failure = control(Err(io::Error::other("sensor gone")), |percent| {
        assert_eq!(percent, 100);
        Ok(())
    });
    assert!(failure.is_err());
    assert!(control(Ok(55_000), |_| Err(io::Error::other("bus unavailable"))).is_err());
}
