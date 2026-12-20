use super::*;
#[test]
fn outcomes_are_persistent_and_retries_do_not_double_count() {
    let directory = tempfile::tempdir().unwrap();
    let token = "a".repeat(32);
    record(directory.path(), &token, false).unwrap();
    record(directory.path(), &token, false).unwrap();
    record(directory.path(), &token, true).unwrap();
    record(directory.path(), &token, true).unwrap();
    let packets = collect(directory.path()).unwrap();
    assert!(packets.contains(&"skillet.release_update.failure_total:1|g".into()));
    assert!(packets.contains(&"skillet.release_update.success_total:1|g".into()));
    assert!(packets.contains(&"skillet.release_update.recovery_required:0|g".into()));
    fs::write(directory.path().join("outcomes.json"), b"corrupt").unwrap();
    assert!(collect(directory.path()).is_err());
}
#[test]
fn failed_journal_is_an_outstanding_recovery_even_with_a_live_coordinator() {
    let directory = tempfile::tempdir().unwrap();
    let coordinator = Coordinator::current().unwrap();
    fs::write(
        directory.path().join("transaction.json"),
        serde_json::to_vec(
            &serde_json::json!({"schema":1,"phase":"failed", "coordinator":coordinator}),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(collect(directory.path())
        .unwrap()
        .contains(&"skillet.release_update.recovery_required:1|g".into()));
    fs::write(
        directory.path().join("transaction.json"),
        serde_json::to_vec(
            &serde_json::json!({"schema":1,"phase":"applying", "coordinator":Coordinator::current().unwrap()}),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(collect(directory.path())
        .unwrap()
        .contains(&"skillet.release_update.recovery_required:0|g".into()));
}

#[test]
fn exited_coordinator_and_unknown_state_never_report_healthy() {
    let directory = tempfile::tempdir().unwrap();
    let mut coordinator = serde_json::to_value(Coordinator::current().unwrap()).unwrap();
    coordinator["pid"] = serde_json::json!(u32::MAX);
    fs::write(
        directory.path().join("transaction.json"),
        serde_json::to_vec(
            &serde_json::json!({"schema":1,"phase":"applying", "coordinator":coordinator}),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(collect(directory.path())
        .unwrap()
        .contains(&"skillet.release_update.recovery_required:1|g".into()));
    fs::write(directory.path().join("transaction.json"), b"corrupt").unwrap();
    assert!(collect(directory.path()).is_err());
}
