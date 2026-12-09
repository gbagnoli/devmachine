use std::process::Command;

#[test]
fn command_tracing_is_filtered_and_keeps_metric_stdout_clean() {
    for (flag, expect_info, expect_debug) in [
        (None, true, false),
        (Some("--verbose"), true, true),
        (Some("--quiet"), false, false),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_skillet"))
            .env("TZ", "UTC-03")
            .args(flag)
            .args([
                "metrics",
                "nut",
                "--ups",
                "fixture",
                "--server",
                "127.0.0.1:0",
                "--dry-run",
                "--dogstatsd-socket",
                "/run/fixture-private-name",
            ])
            .output()
            .unwrap();
        assert!(!output.status.success());
        let stdout = String::from_utf8(output.stdout).unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert_eq!(
            stdout.trim(),
            "_sc|nut.communication|2|#service:nut,ups:fixture"
        );
        assert!(!stdout.contains("Starting Skillet command"));
        assert_eq!(stderr.contains("Starting Skillet command"), expect_info);
        assert_eq!(stderr.contains("Skillet command finished"), expect_debug);
        assert_eq!(stderr.contains("metrics nut"), expect_info);
        for line in stderr
            .lines()
            .filter(|line| line.contains("Skillet command"))
        {
            assert!(line.split_whitespace().next().unwrap().ends_with("+03:00"));
        }
        assert!(!stderr.contains("fixture-private-name"));
    }
}
