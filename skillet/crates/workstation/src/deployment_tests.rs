use super::*;
use std::{
    cell::Cell, os::unix::process::ExitStatusExt as _, path::Path, process::Output, sync::Mutex,
};

static APPLY_LOCK_TEST_MUTEX: Mutex<()> = Mutex::new(());
struct Guest {
    identity: &'static str,
    calls: Cell<usize>,
    code: i32,
}
impl GuestTransport for Guest {
    fn execute(&self, command: &GuestCommand<'_>, _: Option<&[u8]>) -> skillet_vm::Result<Output> {
        assert_eq!(command.program, "cat");
        assert_eq!(command.arguments, ["/etc/skillet/host"]);
        self.calls.set(self.calls.get() + 1);
        Ok(Output {
            status: std::process::ExitStatus::from_raw(self.code << 8),
            stdout: self.identity.as_bytes().to_vec(),
            stderr: b"Permission denied (publickey).\n".to_vec(),
        })
    }
    fn upload(&self, _: &Path, _: &str) -> skillet_vm::Result<()> {
        panic!("identity mismatch must not upload")
    }
}
#[test]
fn mismatch_prevents_credential_delivery() {
    let guest = Guest {
        identity: "joey\n",
        calls: Cell::new(0),
        code: 0,
    };
    assert!(verify_host("clamps", &guest)
        .unwrap_err()
        .to_string()
        .contains("identity differs"));
    assert_eq!(guest.calls.get(), 1);
}
#[test]
fn unknown_profile_prevents_guest_contact() {
    let guest = Guest {
        identity: "clamps\n",
        calls: Cell::new(0),
        code: 0,
    };
    assert!(verify_host("unknown", &guest).is_err());
    assert_eq!(guest.calls.get(), 0);
}

#[test]
fn version_inspection_rejects_unknown_profile_without_contact() {
    let guest = Guest {
        identity: "clamps\n",
        calls: Cell::new(0),
        code: 0,
    };
    assert!(installed_versions("../unknown", &guest).is_err());
    assert_eq!(guest.calls.get(), 0);
}

#[test]
fn ssh_failure_is_not_a_host_identity_mismatch() {
    let guest = Guest {
        identity: "",
        calls: Cell::new(0),
        code: 255,
    };
    let error = verify_host("clamps", &guest).unwrap_err();
    assert!(matches!(error, DeploymentError::Connection { .. }));
    let message = error.to_string();
    assert!(message.contains("publickey"));
    assert!(message.contains("ssh-add"));
    assert!(!message.contains("identity differs"));
    assert!(!message.contains("VM state"));
    let guest = Guest {
        identity: "",
        calls: Cell::new(0),
        code: 1,
    };
    assert!(matches!(
        verify_host("clamps", &guest),
        Err(DeploymentError::IdentityRead { .. })
    ));
}

#[test]
fn agent_setup_hints_cover_missing_empty_and_advertised_sockets_without_mutating_environment() {
    use std::ffi::OsStr;
    for socket in [None, Some(OsStr::new(""))] {
        let hint = ssh_agent_hint(socket);
        assert!(hint.contains("SSH_AUTH_SOCK is unset or empty"));
        assert!(hint.contains("ssh-agent -s"));
        assert!(hint.contains("ssh-add /path/to/your/key"));
        assert!(hint.contains("same shell"));
    }
    let hint = ssh_agent_hint(Some(OsStr::new("/tmp/example-agent.sock")));
    assert!(hint.contains("SSH_AUTH_SOCK is set"));
    assert!(hint.contains("ssh-add -l"));
    assert!(!hint.contains("eval"));
    assert!(!hint.contains("example-agent.sock"));
}

type ActivationCall = (Vec<String>, Option<Vec<u8>>);
#[derive(Default)]
struct ActivationGuest {
    calls: std::cell::RefCell<Vec<ActivationCall>>,
    effective: std::cell::RefCell<String>,
    fail_start: bool,
}
impl GuestTransport for ActivationGuest {
    fn execute(
        &self,
        command: &GuestCommand<'_>,
        input: Option<&[u8]>,
    ) -> skillet_vm::Result<Output> {
        self.calls.borrow_mut().push((
            std::iter::once(command.program.to_string())
                .chain(command.arguments.iter().map(|arg| (*arg).to_string()))
                .collect(),
            input.map(<[u8]>::to_vec),
        ));
        let mut stdout = if command.program == "systemctl" {
            b"LoadState=loaded\nConditionResult=yes\nResult=success\nExecMainStatus=0\nExecMainStartTimestampMonotonic=1\n".to_vec()
        } else if command.arguments.contains(&"--show-cursor") {
            b"-- cursor: fixture\n".to_vec()
        } else {
            Vec::new()
        };
        if matches!(command.arguments, ["-n", "tee", _]) {
            if let Some(input) = input {
                let text = std::str::from_utf8(input).unwrap();
                *self.effective.borrow_mut() = text
                    .lines()
                    .filter_map(|line| line.strip_prefix("ExecStart="))
                    .filter(|line| !line.is_empty())
                    .collect::<String>();
            }
        } else if matches!(
            command.arguments,
            [
                "-n",
                "systemctl",
                "show",
                "--property=ExecStart",
                "--value",
                _
            ]
        ) {
            stdout = self.effective.borrow().as_bytes().to_vec();
        }
        if matches!(
            command.arguments,
            [
                "-n",
                "/bin/sh",
                "-c",
                _,
                "skillet-path-test",
                "-f",
                SELECTION
            ]
        ) {
            stdout = b"no".to_vec();
        }
        let failed =
            self.fail_start && matches!(command.arguments, ["-n", "systemctl", "start", _]);
        Ok(Output {
            status: std::process::ExitStatus::from_raw(i32::from(failed) << 8),
            stdout,
            stderr: Vec::new(),
        })
    }
    fn upload(&self, _: &Path, _: &str) -> skillet_vm::Result<()> {
        Ok(())
    }
}

fn runner() -> TemporaryRunner {
    let token = "0123456789abcdef0123456789abcdef".to_string();
    TemporaryRunner {
        host: "donbot".into(),
        path: format!("/var/usrlocal/bin/.skillet-remote-apply-{token}"),
        upload: "/var/usrlocal/bin/fixture-upload".into(),
        token,
        generic_version: "fixture".into(),
        promotion: None,
    }
}

#[test]
fn current_runner_activation_overrides_only_declared_units_and_cleans_up_failures() {
    for fail_start in [false, true] {
        let guest = ActivationGuest {
            fail_start,
            ..ActivationGuest::default()
        };
        let runner = runner();
        let current = crate::apply_runner_transport::ApplyRunnerTransport::new(&guest, &runner);
        let result = current.execute(
            &GuestCommand {
                program: "/usr/bin/sudo",
                arguments: &["-n", "systemctl", "start", "skillet-caddy-apply.service"],
            },
            None,
        );
        assert_eq!(result.is_err(), fail_start);
        assert!(guest.effective.borrow().contains(&format!(
            "{} apply --host-file /etc/skillet/host --phase caddy",
            runner.path()
        )));
        let calls = guest.calls.borrow();
        assert!(calls.iter().any(|(call, _)| call
            .iter()
            .any(|arg| arg.starts_with("/run/systemd/system/skillet-caddy-apply.service.d/zzzz-"))
            && call.contains(&"rm".into())));
        assert!(!calls.iter().any(|(call, _)| call
            .iter()
            .any(|arg| arg.starts_with("/etc/systemd/system/"))));
    }
}

#[test]
fn current_runner_preserves_payload_stdin_and_does_not_wrap_application_services() {
    let guest = ActivationGuest::default();
    let runner = runner();
    let current = crate::apply_runner_transport::ApplyRunnerTransport::new(&guest, &runner);
    let command = GuestCommand {
        program: "/usr/bin/sudo",
        arguments: &["-n", "tee", "/run/fixture-secret"],
    };
    current
        .execute(&command, Some(b"protected-payload"))
        .unwrap();
    assert_eq!(guest.calls.borrow().len(), 1);
    assert_eq!(
        guest.calls.borrow()[0].1.as_deref(),
        Some(b"protected-payload".as_slice())
    );
    current
        .execute(
            &GuestCommand {
                program: "sudo",
                arguments: &["-n", "systemctl", "start", "jellyfin.service"],
            },
            None,
        )
        .unwrap();
    assert_eq!(guest.calls.borrow().len(), 2);
    let count = guest.calls.borrow().len();
    assert!(current
        .execute(
            &GuestCommand {
                program: "sudo",
                arguments: &["-n", "systemctl", "start", "skillet-full-apply.service"]
            },
            Some(b"unexpected")
        )
        .is_err());
    assert_eq!(guest.calls.borrow().len(), count);
}

#[test]
fn current_runner_stages_implicit_consumers_without_changing_payload_bytes() {
    let guest = ActivationGuest::default();
    let runner = runner();
    let current = crate::apply_runner_transport::ApplyRunnerTransport::new(&guest, &runner);
    current
        .execute(
            &GuestCommand {
                program: "/usr/bin/sudo",
                arguments: &[
                    "-n",
                    "/usr/bin/skillet-donbot",
                    "credential",
                    "install",
                    "tailscale_auth_key",
                    "skillet-full-apply.service",
                ],
            },
            Some(b"private-bytes"),
        )
        .unwrap();
    let calls = guest.calls.borrow();
    assert_eq!(calls[0].1.as_deref(), Some(b"private-bytes".as_slice()));
    assert_eq!(calls[0].0.last().unwrap(), "--no-start");
    assert!(guest.effective.borrow().contains("--phase full"));
    assert!(calls.iter().any(|(call, _)| call.contains(&"start".into())));
}

#[test]
fn personal_syncthing_temporary_command_keeps_its_instance_selector() {
    let args =
        crate::host_apply::temporary_arguments("skillet-syncthing-personal-initialize.service")
            .unwrap();
    assert!(args
        .windows(2)
        .any(|pair| pair == ["--instance", "personal"]));
}

#[test]
fn current_runner_wraps_native_dependencies_and_cleans_up() {
    for (consumer, dependency) in [
        (
            "skillet-gokapi-apply.service",
            "skillet-gokapi-initialize.service",
        ),
        (
            "skillet-partiu-apply.service",
            "skillet-partiu-proxy.service",
        ),
        ("skillet-caddy-apply.service", "skillet-tailnet-ui.service"),
    ] {
        for fail_start in [false, true] {
            let guest = ActivationGuest {
                fail_start,
                ..ActivationGuest::default()
            };
            let runner = runner();
            let result = activate_with_runner(
                &guest,
                consumer,
                runner.path(),
                runner.token(),
                crate::host_apply::temporary_arguments(consumer).unwrap(),
                "joey",
            );
            assert_eq!(result.is_err(), fail_start);
            let calls = guest.calls.borrow();
            for unit in ["skillet-apply.service", dependency, consumer] {
                let path = format!(
                    "/run/systemd/system/{unit}.d/zzzz-skillet-remote-apply-{}.conf",
                    runner.token()
                );
                assert!(calls
                    .iter()
                    .any(|(args, input)| args[1..] == ["-n", "tee", &path] && input.is_some()));
                assert!(calls
                    .iter()
                    .any(|(args, _)| args[1..] == ["-n", "rm", "-f", &path]));
            }
            let initializer = calls
                .iter()
                .position(|(args, _)| args.iter().any(|v| v.contains(&format!("{dependency}.d/"))))
                .unwrap();
            let start = calls
                .iter()
                .position(|(args, _)| args[1..] == ["-n", "systemctl", "start", consumer])
                .unwrap();
            assert!(initializer < start);
        }
    }
}

#[test]
fn full_apply_wraps_only_profile_selected_syncthing_initializers() {
    for host in ["clamps", "joey", "donbot"] {
        for fail_start in [false, true] {
            let guest = ActivationGuest {
                fail_start,
                ..ActivationGuest::default()
            };
            let runner = runner();
            let result = activate_with_runner(
                &guest,
                "skillet-full-apply.service",
                runner.path(),
                runner.token(),
                crate::host_apply::temporary_arguments("skillet-full-apply.service").unwrap(),
                host,
            );
            assert_eq!(result.is_err(), fail_start);
            let profile = skillet_hosts::profile_for_name(host).unwrap();
            let expected = crate::host_apply::syncthing_initializers(&profile);
            let calls = guest.calls.borrow();
            let start = calls
                .iter()
                .position(|(args, _)| {
                    args[1..] == ["-n", "systemctl", "start", "skillet-full-apply.service"]
                })
                .unwrap();
            for unit in [
                "skillet-syncthing-initialize.service",
                "skillet-syncthing-personal-initialize.service",
                "skillet-syncthing-magiusstaff-initialize.service",
            ] {
                let path = format!(
                    "/run/systemd/system/{unit}.d/zzzz-skillet-remote-apply-{}.conf",
                    runner.token()
                );
                let setup = calls
                    .iter()
                    .position(|(args, _)| args[1..] == ["-n", "tee", path.as_str()]);
                let cleanup = calls
                    .iter()
                    .position(|(args, _)| args[1..] == ["-n", "rm", "-f", path.as_str()]);
                if expected.contains(&unit) {
                    assert!(setup.unwrap() < start);
                    assert!(cleanup.unwrap() > start);
                } else {
                    assert!(
                        setup.is_none(),
                        "unexpected initializer override for {host}: {unit}"
                    );
                }
            }
        }
    }
}

struct LockGuest {
    owner: Option<LockOwner>,
    locked: Cell<bool>,
    processes: String,
    guest_identity: Option<LockOwner>,
}

impl GuestTransport for LockGuest {
    fn execute(&self, command: &GuestCommand<'_>, _: Option<&[u8]>) -> skillet_vm::Result<Output> {
        let mut stdout = Vec::new();
        let code = match command.arguments {
            ["-n", "/bin/sh", "-c", _, "skillet-path-test", "-e" | "-L", skillet_cli_common::update_guard::JOURNAL] =>
            {
                stdout = b"no".to_vec();
                0
            }
            ["-n", "mkdir", "-m", "0700", APPLY_LOCK] => i32::from(self.locked.replace(true)),
            ["-n", "/bin/sh", "-c", _, "skillet-path-test", "-d", APPLY_LOCK] => {
                stdout = if self.locked.get() {
                    b"yes".to_vec()
                } else {
                    b"no".to_vec()
                };
                0
            }
            ["-n", "cat", OWNER] => {
                stdout = self
                    .owner
                    .as_ref()
                    .map_or_else(Vec::new, |owner| serde_json::to_vec(owner).unwrap());
                i32::from(self.owner.is_none())
            }
            ["-n", "ps", "-ewwo", "pid=,args="] => {
                stdout = self.processes.as_bytes().to_vec();
                0
            }
            ["-n", "cat", "/proc/sys/kernel/random/boot_id"] => {
                stdout = self
                    .guest_identity
                    .as_ref()
                    .map_or_else(Vec::new, |identity| identity.boot_id.as_bytes().to_vec());
                0
            }
            ["-n", "stat", "-Lc", "%i", path] if path.ends_with("/ns/pid") => {
                stdout = self
                    .guest_identity
                    .as_ref()
                    .map_or_else(Vec::new, |identity| {
                        identity.pid_namespace.to_string().into_bytes()
                    });
                0
            }
            ["-n", "stat", "-Lc", "%i", path] if path.ends_with("/ns/net") => {
                stdout = self
                    .guest_identity
                    .as_ref()
                    .map_or_else(Vec::new, |identity| {
                        identity.network_namespace.to_string().into_bytes()
                    });
                0
            }
            ["-n", "cat", path] if path.starts_with("/proc/") && path.ends_with("/stat") => {
                if let Some(identity) = &self.guest_identity {
                    let mut fields = vec!["S".to_owned()];
                    fields.extend(std::iter::repeat_n("0".to_owned(), 18));
                    fields.push(identity.start_time.to_string());
                    stdout = format!("{} (skillet apply) {}", identity.pid, fields.join(" "))
                        .into_bytes();
                }
                0
            }
            ["-n", "systemctl", "list-jobs", "--no-legend", "--no-pager"]
            | ["-n", "find", ..]
            | ["-n", "tee", OWNER]
            | ["-n", "rm", "-f", "--", RUNNER_MOTD, PENDING_MOTD, OWNER] => 0,
            ["-n", "rmdir", APPLY_LOCK] => i32::from(!self.locked.replace(false)),
            _ => panic!("unexpected guest command: {:?}", command.arguments),
        };
        Ok(Output {
            status: std::process::ExitStatus::from_raw(code << 8),
            stdout,
            stderr: Vec::new(),
        })
    }

    fn upload(&self, _: &Path, _: &str) -> skillet_vm::Result<()> {
        panic!("lock acquisition cannot upload a runner")
    }
}

#[test]
fn force_requires_an_exited_owner_and_an_idle_guest() {
    let _serial = APPLY_LOCK_TEST_MUTEX
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let guest = LockGuest {
        owner: Some(LockOwner::current().unwrap()),
        locked: Cell::new(true),
        processes: String::new(),
        guest_identity: None,
    };
    assert!(acquire_apply_lock(&guest, true)
        .unwrap_err()
        .to_string()
        .contains("is running"));
    let legacy = LockGuest {
        owner: None,
        ..guest
    };
    assert!(acquire_apply_lock(&legacy, true)
        .unwrap_err()
        .to_string()
        .contains("cannot be verified"));
    let mut exited = LockOwner::current().unwrap();
    exited.start_time += 1;
    let busy = LockGuest {
        owner: Some(exited.clone()),
        locked: Cell::new(true),
        processes: format!("{} /usr/bin/skillet apply --phase base\n", exited.pid),
        guest_identity: None,
    };
    assert!(acquire_apply_lock(&busy, true)
        .unwrap_err()
        .to_string()
        .contains("still running"));
    let idle = LockGuest {
        processes: String::new(),
        ..busy
    };
    assert!(acquire_apply_lock(&idle, false)
        .unwrap_err()
        .to_string()
        .contains("rerun the same command with --force"));
    acquire_apply_lock(&idle, true).unwrap();
    assert!(idle.locked.get());
    finish_image_apply(&idle).unwrap();
    assert!(!idle.locked.get());
}

#[test]
fn stale_lock_recovery_allows_read_only_tailnet_ui_broker_and_still_blocks_writers() {
    let _serial = APPLY_LOCK_TEST_MUTEX
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut exited = LockOwner::current().unwrap();
    exited.start_time += 1;
    let broker = LockGuest {
        owner: Some(exited.clone()),
        locked: Cell::new(true),
        processes: "123 /var/usrlocal/bin/.skillet-remote-apply-0123456789abcdef0123456789abcdef tailnet-ui serve\n".into(),
        guest_identity: None,
    };
    acquire_apply_lock(&broker, true).unwrap();
    assert!(broker.locked.get());
    finish_image_apply(&broker).unwrap();

    let mut exited = LockOwner::current().unwrap();
    exited.start_time += 1;
    let writer = LockGuest {
        owner: Some(exited.clone()),
        locked: Cell::new(true),
        processes: format!(
            "{} /var/usrlocal/bin/.skillet-remote-apply-0123456789abcdef0123456789abcdef tailnet-ui serve\n{} /usr/bin/skillet credential install app-key app.service\n",
            exited.pid,
            exited.pid + 1
        ),
        guest_identity: None,
    };
    assert!(acquire_apply_lock(&writer, true)
        .unwrap_err()
        .to_string()
        .contains("still running"));
    assert!(writer.locked.get());
}

#[test]
fn stale_lock_recovery_excludes_only_the_verified_same_host_invoker() {
    let _serial = APPLY_LOCK_TEST_MUTEX
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let current = LockOwner::current().unwrap();
    let mut exited = current.clone();
    exited.start_time += 1;
    let process = format!("{} /usr/bin/skillet apply --phase base\n", current.pid);
    let same_host = LockGuest {
        owner: Some(exited.clone()),
        locked: Cell::new(true),
        processes: process.clone(),
        guest_identity: Some(current.clone()),
    };
    acquire_apply_lock(&same_host, true).unwrap();
    finish_image_apply(&same_host).unwrap();

    let mut different_boot = current.clone();
    different_boot.boot_id.push_str("-other");
    let mut different_pid_namespace = current.clone();
    different_pid_namespace.pid_namespace += 1;
    let mut different_network_namespace = current.clone();
    different_network_namespace.network_namespace += 1;
    let mut different_start_time = current.clone();
    different_start_time.start_time += 1;
    for guest_identity in [
        different_boot,
        different_pid_namespace,
        different_network_namespace,
        different_start_time,
    ] {
        let guest = LockGuest {
            owner: Some(exited.clone()),
            locked: Cell::new(true),
            processes: process.clone(),
            guest_identity: Some(guest_identity),
        };
        assert!(acquire_apply_lock(&guest, true)
            .unwrap_err()
            .to_string()
            .contains("still running"));
    }

    let missing_identity = LockGuest {
        owner: Some(exited.clone()),
        locked: Cell::new(true),
        processes: process.clone(),
        guest_identity: None,
    };
    assert!(acquire_apply_lock(&missing_identity, true)
        .unwrap_err()
        .to_string()
        .contains("still running"));

    let malformed_process = LockGuest {
        owner: Some(exited.clone()),
        locked: Cell::new(true),
        processes: "malformed process row".into(),
        guest_identity: None,
    };
    assert!(acquire_apply_lock(&malformed_process, true)
        .unwrap_err()
        .to_string()
        .contains("invalid guest process listing"));

    let concurrent_writer = LockGuest {
        owner: Some(exited),
        locked: Cell::new(true),
        processes: format!(
            "{}\n{} /usr/bin/skillet credential install key app.service\n",
            process.trim_end(),
            current.pid + 1
        ),
        guest_identity: Some(current),
    };
    assert!(acquire_apply_lock(&concurrent_writer, true)
        .unwrap_err()
        .to_string()
        .contains("still running"));
}

#[test]
fn orphan_recognition_accepts_only_skillet_runtime_override_paths() {
    let token = "0123456789abcdef0123456789abcdef";
    let path = format!(
        "/run/systemd/system/skillet-apply.service.d/zzzz-skillet-remote-apply-{token}.conf"
    );
    assert_eq!(override_unit(&path), Some("skillet-apply.service"));
    assert!(override_unit(&path.replace("skillet-apply.service", "sshd.service")).is_none());
    assert!(override_unit(&path.replace("/run/", "/etc/")).is_none());
}

#[test]
fn stale_lock_probe_ignores_only_the_known_read_only_tailnet_ui_server() {
    let token = "0123456789abcdef0123456789abcdef";
    assert!(!guest_process_is_writer(&format!(
        "/var/usrlocal/bin/.skillet-remote-apply-{token} tailnet-ui serve"
    )));
    assert!(guest_process_is_writer(&format!(
        "/var/usrlocal/bin/.skillet-remote-apply-{token} apply --phase base"
    )));
    assert!(guest_process_is_writer(&format!(
        "/var/usrlocal/bin/.skillet-remote-apply-{token} credential-batch caddy.service"
    )));
    assert!(guest_process_is_writer(
        "/var/usrlocal/bin/.skillet-remote-apply-invalid tailnet-ui serve"
    ));
    assert!(guest_process_is_writer(&format!(
        "/var/usrlocal/bin/.skillet-remote-apply-{token} tailnet-ui reconcile"
    )));
    assert!(guest_process_is_writer(
        "/usr/bin/skillet apply --phase base"
    ));
    assert!(guest_process_is_writer(
        "/usr/bin/skillet-donbot credential-batch caddy.service"
    ));
    assert!(guest_process_is_writer(
        "/usr/bin/skillet credential install app-key app.service"
    ));
    assert!(guest_process_is_writer(
        "/usr/bin/skillet credential install-batch app.service"
    ));
    assert!(guest_process_is_writer("/usr/bin/skillet btrbk apply"));
    assert!(guest_process_is_writer(
        "/usr/bin/skillet credential state app-key"
    ));
    assert!(!guest_process_is_writer(
        "/usr/bin/grep skillet apply /proc/1/cmdline"
    ));
    assert!(!guest_process_is_writer("/usr/bin/skillet --version"));
}

#[test]
fn promotion_publishes_one_selector_for_both_binaries_and_detaches_cleanup() {
    let guest = ActivationGuest::default();
    let mut runner = runner();
    let revision = "1234567890abcdef1234567890abcdef12345678";
    runner.promotion = Some(Promotion {
        revision: revision.into(),
        generation: runner.token.clone(),
    });
    assert!(select_promotion(&mut runner, &guest).unwrap());
    assert!(runner.promotion.is_none());
    let calls = guest.calls.borrow();
    let publication = calls
        .iter()
        .position(|(command, _)| {
            command.iter().any(|arg| arg == "mv")
                && command.last().is_some_and(|arg| arg == SELECTION)
        })
        .unwrap();
    let selection = format!("{revision} {} donbot\n", runner.token);
    assert!(calls[..publication]
        .iter()
        .any(|(_, input)| input.as_deref() == Some(selection.as_bytes())));
    let pending = format!("{STATE_DIR}/pending-{}", runner.token);
    assert!(calls[..publication].iter().any(|(command, _)| {
        command
            .windows(3)
            .any(|args| args == ["restorecon", "-F", pending.as_str()])
    }));
    assert!(!calls[..publication]
        .iter()
        .any(|(command, _)| command.iter().any(|arg| arg == "mv")));
}

#[test]
fn temporary_only_runner_never_publishes_a_selector() {
    let guest = ActivationGuest::default();
    assert!(!select_promotion(&mut runner(), &guest).unwrap());
    assert!(guest.calls.borrow().is_empty());
}

#[test]
fn version_inspection_uses_the_privileged_image_entry_points() {
    struct PrivilegedGuest(Cell<usize>);
    impl GuestTransport for PrivilegedGuest {
        fn execute(
            &self,
            command: &GuestCommand<'_>,
            input: Option<&[u8]>,
        ) -> skillet_vm::Result<Output> {
            let path = ["/usr/bin/skillet", "/usr/bin/skillet-roberto"][self.0.get()];
            assert_eq!(command.program, "/usr/bin/sudo");
            assert_eq!(command.arguments, ["-n", path, "--version"]);
            assert!(input.is_none());
            self.0.set(self.0.get() + 1);
            Ok(Output {
                status: std::process::ExitStatus::from_raw(0),
                stdout: b"skillet 0.4.1\n".to_vec(),
                stderr: vec![],
            })
        }

        fn upload(&self, _: &Path, _: &str) -> skillet_vm::Result<()> {
            panic!("version inspection must not upload")
        }
    }

    let guest = PrivilegedGuest(Cell::new(0));
    let report = installed_versions("roberto", &guest).unwrap();
    assert_eq!(report.generic_version, "skillet 0.4.1");
    assert_eq!(report.host_version, "skillet 0.4.1");
    assert_eq!(guest.0.get(), 2);
}
