use super::super::{Args, Commands as RootCommands};
use super::*;
use clap::Parser as _;

#[test]
fn physical_command_requires_explicit_inputs_and_defaults_to_plain_root() {
    assert!(Args::try_parse_from(["skillet", "install", "prepare", "clamps"]).is_err());
    let args = Args::try_parse_from([
        "skillet",
        "install",
        "prepare",
        "clamps",
        "--disk",
        "/dev/disk/by-id/ata-example",
        "--iso",
        "/private/live.iso",
        "--output",
        "/private/bundle",
        "--ssh-public-key",
        "/private/key.pub",
        "--password-hash-file",
        "/private/password.hash",
    ])
    .unwrap();
    let RootCommands::Install {
        command: Commands::Prepare(request),
    } = args.command
    else {
        panic!("wrong command dispatch");
    };
    assert_eq!(request.host, "clamps");
    assert!(matches!(request.root_profile, RootProfileName::Unencrypted));
}

#[test]
fn physical_and_vm_help_remain_available() {
    for args in [
        vec!["skillet", "install", "prepare", "--help"],
        vec!["skillet", "test", "vm", "create", "--help"],
    ] {
        assert_eq!(
            Args::try_parse_from(args).unwrap_err().kind(),
            clap::error::ErrorKind::DisplayHelp
        );
    }
}

#[test]
fn combustion_copy_requires_exactly_one_target() {
    let base = [
        "skillet",
        "install",
        "copy-combustion",
        "--bundle",
        "/bundle",
    ];
    assert!(Args::try_parse_from(base).is_err());
    for (flag, path) in [
        ("--mount", "/mnt/seed"),
        ("--disk", "/dev/sda"),
        ("--disk", "/dev/disk/by-label/SEED"),
    ] {
        assert!(Args::try_parse_from(base.into_iter().chain([flag, path])).is_ok());
    }
    assert!(Args::try_parse_from(base.into_iter().chain([
        "--mount",
        "/mnt/seed",
        "--disk",
        "/dev/sda"
    ]))
    .is_err());
}

#[test]
fn pi_preparation_requires_explicit_access_and_selects_roberto() {
    let args = [
        "skillet",
        "install",
        "prepare-pi",
        "roberto",
        "--disk",
        "/dev/disk/by-id/usb-fixture",
        "--output",
        "/private/roberto.ign",
        "--password-hash-file",
        "/private/bootstrap.hash",
    ];
    assert!(Args::try_parse_from(args).is_err());
    let parsed = Args::try_parse_from(args.into_iter().chain(["--use-fleet-ssh-keys"])).unwrap();
    assert!(matches!(
        parsed.command,
        RootCommands::Install {
            command: Commands::PreparePi {
                host: PiHost::Roberto,
                ..
            }
        }
    ));
}
