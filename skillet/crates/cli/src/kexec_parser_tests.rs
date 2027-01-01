use super::{Args, Commands};
use clap::{Command, CommandFactory, Parser};
use skillet_cli_common::kexec::runtime::Commands as KexecCommands;
use skillet_cli_common::{HostArgs, HostCommands};

#[test]
fn generic_and_host_parsers_accept_now_with_and_without_force() {
    for (arguments, force) in [
        (&["skillet", "kexec", "now"][..], false),
        (&["skillet", "kexec", "now", "--force"][..], true),
    ] {
        let generic = Args::try_parse_from(arguments).unwrap();
        assert!(matches!(
            generic.command,
            Commands::Kexec {
                command: KexecCommands::Now { force: actual }
            } if actual == force
        ));

        let host = HostArgs::try_parse_from(arguments).unwrap();
        assert!(matches!(
            host.command,
            HostCommands::Kexec {
                command: KexecCommands::Now { force: actual }
            } if actual == force
        ));
    }
}

#[test]
fn force_is_rejected_for_automatic_kexec_commands() {
    for subcommand in [
        "run",
        "cleanup",
        "check",
        "firmware-reboot",
        "trial-complete",
    ] {
        let generic_arguments = ["skillet", "kexec", subcommand, "--force"];
        assert!(
            Args::try_parse_from(generic_arguments).is_err(),
            "generic parser accepted --force for {subcommand}"
        );

        let host_arguments = ["skillet-joey", "kexec", subcommand, "--force"];
        assert!(
            HostArgs::try_parse_from(host_arguments).is_err(),
            "host parser accepted --force for {subcommand}"
        );
    }
}

#[test]
fn force_help_names_only_the_checks_it_skips() {
    fn force_help(mut command: Command) -> String {
        command
            .find_subcommand_mut("kexec")
            .and_then(|kexec| kexec.find_subcommand_mut("now"))
            .and_then(|now| {
                now.get_arguments()
                    .find(|argument| argument.get_id() == "force")
            })
            .and_then(|force| force.get_help())
            .map(ToString::to_string)
            .expect("`now --force` has help text")
    }

    let expected = "Skip shutdown-inhibitor and backup checks";
    assert_eq!(force_help(Args::command()), expected);
    assert_eq!(force_help(HostArgs::command()), expected);
}
