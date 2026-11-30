use super::*;

#[test]
fn completion_retries_only_lock_contention() {
    let mut attempts = 0;
    let guard = wait_for_activation(Duration::from_secs(2), || {
        attempts += 1;
        if attempts == 1 {
            Err(io::ErrorKind::WouldBlock.into())
        } else {
            Ok("guard")
        }
    });
    assert_eq!(guard.unwrap(), "guard");
    assert_eq!(attempts, 2);

    let error = wait_for_activation(Duration::from_secs(2), || {
        attempts += 1;
        Err::<(), _>(io::ErrorKind::PermissionDenied.into())
    })
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    assert_eq!(attempts, 3);
}

#[test]
fn completion_stops_waiting_at_the_deadline() {
    let error = wait_for_activation(Duration::ZERO, || {
        Err::<(), _>(io::ErrorKind::WouldBlock.into())
    })
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
}
