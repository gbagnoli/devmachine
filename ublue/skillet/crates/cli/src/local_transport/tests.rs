use super::*;

#[test]
fn local_exec_preserves_large_binary_input_and_closes_stdin() {
    let transport = LocalTransport { host: "fixture" };
    let input = [0, 0x7f, 0xff, b'\n'].repeat(64_000);
    let output = transport
        .execute(
            &GuestCommand {
                program: "/usr/bin/cat",
                arguments: &[],
            },
            Some(&input),
        )
        .unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, input);
    let eof = transport
        .execute(
            &GuestCommand {
                program: "/usr/bin/cat",
                arguments: &[],
            },
            None,
        )
        .unwrap();
    assert!(eof.status.success());
    assert_eq!(eof.stdout, [] as [u8; 0]);
}
