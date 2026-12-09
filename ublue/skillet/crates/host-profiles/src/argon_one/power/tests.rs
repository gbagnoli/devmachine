use super::*;

fn edge(kind: EdgeKind, ns: u64, seqno: u32) -> EdgeEvent {
    EdgeEvent {
        kind,
        timestamp_ns: ns,
        offset: 4,
        seqno,
        line_seqno: seqno,
    }
}

#[test]
fn only_complete_documented_gpio_pulses_request_power_actions() {
    for (width, expected) in [
        (19, None),
        (20, Some(Action::Reboot)),
        (30, Some(Action::Reboot)),
        (31, None),
        (39, None),
        (40, Some(Action::Poweroff)),
        (50, Some(Action::Poweroff)),
        (51, None),
        (5000, None),
    ] {
        let mut state = None;
        assert_eq!(pulse(&mut state, edge(EdgeKind::Rising, 10, 5)), None);
        assert_eq!(
            pulse(
                &mut state,
                edge(EdgeKind::Falling, 10 + width * 1_000_000, 6)
            ),
            expected
        );
    }
    let mut state = None;
    assert_eq!(
        pulse(&mut state, edge(EdgeKind::Falling, 20_000_000, 7)),
        None
    );
    assert_eq!(pulse(&mut state, edge(EdgeKind::Rising, 0, 9)), None);
    assert_eq!(
        pulse(&mut state, edge(EdgeKind::Falling, 40_000_000, 11)),
        None
    );
}

#[test]
fn shutdown_actions_are_filtered_before_hardware_access() {
    assert!(shutdown_notification("poweroff").unwrap());
    assert!(shutdown_notification("halt").unwrap());
    assert!(!shutdown_notification("reboot").unwrap());
    assert!(!shutdown_notification("kexec").unwrap());
    assert!(shutdown_notification("unknown").is_err());
}
