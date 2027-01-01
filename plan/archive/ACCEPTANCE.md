## Rust dependency security update — 2026-11-08

- Addressed all nine open Skillet Dependabot alerts (#49–57): removed `users`,
  `serde_yml` and `libyml`; upgraded rustls; removed the vulnerable rand 0.8
  dependency branch. The pip/cryptography alert and Python lockfile are unchanged.
- Patched additional Cargo audit findings in ctutils, pulldown-cmark,
  rustls-webpki, webpki-roots, event-listener and Tokio, and replaced the yanked
  async-executor release. Updated Askama and the supported zbus blocking line.
- Formatting, pedantic workspace Clippy and workspace tests pass. The CI Joey
  Fedora container integration passed both applies; repeat apply issued no
  service start/restart. No physical deployment or live VM acceptance was run.
- Final `cargo audit --json`: zero vulnerabilities; four unsuppressed upstream
  maintenance warnings tracked in [dependency maintenance](../DEPENDENCY-MAINTENANCE.md).

## Remote all-services application — 2026-10-12

- Added workstation `apply --host HOST --target USER@HOST` for all canonically
  declared production services. Related Pi-hole/Tailscale credentials stage
  before full apply; tailnet readiness precedes Caddy DNS; SMTP/DDNS/Datadog
  phases follow selection, with monitoring last. Existing enrollment input is
  reused; explicit Tailscale delivery remains the refresh path.
- Standalone production `secrets deliver` stages by default. `--activate`
  explicitly requests its consumer. Both Caddy inputs stage before activation;
  staging still performs the existing scoped-token/DNS reconciliation.
- Workstation SSH defaults to `~/.ssh/known_hosts` and OpenSSH key/agent
  selection, retaining strict trust and noninteractive authentication. VM
  manifests retain their explicit temporary identity and host-key paths.
- Formatting, strict pedantic workspace Clippy and all 422 workspace/all-target
  tests passed (four existing runtime-dependent tests remain ignored). Fedora
  `test run joey --phase base --image fedora:latest` passed both applies; repeat
  apply issued no service start/restart. Added regressions cover credential
  staging, capability selection, failure/retry ordering, skipped-unit refusal,
  bounded enrollment readiness and SSH defaults without vault/provider access.
- Full production orchestration and a named-VM end-to-end run of the new command
  have not been performed. The Fedora check is a base fixture, not application
  or provider acceptance. Existing physical containers were not mutated by
  validation. Complete production data/identity and one-writer DDNS handover
  prerequisites before the operator runs all-services apply.

## Physical clamps production credential preflight — 2026-10-12

- The operator supplied cold-boot journal evidence of successful base apply and
  findmnt evidence of Btrfs `/data` at `/var/lib/data` on the encrypted root
  mapper. The production host vault audit reports eight checked, zero missing
  and zero unused entries. This audit does not establish provider permissions.
- The operator confirmed both production Pi-hole and Tailscale delivery
  commands succeeded. The supplied `podman ps` snapshot shows Pi-hole,
  Tailscale (healthy), Syncthing, UniFi (starting) and Mikochi running. It shows
  Pi-hole publishing TCP/UDP port 53 on both IP families and Syncthing publishing
  TCP/UDP port 22000; their GUI ports remain container-only.
- The snapshot does not prove UniFi readiness, LAN DNS reachability, restored
  production identities, Caddy/SMTP/DDNS/Datadog acceptance or cutover. Keep the
  existing controller/data authoritative until migration; a restored controller
  must be isolated or the prior one stopped.

## Recovery header attachment refresh — 2026-10-12

- A synthetic KDBX regression reproduced the physical backup command's
  `saved vault did not retain the recovery attachment` error when refreshing
  an existing header. The writer retained a sparse binary ID after replacement;
  encrypted serialization packed the binaries without remapping its reference.
- Removing the named reference before adding its replacement fixes the refresh.
  Twelve vault tests passed, including repeated refresh through reopen,
  unrelated binary preservation, unchanged credentials, rejected incorrect
  readback without publication, and refusal to destroy historical references.
  Same-entry history/alias sharing remains explicitly unsupported for changed
  attachment bytes with this library; identical protected content is a no-op.
- Formatting, strict workspace Clippy, all 405 workspace tests and the Fedora
  joey base repeat-apply check passed. These checks use synthetic vaults and
  credentials; they do not establish physical backup or reboot acceptance.
- The operator verified the new physical slot 2 binding against its LUKS slot
  with exit zero after booting signed uCore and adding a temporary passphrase.
  The operator subsequently confirmed successful physical vault/header backup
  and automatic unlocking on an unmasked reboot after one failed attempt.
  Supplied status confirms the signed uCore digest is booted, bootstrap finished
  successfully/active-exited, and no units are failed. The supplied cold-boot
  journal confirms base apply executed and finished successfully; findmnt
  confirms `/var/lib/data` is Btrfs `/data` on the encrypted root mapper.
  The operator removed obsolete slot 1 and supplied a Clevis listing containing
  only slot 2. The operator subsequently reports successful unattended
  power-off/power-on, completing physical cold-boot unlock acceptance after
  manual recovery. Confirmation of post-removal header refresh remains pending;
  first-rebase ordering and physical update/rollback are not covered by this
  successful boot. The earlier failed attempt is consistent with the old binding.

## Physical installer disk confirmation — 2026-10-12

- Confirmation now accepts the prepared disk's resolved kernel name or its
  complete by-id identifier. The prompt shows the actual short name as its
  example; the response acknowledges the fixed target and cannot select another.
  The helper rechecks the prepared link before invoking the installer by-id.
- Nine isolated confirmation regressions passed, covering NVMe/SATA short
  names, the full identifier, wrong disks/partitions, empty input and unrelated
  paths. The 11 MOK cases, both hardware refusal cases, bootstrap regressions,
  CI ShellCheck and whitespace checks also passed. Physical installation is
  still in progress; these checks do not erase any real disk.

## Physical installer MOK status compatibility — 2026-10-12

- The operator confirmed physical TPM 2.0, enabled Secure Boot and MOK
  enrollment. The live image reported `is already enrolled` with exit status 1;
  the prior installer incorrectly refused that evidence. Installation and
  encrypted first boot are still pending.
- The helper now accepts the exact enrolled-certificate result with status
  0 or 1 under the C locale. Regression checks reject pending enrollment,
  blocked certificates, unknown success, tool errors and a missing certificate.
- All 11 trust-predicate cases and both isolated hardware refusal cases passed,
  together with bootstrap regressions, CI ShellCheck and whitespace checks.
  No workstation disk or firmware was modified. Existing prepared media can
  receive only the corrected helper over SSH, retaining its Ignition checksum,
  disk identity and encryption profile.

## NUT collector delivery-path correction — 2026-10-12

- Corrected the timer to invoke `/var/usrlocal/bin/skillet`, matching both
  shared Ignition injection and verified VM binary delivery. A regression
  compares its executable with the actual Butane include; consumer verification
  now creates its harmless placeholder at that same path.
- Formatting, strict workspace Clippy, all 403 workspace tests, the Fedora joey
  base repeat-apply scenario and the real Fedora NUT/systemd consumer passed.
  Native uCore timer execution remains pending; this is delivery-contract and
  consumer validation, not live timer or cloud ingestion acceptance.

## Native NUT metrics and local DogStatsD — 2026-10-12

- Implemented `skillet metrics nut` in the shared static musl guest binary.
  It performs only `LIST VAR`, with a bounded whole-query deadline and response
  sizes, and emits a fixed gauge inventory plus independent UPS status flags.
  Optional absent readings are omitted; query failure submits only a failed
  `nut.communication` check and exits nonzero. No Python, `upsc`, runtime plugin
  downloads, derived Agent image or additional credential is required.
- Successful Datadog apply configures the same caller-selected NUT module's
  `skillet-nut-metrics.timer`, polling every 30 seconds. The collector is
  conditioned on the USB alias and Agent socket. Its unit orders startup
  without activating optional consumers. Repeat apply and interrupted timer
  activation are covered. Driver-instance unit names are now accepted by the
  Agent's monitored-unit validation.
- The official pinned Agent uses a Unix datagram socket under root:root `0700`
  `/run/skillet-dogstatsd`; tmpfiles recreates the directory at boot. UDP port
  is explicitly disabled. Only this socket directory is a writable additional
  mount; host monitoring mounts retain their existing policy.
- Local validation passed: 403 workspace tests, formatting, strict all-target
  Clippy, whitespace checks and the Fedora joey base scenario, with no service
  start/restart on repeat apply. Routine CI needs no vault/provider access:
  parsing tests, local TCP/Unix datagram transports, real CLI success/failure,
  status transitions and canonical profile composition use isolated fixtures.
- Named VM regression `test smoke clamps --instance files` passed its fixture
  checks before/after reboot and restored signed-boot/base/user-environment
  readiness on `clamps-test-files`. This is fixture/runtime evidence, not UPS
  timer or Datadog cloud acceptance.
- The explicit ignored CLI consumer test passed against official Agent 7.84.1
  with a dummy key and `--network none`. The Agent parsed expected gauges and
  both service checks with zero parse errors; actual metric names/tags were
  visible in DogStatsD statistics. Both UDP listener tables were empty. The
  disposable container was removed after the test.
- Read-only live collection passed against the forwarded UPS on both IPv4 and
  IPv6 loopback. It reported model BR1000ELCD, status `OL`, charge 100%, runtime
  3301 seconds and load 11%. A separate network-isolated Agent parsed its
  15 gauges and two service checks, with zero parse errors and no UDP listener.
  No telemetry was sent to Datadog and no UPS control command was issued.
- The safe Fedora NUT consumer check also passed real systemd verification of
  generated collector service/timer syntax. Verification uses a harmless
  executable placeholder; actual collector execution is covered separately.
  Native uCore timer execution, socket permission/SELinux behavior and recovery
  across reboot, cloud ingestion, and physical power-loss acceptance remain
  **unverified**; local receipt is not evidence of those checks.

## Local NUT UPS protection — 2026-10-12

- The shared image now declares Fedora `nut` and `nut-client`, with NUT services
  and enumeration disabled by default. Skillet's optional native module uses
  `/etc/ups`. Only clamps currently selects it: CyberPower CP1500 AVR,
  `usbhid-ups`, USB `0764:0501`, `MODE=standalone` and loopback-only port 3493.
- The root-only retained monitor password is generated locally; root:nut
  configuration grants only `upsmon primary`. The packaged monitor uses normal
  critical-battery handling and `/run/nut/killpower`. Driver/server/monitor
  conditions and scoped udev activation tolerate an absent UPS in ordinary VMs.
  An existing monitor is not stopped when the USB cable vanishes.
- Local musl-target workspace tests, formatting and strict all-target Clippy
  passed. The Fedora joey base integration applied twice without start/restart
  on repeat. Image recipe YAML and both repository whitespace checks passed.
  Pure regressions cover exact USB IDs, no-device convergence, retained secrets,
  repeat apply, interrupted activation and rejected declaration/secret inputs.
- The routine CI consumer check passed against Fedora NUT 2.8.5 in a disposable
  rootless container. It verified the generated udev rule and systemd drop-ins,
  packaged driver-instance lookup and a non-executing USB driver start plan.
  A dummy UPS then answered `OL` over IPv4 and IPv6 loopback; the packaged
  monitor started and accepted reload. The consumer used a harmless shutdown
  command and no USB passthrough; no real host/UPS shutdown was attempted.
- Full BlueBuild image publication, a boot/rebase check of the rebuilt image,
  real USB permissions/polling, battery shutdown, UPS load cycling and firmware
  power-return startup remain **unverified**. BlueBuild CLI is unavailable
  locally; the current published smoke image does not contain these new packages.
  Consumer unit verification is not signed-uCore boot or hardware acceptance.
  See [the UPS design](../../design/ups.md).

## Mikochi and shared tailnet identity — 2026-10-11

- Shared Syncthing composition selects Mikochi on clamps and joey. It serves
  only the declared user-file directory, using Syncthing's process/host mapping,
  without a native login or published port. Caddy receives the authorization
  socket; the gate alone receives daemon access. Encrypted version 3 UI payloads
  carry the shared allowlist from `skillet/tailscale/ui-users` (Password, commas
  or newlines). The unlocked vault audit passed: seven required, none missing,
  invalid or unused. No private identifiers or credential values are recorded here.
- Local musl-target formatting, strict all-target Clippy and all 385 workspace
  tests passed. The Fedora joey base integration applied twice without service
  activation on repeat apply. Bootstrap and hardware regressions passed.
  New CI checks validate generated identity Caddy configuration using the real
  Caddy image and exercise pinned Mikochi 1.12.0 without a vault/provider API:
  no app authentication, 3-MiB upload/download, spaced filenames, mkdir, rename,
  delete, preserved host ownership and denial of an unmounted host symlink target.
- The first disposable `clamps / files` probe rejected `Internal=true` as unsafe:
  Netavark 1.17.2 skips firewall generation for internal networks, allowing direct
  backend access. Mikochi was stopped and that VM disposed through the owner.
  The final profile uses a dedicated **non-internal**, strictly isolated bridge;
  Caddy forwarding is disabled. Runtime smoke now requires positive IPv4/IPv6
  readiness and negative sibling connections, rejecting broken probe commands.
- Fresh `clamps / files`, native `qemu:///session`, SSH port 2203, captured the
  corrected binaries and passed signed image/bootstrap/base/user readiness.
  A temporary Rust driver held the per-run lock and checked domain ownership
  around every guest command: positive readiness passed over IPv4 and IPv6,
  while both sibling bridge connections timed out. There was one Mikochi backend
  network and no host publication. After the synthetic reboot, independent full
  apply and Caddy apply preserved Mikochi's container ID and start timestamp. Real LocalAPI lookup
  matched this workstation's untagged user to the allowlist; the authorization
  endpoint returned 204. This does not establish two-person browser acceptance.
- A preliminary VM obtained four staging ACME certificates and returned its
  explicit non-tailnet 403 after a diagnostic public-resolver change. Public
  ACME resolvers are now in shared rendering, separately from upstream Podman
  DNS. On the fresh VM, provisioning still failed its HTTPS denial/readiness
  check: Let's Encrypt reported **secondary-validation DNS networking errors**.
  Certificate issuance is retrying; fresh live ACME acceptance remains pending.
- End-to-end user HTTPS/file operations remain pending: this workstation's
  connection to the tailnet VM returned `Host is unreachable`. The operator was
  asked to verify human-user TCP 443 grants to the smoke tag. Do not equate
  direct authorization-socket success or direct-container CI file operations
  with successful HTTPS file operations. Irene, unknown-user live requests,
  live revocation/outage, broader symlink behavior and Headscale remain unverified.
  Gokapi mapping and donbot implementation remain planned.
- Synthetic smoke passed first apply, repeat apply and reboot checks. The full
  `--with-applications` run failed because the fresh UniFi controller did not
  listen on UDP 10001 within 120 seconds; it stopped before the Mikochi roster
  probe. The independent Mikochi checks above passed afterward. Full-profile
  application acceptance remains failed; no UniFi requirement was relaxed.

## Fleet rename — 2026-10-11

Current profiles/artifacts use `joey` (formerly beelzebot) and `donbot`
(formerly bender). Dated commands, VM identities and evidence paths below retain
the values actually used; they are not acceptance of freshly renamed machines.
Retained run manifests, provider ownership and vault entries were not mutated.
New image publication and a fresh joey boot/application check remain pending;
see [the joey migration plan](../JOEY-MIGRATION.md).
Rename validation passed: offline locked workspace/all-target compile check,
strict all-target Clippy, formatting and all 372 workspace tests. Nine bootstrap
regressions (including joey/donbot image selection), both hardware refusal cases,
and changed-script ShellCheck passed. The Fedora CI base integration for joey
applied twice, issued no service start/restart on repeat apply and cleaned its
container (exit 0). Document/include links and the image recipe matrix/base-build
dependency resolve. Fresh named-VM acceptance and image builds were not run for
this rename; previous dated results remain historical evidence.

## Live vault-backed root recovery — 2026-10-10

- Fresh native `clamps / vault-recovery`, SSH port 2202, explicitly selected
  `--root-profile tpm`. Native Ignition created LUKS2/Btrfs; both bootstrap
  rebases unlocked unattended and signed-uCore/base/user readiness passed.
  Creation printed the expected `test vm recovery-key` follow-up.
- The first enrollment attempt failed while creating the vault write lock: the
  synced parent directory was read-only for the operator despite a writable
  database file. An owner-checked guest probe confirmed only the original TPM
  slot remained. After the operator granted a narrow directory ACL, enrollment
  succeeded and the test-scoped vault record was saved with verified state and
  the matching LUKS UUID. No production recovery entry was created.
- Repeated `test vm recovery-key clamps vault-recovery` succeeded without
  changing encrypted vault bytes. Guest inspection confirmed exactly two slots:
  TPM plus independent printable recovery passphrase.
- A temporary Rust acceptance driver used the per-run lock, manifest/backend
  ownership validation and guarded SSH transport. It flushed a Btrfs data marker,
  checked a complete cold stop/start, then normal `test vm ready` passed with
  unattended unlock. The boot ID changed; volume UUID, two slots and data marker
  survived. Direct cryptsetup verification accepted the vault passphrase and
  rejected an invalid passphrase. No transient recovery file remained in `/run`.
- Lifecycle disposal removed the test domain and its owned run artifacts;
  encrypted vault bytes stayed unchanged, preserving the test archive. The
  retained `clamps / smoke` VM remained running on port 2201.
- This establishes the live test-scoped vault enrollment/retry/cold-boot slice.
  It does not establish physical production enrollment, header export or recovery
  after simulated TPM loss; those remain pending. No workstation packages installed.

## Recovery-key vault commands — 2026-10-10

- Implemented `secrets root-recovery-key HOST` for production and lifecycle-owned
  `test vm recovery-key HOST INSTANCE` for separately scoped vault archives.
  TPM VM creation prints the follow-up. Vault unlock uses the existing prompt/cache.
- Unit tests cover interrupted pending enrollment, reuse without rotation,
  refusal of mismatched host/volume, persistence failure before enrollment,
  verify-only failure for previously verified keys, CLI argument separation,
  instance-aware unused-entry auditing, and real encrypted KDBX round trips
  preserving recovery identity/state through atomic saves.
- Local fmt, pedantic Clippy, workspace tests, CI ShellCheck and Fedora base/repeat
  apply passed. A private regular-file LUKS2 fixture accepted and verified the
  128-character printable recovery passphrase; no real host disks were touched.
- Not run: new SSH-to-TPM-VM vault archive acceptance or production enrollment.
  No production vault key was created. Header export and physical recovery remain
  pending. This slice does not simulate TPM loss or replace the earlier disposable
  cold-boot acceptance; the two enrollment commands have separate key lifetimes.

## Native optional TPM root — 2026-10-10

- A fresh `clamps / tpm-native` disposable VM used native `qemu:///session`,
  q35 UEFI Secure Boot with enrolled keys, independent NVRAM and an emulated
  TPM2 with SHA256 PCR bank. No workstation packages or physical disks changed.
- Native Ignition created LUKS2 beneath Btrfs; the FCOS 44.20260829.3.1 boot
  and both unsigned/signed uCore bootstrap reboots unlocked unattended. The
  final signed deployment was 44.20260913.3.2, kernel 7.2.5, following the
  initial FCOS kernel 7.1.10. Secure Boot remained enabled. Clevis reported one
  binding to SHA256 PCR 7. No signing/MOK-policy change was performed.
- `test vm encryption-check clamps tpm-native` passed: a generated independent
  64-byte recovery key opens this volume through the passphrase path; only TPM
  and recovery keyslots remain; Btrfs `/var` and `/var/lib/data` share the same
  filesystem, with `/data` mounted at the latter. Root label matches that UUID.
  The flushed data marker and recovery key worked after an owned cold stop/start
  without an unlock prompt. Private recovery directory is 0700; key and 16-MiB
  header backup are 0600 and belong to the disposable run.
- Formatting, pedantic workspace Clippy, all 347 workspace tests, ShellCheck
  for the adapter/acceptance helper/extracted storage helpers, bootstrap state
  regressions, and Fedora base/repeat-apply container checks passed. Routine CI
  needs no vault or provider API. New tests cover retained defaults, capability
  rejection, firmware/TPM ownership, conflicting formatting, account-only input
  staging, symlink refusal and wrong Secure Boot/PCR policy.
- `test smoke clamps --instance tpm-native` passed the real-systemd fixture:
  repeated apply, native Podman/network behavior, stored test credentials/data
  and another unattended reboot. A fresh `plain-native` VM also passed signed
  bootstrap/base/user readiness; `/var` remained plain `/dev/vda4` Btrfs.
  Both original test runs were disposed through the owner, including the
  encrypted disk, TPM/NVRAM and private recovery artifacts. Recreation used a
  different UUID and fresh firmware/TPM state, created a nonempty 0600 serial
  log, reached SSH, and passed the final label/UUID data-subvolume guard. Its
  serial log confirmed successful data-top preparation and data mount. This
  final lifecycle probe was intentionally stopped before another complete
  image bootstrap and disposed; the retained original smoke VM was untouched.
- Flatpak, physical hardware,
  network-disconnected boot, post-bootstrap rollback, TPM-loss/PCR-negative
  boot tests and production vault-backed recovery remain unverified. This is
  the accepted disk-loss/removal scope, not authenticated whole-machine boot.

## Structured SMTP vault audit — 2026-10-09

- `skillet secrets check --host clamps --environment test` opened the unlocked
  vault and passed: seven required entries, zero missing/invalid, zero unused.
  The shared `skillet/smtp` entry includes required Username/Password and custom
  host/port/tls fields. The audit checks format and required STARTTLS policy;
  it makes no provider calls and prints no field values.
- Shared metadata drives field validation, missing-field instructions and the
  root checklist. SMTP is a shared fleet preparation requirement in prod/test;
  credential-free synthetic agent profiles are excluded. Runtime SMTP delivery
  is still planned. Existing single-value readers retain Password semantics.
- Formatting, pedantic workspace Clippy and all 311 workspace tests passed.
  Added coverage for missing/invalid structured fields, protected custom reads,
  exact-path ambiguity, deduplication and both-environment unused auditing.
  Fedora base/repeat check passed with no service start/restart on the second apply.
- No container behavior changed; no additional VM or Mailjet delivery acceptance
  is claimed. Postfix provisioning and verified-sender setup remain pending.

## UniFi isolated restore completed — 2026-10-09

**Passed: cross-architecture backup restore, operator UI inspection, repeat
module apply, reboot/data persistence and owned disposable cleanup.**

- Operator successfully logged in and confirmed the restored devices and
  configuration look correct. This completes the authenticated inspection
  left pending in the entry below; no password/database reset was needed.
- Restored state and configuration persistence checks are recorded below.
  This remains module-only acceptance; production adoption and Site Manager
  connectivity were intentionally excluded by the persistent isolation fence.
- Stopped `unifi.service` through the ownership-checked transport, then ran
  `skillet test vm destroy clamps unifi-restore`; disposal succeeded.
  Owned `test vm list clamps` shows only the existing smoke instance, and
  the restore run directory is absent. The original and protected independent
  backup copies remain present. Existing smoke VM was not modified.
- No production controller/device changes or outgoing recovery emails occurred.

## UniFi restored-data persistence — 2026-10-09

**UI import and restored-data persistence verified; authenticated UI acceptance
and final disposable cleanup remain pending.**

- Operator uploaded the supplied backup using the setup UI. Aggregate database
  state now contains two sites, one network, four WLANs, three devices and one
  admin, versus one WLAN/zero devices/zero admins before UI import. Source
  inventory equivalence has not been independently verified.
- The actual UniFi module-only driver passed repeat apply before and after an
  owned reboot. Network/WLAN collection hashes matched the post-import baseline
  throughout. No import occurs during ordinary apply.
- After boot startup completed, UniFi was active/running with Result=success,
  NRestarts=0 and local HTTPS HTTP 200. Rootful host networking and image user
  `unifi` remain configured; data-root metadata was 999:999, mode 0750.
- The persistent fence was active after reboot; UniFi Requires/After still
  includes it. Both-family drop policies remained installed, with 48 dropped
  output packets observed. A subsequent public IPv4 HTTPS probe timed out.
  Dedicated LAN/tailnet/IPv6 endpoint probes remain unverified.
- Operator cannot log in with the recorded password; password age is uncertain
  and SMTP is not configured. No password reset, database credential edits or
  cloud enrollment were attempted. Authenticated inspection is still pending.
- Retain the isolated `clamps-test-unifi-restore` VM for login investigation.
  Do not remove its fence. Final controller stop/disposal is deferred until the
  operator completes that inspection; independent private backups are retained.
- This is module-only acceptance, not full-host/device/Site Manager acceptance.
  No production controller or device was modified. Only documentation changed
  in this follow-up; existing code validation is recorded below.

Email delivery follow-up: [server email plan](../CLAMPS-EMAIL.md).

## UniFi restore preparation — 2026-10-09

**Preparation passed; backup restore remains unverified.**

- User supplied an October 1 `.unf` Network backup, 212,880 bytes. Its original
  automatic-backup filename identifies UniFi 10.0.162. The private original is
  retained and ignored by Git; a mode-0600 working copy is outside the checkout
  in a mode-0700 directory. Production SSH rejected this workstation's key;
  current production runtime/version and source inventory counts are unverified.
- A dedicated native `clamps-test-unifi-restore` VM on SSH port 2202 passed
  fresh signed-image, base and user-environment readiness. The retained smoke
  VM's configuration was untouched. No provider credentials were provisioned.
- The real UniFi recipe was applied alone using the `acceptance_apply` test
  driver. Observed package `10.0.162-32076-1`, MongoDB 3.6.8 x86_64, rootful
  host networking and numeric data-root ownership 999:999, mode 0750.
  Local HTTPS returned 200.
- First isolation attempt blocked SSH before any controller or backup import;
  that empty VM was disposed successfully and recreated. The revised nftables
  policy uses standard filter priority, preserves loopback/SSH/DHCP/IPv6
  neighbour discovery, and drops other input/output/forwarding for both IP
  families. Its empty-guest rollback timer was stopped before backup delivery.
- The revised policy passed fresh management access. Direct HTTPS to a public
  IPv4 address timed out, with the output drop counter showing blocked packets.
  An empty-controller reboot preserved SSH and both active fence/controller
  services; the fence remained installed and counted 67 dropped output packets
  when inspected. The controller's unit Requires/After includes the fence.
  This is not an individual live IPv6/LAN/tailnet reachability probe.
- The provided backup was copied privately only after those checks. Installed
  command help lists `restore <file>`; attempting it while live reports
  `Already running`. A stopped-controller restore using the same image/data
  paths in a one-off `network=none` container exits unsuccessfully with a
  missing Spring bean (`com.ubnt.service.system.status.o0OO`). No successful
  import or backup validity is established.
- Normal service restarted behind the fence and HTTPS returned 200. Database
  aggregate observations were two sites, one network, one WLAN, zero devices
  and zero admins. Awaiting setup/UI restore via owned localhost forwarding;
  post-restore configuration, repeat apply, reboot/data survival and final
  VM cleanup remain pending. Site Manager/adoption remain cutover checks.
- Formatting, pedantic Clippy and all 307 workspace tests passed, including
  compilation of the UniFi-only driver. Cargo reported the deployed driver
  artifact at the selected musl release path. Fedora base/repeat validation
  and Butane bootstrap regression checks passed. No workstation packages
  were installed.

Private diagnostics are under `/tmp/skillet-unifi-restore-isolation/`; readiness,
image-pull and fence preparation logs use `/tmp/skillet-unifi-*` paths. Do not
publish their contents or treat a failed restore command as acceptance.

## Owned localhost UI forwarding — 2026-10-08

- `test vm ssh HOST INSTANCE --forward LOCAL:GUEST` retains the existing run
  lock and domain UUID/disk checks. Both listener and destination are IPv4
  loopback; duplicate ports and malformed/nonlocal targets are rejected.
- Native live check used an interactive, read-only session to the retained
  `clamps-test-smoke`, forwarding workstation port 18443 to guest port 22.
  Curl received `SSH-2.0-OpenSSH_10.2`; its two-second timeout was expected
  because no SSH negotiation was sent. On successful shell exit the local
  listener disappeared. Guest configuration was not changed.
- SSH multiplexing is disabled for forwarded sessions so a persistent master
  cannot retain the listener. Bind failure is fatal. Unit tests cover the
  arguments, invalid ports/addresses, duplicate ports and CLI parsing.
- Formatting, pedantic workspace Clippy, all 307 workspace tests and the
  Fedora base/repeat container check passed. Flatpak backend acceptance remains
  parked; this live check used native libvirt.

# Clamps VM acceptance log

## Datadog NPM/USM and lab isolation, 2026-10-08

- Created fresh `clamps-test-datadog`, native `qemu:///session`, SSH 2202, from
  `69e908d`. Signed boot, base/user-environment readiness, Pi-hole/Tailscale/full
  application provisioning and `--with-datadog` succeeded with the cached vault.
  Caddy and DDNS were outside this scoped run. The retained smoke VM was untouched.
- Baseline Agent had `SYS_ADMIN` but no `PERFMON`. A software perf-event syscall
  returned ENOSYS (38); tracer logs reproduced unsupported perf attachment and
  read-only fallback tracing failures. The installed seccomp profile explicitly
  gates the perf-event allow rule on `CAP_PERFMON`.
- Deployed the working-tree fix through owned `test vm update`; original capture
  evidence was preserved. Added `PERFMON` only for caller-selected network
  monitoring. Effective default seccomp and read-only debugfs remained in place;
  no privileged mode or extra host installation. The syscall then returned a
  valid descriptor (4, errno 0). NPM/USM network tracer, event monitor and discovery
  modules started. Kernel: `7.2.5-200.fc44.x86_64`; SELinux enforcing; BIOS VM, so
  Secure Boot was unavailable and remains unverified.
- System-probe connection endpoint returned HTTP 200 and 63 connections. A private
  Syncthing health request returned OK; six tracked connections involving port
  8384 had nonzero byte counters, HTTP classification and HTTP aggregates. These
  are connection records, not a count of distinct requests. USM reported Running.
- Agent reported `env:test` / `region:lab`, successful submissions (56 core
  forwarder transactions at one sample), no Autodiscovery errors, one Syncthing
  HTTP check, three process checks, one Btrfs and one systemd check. Repeat
  Datadog apply preserved every container ID; Agent `NRestarts=0`.
- Named fixture smoke and guarded reboot/readiness recovery passed. After reboot,
  without manual Agent restart, `PERFMON`, default seccomp, USM Running, tracer
  polling, tags and the same application check counts were present; successful
  submissions reached 92 in the sampled boot. A new health request yielded ten
  bridge records with HTTP classification, HTTP aggregates and nonzero byte
  counters. Agent remained active/running with `NRestarts=0`; no ERROR logs in
  the sampled two-minute steady-state window. Startup socket/remote-config
  retries before warmup were transient. Readiness restores original captured
  binaries by design; this reboot used the explicitly deployed fix at boot.
- Provider monitor read-back before/after reboot: both all-host monitors retain
  their test exclusions and return zero test-host groups. Host-tag read-back
  returned HTTP 403 with the monitor-only key; remote tag receipt and PagerDuty
  incident delivery were not independently verified. Appropriate host-read
  access is still needed for the former.
- Formatting, pedantic workspace Clippy, workspace tests and Fedora base repeat
  apply passed. Regression assertions cover the explicit capability and retained
  default seccomp/read-only debugfs; the non-network caller has no added caps.
  Smoke evidence was generated under `/var/lib/skillet-smoke/`; private local
  command logs are under `/tmp/skillet-datadog-*.log`.
- Owned Tailscale identity cleanup and VM disposal passed. The run directory
  was removed and the retained smoke VM remained running.


## Datadog monitor setup, 2026-10-08

- Verified the API/application key pair from KeePassXC using
  `skillet/datadog/api-key` and `skillet/datadog/monitor-setup-key`.
  Key-pair validation and the six-monitor inventory returned HTTP 200.
- The all-host Agent no-data and NTP service-check queries now include
  `.exclude("env:test")`. Both provider validations succeeded before mutations;
  query-only updates returned HTTP 200 and read-back confirmed the exclusion.
- Compared options, messages, names, types, tags and priority before/after;
  notification routing and production no-data policy were preserved. Other
  monitors have explicit production targets and were not changed. Historical
  test-group reevaluation and actual PagerDuty notification behavior were not
  observed in this check.
- Complete original monitor snapshots are in a private local temporary
  directory outside the repository. The setup key was used only in memory on
  the workstation; no credentials or real provider identifiers were committed.
- Updated the secret inventory to the user's chosen setup-key path. No VM
  operations or new Agent submissions were performed. Live region-tag
  ingestion remains pending.

## Datadog test alert isolation, 2026-10-08

- Credential delivery retains `env:prod`/`env:test` and now derives production
  region from the canonical host caller (`ftwo` for Clamps). Every test uses
  `region:lab`; conflicting template region tags are replaced.
- Formatting, pedantic workspace Clippy, workspace tests and the Fedora base
  scenario passed. New offline tests cover production/test tag policy, different
  caller regions, retained unrelated tags, conflicting template regions,
  idempotent rendering, invalid inputs and stdin-only delivery. Fedora repeat
  apply issued no service start/restart.
- At this slice's validation, provider monitor edits were pending. The
  subsequent monitor setup above completed the query exclusions using the
  optional workstation application key; ingestion credentials alone cannot
  administer monitors.
- Live Datadog tag/submission acceptance was deferred to avoid generating
  unwanted notifications before monitor setup. Region-tag ingestion remains
  unverified. No VM
  was created, provisioned or destroyed for this slice.

## Datadog automatic boot discovery, 2026-10-08

- Implemented Agent `After=` ordering from the existing caller-selected
  monitored unit list. No application `Wants=` or `Requires=` was added; missing
  optional credentials do not activate their consumers. Reject Agent self-ordering
  before any mutation. No changes to container privileges or eBPF policy.
- Formatting, pedantic workspace Clippy, all 301 workspace tests and Fedora
  base integration passed on 2026-10-07. Repeat base apply issued no service
  activation. The actual Quadlet compiler retained the ordering. New offline
  regressions cover caller-provided units, ordering versus activation, and
  self-dependency rejection; routine CI needs no vault or external runtime.
- Created fresh `clamps-test-discovery` on port 2202 from the working-tree fix
  based on `869c438`; the retained smoke VM on port 2201 was untouched. The
  source capture includes the fix. Signed boot/readiness and Pi-hole, Tailscale,
  DDNS and Datadog provisioning succeeded. Local debug image hashing was stopped
  before VM definition and the recorded preparation resumed using release CLI.
- Initial status: one Syncthing HTTP check, four process instances, no current
  check/submission errors. Direct owned reboot automatically restored the same
  checks without an Agent restart. Startup timestamps confirmed the five active
  monitored containers started before the Agent. Status was sampled again after
  initial Agent warm-up; an early probe before auth-token creation was inconclusive.
- Repeating the Datadog credential phase preserved every container ID.
  `test smoke clamps --instance discovery` passed all fixture cases across a
  second reboot and readiness recovery, using release binaries. Smoke initially
  refused the Started lifecycle state after direct reboot; explicit `test vm
  ready` completed before retry. `--with-applications` was not used.
- After the second reboot: one HTTP and four process checks, no current check,
  Autodiscovery or submission errors; Agent `NRestarts=0`. No manual Agent
  restart was used during either recovery check. Caddy was not provisioned;
  later application-start/event reconciliation is not established by this test.
- eBPF remains the separate unresolved acceptance gap from 2026-10-07. This
  slice changes boot ordering only; it does not establish probe/kernel/Secure
  Boot compatibility or richer application metrics.
- Owned Cloudflare/Tailscale cleanup and VM disposal completed successfully.
  The run directory was removed; the retained smoke VM remained running.
  Private zones, tokens and status payloads were kept out of tracked files.

## DDNS and Datadog named-VM acceptance, 2026-10-07

- Used separate `clamps-test-monitoring`, instance `monitoring`, SSH port 2202,
  on native `qemu:///session`. The retained `clamps-test-smoke` stayed running
  on port 2201. KVM is available outside the sandbox. Tested working-tree
  changes based on `bbfcae8`; the run's original capture preceded live fixes.
- Shared Datadog API-key/public site change passed the six-required-entry vault
  audit, formatting, pedantic workspace Clippy, all 299 workspace tests, and
  Fedora base integration (two applies, no repeat service activation). The
  actual Quadlet generator accepted the Agent and Autodiscovery fixtures.
- Provisioned Pi-hole, Tailscale, DDNS and Agent using cached vault access and
  the ownership-checked CLI. DDNS published one allowlisted, marked public A
  record and verified publication on repeat provisioning and after reboot.
  Disposable reprovisioning replaces its bounded token by design; it does not
  establish token reuse. Ordinary repeat apply preserved all container IDs.
- Live acceptance found and fixed three defects: socket-as-directory volume
  convergence, HTML escaping of Quadlet label quotes, and replacement of the
  Agent's built-in integration directory. Mounted the socket's parent and
  individual integration directories; machine templates preserve literal text.
- Confirmed Agent 7.84.1, VM hostname, SELinux enforcing, API key validation,
  successful submissions with no submission errors, Btrfs/network/systemd/SSH
  checks, default host/container checks, Syncthing HTTP and four process checks.
  Configured checks had no current errors; Docker had an initial historical
  error but no current error/warning. Agent listeners observed on loopback
  5000/5001; no 8125/8126 listener was observed. Dashboard/graph verification
  and detailed host metric-value comparison were not performed.
- `skillet test smoke clamps --instance monitoring` passed all synthetic
  fixture cases across reboot and readiness. It did not run `--with-applications`.
  Readiness reinstalled original captured binaries/definitions; restored the
  current build with `test vm update`, reconverged phases, then used an owned
  direct reboot for the monitoring recovery check.
- DDNS and Agent units and credential apply phases recovered successfully.
  Host checks and submissions resumed. Application Autodiscovery did not
  recover automatically: HTTP/process instances were absent despite running
  labelled containers. A manual Agent restart restored one HTTP and four
  process checks. Automatic application monitoring recovery remains failed.
- eBPF network tracing remains failed: probe attachment reported “function not
  implemented”, and fallback kprobe registration could not write read-only
  tracing files. Secure Boot state was not verified. Do not claim eBPF parity;
  the active container and successful host network check do not prove it.
- `test vm destroy clamps monitoring` completed Cloudflare owned-record/token
  cleanup, Tailscale cleanup and VM disposal. The run directory was removed;
  native libvirt listed only retained `clamps-test-smoke`. No production
  handover was attempted. Unrelated provider-resource preservation has offline
  ownership coverage; a full live provider inventory comparison was not done.
- Next: fix boot-time Autodiscovery reconciliation and review eBPF kernel,
  seccomp and tracing access; see `../plan/CLAMPS-DATADOG.md`. Private ping,
  richer application metrics and production acceptance remain separate work.

## Datadog offline validation, 2026-10-07

- Approved rootful Agent recipe and delivery implemented; Clamps selects it
  separately from ordinary full apply. No live telemetry was enabled here.
- Formatting, pedantic Clippy, all 291 workspace tests, the Fedora base
  integration scenario (two applies, repeat with no service activation), and
  all eight Butane bootstrap regressions passed on the musl target.
- The installed Quadlet generator accepted the actual Agent recipe emitted by
  the offline `skillet_datadog` `agent` example. Generated ExecStart retains
  host PID/cgroup/network namespaces, optional eBPF capabilities, read-only
  mounts without host relabeling, and native Podman environment-secret
  references. No literal API key or published ports appear in the Quadlet.
- Unit regressions cover input validation, storage prerequisites, independent
  credential phase, environment tags, stdin-only delivery, repeat apply,
  secret rotation, and retry after a failed restart.
- Official pinned image metadata reports Agent 7.84.1. The image's startup
  requires `DD_API_KEY`; native Podman environment-secret injection is used.
- Live named-VM Agent acceptance was unverified at this stage. The absent
  `/dev/kvm` observation was inside the sandbox; a later native workstation
  check confirmed KVM and session libvirt are available. Agent status/version, socket discovery, actual host/Btrfs
  observations, systemd/SSH checks, eBPF under uCore Secure Boot/SELinux,
  listener exposure, reboot recovery, and Datadog ingestion still need tests
  with the shared `skillet/datadog/api-key` and public template site configuration.
  No vault unlock was attempted for this Agent validation.

## Disposable DDNS attempt and cleanup, 2026-10-06

- Built the current Skillet CLI with Rust 1.99 and created a separate
  `clamps-test-ddns` VM on the native session libvirt runtime, leaving the
  retained `clamps-test-smoke` VM untouched. The guest completed signed boot
  and Skillet readiness.
- Ran `skillet test vm provision clamps ddns --with-ddns`. Pi-hole and
  Tailscale provisioning completed, then DDNS preflight stopped because the
  test KeePassXC entry
  `skillet/environments/test/hosts/clamps/cloudflare/ddns-config` is absent.
  The failure occurred before Cloudflare mutation: no DDNS child token,
  ownership journal, or DNS record was created.
- Ran `skillet test vm destroy clamps ddns`. Skillet removed the recorded
  Tailscale identity and disposed the VM and its temporary SSH material. No
  production DNS or other VM was touched.
- Live DDNS record creation, updater convergence, and exact-record cleanup are
  still parked until the test-only DDNS config entry is added to KeePassXC.
  The disposable ownership/create/cleanup paths are covered by workstation
  fake-provider tests; this attempt is not live DDNS ownership acceptance.

## DDNS lifecycle local validation, 2026-10-06

- Passed `cargo fmt --all -- --check`, `git diff --check`, strict workspace
  Clippy, and `cargo test --workspace --all-targets --offline` using Rust 1.99
  and the configured x86_64 musl target. The full suite passed; workstation
  coverage now includes 77 tests.
- Added a Cloudflare API fixture regression proving cleanup refuses an extra,
  unjournaled record carrying the disposable marker before sending any DELETE.
  Disposable provisioning tests cover bounded credentials, exact configured
  names, journal identity, mismatch refusal, cleanup/retry and safe errors.
- Did not run live DDNS container/record acceptance: test configuration was
  missing, so no DDNS guest credential or service was activated. The VM attempt
  and recorded Tailscale cleanup are described above.

## DDNS local implementation checks, 2026-10-06

- Evaluated upstream 2.2.0 (source revision
  `7c6d5b43c1d400f4977f2b25bd44d784bb601ae3`) and its multi-platform image index
  `sha256:5f2471be9efd9f0c95f973645cc87f05d501020ded94d380a2120fbfdf812d3d`.
  Image inspect confirmed `/cloudflare-ddns --repeat`, working directory `/`,
  and default root identity. Ran the exact image as `0:0`, `--network=none`,
  `--dry-run` with a dummy JSON Podman secret at `/config.json`, mode `0400`.
  The binary accepted the config and skipped updates after IP discovery failed,
  as expected without networking. The container and dummy secret were removed.
  This verifies consumer parsing/mount access, not DNS updates or rootful uCore.
- DDNS and canonical profile tests cover caller selection, phase credentials,
  missing storage/input, no published ports, no plaintext config files, repeat
  apply, rotation, and failed-activation retry. Fake provider/transport tests
  cover persistent token reuse, vault conflicts, saving/revocation failure,
  interrupted delivery retry and record takeover/namespace protection. Routine
  CI uses no vault, live Cloudflare, IP-discovery service or hypervisor.
- Workspace musl tests, pedantic Clippy and formatting passed with Rust 1.99.
  Fedora base integration applied twice without repeat service actions and
  removed its container. Bootstrap regression tests passed all eight cases.
- Superseded by the later disposable DDNS attempt recorded above. That attempt
  created and disposed a named uCore VM using the native session libvirt runtime;
  test-only config was missing, so live DDNS records and provider cleanup remain
  unverified. No production activation or old-writer handover was attempted.

## CI lint recovery, 2026-10-06

- [CI run 37440317671](https://github.com/gbagnoli/devmachine/actions/runs/37440317671)
  at `c8f5d7e` failed strict Rust 1.99 Clippy's `assert_is_empty` lint and
  ShellCheck SC2015 on the desktop llama helper's intentional best-effort stop.
  Replaced affected collection assertions with equality assertions that expose
  actual values on failure. The workflow excludes only SC2015 for that helper
  and still runs its other ShellCheck checks; desktop runtime files are unchanged.
- After the user updated local Rust to 1.99, passed the musl-target commands
  `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets --offline -- -D warnings`,
  `cargo test --workspace --all-targets --offline`, and
  `cargo run --bin skillet -- test run beezelbot --phase base --image fedora:latest`.
  Used the existing cross compiler on PATH and existing Cargo build cache.
  The Fedora container applied successfully twice without repeat service actions
  and was removed afterward. The complete workspace suite, including provider
  HTTP fixtures, passed outside the sandbox's localhost-listener restrictions.
- The exact updated workflow ShellCheck command and
  `bash ublue/butane/tests/bootstrap.sh` passed. Remote CI must rerun after push;
  Syncthing live VM acceptance remains parked. No vault/provider/VM contact was
  required by these local checks.

## Migration documentation audit, 2026-10-06

- Reconciled the refactor/migration status against current source and recorded
  acceptance. Refactor code is committed; Syncthing ownership-fix VM acceptance
  stays parked until Flatpak libvirt access returns. Remote CI remains pending.
- Added the source-level Rupik parity checklist and DDNS implementation plan.
  The active Chef path includes DDNS and Datadog. Chef's Tailscale exit-node
  advertisement has no corresponding option in current Skillet composition.
  The legacy NAT/second updater recipe is outside the default include path;
  its effective live state remains unknown.
- Recorded the user's decision to retain Datadog. DDNS remains planned;
  Datadog port and isolated UniFi backup/restore follow it. No provider mutation,
  guest operation, production data transfer, or new runtime acceptance occurred.
- Prior ownership-fix validation passed formatting, GNU-target strict workspace
  Clippy, and Syncthing/host-profile/Podman tests. The full workspace run had 10
  provider-fixture failures (`Operation not permitted` creating local HTTP
  listeners) in this sandbox. Do not treat that run as a full-suite pass.

## Interrupted reboot checkpoint recovery, 2026-10-05

- Added `bash ../skillet/integration_tests/interrupted-reboot-recovery.sh HOST INSTANCE`
  to exercise the persisted checkpoint and recovery across separate Skillet
  processes. The first smoke run intentionally exits after recording
  `Started`, before asking libvirt to reboot; the script verifies that phase,
  runs `test vm ready`, verifies `Ready`, then runs an ordinary fixture smoke
  reboot. The fault point is hidden from normal CLI help and is only available
  to the disposable-VM smoke command.
- Passed on the existing `clamps/smoke` VM without the optional application
  check. The interrupted run remained `Started`; separate readiness restored
  `Ready`; the normal fixture reboot passed and the VM returned to `Ready`.
- The optional `--with-applications` variant also reached the injected
  interruption and recovered readiness, but its final application check
  failed because `/var/lib/data/syncthing` was `core:core` after reboot while
  the profile declares `giacomo:giacomo`. Syncthing's journal also showed
  permission denied opening its config lock. The profile now separates the
  host data owner from container UID/GID 1000 and maps that container identity
  to the host account through Podman's typed namespace mapping. Regression
  coverage is added; live acceptance of this fix is parked until workstation
  access to the Flatpak libvirt backend returns.
- Passed workspace formatting check, `cargo test -p skillet --no-run`,
  `cargo clippy -p skillet --all-targets -- -D warnings`, ShellCheck for the
  recovery script, and `git diff --check`. The complete workspace suite and
  remote CI have not been rerun for this change.

## Refactor follow-up, 2026-10-05

- The first live UI retry exposed a host/Podman rootless networking mismatch:
  the VM could not connect to Caddy through `127.0.0.1`, while direct access to
  Caddy's dynamically inspected bridge address returned the intended 403. The
  denial probe now discovers the current Caddy container IPv4 at runtime.
  Disposable provisioning then passed and reused its journaled state.
- Passed `cargo run --release -p skillet -- test smoke clamps --instance
  smoke --with-applications` on the provisioned named VM. After fixture reboot,
  Skillet verified active Pi-hole, Tailscale, Syncthing, UniFi,
  `skillet-btrbk.timer`, and Caddy; container network/mount state, declared
  ownership, listeners, Pi-hole and Tailscale health; unchanged runtime after
  repeat apply; and marker persistence across reboot. The VM returned to
  `Ready`. Application acceptance derives from the host profile.
- Passed `cargo fmt --all -- --check`, strict workspace Clippy, workspace
  all-target tests, the CI Fedora container command
  (`cargo run --bin skillet -- test run beezelbot --phase base --image
  fedora:latest`), bootstrap state regressions, and the workflow ShellCheck
  command. Exact commands are in `../AGENTS.md` and `../skillet/AGENTS.md`.
- Existing `clamps/smoke` ownership was verified with
  `cargo run --release -p skillet -- test vm status clamps smoke`. `test vm
  update clamps smoke` delivered current binaries, and `test vm ready clamps
  smoke` passed. Then `cargo run --release -p skillet -- test smoke clamps
  --instance smoke` passed fixture convergence, pre/post-reboot assertions,
  new boot detection, captured binary verification, and readiness recovery.
- Injected tests cover active services, container network, bind paths, named
  versus numeric host ownership, listeners, health probes, repeat-apply
  identity, data mount, and reboot persistence. Live checks corrected the
  initial ownership expectations: Pi-hole may change writable directory owners,
  and Syncthing's declared host account differs from its container UID.
- Remote CI is pending until these working-tree changes are pushed. Production
  renewal, external-network denial, and interrupted-reboot fault injection
  remain outside this local acceptance result.

## Refactoring and disposable UI revalidation, 2026-10-04

- Passed `cargo fmt --all -- --check`, strict workspace Clippy, and
  `cargo test --workspace --all-targets --offline`. The CI Fedora repeat-apply
  command passed: `cargo run --offline --bin skillet -- test run beezelbot
  --phase base --image fedora:latest`.
- A fresh `clamps-test-generic-ui` VM was created on SSH port 2202 and reached
  `Ready` through signed uCore boot, bootstrap, and user-environment checks.
  `cargo run --offline --bin skillet -- test smoke clamps --instance
  generic-ui` passed its real systemd/Podman apply, failure-recovery, and
  reboot-persistence cases. `test vm destroy clamps generic-ui` removed the
  disposable VM and its recorded Tailscale device.
- Live provisioning exposed two fresh-host issues and they are fixed in code:
  staged Butane `mode` values are normalized to numeric values before compile,
  and Pi-hole credentials are delivered before Tailscale so the full-apply
  unit receives its complete credential prerequisites. Tailscale enrollment
  now treats a confirmed absent container as unenrolled while keeping other
  Podman probe failures fail-closed. Unit coverage and all local checks pass.
- The corrected environment paths were exercised from a fresh credential-empty
  VM. `test vm provision clamps generic-ui --with-ui` completed using the test
  KeePass group. Caddy's guest journal confirmed successful certificate
  issuance from `acme-staging-v02.api.letsencrypt.org-directory` for all three
  declared UI names. The provisioning probes also received the configured 403
  tailnet-denial response over HTTPS for the UI names.
- `test vm destroy clamps generic-ui` completed Cloudflare ownership cleanup,
  removed the disposable Tailscale device, and deleted the VM. No production
  DNS or credentials were changed. A separate tailnet-client URL check,
  cryptographic SAN/chain verification, and denial from a separate outside
  network remain unverified; staging certificates are intentionally untrusted.

## Recoverable VM creation intent, 2026-10-03

- Creation now writes a mode-0600 Rust manifest with a generated domain UUID
  before installer staging. Repeated preparation resumes only the same
  `Preparing` intent with matching backend, runtime, SSH port, and source
  revision; ambiguous and progressed directories are refused.
- The UUID is embedded in native libvirt XML and passed to Flatpak `virt-install`.
  Native definition is recorded as `Defined` before start. Failed start no
  longer undefines the guest. Re-running create checks UUID and disk ownership,
  starts a verified stopped domain, or resumes staging when no domain exists.
  Captured hashes and `Started` are written after the helper succeeds.
- Local regression tests cover intent reuse/conflict, private run-directory
  permissions, and phase transitions. Passed `cargo fmt --all --check`,
  offline workspace all-target Clippy with `-D warnings`, offline workspace
  tests/build, the CI Fedora repeat-apply container integration, ShellCheck for
  both changed helpers, CLI help, and `git diff --check`. No VM, libvirt domain,
  vault, or provider resource was contacted for this change.

## Native XML rendering, 2026-10-03

- Native domain XML is rendered in `skillet_vm` with `quick-xml`, written
  atomically as a private file under the manifest's run directory, and consumed
  by the existing `virt-xml-validate` and `virsh define` steps. The renderer
  carries the manifest UUID, exact disk and Ignition paths, QEMU fw_cfg input,
  passt loopback SSH forwarding, serial console, and original machine profile.
  Attribute escaping is checked using a path containing `&`.
- Removed the Python XML generator and the Python 3 VM preflight requirement.
  Backend/emulator selection and subsequent define/start remain in Bash for now;
  Flatpak still delegates VM construction to `virt-install`.
- Passed format, offline workspace all-target Clippy (`-D warnings`), workspace
  tests (51 VM tests), build, ShellCheck for both changed helpers, and the CI
  Fedora repeat-apply container integration. The renderer test validates the
  generated XML against the same name, UUID and disk ownership parser used by
  status inspection. No VM/libvirt domain was contacted.

## Rust readiness migration, 2026-10-03

- The CLI's `test vm ready HOST INSTANCE`, create's readiness phase,
  `test-vm HOST ready INSTANCE` and the retained RUN_DIR helper now share
  Rust readiness. It uses the run lock, recorded SSH target, ownership checks
  after waits, captured binaries, bounded probes and explicit profile boot
  expectations. It does not use embedded shell or `systemctl --wait`.
- Preserved signed-origin, base-unit, artifact bytes/metadata, SELinux,
  resolver/DNS, masked-unit, Homebrew and dotfiles acceptance checks. Both
  binaries are verified again after apply. Ready/deployed state is saved only
  after all checks and final domain ownership validation.
- Forty-nine VM tests pass, including success/retry, SSH/signed-boot timeout,
  bootstrap/apply failure, ownership loss, capture tampering, signed-origin
  refusal, guest security/user-environment failures and directory-based legacy
  identity lookup. Failure retains private diagnostic logs; ownership loss
  refuses further guest contact. The temporary boot policy lookup remains to
  be consolidated in workstream 2.
- Passed static-musl `cargo fmt --all --check`, offline workspace all-target
  Clippy with `-D warnings`, offline workspace tests/build, the routine Fedora
  base integration (both applies; no repeat service start/restart), readiness
  CLI help, ShellCheck for both changed helpers, and `git diff --check`.
- Live native/Flatpak readiness, rebase and retained-run import remain
  unverified. The user's VM and provider resources were not contacted or
  modified. No vault unlock or workstation installation was needed.

## Readiness retry recovery, 2026-10-03

- A readiness retry now persists `Started` before guest work, so failure after
  updating a previously `Ready` run cannot leave the prior success checkpoint
  in place. Only full acceptance plus a final owner check persists `Ready` and
  the captured deployed hashes.
- A guarded transport checks domain identity before and after every guest
  command and upload, including systemd service starts. A changed owner halts
  the sequence before subsequent service operations or diagnostics.
- Regression tests begin timeout/bootstrap/apply retry cases in `Ready` and
  verify the saved phase becomes `Started`; an ownership-loss case during the
  Brew start confirms dotfiles is not started afterward. Full validation is
  complete: formatting, all-target offline Clippy, workspace tests/build,
  Fedora repeat-apply integration, readiness CLI help, ShellCheck for both VM
  wrappers and `git diff --check` pass. Live VM acceptance remains pending.

## Retained VM update migration, 2026-10-03

- Rust now builds both binaries from Cargo-reported paths, checks recorded
  domain ownership, and delivers through the shared noninteractive SSH adapter.
  Updates and disposal use the same per-run lock. Original captured hashes are
  preserved; deployed hashes are saved only after both installed files verify.
- Adapter tests cover repeated delivery without upload/install, interrupted
  installation and retry, hash mismatch, cleanup-phase refusal, shared lock
  contention and rejection of nonregular manifest files. Forty VM tests pass.
- Passed `cargo fmt --all --check`, offline workspace all-target pedantic
  Clippy with `-D warnings`, offline workspace tests and static musl build.
  Passed `skillet test run beezelbot --phase base --image fedora:latest`:
  both applies succeeded and the repeat issued no service start/restart.
  ShellCheck for `bin/test-vm` and `git diff --check` passed.
- No live VM was contacted or changed: VM creation is running in the user's
  other panel. Live update, boot, and migration acceptance remain unverified.

## VM refactoring foundation, 2026-10-03

- Source slice: after roadmap commit `471068f`, added `skillet_vm` manifest
  types and shared CLI identity validation. No guest service behavior changed.
- Passed on the static-musl target, with the existing cross compiler on PATH:
  `cargo fmt --all --check`,
  `cargo clippy --offline --workspace --all-targets -- -D warnings`,
  `cargo test --offline --workspace`, and `cargo build --offline`, followed by
  `./target/x86_64-unknown-linux-musl/debug/skillet test run beezelbot --phase base --image fedora:latest`.
  The isolated Fedora container passed both applies with no repeat start/restart
  and was removed afterward. Eight new manifest tests cover strict import,
  preserved journals/hashes, metadata permissions and ownership/path refusal.
- Initial GNU-target checks under `/tmp` ran out of space. Only this task's
  temporary build directory was removed; subsequent builds used `/home`.
  The cross compiler was present outside the restricted filesystem view; no
  software was installed.
- Live creation/import/readiness/destruction checks are deferred. The user is
  creating a smoke VM in another panel; it and its artifacts were left alone.
  No vault, Cloudflare or Tailscale request was needed for this slice.

## Shared SSH transport contract, 2026-10-03

- Source slice: follows `67d8f54`. Added `GuestTransport` and `SshTransport`
  for literal executable/argument requests, explicit target and host-key policy,
  noninteractive SSH/SCP, and stdin delivery. No live SSH command was run.
- Subprocess I/O is memory-backed with concurrent pipe readers/writer, bounded
  output and complete-operation timeout. Tests cover a 1 MiB round trip, a
  blocked stdin writer, unconsumed input on nonzero exit, key/target validation,
  shell metacharacter quoting, upload traversal refusal, DNS/IPv6 targets and
  explicit host-key enrollment versus verification. Thirty-five VM tests pass.
- Passed static-musl workspace format, all-target pedantic Clippy,
  workspace tests/build and the routine Fedora base container integration.
  Readiness/delivery migration and live transport acceptance remain pending;
  no vault unlock, provider mutation or change to the user's VM was attempted.

## Interrupted local artifact removal, 2026-10-03

- Follow-up to `d799ace`: disposal now removes application artifacts before
  deleting authoritative/legacy recovery records. A deterministic local
  removal failure leaves both the versioned manifest and original identity/
  hash records readable; retry finishes artifact deletion.
- Twenty-seven VM tests, workspace tests, all-target pedantic Clippy,
  formatting, routine Fedora container integration and whitespace checks pass.
  This is local fault injection; live VM disposal remains deferred.

## Rust catalog and Cargo artifact selection, 2026-10-03

- Source slice: follows `d799ace`. Both list entry points delegate to Rust
  catalog/inspection, without rewriting manifests. Cargo JSON selection now
  supplies the container runner. Twenty-six VM tests cover catalog availability,
  partial-run discovery, non-default artifact paths/profiles, missing/duplicate
  artifacts, and existing ownership/cleanup cases.
- Passed static-musl formatting, workspace all-target pedantic Clippy,
  workspace tests/build, helper ShellCheck and whitespace checks. Also passed:
  `CARGO_TARGET_DIR=/home/giacomo/.cache/devmachine-target ./target/x86_64-unknown-linux-musl/debug/skillet test run beezelbot --phase base --image fedora:latest`.
  The runner selected the cache directory's Cargo-reported host binary rather
  than a conventional workspace path; both applies passed and cleanup completed.
- Live VM catalog/runtime checks and retained-run lifecycle acceptance remain
  deferred. No VM mutation, vault prompt or external provider call was attempted.

## Rust VM inspection and disposal, 2026-10-03

- Source slice: follows `544b8e5`. `test vm status` and both destroy entry
  points use `skillet_vm`. Native and Flatpak command contracts are covered
  without contacting libvirt. Destructive actions use the recorded UUID.
- Twenty-one VM regression tests pass, including absent guests, failed runtime
  queries, reused names/renamed UUIDs, wrong disks, literal subprocess arguments,
  bounded command timeout, concurrent disposal, external cleanup failure/retry,
  and local cleanup retry after the external phase was already completed.
- Passed the same static-musl workspace format, all-target pedantic Clippy,
  workspace tests/build and Fedora base integration commands listed above;
  also passed `shellcheck -x butane/bin/test-vm` and `git diff --check`.
- No live VM mutation, retained-run import, provider call or vault unlock was
  attempted. Live cleanup and Flatpak runtime acceptance remain unverified.
  The user's concurrent VM creation was left untouched.

Status: clean disposable VM create, readiness, and the real Skillet smoke
scenario passed on 2026-09-26. A subsequent fresh VM reached the signed
deployment and installed the full user environment. Bootstrap interruption
recovery remains unverified.

## Shared bootstrap and user environment

- The host-independent `ucore-bootstrap.service` read clamps' image reference
  from `/etc/ucore-bootstrap-image` and completed both rebases on a fresh VM.
- `brew-install.service` and `dotfiles-install.service` completed with status
  0. The `core` Brewfile bundle check passed, and the Brewfile and SSH key
  symlinks resolve into the dotfiles checkout. Completion markers survive
  reboot and allow an interrupted installation to retry.
- The first readiness run failed only because its symlink check compared a
  resolved `/var/home` path with an unresolved `/home` path. After correcting
  the comparison, `test-vm clamps ready smoke` passed on that same VM.
- `test-vm clamps reboot smoke` followed by `test-vm clamps ready smoke` passed; the
  temporary SSH key and completion markers survived the reboot.
- The VM interface is now `test-vm <host> <command> <instance>`, with `list`
  also accepting a host or listing all hosts. The Skillet wrapper accepts
  host and instance for `test vm create` and `test vm destroy`.
  `test-vm clamps status smoke` confirmed the retained domain. `test-vm list`
  showed clamps as available, smoke as running, a prior incomplete run as
  invalid, and beezelbot as unavailable because its Butane file is absent.
  Other hosts still need their own Butane configuration and host artifact.
- A second fresh VM, `clamps-test-generic` on port 2202, was created with the
  generalized command and passed signed-boot and full user-environment
  readiness.

## Passing clean run

- `cargo run --release -p skillet -- test vm create` created
  `clamps-test-smoke` from a fresh FCOS qcow2 and returned success without
  manual guest repair. The VM remains available for smoke runs.
- `runs/clamps-test-smoke/final-status.json` records the booted origin as
  `ostree-image-signed:docker://ghcr.io/gbagnoli/ucore-clamps:latest`; the
  previous deployment is the unsigned clamps image.
- The readiness helper verified the generated SSH key, guest binary SHA, successful
  repeated base apply, enforcing SELinux, NetworkManager's resolver, working
  DNS, and masked `systemd-resolved`.
- Ignition keys survived under `~/.ssh/authorized_keys.d/ignition`. Skillet's
  SSH config now includes that path. The image repo has the matching change,
  which will take effect after its next image build.
- `cargo run --release -p skillet -- test smoke clamps` passed the real
  Podman/systemd fixture, repeated apply, config and secret changes, injected
  startup failures, and post-reboot persistence. Snapshots and journals remain
  under `/var/lib/skillet-smoke` in the disposable VM.

## Preflight and failed attempts

- Native `virsh -c qemu:///session list --all` worked with host execution and
  showed no existing domains before provisioning. Host has `passt` and
  `virt-install`; a read-only XML preview showed loopback-bound passt forwarding.
- Initial launcher attempt `clamps-agent2-0925-01` stopped before VM creation
  on an invalid yq expression; fixed in `bin/butane`.
- `clamps-agent2-0925-02` compiled strict Butane output but QEMU refused to
  open the fw_cfg Ignition file in the workspace (`Permission denied`).
- `clamps-agent2-0925-03` produced the same QEMU error with artifacts under
  `/tmp`. No domain remained after either failed virt-install. The current
  source adds the Ignition file as a read-only libvirt-managed raw attachment;
  a later clean VM create passed. Per-VM confinement was not
  disabled and host security policy was not changed.
- Failed generated artifacts remain in ignored `runs/` and `/tmp` paths for
  diagnosis. They contain private test SSH keys and should not be committed.
- A later `runs/clamps-test-0925-05` directory contains generated artifacts
  but no recorded domain UUID or acceptance results. This is not evidence of
  a successful guest boot. The helper now selects a separate native libvirt
  runtime to avoid mixing native and Flatpak daemon filesystem views; that
  approach passed the clean create recorded above.
- `runs/clamps-test-smoke` created a running VM, but SSH on port 2201 never
  became available. The serial console showed Ignition still reading the
  2.5 MiB `fw_cfg` payload after about 30 host minutes; the dominant
  embedded entry was the 4.9 MiB `skillet-clamps` binary. Ignition documents
  that large QEMU `fw_cfg` configs can take an unreasonable time to read
  ([release notes](https://coreos.github.io/ignition/release-notes/)). The VM
  launcher now omits that binary from the VM-only Ignition config and
  the readiness helper transfers it over SSH after first boot. The clean create
  recorded above validated this change.

## Static checks

- ShellCheck passes for the four launcher/readiness scripts, bootstrap
  regression script and both Skillet smoke scripts.
- Full strict Butane compilation passed on 2026-09-26 with an earlier staged
  source and rebuilt host artifact. Local output:
  `/tmp/clamps-commit-validation-93upz2et/ignition/clamps.ign`.
- `bash tests/bootstrap.sh` passes eight mocked deployment-state cases:
  fresh clamps and bender boots, unsigned boot with signed rollback, signed pending, signed
  booted (tag and digest), reboot retry limit, and rebase failure.
  These are regression checks, not a replacement for actual VM boots.
- Review corrected duplicate `:latest` matching, rollback selection as a
  pending deployment, and reuse of a stale default Skillet build. The default
  launcher now rebuilds; `--artifact` remains an explicit override.
- Skillet review passed formatting, 25 workspace tests, configured pedantic
  Clippy with warnings denied, and the offline static release build.
- Current VM Skillet artifact SHA256:
  `6cdb80f03221c0fb9521f7ff9a58ee33844fb7262651ff47793b9a9f70ec7784`.

## Exit criteria

| Criterion | Result | Evidence / next command |
| --- | --- | --- |
| Clean install | Pass | Clean `test vm create` returned success |
| Access | Pass | Generated key authenticated after signed boot |
| Rebase sequence | Pass | Booted signed and previous unsigned clamps deployments |
| Resolver continuity | Partial | Final boot passed; each intermediate boot not checked |
| Artifact delivery | Pass | Guest SHA matched `skillet.sha256` |
| Automatic apply | Pass | Boot unit completed with status 0 |
| Repeat apply | Pass | `test-vm clamps ready smoke` reran the base unit with `systemctl --wait` |
| Reboot | Pass | Smoke reboot preserved data and container state |
| Interruption | Not run | Interrupt an isolated bootstrap, then recover |
| Repeatability | Not run | Second fresh VM after first passes |
| Real Skillet scenario | Pass | `skillet test smoke clamps` returned success |

The passing VM is retained for further inspection. The mutable
source-tree helper has not been installed as a frozen, persistently approved
host tool; it still uses normal command approvals.

## Pi-hole credential slice, 2026-09-27

- Fresh `clamps-test-pihole` VM on port 2202 passed `test vm create clamps
  pihole`, including unsigned/signed image rebases and base readiness. Its
  ignored `runs/clamps-test-pihole/` directory retains build and VM evidence.
- `test vm provision clamps pihole` delivered a generated dummy password via
  SSH stdin. The guest installed mode 0600, root-owned encrypted credential
  and loaded it through `skillet-full-apply.service`. A comparison of decrypted
  credential bytes with the live container's `/run/secrets/pihole_web_password`
  passed without printing the value.
- First full apply exposed a pre-existing `useradd` same-name group bug and a
  non-root Pi-hole startup failure. Both were fixed. `test vm update clamps
  pihole` deployed the current host binary while retaining the creation
  snapshot. Pi-hole then stayed active.
- Repeat provision kept container ID
  `de3716fc0a698771f792a1c909cec4f5486bbbe15f5fb74292da5a4b94c05e8c`.
  Explicit `--rotate` changed it to
  `dc4a8970644a44684b0d00b0f7dbf0d9bd242848b3a3ab2ff7b46bff94c55e87`,
  and the mounted secret matched the new credential. A reboot brought Pi-hole
  back active with the encrypted file intact.
- `skillet test smoke clamps --port 2202 --identity
  ../butane/runs/clamps-test-pihole/ssh/id_ed25519` passed its real-systemd
  fixture, including its own reboot. Evidence is under
  `/var/lib/skillet-smoke/` on the retained VM.
- Final workspace checks passed: 32 Rust tests, pedantic Clippy with warnings
  denied, `shellcheck` and `bash -n` for `bin/test-vm`, and `git diff --check`.
- Post-delivery OS rebase, interruption recovery, production TPM binding,
  Cloudflare token migration, and Pi-hole DNS/web behavior were not checked.

## Fresh default smoke VM, 2026-09-27

- The retained `clamps-test-smoke` VM predated `skillet-full-apply.service`:
  readiness passed, but `test vm provision clamps smoke` failed because that
  unit was absent. The owned disposable domain and run directory were removed.
- `test vm create clamps smoke` then built a fresh VM from current Butane and
  passed signed-image readiness and the user-environment checks. The run
  artifacts remain in the ignored `runs/clamps-test-smoke/` directory.
- `test vm provision clamps smoke` delivered a generated dummy credential and
  completed full apply. `test smoke clamps` passed all real-systemd/Podman
  fixture cases, including repeat apply, recovery, secret rotation, and reboot
  persistence. Guest evidence remains under `/var/lib/skillet-smoke/`.
- This run used no KeePassXC vault or Cloudflare token. It did not check
  storage mounts, Pi-hole DNS/web behavior, or post-delivery OS rebase.

## Shared Btrfs data storage, 2026-09-27

- Fresh `clamps-test-storage` VM on port 2203 booted from Butane with the
  shared `data-storage.bu` include. After the signed uCore bootstrap,
  `/var/lib/data` mounted as Btrfs `/data` on the same filesystem as `/var`.
  `skillet-data-prepare.service` created the `containers` subvolume and
  restored the rootful graphroot SELinux label. Podman reported graphroot
  `/var/lib/data/containers/system`, runroot `/run/containers/storage`, and
  driver `overlay`.
- Dummy-credential provisioning created the `pihole` child subvolume and
  started Pi-hole with bind paths under `/var/lib/data/pihole/{etc,dnsmasq.d,log}`.
  Repeated full apply retained the subvolume and running container. After
  Pi-hole changed ownership of its own files, two further applies made no
  metadata changes or container replacement.
- A sentinel in the Pi-hole data tree survived VM reboot. Temporarily masking
  `var-lib-data.mount` caused full apply to fail without creating fallback
  Pi-hole or container paths. A wrong tmpfs mount was rejected by both the
  shared preparation script and Skillet before either wrote to it. Restoring
  the real mount and running normal convergence recovered Pi-hole and retained
  the sentinel. The temporary mount override was removed.
- The real Podman/systemd `test smoke clamps` scenario passed against this VM,
  including its reboot and recovery cases, after deployment of the final
  shared full-apply guard. Workspace tests, pedantic Clippy, ShellCheck for
  both storage scripts, and `git diff --check` passed. These checks did not include a
  post-provision OS rebase or the physical stock SSD. Other host templates do
  not yet merge the shared include because they do not yet exist.

## KeePass use-or-create smoke, 2026-09-28

- Fresh `clamps-test-credential-e2e` VM on port 2202 passed current Butane
  readiness, including signed uCore boot and the user environment. The updated
  Rust host command installed a generated dummy Pi-hole credential; full apply
  completed and Pi-hole became active. The guest credential is root-owned and
  mode 0600.
- `skillet test smoke clamps --port 2202 --identity
  ../butane/runs/clamps-test-credential-e2e/ssh/id_ed25519` passed all fixture
  cases and reboot persistence. Guest snapshots remain under
  `/var/lib/skillet-smoke/` on the retained VM.
- An empty disposable KDBX could not replace the VM's existing credential.
  After removing only that VM's dummy credential and Podman secret, the same
  vault created `skillet/hosts/clamps/pihole/web-password` and delivered it.
  A repeat delivery reopened the saved entry and completed full apply. The
  encrypted vault backup was retained, the host reported `present`, Pi-hole
  was active, and full apply reported `Result=success` and `ExecMainStatus=0`.
- On this workstation, both Skillet and `keyctl timeout` received permission
  denied when setting expiry on a new user key. Skillet unlinked that key and
  continued without caching the dummy unlock; the user keyring was empty after
  the run. The three-hour kernel expiry path remains unverified here. No
  production vault, production host, or physical disk was used.
- Follow-up: `keyctl timeout` succeeded for a dummy key stored in a named
  session keyring. Linking that keyring from the user keyring kept the same
  named ring and dummy key available to a later process. Skillet now uses that
  arrangement for the three-hour cache; the KeePass-backed end-to-end flow has
  not yet been repeated with this implementation.

## Post-delivery OS update/rebase and credential recovery, 2026-09-28

- On `clamps-test-credential-e2e`, the signed `latest` ref had a newer image
  available (digest `5d11f1003ffa1cb2a528c2e6943fa505dad86c2d3e5bf87b5330978111f3e0d2`).
  `rpm-ostree upgrade` staged it, and `test-vm clamps ready credential-e2e`
  passed after reboot. The encrypted Pi-hole credential remained present and
  decryptable; full apply returned success, the Podman secret was present, and
  Pi-hole was active.
- An explicit signed rebase to that same image digest also staged and booted.
  Readiness passed again; credential decryption and full apply succeeded, and
  Pi-hole returned active. A same-tag rebase had been a no-op because the refs
  were equal, so the newer signed image was staged first.
- To exercise delivery recovery, a runtime-only systemd drop-in temporarily
  forced `skillet-full-apply.service` to fail. Skillet `test vm provision
  clamps credential-e2e --rotate` returned the expected activation error after
  atomically installing a new encrypted credential. `systemd-creds decrypt`
  validated it; the existing Podman secret and running Pi-hole were retained.
  After removing the drop-in, normal `test vm provision clamps credential-e2e`
  reused the installed credential, full apply succeeded, the Podman secret ID
  changed, and Pi-hole remained active. The runtime drop-in was removed and
  systemd reloaded.
- This tests recovery after guest-side atomic credential installation when
  activation fails. A disconnect during the input stream or encryption is
  still untested. The software-only VM also reports that its systemd host key
  is not on encrypted media; production TPM binding remains open.

## Syncthing service, 2026-09-28

- On the named disposable `clamps-test-credential-e2e` VM, a full apply created
  `/var/lib/data/syncthing` as a Btrfs subvolume and started the separate
  `syncthing` Quadlet container on the shared clamps network. Container-name
  DNS resolved both bridge addresses, and `http://syncthing:8384` returned
  HTTP 200 from another container.
- The VM showed the Chef-equivalent host publications for GUI port 8384 and
  transfer port 22000 on IPv4 and IPv6. A repeated full apply preserved the
  container ID and configuration hash. Its empty data tree generated a VM-only
  device identity; no production Syncthing identity was copied or run.
- These are the previous session's runtime results. On the current workstation,
  `test-vm clamps list` reports this domain as `missing`, so no fresh VM
  rerun was made before committing. Real peer connectivity and production
  state transfer remain cutover work. The GUI publication must be removed or
  locally restricted before tailnet access can serve as its sole gate.

## Btrbk image and VM attempt, 2026-09-29

- Image workflow [run 36552978960](https://github.com/gbagnoli/ucore-images/actions/runs/36552978960)
  succeeded for `ucore-common` and all three host images. The published clamps
  image digest is
  `sha256:e6c0cd35641199ddb5e2d9ca0f281dc1d640126ae5b2a04fa87c65163cedfd7c`.
- The user created `clamps-test-smoke` with `./butane/bin/test-vm clamps
  create smoke`. The guest booted the expected signed image and confirmed
  `btrbk-0.32.7-1.fc44.noarch` is present, `btrbk.timer` is masked, and
  `/var/lib/data` is Btrfs subvolume `/data` on the expected UUID.
- The first readiness attempt hung during baseline convergence. Guest
  `systemd-sysctl.service` is `Type=oneshot`, `RemainAfterExit=yes`; passing
  `--wait` made systemctl wait for this persistent unit to stop. The rule was
  corrected: ordinary `systemctl start` and `restart` wait for the requested
  job. Skillet, credential delivery, the VM readiness helper, and its usage
  example now omit `--wait`. Rebuilt clamps completed base apply successfully.

## Btrbk snapshot verification, 2026-09-29

- Dummy-credential provisioning completed full apply. Pi-hole and Syncthing
  started, the `/var/lib/data/syncthing` Btrfs subvolume was present, and
  `/etc/btrbk/btrbk.conf` contained only that source with the Chef-equivalent
  hourly retention (`6h`, `24h 31d 6m`). `skillet-btrbk.timer` was active and
  enabled while the packaged daily `btrbk.timer` remained masked.
- `btrbk -n -v run` showed only `/var/lib/data/syncthing` as its source and
  `/var/lib/data/snapshots/syncthing/syncthing.<timestamp>` as its target.
  A real run created read-only snapshot `syncthing.20260929T1402`. A disposable
  sentinel was changed in the live tree, then restored from that snapshot into
  `/var/tmp/skillet-btrbk-restore`; byte comparison passed. The temporary
  restore subvolume and sentinel were deleted, while the btrbk snapshot was
  retained.
- Repeated full apply preserved the btrbk config and timer hashes and retained
  the existing snapshots. The timer fired at 14:00:30 and created
  `syncthing.20260929T1400`. After a VM reboot, Pi-hole, Syncthing, and
  `skillet-btrbk.timer` were active; the timer remained enabled, the package
  timer remained masked, both snapshots remained, and the next hourly run was
  scheduled for 15:00 CEST.
- `cargo run --release -p skillet -- test smoke clamps` passed the real-runtime
  systemd/Podman fixture checks through reboot. Local validation passed:
  formatting, 45 workspace tests, pedantic Clippy with warnings denied, the
  CI-style container command, `bash -n` and ShellCheck for `test-vm-ready`,
  and `git diff --check`. The CI-style command ran from `/tmp` because the
  checked-out workspace mount is read-only to shell commands.
- Fail-closed behavior for missing and wrong `/var/lib/data` mounts was already
  exercised against the shared storage configuration (see the shared Btrfs
  data storage section above); btrbk unit tests also reject a wrong mount
  before writing managed state. The disposable VM used an empty Syncthing
  subvolume. The user confirms Syncthing data is designed without nested
  subvolumes; the btrbk design treats selected sources as leaf subvolumes and
  does not support nested subvolumes.

## Generic private UI slice, 2026-10-01

- `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, `cargo
  build`, and the CI command `skillet test run beezelbot --phase base --image
  fedora:latest` passed. New tests cover a non-clamps Syncthing-only declaration
  in production and test, derived names, multi-service rendering, zone suffix
  validation, rejection of invalid/duplicate services, and receiver-side
  payload matching. A repeated Caddy apply test confirms unchanged generated
  config does not restart the proxy container. Existing container tests still
  pass.
- Fresh `clamps-test-generic-ui` completed Ignition, signed uCore rebase,
  base apply, Homebrew, and dotfiles installation using the pre-correction
  static host-binary unit. A `%H` experiment failed because systemd expands it
  to the full VM hostname, which is distinct from the host profile. The shared
  unit now invokes the generic CLI with `/etc/skillet/host`; clamps writes the
  stable profile `clamps`, and its credential-gated full-apply unit is in a
  clamps-specific include.
- On the existing `clamps-test-generic-ui` disposable VM, installed the current
  generic and clamps binaries, wrote the stable host profile, and used a
  temporary systemd drop-in to run the base unit through the generic
  `--host-file` invocation. The unit reported success while the VM hostname
  remained `clamps-test-generic-ui`. The real `skillet test smoke clamps
  --port 2202 --identity <run-dir>/ssh/id_ed25519` passed through reboot. This
  verifies the generic runtime path; a fresh VM from the updated Ignition and
  binary-staging flow is still pending. The prior guest evidence remains in its
  ignored run directory.
- Strict Butane compilation passed for the updated clamps config and both
  shared and clamps-specific unit fragments. Running the normal wrapper built
  and staged both current static binaries; decoded merged Ignition confirmed
  `/etc/skillet/host=clamps`, generic `skillet` commands for base/full/Caddy,
  and the host binary at `/var/usrlocal/bin/skillet-clamps`.
  `bash -n`, ShellCheck, and `git diff --check` also passed for the changed
  launchers. The exact CI integration command passed in a writable temporary
  checkout after the workspace mount rejected Cargo output; that run used the
  default CI test image and reported repeat apply with no extra service starts.
- The earlier Caddy gate check had no credentials and confirmed only that the
  unit remained skipped. No domain/token was delivered;
  Caddy startup, ACME issuance, HTTPS proxy access, renewal, and DNS lifecycle
  remain unverified. `beezelbot` has no Butane template, so its real-runtime
  service behavior remains unverified.

## Cloudflare UI lifecycle implementation, 2026-10-02

- `cargo fmt --all` passed.
- `CARGO_TARGET_DIR=/home/giacomo/.cache/devmachine-target
  CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
  cargo test --workspace --target x86_64-unknown-linux-gnu` passed (63 tests).
- `CARGO_TARGET_DIR=/home/giacomo/.cache/devmachine-target
  CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
  cargo clippy --workspace --all-targets --target x86_64-unknown-linux-gnu --
  -D warnings` passed. Cloudflare tests use a local mock HTTP server and need
  no KeePassXC unlock, Cloudflare account, or live zone.
- The CI integration command `skillet test run beezelbot --phase base --image
  fedora:latest` passed using the GNU-target CLI. Its repeat apply issued no
  extra service starts.
- `skillet test vm list clamps` found `generic-ui` and `smoke` running. Updating
  `generic-ui` for the integration test was attempted, but `test-vm update`
  requires both x86_64 musl artifacts; the generic CLI artifact was missing.
  The musl Rust target is installed, and the existing cross compiler requires
  `/opt/x86_64-linux-musl-cross/bin` in PATH. The earlier diagnosis of a missing
  compiler was incorrect. No packages or toolchains were installed. The VM smoke script,
  `--with-ui` provisioning, real Cloudflare mutations, staging ACME, and HTTPS
  acceptance remain unverified.

### Musl build and live UI attempt, 2026-10-02

- With `/opt/x86_64-linux-musl-cross/bin` prepended to PATH and
  `CARGO_TARGET_DIR=/home/giacomo/.cache/devmachine-target`,
  `cargo build --release --target x86_64-unknown-linux-musl -p skillet
  -p skillet-clamps` passed using the existing toolchain.
- `skillet test vm update clamps generic-ui` installed both static binaries
  in the existing named disposable VM.
- `skillet test vm provision clamps generic-ui --with-ui` stopped at vault
  unlock: the kernel cache was unavailable and the tool process had no terminal
  (`reading database password from terminal: No such device or address`).
  No Cloudflare API or live certificate acceptance is claimed. User terminal
  unlock is needed before continuing retained-VM checks and the fresh
  destroy/create/provision/verify/dispose cycle.

### Cloudflare zone preflight permissions, 2026-10-02

- After user unlock, `skillet test vm provision clamps generic-ui --with-ui`
  reached Cloudflare and returned HTTP 403 / code 9109 during the configured
  zone lookup using the workstation issuer. This occurs before child-token
  issuance and DNS reconciliation. Caddy ACME/HTTPS remain unverified.
- The README had incorrectly excluded zone permissions from the issuer.
  Corrected setup requires Zone Read on configured zones as well as User API
  Tokens Read/Edit; DNS Write is still confined to child tokens. The rebuilt
  CLI reproduced the error with zone-preflight permission context.
- `cargo fmt --all --check`, workspace tests (64 tests), and all-target
  pedantic Clippy passed with `--target x86_64-unknown-linux-gnu` for tests and
  Clippy. The CI integration scenario `skillet test run beezelbot --phase base
  --image fedora:latest` passed; repeat apply issued no service restarts.
  `cargo build --release --target x86_64-unknown-linux-musl -p skillet` passed
  with the documented compiler PATH. The HTTP mock regression test verifies
  useful 403 context without token or configured zone ID disclosure.
- Live acceptance is pending issuer zone access being updated in Cloudflare;
  no live certificate issuance or fresh full cycle is claimed.

### Relative UI namespace, 2026-10-02

- `dns/cloudflare-zone-id` remains mandatory. Workstation production delivery,
  opt-in VM UI provisioning, and VM cleanup now resolve the optional
  `dns/ui-domain` as a relative prefix appended to the fetched zone domain.
  An absent entry defaults to `ui`; an empty entry is invalid. Full-domain
  values are also treated as relative and require deliberate local migration.
- `cargo fmt --all --check`, workspace tests (66 tests), and all-target
  pedantic Clippy passed; tests and Clippy used the GNU target. Tests cover
  default/multiple-label prefixes, environment isolation, always-appended
  zone suffixes, invalid prefixes and excessive total domain length.
- Both musl release binaries built successfully with the documented compiler
  PATH. `skillet test run beezelbot --phase base --image fedora:latest` passed
  with no repeat-apply service restart. The named `clamps-test-generic-ui` VM
  was updated with both binaries.
- `integration_tests/smoke-ssh.sh --target giacomo@127.0.0.1 --port 2202
  --identity ../butane/runs/clamps-test-generic-ui/ssh/id_ed25519
  --disposable-target --binary
  /home/giacomo/.cache/devmachine-target/x86_64-unknown-linux-musl/release/skillet
  --clamps-binary /var/usrlocal/bin/skillet-clamps` passed all fixture cases,
  failure recovery and reboot persistence. Evidence is retained in the guest
  under `/var/lib/skillet-smoke/`. This fixture check is not live ACME acceptance.
- Live Cloudflare/Caddy acceptance remains pending migration of the existing
  vault prefix. No new DNS mutations or certificate issuance are claimed for
  this change.

### Live issuer retry, 2026-10-02

- Retried `skillet test vm provision clamps generic-ui --with-ui` using the
  cached vault unlock. Zone lookup and relative namespace resolution succeeded.
- The first retry found that the saved issuer is account-owned and correctly
  has Account API Tokens Write. The original Skillet implementation called
  user-token endpoints, which returned HTTP 403 / code 9109. This endpoint
  mismatch was corrected by deriving the account ID from the selected zone and
  using account-token endpoints for discovery, creation, listing, and revoke.
- See the live account-token and Caddy result below; the earlier blocked state
  has been resolved.

### Account token, Cloudflare DNS, and Caddy live acceptance, 2026-10-02

- The account-owned issuer passed permission-group discovery and created the
  scoped child token. Cloudflare DNS reconciliation created the expected five
  owned records for the machine address, canonical UIs, and declared alias.
- Caddy's disposable container started and obtained Let's Encrypt staging
  certificates for Pi-hole, Syncthing, and the Syncthing alias using DNS-01.
  OpenSSL checks confirmed each certificate SAN matched the requested name and
  the issuer was staging.
- From the workstation on the tailnet, DNS resolved over IPv4 and IPv6. HTTPS
  returned Pi-hole `/admin/` login redirects (302) and Syncthing canonical and
  alias pages (200) over both address families. Bare Pi-hole `/` returns 403;
  its UI is at `/admin/`.
- `skillet test vm destroy clamps generic-ui` completed. It removed the owned
  Cloudflare records and child tokens through account endpoints, removed the
  Tailscale device, undefined the libvirt domain, and removed Cloudflare
  ownership metadata. The retained unrelated `clamps-test-smoke` VM remains.
- `cargo fmt --all --check`, workspace GNU tests (67 tests), all-target
  pedantic Clippy, and `skillet test run beezelbot --phase base --image
  fedora:latest` passed. The account create/list/revoke endpoints and Caddy
  config directory mount have regression coverage.
- This validates staging only. A request from outside the tailnet and
  production ACME issuance/renewal were not tested.

### Cloudflare API failure recovery tests, 2026-10-02

- Added local mocked-HTTP tests under `skillet/crates/cli/src/cloudflare_tests.rs`.
  They run as part of the existing workspace `cargo test` CI job and require
  no vault, Cloudflare account, credentials, or DNS zone.
- The token test models Cloudflare committing a named token while returning an
  error; retry lists and revokes that orphan before creating exactly one
  replacement. DNS reconciliation retries after a create failure and adopts
  the already committed records without duplicates. Cleanup retries after a
  partial delete failure and preserves a record owned by another marker.
- Focused Cloudflare tests pass (10 tests). `cargo fmt --all --check`, all 70
  workspace tests, `cargo clippy --all-targets -- -D warnings`, and
  `skillet test run beezelbot --phase base --image fedora:latest` all pass.

### Non-tailnet Caddy denial probe, 2026-10-02

- Caddy now returns a distinctive 403 body for requests outside the Tailscale
  IPv4/IPv6 ranges. Opt-in `test vm provision --with-ui` probes each declared
  canonical name and alias from the guest's loopback address, using the UI
  hostname for TLS SNI and the HTTP Host header.
- The user completed live `test vm provision clamps generic-ui --with-ui` on
  the disposable VM. Provisioning returned successfully, which means the
  loopback probe received the exact configured 403 for every declared UI name
  and alias. Follow-up inspection found the Caddy container running and three
  successful certificate issuance events in its logs.
- The Caddy renderer test, workspace suite, Clippy, and routine integration
  scenario pass. This loopback check does not replace a request from an
  independent network outside the VM. The disposable VM remains running for
  manual inspection.

### Pi-hole DNS behavior on smoke VM, 2026-10-02

- On the running `clamps-test-smoke` VM, Pi-hole was active and published DNS
  listeners on wildcard IPv4 and IPv6 addresses. Queries for a public test
  name succeeded over UDP and TCP through the VM's IPv4 and IPv6 interface
  addresses.
- A temporary Pi-hole v6 `dns.hosts` record using the documented
  `"IP HOSTNAME"` format resolved over both transports and address families.
  The original empty custom-host setting was restored and verified afterward.
  The unauthenticated admin page redirected to login (302), and the unauthenticated
  API auth endpoint returned 401.
- This VM uses libvirt's user-mode `passt` network with only SSH forwarded to
  the workstation. Its active firewalld zone has no explicit DNS service or
  port allowance. Guest-local queries do not establish client ingress, so LAN
  reachability and host-firewall behavior remain unverified; validate them on
  a bridged/physical clamps network before cutover. No production DNS records
  were supplied or changed.

### UniFi rupik source inventory, 2026-10-02

- The sanitized inventory log is `/tmp/rupik.log` on the workstation. Rupik is
  ARM64 and runs `jacobalberty/unifi:latest`, package `10.0.162-32076-1`, in a
  rootful host-network container as image user `unifi` (UID/GID 999). Podman
  reports host UID 999 as `systemd-coredump`; Chef separately creates host
  `unifi` UID/GID 2666. The data tree is owned by 999:999, mode 0750, and uses
  1.2 GiB. `/srv` is Btrfs; the image's `/unifi/run` is a separate generated
  Podman volume.
- Observed listeners: TCP 8080, 8443, 6789, 8843, 8880; UDP 3478, 10001. HTTPS
  on local 8443 returned 302. No UniFi nginx route appears in the Chef repo.
  Eight small monthly `.unf` backup files were listed through October 2026;
  validity and restore compatibility are unverified. Clamps is x86_64, so a
  backup restore from the ARM64 controller must pass on an isolated VM before
  any production migration. The full private controller settings were not
  included in this log.

### UniFi Skillet implementation, 2026-10-02

- Added reusable `skillet_unifi` support and enabled it from clamps full
  apply. It requires `/var/lib/data`, creates `/var/lib/data/unifi` as a Btrfs
  subvolume, mounts it at `/unifi`, and configures rootful Podman with mandatory
  host networking, the Chef image family, `User=unifi`, `TZ=Europe/Madrid`,
  restart-at-boot, and registry auto-update.
- Skillet updates only the subvolume root to numeric UID/GID 999; it does not
  recursively alter existing controller data and does not require matching
  host account names. The first disposable VM apply exposed that clamps uCore
  has no passwd entry for UID 999. Numeric ownership handling and regression
  tests were added in follow-up commit `6765ecb`.

### UniFi empty-controller VM acceptance, 2026-10-03

- Updated the running `clamps-test-unifi` disposable VM with the new `skillet`
  and `skillet-clamps` binaries using `cargo run --release -p skillet -- test
  vm update clamps unifi`.
- Retried `skillet-full-apply.service`; it completed with status 0. The
  `unifi.service` Quadlet is active and `podman inspect` reports
  `network=host` with `/var/lib/data/unifi:/unifi` mounted.
- `/var/lib/data/unifi` is a Btrfs subvolume with owner `999:999` and mode
  `750`. The container started and emitted UniFi application initialization
  logs.
- Repeated the full apply. It completed with status 0, UniFi remained active,
  and the container ID stayed unchanged. Backup restore, reboot persistence,
  and expected host listener checks remain pending; see
  [the UniFi plan](../CLAMPS-UNIFI.md).

### Rust VM local artifact preparation, 2026-10-03

- `skillet_vm::provisioning` now owns preparation of the disposable VM's copied
  disk and Ed25519 SSH key. Disk copies are staged beside the destination and
  atomically renamed; a SHA-256 sidecar records the selected image. Repeated
  preparation reuses a byte-identical disk and matching key pair, repairs a
  changed image while the run is still `Preparing`, and rejects partial keys,
  symlinked inputs, or progressed runs. The hidden `skillet test vm
  prepare-local` command bridges `coreos-install` to this library and returns
  the public key for Ignition rendering.
- `cargo fmt --all --check`, workspace pedantic Clippy with warnings denied,
  all 131 workspace tests, and `cargo build --offline --workspace` passed.
  `bash -n` and ShellCheck passed for `coreos-install`; `git diff --check`
  passed. The CI-style `cargo run --release -p skillet -- test run beezelbot
  --phase base --image fedora:latest` passed, including repeat apply without
  service restarts.
- No VM was created or changed for this slice. Template staging, Butane
  compilation and native define/start remain in the Bash installer; Flatpak
  creation and end-to-end VM acceptance remain pending.

### Rust VM Butane source staging, 2026-10-03

- `skillet_vm::staging` now copies the selected host config, `.bu` includes,
  and both captured binaries into the owned run directory. It specializes the
  guest hostname, injects the validated disposable SSH key, removes image
  binary entries and VM-only password-expiry resources, and adds the test-only
  sudoers file. Artifact hashes and `run.conf` compatibility metadata are
  written atomically. Repeated staging is idempotent and requires the current
  persisted run to remain `Preparing` while holding its run lock.
- `coreos-install` delegates disk/key preparation and staging to hidden Rust
  VM commands. Bash now invokes the standalone Butane compiler on the Rust-
  staged tree. Native define/start and tool-version capture remain in Bash.
- Formatting, workspace Clippy with warnings denied, all 134 workspace tests,
  workspace build, `bash -n`, ShellCheck, and `git diff --check` passed. The
  CI-style beezelbot base container scenario passed, including repeat apply
  without service starts.
- No VM was created or changed. The staged tree was exercised through fixture
  tests, but a fresh VM create through the combined flow was not verified.
  Native define/start remain in Bash; Flatpak creation is still unverified.

### Rust native VM define and start, 2026-10-03

- Native VM creation now resolves the x86_64 HVM emulator from the selected
  libvirt connection, captures tool versions, renders the owned domain XML,
  defines and starts the domain, and records its UUID in Rust. The lifecycle
  validates UUID and disk ownership after each backend observation. A retry
  after define or start can continue from the manifest and current domain
  state. `test-vm` delegates native resume to the same Rust command; Flatpak
  `virt-install` remains on its compatibility path.
- Fake-backend coverage verifies successful creation, recovery from an
  existing defined domain, idempotent running-domain retries, refusal of a
  foreign UUID, start-failure retry, and x86_64 emulator selection. The VM crate's 62 tests and the
  full workspace test suite and pedantic Clippy with warnings denied passed.
  Formatting, ShellCheck, Bash syntax, and `git diff --check` passed.
- No live VM was created or changed. The combined native flow and Flatpak
  creation remain to be exercised on their respective backends.

### Rust VM reboot and guest access, 2026-10-03

- `test-vm` now delegates reboot, interactive SSH, and guest diagnostics to the
  Skillet CLI. Rust holds the per-run lock, validates domain UUID/disks before
  guest access, and validates ownership after each operation. Reboot marks a
  previously Ready run Started before issuing the backend command, so stale
  readiness cannot survive an interrupted reboot. Interactive SSH attaches a
  terminal directly; captured logs remain bounded through the shared transport.
- Unit coverage verifies that interactive SSH allocates a terminal and uses
  the manifest target, and that a reboot invalidates Ready state. Workspace
  tests and pedantic Clippy passed; shell checks and formatting passed.
- No live VM was contacted. Reboot and interactive access remain unverified
  against a live guest in this slice. The CI-style container integration
  command was unavailable: Podman cannot set the sticky bit on
  `/run/user/4000/libpod` because the filesystem is read-only. No container
  was started.

### Rust Flatpak VM creation adapter, 2026-10-03

- Added a bounded `virt-install` adapter that uses the recorded Flatpak runtime
  and preserves the manifest UUID, disk, Ignition, QEMU user-networking, and
  forwarded SSH port. Flatpak definition now uses the common Rust phase and
  ownership recovery logic, including a retry when `virt-install` created or
  started the guest before an interrupted response. `coreos-install` delegates
  both native and Flatpak domain creation; Bash no longer records the domain
  UUID or start phase.
- Fake adapter and lifecycle coverage checks the executable wrapper, runtime
  environment, UUID, disk/network arguments, successful transition and retry
  behavior. The workspace suite passed, including 66 VM crate tests, and
  pedantic Clippy passed; formatting, ShellCheck, Bash syntax, and
  `git diff --check` passed.
- No Flatpak VM was created. Live acceptance remains unverified on Bazzite.

### Rust-owned VM create orchestration, 2026-10-03

- `skillet test vm create HOST INSTANCE` now owns the full create path: backend
  selection/runtime startup, image resolution, guest binary build, disk/key
  preparation, Butane staging/compilation, native or Flatpak define/start, and
  readiness. Create holds a dedicated per-run orchestration lock while calling
  the lower-level locked operations. Repeated create skips the SSH-port
  availability probe once a guest is already running. It preflights KVM and
  the forwarding port before expensive preparation. `bin/test-vm` is now a
  narrow compatibility argument adapter; the separate Bash `coreos-install`
  and hidden preparation/staging/creation CLI commands were removed.
- Passed `cargo fmt --all --check`, offline workspace tests (72 VM crate tests
  plus all other workspace suites), and offline workspace all-target Clippy
  with warnings denied. Built the static-musl CLI using
  `PATH=/opt/x86_64-linux-musl-cross/bin:$PATH` and the configured external
  Cargo target directory. `shellcheck -x` and `bash -n` passed for all affected
  VM/compiler wrapper scripts. CLI create help and `git diff --check` passed.
- Passed the CI integration command:
  ```bash
  CARGO_TARGET_DIR=/home/giacomo/.cache/devmachine-target \
    /home/giacomo/.cache/devmachine-target/x86_64-unknown-linux-musl/debug/skillet \
    test run beezelbot --phase base --image fedora:latest
  ```
  Both applies
  succeeded and the repeat issued no service restart; the test container was
  removed.
- Live VM acceptance was not run because this workstation has no `/dev/kvm`
  device (`stat /dev/kvm` reports “No such file or directory”). The recorded
  `clamps/smoke` run was reported as unavailable by `test vm list`; it was not
  altered. Native/Flatpak create, readiness, reboot, and destroy remain
  unverified live.

### Canonical host profiles, 2026-10-03

- Moved host service composition and boot expectations into the canonical
  `skillet_hosts` crate. Profile-level unit coverage checks all current hosts'
  service sets, UI ports/aliases, credential consumers, network parameters,
  mount needs, and snapshot configuration. Added a profile with a credentialed
  Pi-hole service without UI exposure, and an explicit no-service baseline.
  Unknown hosts are rejected before effects. The smoke fixture is now selected
  by a separate hidden test command rather than a synthetic host identity.
- Passed `cargo fmt --manifest-path ublue/skillet/Cargo.toml --all`,
  `cargo test --offline --manifest-path ublue/skillet/Cargo.toml --workspace`,
  and `cargo clippy --offline --manifest-path ublue/skillet/Cargo.toml
  --workspace --all-targets -- -D warnings`. Passed ShellCheck and Bash syntax
  checks for `smoke-ssh.sh` and `smoke-guest.sh`.
- Passed the CI container command using the Cargo-reported beezelbot binary:
  `ublue/skillet/target/x86_64-unknown-linux-musl/debug/skillet test run
  beezelbot --phase base --image fedora:latest`. Both applies succeeded and
  the test container was removed.
- Live base/full apply on a retained VM remains unverified because `/dev/kvm`
  is absent. No VM was created, contacted, or changed in this slice.

### Injected account, credential, and ownership inputs, 2026-10-04

- Host composition now receives systemd credential values explicitly. The CLI
  loads only the profile-declared credentials needed by the selected phase.
  Account lookups use the injected system boundary. Podman reads subordinate
  ID data via the injected file resource and refuses missing, malformed,
  duplicate, overflowing, or undersized ranges instead of using a fixed range.
- Directory ownership now uses one value supporting account names or numeric
  IDs. The numeric-ID path does not require a host account, and the fake keeps
  mode/ownership state through later existence-only checks. Tests preserve a
  child file across repeat apply and cover file-versus-directory errors,
  injected filesystem failures, account-ID mismatch, and mapping failures.
- Passed offline workspace tests for core, Podman, UniFi, and full workspace;
  pedantic Clippy with warnings denied; formatting; ShellCheck and Bash syntax
  checks; and the CI container integration command (beezelbot base apply twice,
  then remove the container).
- Workstream 3 remains in progress: the remaining broad file/system trait
  decomposition and live ownership/mount checks are outstanding. No live VM
  was changed; `/dev/kvm` is absent on this workstation.

### Cohesive file effect capabilities, 2026-10-04

- Split file access into read, mutation, and Btrfs storage traits. Recorder,
  local adapter, and fake implement those contracts individually. Updated
  service and Podman recipe bounds to declare the operations their composition
  uses; retained the aggregate for host composition during migration.
- Passed `cargo fmt --manifest-path ublue/skillet/Cargo.toml --all`, offline
  workspace tests, and offline workspace all-target Clippy with warnings
  denied. Passed `git diff --check`.
- Passed the CI container integration command:
  `ublue/skillet/target/debug/skillet test run beezelbot --phase base --image
  fedora:latest`. Both applies succeeded, the second caused no service restart,
  and the test container was removed.
- System capability splitting and live VM ownership/mount acceptance remain
  pending. This workstation has no `/dev/kvm`; no VM was changed.

### Cohesive system effect capabilities, 2026-10-04

- Split system effects into account lookup, account mutation, Podman-secret,
  and service capabilities. Narrowed Podman, hardening, service, and backup
  crate bounds; host composition keeps the aggregate trait. Linux, recorder,
  and mock adapters implement each capability.
- Passed workspace formatting, offline workspace tests, and offline workspace
  all-target Clippy with warnings denied. The full CI command
  `ublue/skillet/target/debug/skillet test run beezelbot --phase base --image
  fedora:latest` exited 0: both applies succeeded, repeat apply issued no
  restart, and the disposable test container was removed.
- Live ownership and Btrfs mount acceptance remains unverified because this
  workstation has no `/dev/kvm`; no VM was changed.

### Shared guest credential delivery, 2026-10-04

- Production host secret delivery and disposable VM provisioning now call the
  same `skillet_vm::credential::install` API over `GuestTransport`. The helper
  validates host/credential/unit inputs, supports immediate or deferred unit
  activation, delivers bytes on stdin, and returns sanitized guest errors.
- Tests cover stdin-only delivery, deferred activation arguments, invalid
  inputs before transport, and remote failure diagnostics. Passed offline
  workspace tests, workspace formatting, and strict all-target Clippy.
- The CI container integration command exited 0. Both base applies succeeded,
  repeat apply did not restart a service, and the disposable test container
  was removed. VM credential rotation/recovery acceptance remains pending; no
  `/dev/kvm` is available here.

### Tailscale Rust HTTP client, 2026-10-04

- Replaced the curl-based Tailscale API adapter with the workspace `reqwest`
  blocking client. The endpoint is injectable through a test-only constructor;
  production uses the HTTPS endpoint with bounded connect/request timeouts and
  Rustls.
- Local HTTP fixture tests cover OAuth auth-key creation, bearer auth, tagged
  device lookup/deletion, and a forbidden response. Full workspace
  formatting/tests/strict Clippy passed. The static-musl CLI built with
  `PATH=/opt/x86_64-linux-musl-cross/bin:$PATH`.
- CI container integration exited 0: both applies succeeded, repeat apply
  issued no service restart, and the container was removed. No live Tailscale
  API request was made.

### Workstation vault library, 2026-10-04

- Added `skillet_workstation` and moved KeePassXC opening, exact secret lookup,
  atomic encrypted save, backup/conflict checks, XDG location, lock operation,
  and named-session kernel cache out of CLI code. The API returns `thiserror`
  errors and keeps the unlocked database/password private.
- Workstation tests passed for exact entries, XDG fallback, correct/wrong
  KDBX passwords, symlink-target replacement and backup, concurrent-change
  refusal, absent-vault error before prompting, and three-hour cache expiry and
  clearing.
- Passed workspace formatting, tests, strict all-target Clippy, and static
  musl build. CI container integration exited 0; both applies succeeded,
  repeat apply did not restart, and the container was removed. Live credential
  delivery and rotation recovery on a disposable VM remain unverified because
  `/dev/kvm` is unavailable.

### Cloudflare workstation provider library, 2026-10-04

- Moved the Cloudflare SDK adapter, scoped account-token issuance/revocation,
  DNS reconciliation, desired record validation, and the local HTTP fixtures
  into `skillet_workstation::cloudflare`. The library uses a `thiserror`
  boundary preserving SDK/JSON sources; the CLI calls the library API.
- The 10 Cloudflare provider tests passed, including DNS reconciliation and
  ambiguous-token retry cases. Full workspace formatting/tests/strict
  all-target Clippy and the static-musl build passed. CI container integration
  exited 0; both applies succeeded, repeat apply issued no restart, and its
  disposable container was removed. No live Cloudflare API mutation was made.

### Tailscale workstation provider library, 2026-10-04

- Moved OAuth, auth-key, tagged-device lookup, and device-removal operations
  into `skillet_workstation::tailscale`; removed the CLI's direct `reqwest`
  dependency. Provider errors use `thiserror` and preserve transport sources.
- Local HTTP fixture tests passed for token/auth-key requests, tagged lookup and
  removal, and API errors. Workspace formatting, offline tests, strict
  all-target Clippy, and the CI container integration command passed. The
  integration command applied the beezelbot base twice, confirmed the repeat
  caused no service restart, and removed its disposable container.
- Live Tailscale API/VM acceptance was not run. Lifecycle ownership and
  production-versus-test orchestration remain pending in workstream 4.

### Explicit workstation environment policy, 2026-10-04

- Added typed production/test provisioning policy for UI domain lookup,
  shared Cloudflare zone lookup, live versus staging ACME, Cloudflare token
  lifetimes, cleanup-token lifetime, and production/disposable Tailscale tags.
  Production UI delivery and disposable VM issue/cleanup now use that policy.
- The two policy unit tests and full offline workspace tests passed. Strict
  workspace all-target Clippy passed. The CI container integration exited 0:
  both applies succeeded, the second caused no service restart, and the
  disposable container was removed. No provider or VM resources were changed.

### Podman host-wide DNS policy, 2026-10-04

- Moved Aardvark's host-wide DNS listener config out of each container apply.
  The canonical profile selects the policy when Pi-hole is declared; host
  composition writes it before service recipes. Container apply now only owns
  its Quadlet and declared network.
- Podman and host-profile tests passed, including idempotent listener config
  and profile selection. Full offline workspace tests, strict all-target
  Clippy, formatting, and the CI container integration passed. The CI
  beezelbot base fixture applied twice without restart and its container was
  removed.
- Live Pi-hole port 53 and service-name DNS behavior was not verified; no
  `/dev/kvm` is available on this workstation.

### Explicit Podman process identity, 2026-10-04

- Replaced the ambiguous container UID/GID + host-user fields with explicit
  image-default, named, and numeric identities. Namespace mapping is a separate
  opt-in input requiring an existing host account and subordinate ranges; the
  generic adapter no longer creates accounts. UniFi's named process user now
  comes from the typed identity field.
- Podman and UniFi tests passed for image-default, named, numeric, mapped
  identity, map-range validation, and rejection of raw typed-field conflicts
  before effects. Full offline workspace tests, strict all-target Clippy,
  formatting, and the CI container integration passed. The container applied
  beezelbot base twice with no restart on the second apply, then was removed.
- No live container identity or ownership checks ran; `/dev/kvm` is unavailable
  on this workstation.

### Typed Podman networks and port publications, 2026-10-04

- Host composition now creates each profile bridge network once; application
  recipes attach by network name. Container network mode and port bindings are
  typed values. Dual-stack Pi-hole, Syncthing, and Caddy publications plus
  UniFi/Tailscale host networking retain their prior intent. Raw directives
  that conflict with typed fields fail validation.
- Podman, service, and full workspace tests passed. Strict all-target Clippy
  passed. The CI container integration exited 0; beezelbot base applied twice
  without a restart on the repeat and its container was removed.
- No named-VM DNS/discovery or service networking test ran; `/dev/kvm` is not
  available here.

### Shared service-data mount dependency, 2026-10-04

- Added a reusable typed Podman mount dependency that renders preparation,
  bind, ordering, and mountpoint assertion directives. Persistent Pi-hole,
  Syncthing, UniFi, Caddy, and Tailscale containers use it. Ignition still owns
  filesystem and graphroot preparation; applications own their child data
  directories and ownership.
- The dependency rendering/rejection tests and full workspace tests passed.
  Strict all-target Clippy and the CI container integration passed; both
  beezelbot base applies succeeded with no restart on the second apply and the
  disposable container was removed.
- Live mount/boot-order checks need a named VM and remain unverified because
  `/dev/kvm` is unavailable here.

### Shared activation, sanitized recording, and test fixture split, 2026-10-04

- Added shared activation/revision handling to hardening, Podman containers,
  and the btrbk timer. Unit tests verify changed definitions, stopped services,
  no-ops, oneshot semantics, and recovery after failed reload/start/restart.
- `apply --record` now writes versioned YAML atomically after both successful
  and failed applies. Records include operation outcomes, omit content and
  secret fingerprints, and do not retain raw effect error messages. Tests cover
  failed applies and combined apply/record persistence failure.
- Extracted `skillet-smoke-fixture` from production host/CLI dispatch and moved
  its guest entrypoint to a standalone shell file. Cargo-reported artifact
  selection follows the invoked Skillet target/profile. The smoke runner
  verifies the fixture transfer and the installed generic/host binaries against
  the expected recorded hashes. CI includes Butane and helper paths, all-target
  formatting/Clippy/tests, extensionless shell helpers, and the Fedora
  container integration command.
- Local full workspace tests, strict all-target Clippy, formatting, ShellCheck,
  and the CI container integration passed. The beezelbot base phase applied
  twice; the repeat issued no service start/restart and the disposable container
  was removed. The container runtime needed SIGKILL after its 10-second stop
  timeout during cleanup; this did not fail the test.
- Fresh VM activation/reboot, host-profile acceptance, and retained-run recovery
  are unverified because this workstation has no `/dev/kvm`.

### Typed Podman volume-root ownership, 2026-10-04

- Added optional typed host mode and ownership to each bind-volume declaration.
  Podman applies these only to the mount root. UniFi now declares mode `0750`
  and numeric UID/GID `999` as part of its volume; other existing volumes leave
  ownership unspecified. Descendant data is not recursively changed.
- The focused Podman and UniFi tests passed. The full offline workspace test
  suite, strict all-target Clippy, formatting, and the documented beezelbot
  Fedora container integration passed. The integration applied twice; the
  second apply did not restart services. Podman needed SIGKILL after its
  10-second stop timeout while removing the test container.
- A regression test confirms the typed metadata does not change the existing
  Quadlet bytes. VM verification of actual volume ownership, descendants, and
  service restart behavior remains unverified because `/dev/kvm` is absent.

### Workstation-owned disposable provisioning state, 2026-10-04

- Moved Cloudflare ownership JSON, Tailscale pending-enrollment markers, and
  enrolled-device records from the CLI into
  `skillet_workstation::provisioning_state`. Filenames are unchanged. New
  journals include separate host/environment/instance identity fields; readers
  accept the prior JSON and hostname-only marker formats with exact identity
  checks. Writes are atomic and mode `0600`; reads and writes reject
  symlinks/non-regular files. Retrying with another VM identity fails closed.
- Workspace all-target tests, strict Clippy, and formatting passed. State tests
  cover private file mode, state round trips, symlink refusal, idempotent marker
  writes, typed identity conflict refusal, legacy state compatibility, and
  marker cleanup. The documented
  beezelbot Fedora container integration passed twice without a restart on the
  second apply; cleanup escalated to SIGKILL after its 10-second timeout.
- No provider resources or live VMs were changed. Full enrollment/cleanup
  acceptance remains pending; `/dev/kvm` is absent.

### Shared private UI provisioning plan, 2026-10-04

- Added `skillet_workstation::ui_provisioning` as the shared derivation for
  profile-declared Caddy sites and Cloudflare A/AAAA/CNAME records. Production
  and disposable VM delivery now use the same plan and explicit environment
  policy. It reads the services from the canonical host profile, including
  rendered aliases, without host-specific UI code in the delivery path.
- The three focused UI plan tests passed, followed by all workspace tests
  (including 33 workstation tests), strict all-target Clippy, and format check.
- `cargo run --offline --manifest-path skillet/Cargo.toml --bin skillet --
  test run beezelbot --phase base --image fedora:latest` exited 0. Both applies
  succeeded; the repeat issued no service start/restart. Podman needed SIGKILL
  after its 10-second stop timeout during test-container cleanup.
- This exercised derivation and the existing base container fixture only. No
  Cloudflare mutation, credential delivery, or live VM check was performed.
  `/dev/kvm` is unavailable on this workstation.

### Tailscale guest status parsing boundary, 2026-10-04

- Moved guest `tailscale status --json` interpretation from CLI orchestration
  into `skillet_workstation::tailscale`. The provider returns no addresses
  until its backend is running and rejects malformed or incomplete running
  responses; the CLI retains only remote invocation and bounded retry policy.
- All seven Tailscale provider tests passed, including running/non-running,
  invalid-address filtering, malformed JSON, and missing address arrays. The
  full workspace tests, strict all-target Clippy, and formatter check passed.
- The documented beezelbot container integration built its target executable
  but produced no runtime output for over 45 seconds. No matching Skillet or
  Podman worker appeared in the process listing; the command was interrupted.
  Treat this integration as unverified for this slice.
- No VM or live provider API was contacted. `/dev/kvm` remains unavailable.

### Shared Tailscale guest enrollment retry, 2026-10-04

- Moved the bounded retry loop into `skillet_workstation::tailscale` while
  keeping the guest SSH probe in the CLI. Empty status and transient probe
  errors retry until the supplied timeout; tests cover delayed success and
  timeout without sleeping.
- All 9 Tailscale provider tests passed. Workspace format, all-target tests,
  and strict all-target Clippy passed.
- The beezelbot Fedora base integration exited 0: both applies succeeded and
  the repeated apply issued no service start/restart. The disposable container
  needed SIGKILL after Podman's 10-second stop timeout during cleanup. This
  successful retry supersedes the stalled integration attempt recorded above.
- No VM or provider API was contacted. `/dev/kvm` remains unavailable.

### Fail-closed Tailscale enrollment probe, 2026-10-04

- Initial enrollment now propagates SSH/status command errors rather than
  interpreting them as an empty device state. The new regression test confirms
  a failed guest status command refuses enrollment even when stdout resembles
  a valid `NeedsLogin` response.
- The focused regression test, full offline workspace tests, strict all-target
  Clippy, and format check passed. The beezelbot Fedora base integration exited
  0; both applies succeeded, and the repeat issued no service start/restart.
  Podman needed SIGKILL after its 10-second stop timeout while cleaning up the
  disposable container.
- No live VM or provider API was used. `/dev/kvm` remains unavailable.

### Shared deferred credential-set delivery, 2026-10-04

- Added `skillet_vm::credential::install_set`, which validates the full
  duplicate-free credential set before any guest mutation and applies a single
  consumer/activation policy. Production and disposable Caddy flows install
  `caddy_sites` and `cloudflare_acme_token` as one deferred set, then activate
  Caddy after successful delivery.
- Credential delivery tests passed for stdin-only payloads, deferred
  activation, complete-set validation, duplicate refusal, and guest failure.
  Workspace formatting, all-target tests, and strict all-target Clippy passed.
- The beezelbot Fedora base integration exited 0: two applies succeeded, the
  repeat issued no service start/restart, and the disposable container was
  removed. Podman needed SIGKILL after its 10-second stop timeout.
- No VM credential delivery or live provider API was run; `/dev/kvm` is
  unavailable.

### Workstation-owned disposable Tailscale enrollment, 2026-10-04

- Moved the test VM enrollment transaction into
  `skillet_workstation::tailscale_enrollment`. The CLI supplies typed host,
  environment, instance, VM hostname, run directory, provider credentials, and
  verified guest transport. The workflow persists intent, reuses an existing
  enrollment, refuses failed status probes before auth-key creation, delivers a
  one-use key only after a successful empty observation, verifies the tagged
  device, and saves the ownership record before removing pending state.
- Four orchestration tests passed with fake guest transport and provider:
  existing enrollment, new enrollment/key delivery, failed-probe recovery
  state, and refusal of production policy. Full workspace tests, strict
  all-target Clippy, and formatting passed.
- The beezelbot Fedora base integration exited 0: both applies succeeded, the
  repeat issued no service start/restart, and the disposable container was
  removed. Podman needed SIGKILL after its 10-second stop timeout.
- No VM or live Tailscale API was contacted. `/dev/kvm` is unavailable.

### Workstream 3 ownership API audit, 2026-10-04

- Static search found no `/etc/subuid` or `/etc/subgid` reads outside the
  Podman adapter and no recipe reads of `CREDENTIALS_DIRECTORY`; account/NSS
  lookups remain in the system adapter. File, systemd, and Btrfs observations
  remain inside their declared core adapters.
- The ownership contract still has a concrete gap: file mutation accepts
  separate name-only owner/group arguments while directory mutation accepts
  the shared named-or-numeric `Ownership` type. A proposed broad core API
  migration was rejected by automatic review because it affects filesystem
  behavior across recipes. No source changes were made for that rejected
  migration. `/dev/kvm` is absent, so privileged ownership and mount checks
  remain unavailable.

### Workstation-owned non-UI credential delivery, 2026-10-04

- Moved production Pi-hole password reuse/use-or-create and Tailscale auth-key
  creation/delivery into `skillet_workstation::credential_delivery`. Disposable
  Pi-hole secret reuse/rotation now uses the same module. The shared
  `vault::SecretStore` and `VaultSecretStore` adapter also back Caddy token
  provisioning. The CLI now selects its typed workflow and constructs the
  verified transport.
- The workstation suite passed (66 tests), including missing/existing Pi-hole
  secrets, refusal when the guest already has an untracked secret, disposable
  reuse/rotation and inspection failure, and production-tagged Tailscale key
  delivery. Full workspace tests, strict all-target Clippy, and formatting
  passed.
- The documented Fedora Podman base integration exited 0: both applies
  succeeded; the repeat issued no service start/restart and the container was
  removed. Podman needed SIGKILL after its 10-second stop timeout.
- No production vault, live provider API, or named VM was used. Production
  credential acceptance remains unverified; `/dev/kvm` is unavailable.

### Workstation-owned persistent private UI provisioning, 2026-10-04

- Moved persistent Caddy provisioning into one workstation operation. It checks
  the host profile, resolves the tagged Tailscale device, builds the shared UI
  plan, reuses or mints a zone-scoped ACME token, migrates the prior production
  KeePass entry when present, reconciles owned DNS, installs both Caddy
  credentials before activation, and uses the existing verified guest
  transport. Failed encrypted vault persistence revokes the newly issued
  token. The CLI now supplies inputs and dispatches the operation.
- Fake store/provider/guest tests cover token reuse, issuance-before-DNS,
  legacy migration, vault conflict refusal, failed-save revocation, and
  deferred activation after the full credential set. Full workspace tests,
  strict all-target Clippy, and formatting passed (56 workstation tests).
- The beezelbot Fedora base integration exited 0: both applies succeeded; the
  repeat issued no service start/restart and the container was removed. Podman
  needed SIGKILL after its 10-second stop timeout during cleanup.
- No vault or live provider credentials were used here. Caddy certificate
  acceptance and Tailscale device lookup on a named production host remain
  unverified; `/dev/kvm` is unavailable.

### Workstation-owned disposable Caddy guest delivery, 2026-10-04

- Moved disposable Caddy credential-set installation, activation, per-name
  non-tailnet denial probes, and superseded-token revocation into
  `skillet_workstation::ui_provisioning`. Retry timing is bounded per hostname.
  Old tokens are retained until guest activation and every canonical UI/alias
  probe succeeds.
- Fake guest/provider tests cover deferred credential delivery, all-name probe
  arguments, revocation after success, and retaining older credentials when
  the denial response fails. Full workspace tests, strict all-target Clippy,
  and formatting passed (58 workstation tests).
- The beezelbot Fedora base integration exited 0: both applies succeeded; the
  repeat issued no service start/restart and the container was removed. Podman
  needed SIGKILL after its 10-second stop timeout during cleanup.
- No VM, vault, or live provider API was used. Live Caddy ACME/HTTPS acceptance
  remains pending because `/dev/kvm` is unavailable.

### Workstation-owned disposable Cloudflare UI transaction, 2026-10-04

- Moved disposable UI token issuance and DNS reconciliation into
  `skillet_workstation::ui_provisioning`. It persists intent before token
  creation, checks the vault snapshot immediately before issuing, saves token
  ID/expiry before DNS changes, and saves owned record IDs after reconciliation.
- Six UI provisioning tests passed, including write-ahead ordering, vault
  change refusal, and retaining token ownership when DNS reconciliation fails.
- The full workspace tests, strict all-target Clippy, and formatting checks
  passed (44 workstation tests in the workspace run).
- The documented beezelbot Fedora base integration exited 0: both applies
  succeeded; the repeat issued no service start/restart. Podman needed SIGKILL
  after its 10-second stop timeout during cleanup.
- Guest credential delivery, Caddy HTTPS acceptance, and live Cloudflare API
  behavior were not exercised here. `/dev/kvm` is unavailable.

### Workstation-owned disposable Cloudflare cleanup, 2026-10-04

- Moved disposable UI cleanup into `skillet_workstation::ui_provisioning`.
  Before provider mutations, it checks the test policy, typed VM identity,
  deterministic token/marker names, configured zone, and current relative UI
  namespace. It removes marker-owned DNS, revokes disposable and cleanup
  tokens, then removes the journal. Failures leave ownership state retryable;
  malformed and symlinked state paths are refused.
- Cleanup tests cover successful revocation and journal removal, repeated
  cleanup with no journal, identity mismatch before mutation, and DNS failure
  retaining the journal. State tests cover regular-file presence/removal and
  symlink refusal. The full workspace tests, strict all-target Clippy, and
  formatting checks passed (48 workstation tests).
- The beezelbot Fedora base integration exited 0: both applies succeeded; the
  repeat issued no service start/restart and the container was removed. Podman
  needed SIGKILL after its 10-second stop timeout during cleanup.
- No VM or live Cloudflare API was contacted. `/dev/kvm` is unavailable.

### Workstation-owned disposable Tailscale cleanup, 2026-10-04

- Moved test-device cleanup into `skillet_workstation::tailscale_enrollment`.
  The operation validates the disposable environment and typed host/instance/
  VM hostname, verifies ownership journals, asks the provider to remove only
  the recorded tagged device, and removes recovery files after provider success
  or an already-absent device response. Provider errors retain the journal.
- The workstation crate tests passed (51 tests), including provider failure
  retry, recorded-device identity verification, local journal cleanup, and
  identity mismatch refusal before provider calls. Full workspace tests,
  strict all-target Clippy, and formatting also passed.
- The beezelbot Fedora base integration exited 0: both applies succeeded; the
  repeat issued no service start/restart and the container was removed. Podman
  needed SIGKILL after its 10-second stop timeout during cleanup.
- No VM or live Tailscale API was contacted. `/dev/kvm` is unavailable.

### Manifest-backed disposable provisioning transport, 2026-10-04

- Removed the disposable provisioner's call through the `test-vm` compatibility
  wrapper and its parser for legacy `run.conf`. It now loads the typed run
  manifest, holds the per-run lock, uses its recorded SSH target, and validates
  the expected running domain before and after each guest operation.
- Destroy's provider cleanup callback now receives the validated run identity
  from the lifecycle orchestrator, checks it against the CLI request, and
  derives the cleanup journal path from that recorded identity.
- Extracted `OwnershipCheckedTransport` from readiness so both readiness and
  workstation provisioning use the same pre/post ownership-check contract.
  Transport tests cover both checks around execution/upload and report ownership
  loss after a remote operation.
- `cargo fmt --all -- --check`, `cargo test --workspace --all-targets --offline`,
  and `cargo clippy --workspace --all-targets --offline -- -D warnings` passed.
  The workspace suite includes 66 workstation tests.
- `cargo run --offline --bin skillet -- test run beezelbot --phase base --image
  fedora:latest` exited 0. Both applies succeeded and the repeat issued no
  service start/restart; Podman needed SIGKILL after its 10-second stop timeout
  during cleanup.
- No named VM or production vault/provider was used. `/dev/kvm` is absent, so
  named-VM delivery, cleanup, and production credential acceptance remain
  unverified.

### Unified typed file ownership API, 2026-10-04

- File and directory mutation APIs now accept the same `Ownership` value for
  optional named or numeric UID/GID. Local files and directories resolve named
  identities consistently, while numeric IDs do not require a matching NSS
  account. Existing metadata omitted from an ownership request is preserved.
- Recorder operations serialize this common ownership value; diagnostic
  recording schema is now version 2. Version 1 output remains historical and
  is not rewritten.
- Added local filesystem tests for numeric ownership and idempotent repeat
  apply, plus a numeric comparison test that does not perform NSS lookup.
  Existing shared mutation contract tests continue to exercise both the local
  and fake file adapters.
- `cargo fmt --all -- --check`,
  `cargo test --workspace --all-targets --offline`, and strict all-target
  Clippy passed. The beezelbot Fedora base integration exited 0: both applies
  succeeded, the repeat issued no service start/restart, and the disposable
  container was removed. Podman needed SIGKILL after its 10-second stop
  timeout during cleanup.
- Named-VM ownership/mount acceptance remains unverified because `/dev/kvm`
  is unavailable on this workstation.

### Standalone KeePassXC unlock, 2026-10-04

- Added `skillet secret unlock` to verify the configured KeePassXC database
  and establish the existing three-hour session-keyring cache without starting
  host or VM provisioning. `--database` and `--key-file` override the defaults.
- The command exits with an error if the vault opens but the cache cannot be
  established. CLI parsing tests cover the default path and both overrides;
  the vault cache tests cover the three-hour expiry and the cache result.
- `cargo fmt --all -- --check`, offline workspace all-target tests, and strict
  offline all-target Clippy passed. The beezelbot Fedora base integration
  exited 0: both applies succeeded, the repeat issued no service start/restart,
  and Podman removed the disposable container after its stop timeout.
- Interactive validation against the user's vault was not run because the
  password must be entered by the user.

### Retained clamps smoke VM readiness and fixture, 2026-10-04

- The retained `clamps-test-smoke` VM was running but its local run state was
  not marked ready. The first readiness attempt reached signed boot and base
  apply, then found `uv` missing from the cloned dotfiles Brewfile. Installed
  the missing dependency inside the disposable VM with its existing Brewfile;
  no workstation packages were installed.
- Retried `cargo run --offline --bin skillet -- test vm ready clamps smoke`;
  it passed signed boot, base apply, Homebrew bundle, and user-environment
  checks. `cargo run --offline --bin skillet -- test smoke clamps` then passed
  all fixture cases, including its reboot phase. Guest snapshots and journals
  are under `/var/lib/skillet-smoke/`; the VM remains running for inspection.
- Vault-backed Caddy/Cloudflare provisioning was not attempted. Although the
  user unlocked the vault interactively, the assistant execution process could
  not read that session keyring entry and has no interactive password input.
  No provider mutations were made by this attempt.

### Fresh disposable UI and roadmap acceptance, 2026-10-04

- After the environment-scoped vault paths were corrected, a fresh
  `clamps-test-generic-ui` VM completed create, signed readiness, and
  `test vm provision clamps generic-ui --with-ui`. Provisioning used the test
  vault entries, enrolled the disposable VM in Tailscale, reconciled owned
  Cloudflare DNS, delivered credentials, and activated Caddy.
- Guest Caddy logs confirmed successful Let's Encrypt staging ACME issuance
  for every declared UI name. The in-guest HTTPS loopback denial probes returned
  the expected 403 for each name. The fixture smoke passed, including its
  failure-recovery and reboot cases. Destroy removed the journaled DNS/token
  and Tailscale resources before deleting the VM. No production credential or
  production issuer was used.
- Local validation on this runner: `cargo fmt --all -- --check`, strict
  all-target Clippy, and all workspace/all-target tests (244 passed) passed for
  the configured musl target. The CI integration command
  `cargo run --bin skillet -- test run beezelbot --phase base --image
  fedora:latest` passed both applies; repeat apply caused no service
  start/restart. Workflow-wide ShellCheck and
  `bash ublue/butane/tests/bootstrap.sh` passed. A supplementary GNU-target
  suite and integration also passed. The integration container needed SIGKILL
  after its 10-second stop timeout.
- At this checkpoint, retained-host repeat apply, live process/network/storage
  assertions, credential rotation, and post-rotation reboot were outstanding.
  They were completed in the following retained-VM acceptance entry. Remaining
  live gaps are listed there.

### Retained clamps VM apply, storage, and repeat-apply acceptance, 2026-10-04

- Host-context verification confirmed `/dev/kvm` and the running retained
  `clamps-test-smoke` VM. `test vm ready clamps smoke` passed, including signed
  boot, captured-binary delivery, base apply, and user-environment checks.
- `test vm provision clamps smoke` completed twice after one manually
  interrupted attempt. The successful retries enrolled/verified the test VM in
  Tailscale, delivered Pi-hole credentials, and completed the declared clamps
  application. No Caddy or Cloudflare operation was requested in this run.
- The fixture smoke passed after provisioning, including pre-reboot failure
  recovery and post-reboot checks. `test vm status clamps smoke` confirmed the
  recorded domain remained running and owned after the cycle.
- Guest inspection through `test vm ssh` confirmed `/var/lib/data` is the
  Btrfs `data` subvolume mounted from the VM disk; Podman graph storage and
  Pi-hole, Syncthing, Tailscale, and UniFi use the expected paths under it.
  Pi-hole and Syncthing use the bridge network; Tailscale and UniFi use host
  networking. UniFi's container user and data-root ownership resolved to the
  declared numeric identity. All four service containers were running, and
  UniFi reported healthy.
- A further full provisioning apply left the recorded Podman start timestamps
  unchanged for all four service containers, confirming no restart on repeat.
- `test vm provision clamps smoke --rotate` succeeded. Pi-hole's container
  restarted with the new generated test credential; Syncthing, Tailscale, and
  UniFi start times did not change. A normal apply afterward left all four
  start times unchanged. After another fixture reboot, all four services and
  the fixture container were running, the encrypted Pi-hole credential file
  was present, and `skillet-full-apply.service` reported `Result=success`.
- For the ownership check, created a temporary child with UID/GID `12345:12345`
  and mode `0600`, then changed only its managed UniFi volume root to
  `12345:12345`/`0700`. Host apply restored the volume root to `999:999`/`0750`
  and preserved the child's UID/GID/mode. The temporary file was removed,
  UniFi was healthy, and `systemctl --failed` was empty afterward.
- At this checkpoint, controlled interrupted recovery and legacy-manifest
  import remained open. Both passed in the following acceptance entry.
  Production delivery/renewal and outside-tailnet denial remain separate
  deferred acceptance.

### Legacy manifest import and interrupted provisioning recovery, 2026-10-05

- Legacy import: on the running retained `clamps-test-smoke` VM, temporarily
  moved the current `vm.json` aside and ran
  `skillet test vm ready clamps smoke --verbose`. Skillet read the legacy
  `run.conf`, validated its UUID and disk against the live libvirt domain,
  imported the state, reapplied signed-boot/readiness checks, and returned
  success. The resulting `vm.json` was mode `0600`, phase `ready`, and retained
  the captured/deployed artifact hashes. `run.conf` had the same SHA-256 before
  and after; the original manifest backup was removed after verification.
- Interrupted recovery: created the disposable `clamps-test-recovery` VM on
  port 2202 and completed readiness. Started
  `skillet test vm provision clamps recovery --verbose`, then sent Ctrl-C only
  after `tailscale-pending` existed. Before and after interruption the marker
  was mode `0600` with the expected test host/environment/instance identity;
  `tailscale.json` was absent and the VM manifest remained `ready` with the
  same UUID. The command exited on interruption without removing ownership
  state.
- Retried the same provision command. It delivered the Tailscale credential,
  completed full service apply and enrollment, wrote `tailscale.json`, and
  removed `tailscale-pending`. `skillet test smoke clamps --instance recovery`
  passed all fixture cases, including reboot. `skillet test vm destroy clamps
  recovery --verbose` removed the journaled Tailscale ownership and disposed
  the VM. A final VM list showed only the retained `clamps-test-smoke`; its
  libvirt domain and disk were untouched.
- No production credentials, production DNS, or Cloudflare APIs were used for
  this recovery check. Production delivery/renewal and outside-tailnet denial
  remain deferred from the refactoring gate.


### Native fleet SMTP provisioning, 2026-10-09

- ucore-images commit `3223d48` adds Postfix and `cyrus-sasl-plain` to the common
  image, initially disabled. The previously published common image was inspected
  and lacked both packages. Package availability was verified in a disposable
  Fedora image; the signed uCore image rebuild remains an operator step.
- Passed `cargo fmt --all -- --check`, pedantic workspace Clippy, all 323 workspace
  tests, Fedora beezelbot base integration (repeat apply issued no service
  start/restart), Butane bootstrap regression tests, and Ruff check/format for
  the native acceptance fixture. These checks require no provider credentials.
- Production `secrets check --host clamps --environment production` passed:
  7 required checked, 0 missing/invalid, 0 unused, including SMTP sender/custom
  fields. This validates presence/formats, not Mailjet permissions or sender DNS.
- Ran `crates/smtp/tests/native_acceptance.py` against the Cargo-reported musl CLI
  in fresh disposable Fedora systemd containers with `--network none` and
  synthetic credentials/addresses. Capture and production-policy runs passed;
  both containers were removed. No provider APIs or external email were used.
- Actual Postfix accepted host sendmail submission, preserved the recipient and
  queued message across stop/apply-start, and delivered to the loopback capture
  sink after an upstream outage. Repeated apply preserved the Postfix PID.
  Credential preparation regenerated a deleted volatile map. The production
  map was root-owned mode `0640`, under root/Postfix-group mode `0750`; a query
  under the Postfix worker identity verified backend access.
- With production policy and a synthetic upstream that did not offer STARTTLS,
  Postfix retained the queued message and sent no AUTH, MAIL or message content.
  Sender canonical rewriting preserved the recipient. This is not acceptance
  of provider authentication or certificate validation against a TLS server.
- Pending: rebuilt uCore VM with enforcing SELinux, boot/reboot/rebase map and
  queue persistence, non-loopback access rejection, certificate/authentication
  failures, explicit Mailjet/Gmail delivery with SPF/DKIM/DMARC inspection, and
  UniFi recovery-email configuration. Bridge clients and queue-age/send-failure
  metrics are separate remaining implementation slices; unit health is declared.


### Rebuilt uCore SMTP capture acceptance, 2026-10-09

- [Image workflow 37916306725](https://github.com/gbagnoli/ucore-images/actions/runs/37916306725)
  succeeded for ucore-images `3223d48`. Created the owned disposable
  `clamps-test-smtp` on port 2202; UUID
  `59878d4b-8095-4ebb-81e9-dc9e4658914d`. The retained smoke VM was untouched.
  Signed clamps boot/readiness passed; the guest contained
  `postfix-3.10.14-1.fc44` and `cyrus-sasl-plain-2.1.28-35.fc44`.
- Fresh activation exposed missing package `/var` state on ostree. Skillet now
  initializes the full packaged queue directory layout, PID directory and
  `/var/lib/postfix` with package ownership/modes before confined startup, then
  restores security labels. Initializing only the queue root was insufficient:
  confined startup could not initialize all remaining directory metadata.
- Capture-only delivery used `test vm provision clamps smtp --smtp-only` without
  vault/provider access. With SELinux enforcing, native Postfix and credential
  preparation started, host sendmail queued a synthetic message, and connections
  to the guest's non-loopback IPv4 address on port 25 were rejected.
- Removed the volatile map, rebooted through `test vm reboot`, and ran owned
  readiness. The encrypted credential survived, boot regenerated the map, and
  the synthetic message persisted and delivered to a temporary loopback sink.
  The first observation captured a transient maildrop ID; subsequent checks
  waited for the finalized deferred ID before comparing identities.
- Exercised signed common-image rebase and return to signed clamps. For the
  direct common check, temporarily changed `/etc/ucore-bootstrap-image` to the
  common image and restored it before returning. Disabling bootstrap alone is
  insufficient because the base unit requires it and can start it again.
  Confirmed actual signed common boot, unchanged finalized queue ID, regenerated
  map, enforcing SELinux, and successful retry. Signed clamps readiness passed
  after restoring its bootstrap target. All guest assertions used the owned
  `test vm ssh` interface; reboot and readiness used the Rust lifecycle owner.
- Local checks passed: formatting, pedantic workspace Clippy, 324 workspace
  tests, Fedora base repeat-apply integration, and Ruff check/format. Both native
  fixture policies additionally passed after deleting package queue/data state
  inside isolated disposable containers; both containers were removed.
- After returning to signed clamps, updated both guest binaries to the current
  fix and repeated capture provisioning. Confirmed the restored image/target,
  empty queue, retained encrypted credential, and unchanged Postfix PID on repeat
  apply. Disposed `clamps-test-smtp`; final VM list retained only the running
  `clamps-test-smoke` on port 2201.
- No real provider credential or external email was used. Production credential
  map access and certificate/authentication failures under enforcing SELinux,
  Mailjet/Gmail delivery, sender-domain verification and UniFi SMTP settings
  remain pending. Bridge clients and queue-age/send-failure metrics remain
  implementation follow-ups in `plan/CLAMPS-EMAIL.md`.

## 2026-10-09 — live Mailjet relay and Gmail receipt

- Created fresh owned `clamps-test-mailjet` on native `qemu:///session`, SSH port
  2202. Signed uCore boot and base readiness passed; retained smoke VM untouched.
- Explicit `--smtp-only --live-smtp` provisioning used cached KeePass access and
  shared encrypted credential delivery. Normal VM provisioning remains capture-only;
  the override does not change VM environment or enable other production services.
- Submitted one operator-authorized message. Initial delivery deferred because
  the compatibility CA symlink was absent and the SMTP worker could not read
  RAM credentials with the generic SELinux label. TLS policy prevented plaintext
  fallback. Fixed the extracted trust-bundle path and runtime credential labeling,
  updated both guest binaries, and retried the original queue entry without
  submitting a duplicate.
- Mailjet accepted the original message over verified TLS with SMTP authentication.
  Operator confirmed Gmail receipt. SELinux remained enforcing; credentials have
  `postfix_etc_t`, root/Postfix ownership and restricted Unix permissions. Queue
  drained. Encrypted credential preparation recreated the deleted RAM map with
  the correct label. Restarting the prerequisite stopped its dependent Postfix unit;
  apply recovered it. A subsequent ordinary repeat production apply preserved
  Postfix PID and empty queue.
- Local checks: 328 workspace tests, formatting, pedantic Clippy, Fedora base
  repeat-apply, and Ruff check/format passed. Isolated native capture and
  production-policy fixtures passed from absent mutable package state; configured
  CA bundle exists, and an upstream without STARTTLS receives no credentials/mail.
- SPF/DKIM/DMARC headers, explicit invalid-certificate/authentication cases, and
  UniFi recovery-email integration remain unverified. No additional provider
  messages were submitted. The disposable Mailjet VM and fixture containers were
  removed after acceptance; provider secrets/private sender details are not recorded.

## 2026-10-09 — caller-selected Tailscale exit-node configuration

- Clamps declares production exit-node advertisement. Production delivery wraps
  its one-use key with resolved routing policy in a versioned encrypted payload;
  disposable delivery explicitly disables advertisement. No hostname-based
  environment inference, new vault entries, or control-plane ACL mutations.
- Raw retained credentials remain readable with advertisement disabled;
  production redelivery activates the declared policy. Only the decoded key is
  delivered to the Podman secret. Invalid/unknown payload versions fail safely.
- Retained host networking, state, capabilities and `TS_AUTH_ONCE=true`.
  Quadlet health readiness orders native `tailscale set` after CLI availability,
  so persisted preferences converge on service startups as well as first join.
  Explicit false withdraws previous advertisement. Existing shared IPv4/IPv6
  forwarding settings already enable routing; no image changes were needed.
- Formatting, pedantic Clippy, all 331 workspace tests and Fedora base repeat-apply
  passed. Installed Podman 6.1 Quadlet compiler accepted a focused directive
  fixture for both true and false, including healthy notification and the native
  post-start preference command. Fixtures did not start containers or enroll nodes.
- Live VM/client routing was intentionally omitted by operator decision, rather
  than recorded as passing. Production tailnet exit-node approval and client
  selection remain operator deployment steps. Retained smoke VM was not modified.


## 2026-10-09 — read-only host baseline audit

- Used the owned `test vm ssh clamps smoke` transport for bounded read-only
  inspection of the retained VM. No reapply, reboot, service or account changes.
- SSH server syntax and client configuration parsing passed. Effective key-only
  authentication, root policy, forwarding and SFTP match the public Chef role.
  SSH service enabled/active; home and Ignition key permissions appropriate.
- Sudo syntax passed. Base uCore sudo-group rule grants passwordless access,
  independently of the VM override. This differs from Chef's default password
  requirement. Production forced-password-change behavior is removed by VM
  staging and was not accepted here.
- Eternal Terminal installed/enabled/active with dual-stack TCP 2022 listeners;
  an end-to-end ET client session and physical firewall access were not tested.
- Giacomo UID/GID is 1001, versus Chef's declared 1000; Core owns 1000. Live
  user authorized_keys contains seven keys in addition to the Ignition file;
  no key material or password hashes copied into this record.
- Brew and dotfiles oneshots succeeded and their markers exist. Installer `-V`
  explicitly skips Vim plugins; plugin installation remains deferred.
- SELinux enforcing, auditd active/enabled, both forwarding sysctls set to one.
  OS-hardening placeholder and observed login-policy differences remain open.
  WOL installed; private target shortcuts and actual wake-up were not tested.
- Source comparison confirmed identical image/Skillet SSH and sysctl files.
  Findings and ordered follow-ups: `../plan/CLAMPS-BASELINE-AUDIT.md`.


## 2026-10-09 — explicit administrative access finalization

- Operator accepted UID 1001 and selected temporary passwordless provisioning,
  followed by password-required sudo and first-login password change.
- Shared guest/host CLI now offers `access finalize --user <account>`; base apply
  never invokes it. New production Butane inputs no longer run early automatic
  expiry. Existing install media must be regenerated; installed legacy expiry
  units require explicit retirement. No retained VM or production account changed.
- Finalization validates sudo policy, installs the account's PASSWD override and
  expires its existing password. Root-only intent/completion state and a lock
  support retry without expiring a password already changed by the operator.
- Formatting, pedantic Clippy, 338 workspace tests, Fedora base repeat-apply and
  all eight bootstrap regressions passed. CI unit coverage includes command
  parsing, one-time expiry, expiry failure/retry, interrupted recovery preserving
  a changed password, invalid journal rejection and account-name validation.
- An isolated Fedora container with native sudo/shadow tools passed temporary
  passwordless access, final expiry, passwordless rejection, new-password sudo
  acceptance, repeat finalization preserving password age, and sudo syntax.
  Synthetic passwords only; fixture removed. No workstation packages installed.
- Interactive first-login password change over SSH/console on a fresh uCore
  install remains unverified. Later workstation delivery currently assumes
  passwordless sudo; finish it first, then use interactive sudo/root administration.


## 2026-10-10 — TPM/boot capability audit

- Used the owned retained `clamps/smoke` SSH transport for read-only package,
  boot-layout and deployed-initramfs inspection. No guest state mutation,
  reboot, credential delivery, enrollment or formatting.
- Deployed uCore: Clevis 21, cryptsetup 2.8.8, dracut 108, systemd 259.8 with
  TPM2 support, TPM2 tools 5.7. Initramfs includes Clevis TPM2, cryptsetup,
  systemd TPM token plugin and Btrfs. Boot entries use separate kernel/initrd;
  EFI runtime and TPM devices absent in the existing BIOS VM. ukify and
  systemd-measure were not found; signed PCR policies are not configured.
- Workstation: KVM present; swtpm 0.8, QEMU 10.1, libvirt 11.10, edk2 OVMF
  installed. q35 domain capabilities advertise EFI/Secure Boot and emulated
  TPM2. Secure Boot firmware and enrolled-key NVRAM template files exist.
  No physical TPM device exposed. No workstation packages installed.
- Reviewed current CoreOS/Clevis/systemd upstream documentation. Native TPM
  encryption and signed-PCR boot integrity are distinct guarantees; protection
  scope choice remains pending. Initial FCOS image initramfs, PCR banks, actual
  UEFI/Secure Boot/MOK startup and encrypted rebase/rollback are unverified.
- Updated storage design and TPM plan. No encrypted profile or VM was created;
  current install templates and both repositories' runtime code are unchanged.

## 2026-10-11 — protected header backup and native TPM-loss recovery

Native `qemu:///session`, fresh `clamps / header-recovery` (SSH 2202), recovery
clone `clamps / tpm-loss` (2203). The existing `clamps / smoke` VM on 2201 was
preserved. No workstation packages or physical disks/TPMs were changed.

Passed:

- Fresh TPM-profile install reached signed uCore and base/user readiness.
- `test vm recovery-key clamps header-recovery` persisted the independent key,
  volume UUID and verified `root-luks.header` attachment in the encrypted vault.
  Repeating it left the encrypted vault bytes unchanged.
- The archived header was restored onto a new 64 MiB tmpfs regular-file fixture;
  the archived passphrase unlocked it. The fixture and plaintext inputs were removed.
- A stopped disk copy received independent TPM/NVRAM and an unlogged console.
  The fresh TPM failed automatic unlock and reached the passphrase prompt;
  the vault passphrase booted the same encrypted volume.
- Explicit re-enrollment verified the new TPM before deleting the old binding,
  retained the independent recovery slot, and saved a separate clone header.
- Two unattended cold boots preserved volume identity and the flushed data
  sentinel, with exactly two keyslots. Repeating completed recovery left vault
  bytes unchanged and introduced no additional slots.
- The original TPM still unsealed its original key and unlocked its unchanged
  volume. Its header archive matched the pre-clone hash throughout recovery.
- Both owned recovery VMs, disks, TPM/NVRAM and run artifacts were disposed.
  Vault archives remained unchanged; the original smoke VM remained running.

Driver: `cargo run --release -p skillet_workstation --example tpm_recovery --
../butane clamps header-recovery tpm-loss 2203 ACTION`, with `clone`, `unlock`,
`rebind`, `verify` in order. Usage is in the Skillet README. Clone preflight
allows known readiness evidence but rejects provider journals, containers,
Podman secrets and delivered encrypted credentials.

Local checks passed: formatting, pedantic workspace Clippy, all 363 workspace
and example tests, ShellCheck for the three recovery helpers, and Fedora
`test run beezelbot --phase base --image fedora:latest` (both applies succeeded;
repeat apply issued no service start/restart). Routine CI uses fixture KDBX and
fake transports; this live run used the cached vault unlock.

Still unverified: physical TPM/firmware compatibility and rescue installation,
Flatpak encrypted-VM acceptance, offline-network and remaining boot-policy /
update / rollback matrix cases. A header backup is not a service-data backup.


## 2026-10-11 — physical installation media

- `skillet install prepare HOST` selects an explicit whole-disk by-id identifier,
  private bootstrap key/hash, and independent plain/TPM root profile. It leaves
  the committed VM `/dev/vda` template unchanged and never writes a block device.
- Real FCOS 44.20260913.3.2 x86_64 live ISO downloaded and signature-verified by
  the existing CoreOS installer container. Plain and TPM USB ISOs generated
  successfully using disposable access inputs; TPM used a disposable DER
  certificate, not an enrolled hardware key.
- Extracted both ISOs with `iso ignition show`, recursively decoded their merge
  payloads, and verified the embedded destination-Ignition digests. Destination
  storage selected the requested by-id disk; plain retained raw Btrfs and TPM
  selected LUKS2 -> `/dev/mapper/root` -> Btrfs with networkless Clevis policy.
  Verified private output-directory and Ignition permissions and replaced access
  inputs without printing credential values.
- Full destination payload exceeded CoreOS's 256 KiB embedding limit. The
  implemented flow embeds only the live helper/policy, operator public key and
  payload digest; destination Ignition is transferred over verified SSH or
  separate data media and verified in root-only live tmpfs before installation.
- CI/local checks: fmt, pedantic Clippy, 370 workspace/all-target tests, Fedora
  base integration (two applies, no repeated service starts), ShellCheck,
  all eight bootstrap regressions and isolated hardware-helper refusal tests
  passed. CI now lints the live helper and rejects mismatched payloads/absent
  target disks without vault/provider access or host block-device exposure.
- Native `clamps / physical-regression` on port 2202 booted the unchanged
  `/dev/vda` installation, accepted SSH/binary delivery and reached signed
  bootstrap. Initial readiness was paused to inspect slow image-layer downloads;
  one retry lost SSH during a bootstrap reboot. The following retry reached
  base/user-environment apply and temporarily received SSH connection resets.
  After a quiet interval and retry, full readiness passed with recorded phase
  `Ready`, including base apply, user environment and artifact verification.
  Private evidence was retained before disposing of this regression VM.
- Unverified: booting the new USB ISO itself, actual S13 disk installation,
  physical TPM/Secure Boot/MOK enrollment, LAN and production cutover. See
  [the physical runbook](../../butane/HARDWARE.md). Existing smoke VM was not modified.


## 2026-10-11 — boxy replacement host/boot slice

- Source inventory: `roles/boxy.rb` and the default cookbook includes. Shared
  services selected by canonical `beelzebot`: Pi-hole, host-network Tailscale,
  Syncthing, caller-selected Syncthing-only btrbk, DDNS, Datadog and SMTP;
  generic Caddy exposes only the declared UIs. UniFi is not selected.
- Operator explicitly authorized removing the misspelled profile/package without
  compatibility. At that time commands and CI used `beelzebot`; earlier log entries
  retain the command spelling actually executed. No vault or manifest migrated.
- Local: all 372 workspace/all-target tests, formatting, strict pedantic Clippy,
  Fedora `test run beelzebot --phase base --image fedora:latest` (two applies,
  no repeated starts/restarts), ShellCheck, nine bootstrap regressions and both
  guarded hardware-helper refusal cases passed. Routine checks used no vault,
  provider or hypervisor credentials.
- ucore-images: YAML parsing, Pi-hole DNS mask and serialized common-before-host
  workflow assertions passed. The recipe change is committed; its rebuilt remote
  image/CI has not been checked. The new Butane template also masks resolved
  at day zero so the older correctly named image can boot with this policy.
- Native named run: `test vm create beelzebot migration --port 2202`, plain root,
  `/dev/vda`, existing verified FCOS image; the clamps smoke VM was preserved.
  Strict compilation and decoded destination Ignition assertions passed for
  canonical host/image, resolved mask, full-apply credentials and disk layout.
  Captures were built from the working tree before commit `13961a1`; its manifest
  records the previous HEAD. Recorded hashes bind the delivered artifacts.
- Signed boot and binary delivery reached the base/user-environment stage;
  full base/user readiness passed. `test smoke beelzebot --instance migration`
  passed namespaced fixture convergence/failure/recovery checks, repeat apply,
  reboot/persistence and final readiness. This was fixture mode, not full declared
  application acceptance. The native run remains `Ready` on SSH port 2202 for
  the next slice; final manifest/status/journals and command logs are preserved
  privately at `/tmp/beelzebot-migration-evidence`.
- Vault-dependent audit could not unlock: `secrets check --host beelzebot
  --environment test` returned `reading database password from terminal: No such
  device or address`; the cache was unavailable in this process. No provider
  mutation, production identity, DNS publication or real service-data transfer.
  Full application/provider acceptance remains pending an operator unlock.
- Remaining parity: private Pi-hole v6 DNS configuration delivery, boxy's subnet
  routing/acceptance/SNAT policy, private cross-host UI/probes, source data/ACLs,
  physical deployment and cutover. See `../plan/JOEY-MIGRATION.md`.


## 2026-10-13 — native host networking (local validation)

- Shared caller-selected wired/Wi-Fi configuration and encrypted production
  delivery implemented. Clamps declares both; other callers and disposable
  provisioning retain DHCP. Network input is separate from full application.
- Injected tests cover address/subnet/field validation, private error handling,
  DNS order, Wi-Fi escaping, metadata, fresh live staging, boot autoconnect,
  repeat preparation, retained DHCP recovery, host binding and test-policy refusal
  before any production vault read. The phase rejects diagnostic recording.
- Actual `nmcli` 1.54.3 offline parser accepted both fixture keyfiles, including
  byte-encoded SSID and escaped PSK, and retained IPv4/DNS/security policy through
  a consumer roundtrip. No live NetworkManager connection was loaded or activated.
- Local checks passed: workspace formatting, strict pedantic Clippy, 433
  workspace/all-target tests (five routine ignores), explicit offline consumer
  test, static musl release builds, and Fedora `test run joey --phase base
  --image fedora:latest`: both applies succeeded without repeated service starts.
- Operator-unlocked production vault audit: 10 required entries checked,
  zero missing/invalid, zero unused. Separate in-memory typed validation passed
  for host/subnet/Wi-Fi settings and confirmed loopback as dns2 on both
  interfaces. No private network values, SSID or key were printed or persisted
  in diagnostic artifacts; the temporary verifier source was removed.
- No production network configuration was delivered or activated. Generic/host
  binary deployment, image Wi-Fi support, real systemd boot ordering, static
  address adoption, physical Wi-Fi association, LAN/Tailscale reachability and
  reboot recovery remain unverified. See `../plan/HOST-NETWORKING.md`.


## 2026-10-13 — documentation ownership and archive reconciliation

- Main Skillet README reduced to build, brief testing and numbered physical
  installation steps. Module operating instructions now live with their crate;
  Tailscale/TPM use focused pages under their existing owners. VM instructions
  have one crate guide; Butane documents compiler inputs and the hardware helper.
- Current plans retain unfinished work/acceptance; completed workstreams and
  previous milestone versions are archived. Designs retain decisions and
  constraints. The historical acceptance body and archived plan bodies were
  compared against commit `32eaea3`: observations/commands/dates were preserved,
  with only link rebasing and archive banners. No test was marked passed merely
  because its implementation or a different backend had evidence.
- Local validation: Markdown files/anchors checked, eight documented CLI help
  groups verified, generated secret-checklist equality, formatting, strict
  workspace Clippy, 433 workspace/all-target tests (five routine ignores), and
  Fedora base repeat apply passed. Repeat apply issued no service start/restart.
- Documentation metadata links changed; runtime behavior did not. No vault,
  provider, VM lifecycle or physical-host operation was performed by this cleanup.
  Remote CI and existing parked live acceptance remain separate open checks.

## 2026-10-13 — shared binary build identity

- Generic, clamps and joey binaries reported the same shared release/revision
  with their own executable names; guest base apply logged that version.
- Release version is centralized in `[workspace.package].version`; vergen-gix
  captures revision/dirty state with build-only Rust Git dependencies.
- An isolated temporary repository exercised the actual build script/version
  module: clean checkout, tracked dirty edit, restored source, new empty commit,
  packed refs, empty commit after packing, detached HEAD and removal of `.git`.
  All incremental rebuild checks passed without `cargo clean`; archives reported
  `git.unknown`. No production repository refs were mutated by this probe.
- Formatting, strict workspace Clippy and 437 workspace/all-target tests passed
  (five routine ignores). Fedora joey base repeat apply passed with no repeated
  service start/restart. Physical binaries were not deployed by this change.

## 2026-10-13 — production deployment before apply

- Added `deploy --host HOST --target USER@HOST`; remote apply deploys first by
  default, with `--no-deploy` restricted to remote use. Both paths print versions;
  standalone deployment has no vault or service activation dependency.
- Physical and VM updates share Cargo-reported artifact selection and verified
  per-executable atomic delivery. VM run guards/capture evidence are preserved.
  Uploaded bytes/root ownership/mode are checked before promotion, SELinux labels
  are restored, and both installed hashes and versions are checked. A failed
  partial pair prevents apply and retry converges the remaining executable.
- Local checks passed: formatting, strict workspace Clippy, 445 workspace/all-target
  tests (five routine ignores), deploy/apply CLI help, and Fedora joey base repeat
  apply with no repeated service start/restart. Stateful fake transport tests
  cover both files, corrupt staging, partial replacement/retry, no-op delivery,
  profile mismatch before build/upload, and retained VM disposal guards.
- Live deployment to physical clamps and native/Flatpak VM update were not run.
  The last read-only SSH probe to the physical host timed out; mock delivery and
  container baseline results do not establish real SSH/SELinux deployment acceptance.

## 2026-10-13 — clamps physical networking (operator report)

- After deployment-before-apply was implemented, the operator reported that
  provisioning worked and wired/Wi-Fi were correctly configured on physical
  clamps. Wi-Fi connectivity was also exercised successfully.
- This establishes operator-observed physical interface configuration and
  wireless connectivity; no independent guest diagnostics were captured here.
  Exact DNS order/outage behavior, route metrics/permanent MAC, preparation
  ordering, repeat apply and another unattended reboot were not reported and
  remain explicit networking acceptance checks. Application migration, client
  access and TPM update/recovery checks are separate.

## 2026-10-14 — clamps recovery cleanup (operator report)

- Operator confirmed completion of the supplied physical cleanup procedure:
  verified independent vault recovery/header before removal, removed the
  temporary short LUKS passphrase, retained the TPM binding, reran Skillet
  recovery provisioning to verify the retained key and refresh the vault header,
  backed up/synced the updated vault, and confirmed unattended reboot.
- This is operator-reported acceptance on the stock disk, not an independently
  captured diagnostic run. Networkless cold boot, an approved OS update/rollback,
  physical rescue/TPM replacement and final-disk acceptance remain separate.

## 2026-10-14 — clamps signed update and update timers (operator report)

- Operator confirmed successful rebase/reboot. Posted status shows signed
  `ucore-clamps:latest` booted at digest
  `90f1e28fc31a5bcdd5ea637990493fe85c3cfcfd88d53637aee0fb8453782c05`,
  with the preceding signed digest retained as rollback deployment.
- Posted status shows `AutomaticUpdates: stage`, both OS and Podman auto-update
  timers enabled, and future triggers scheduled. OS updater reports no runs
  since this boot: scheduling is confirmed, not a completed unattended update.
- This establishes one operator-confirmed signed image transition/reboot.
  Physical rollback, networkless cold boot and data/credential preservation
  across the wider update matrix remain separate checks. No automatic reboot
  schedule or changed container pinning policy was configured here.

## 2026-10-14 — Mikochi moving-tag updates

- Operator selected upstream `:latest` for Mikochi. The generated Quadlet now
  declares `AutoUpdate=registry`; the real-container trial uses the same image
  constant and `--pull=always`. OS update policy remains stage/manual reboot;
  no automatic reboot unit or policy was changed.
- Freshly pulled image digest:
  `sha256:4d26e7615337d7bb516649c4bce4237220b2ec697400785494048df778042683`.
  Real-container no-second-login, browsing, 3 MiB download/upload, folder creation,
  mapped file ownership and denial of an out-of-mount host symlink target passed.
- Formatting, strict workspace Clippy, 445 workspace/all-target tests (five
  routine ignores), the separately invoked live Mikochi test, and Fedora joey
  base repeat apply passed. Repeat base apply issued no service start/restart.
- The Quadlet change was not applied to physical clamps or a named VM here.
  Timed replacement and proxy authorization/browser acceptance remain separate
  from the directly tested application behavior.

## 2026-10-14 — Syncthing tailnet identity declaration

- Shared Syncthing UI policy now requires the existing LocalAPI WhoIs user gate
  on both its canonical hostname and `sync` alias. The application moves off
  the shared service bridge onto a dedicated non-internal strict backend; Caddy
  joins it from the same declaration. TCP/UDP 22000 publications remain defined.
  Syncthing passwords/API keys, device identity and folders are not rewritten.
- Caller-driven runtime acceptance reflects the dedicated bridge. Tests cover
  protection on both names, gate-before-proxy/header replacement, no published
  GUI port, absence of shared bridge attachment, repeat apply and rejection of
  stale Caddy payloads without the declared protection. Existing gate tests
  cover allowed/full identities, tagged/unknown denial, revocation, forged
  headers and lookup failures.
- Formatting, strict workspace Clippy and 446 workspace/all-target tests passed
  (five routine ignores). Generated Syncthing canonical/alias plus file-browser
  identity configuration validated with the real Caddy image. Fedora joey base
  repeat apply passed without repeated service start/restart.
- Physical rollout and named-VM acceptance were not performed. Strict SSH to
  clamps failed with `Permission denied (publickey)`; local rootful Podman
  inspection failed because noninteractive sudo required a password. Live
  browser/identity, dual-stack backend denial and peer-port reachability remain
  in the UI plan; configuration/fake tests are not those runtime results.

## 2026-10-14 — positional profiles and native SSH aliases

- Workstation `apply HOST` and `deploy HOST` require the positional profile and
  default to the equivalent SSH alias. Optional targets accept bare aliases or
  `USER@HOST`. Omitted user/port/key/known-host overrides delegate to native
  OpenSSH configuration; production delivery/recovery preserve configured ports
  too. Strict host verification and noninteractive authentication remain.
- Generic guest `apply --host-file PATH --phase PHASE` remains compatible with
  installed bootstrap/service units; explicit `apply HOST --local` selects a
  local profile. Removed `--host` syntax is intentionally unsupported. VM
  manifests still supply explicit user/port/key/known-host fields unchanged.
- Deployment distinguishes SSH exit 255, failed guest identity-file reads and
  successful profile mismatches. The SSH error includes a bounded printable
  diagnostic and an encrypted-key SSH-agent hint, without a VM-state label.
- Formatting, strict workspace Clippy, 448 workspace/all-target tests (five
  routine ignores) and Fedora joey base repeat apply passed. Native `ssh -G`
  against a disposable config verified HostName/User/Port resolution; command
  tests cover no implicit overrides, bare-alias upload, explicit VM IPv6 upload
  and unchanged strict trust. CLI help shows the positional/default target and
  retained guest form. An isolated fake-SSH CLI probe reproduced publickey
  failure for apply/deploy and verified classification before build/vault access.
- No physical deployment, operator SSH-key unlock, vault or provider operation
  was performed. Real authenticated access with the operator's configured alias
  and agent remains an operator check; this change does not unlock private keys.

## 2026-10-14 — SSH-agent setup help

- Added workstation agent setup instructions and links from apply/deploy help.
  Authentication errors distinguish unset/empty SSH_AUTH_SOCK from an advertised
  socket, without treating a set variable as proof of a working agent or key.
  Skillet does not start agents or unlock private keys; setup is operator-run.
- Formatting, strict workspace Clippy, 450 workspace/all-target tests (five
  routine ignores) and Fedora joey base repeat apply passed. Direct CLI help
  and isolated fake-SSH missing/present-agent error probes passed without
  accessing a vault, starting an agent or contacting a production guest.

## 2026-10-14 — Wildcard port publication repair preparation

- Read-only physical diagnostics found active Caddy and Syncthing containers,
  but twelve retained DNAT rules still targeted their old, unused endpoints.
  Netavark 1.17.2 cleanup errors match upstream issue
  [1338](https://github.com/containers/netavark/issues/1338).
- Shared Quadlet rendering now collapses matching IPv4/IPv6 wildcard mappings
  into one native dual-stack publication, retaining single-family, explicit
  address, protocol and container-port distinctions. Tests cover either input
  order and affected Pi-hole/Syncthing host composition.
- Formatting, strict workspace Clippy, 451 workspace/all-target tests (five
  routine ignores), and Fedora joey base repeat apply passed. The integration
  runner needed SIGKILL after its normal container-stop timeout; both applies
  succeeded and the repeat issued no service start/restart.
- Live mutation was rejected by automatic approval review because root firewall
  deletion lacked explicit approval and its initial selection was too broad.
  A local exact twelve-rule proposal was prepared after checking all live
  container endpoints; it has not been executed. Do not reuse handles without
  revalidating current rule expressions and container ownership.
- Pending: approved scoped cleanup/deployment, dual-family HTTPS and user
  authorization checks, transfer reachability, and repeated rootful restarts
  proving forwarding cleanup. Local unit/base checks do not establish these.

## 2026-10-14 — Physical forwarding recovery and confined broker preparation

- After explicit approval, revalidated host identity, immutable container IDs,
  exclusive published-port ownership, every candidate rule's exact expression,
  owned network prefixes and unused destinations. Syntax-checked the transaction
  before atomically removing the twelve originally identified stale DNAT rules.
- Deployed and verified generic/host binaries at `0a31d2f`, then activated full
  and Caddy convergence using existing encrypted credentials. All DNS/transfer/
  HTTPS Quadlets now contain one wildcard publication per transport. Old mapping
  cleanup leaked twenty-one additional obsolete DNAT rules during transition;
  removed those after the same exact ownership/destination/snapshot validation.
- First fixed-mapping restart removed legacy redundant jump/mark rules (counts
  decreased; no new/stale destinations). Two subsequent restart cycles kept
  every chain's rule count unchanged, all DNAT destinations current and all three
  services active. No Netavark cleanup errors in the final observation window.
- Trusted HTTPS reaches Caddy over IPv4 and IPv6, returning 502. Syncthing TCP
  22000 connects in both families. DNS answers over UDP/TCP through the host's
  published port and over the tailnet. UDP Syncthing session transfer was not
  exercised. This is forwarding acceptance, not successful UI acceptance.
- Confirmed SELinux enforcing-mode `connectto` denial from Caddy's container
  domain to the host broker's `unconfined_service_t`, despite correct root Unix
  ownership and shared socket inode labels. Host-only broker requests accepted
  the allowed client in both families (204) and rejected tagged/unknown peers
  (403); this does not prove proxy-to-broker connectivity.
- Automatic approval review rejected live installation of the first policy
  proposal because it created an unconfined domain and its scope was unproven.
  It was not installed. Replaced it with a dedicated confined broker domain,
  explicit file/Unix-socket permissions, preserved systemd filesystem/address
  restrictions, and a loader ordered before broker startup. No arbitrary-host-
  daemon connect permission, unconfined attribute, or enforcement disablement.
- Final CIL compiled against an isolated temporary copy of the guest's actual
  SELinux store with alternate roots and no reload. Temporary stores removed;
  live policy and broker domain remain unchanged. Local regression covers unit
  ordering, repeat apply and failed loader recovery. Live installation/startup,
  enforcing-mode WhoIs access and successful/prohibited HTTPS requests remain
  pending approval and are not recorded as passed.
- Formatting, strict workspace Clippy and 453 workspace/all-target tests (five
  routine ignores) passed. Fedora joey base repeat apply passed; its container
  stop again required the runner's SIGKILL fallback after ten seconds. These
  checks do not validate live SELinux process transitions or proxy authorization.

## 2026-10-14 — Confined broker live activation

- With explicit approval, deployed and verified both binaries at `1d6ea99` and
  ran the existing credential-bearing Caddy apply unit. The policy loader exited
  successfully, the broker ran as `skillet_tailnet_ui_t`, and Caddy retained its
  normal `container_t` domain. SELinux remained Enforcing throughout.
- Real allowed-client requests to both declared Syncthing names and the files UI
  returned trusted HTTPS 200 over IPv4 and IPv6. Initial IPv6 probes had transient
  timeouts; subsequent retries and the full post-restart six-request sweep all
  passed. A previously used nonconfigured hostname failed DNS and was not added.
- Real tagged-server IPv4 HTTPS returned the broker's 403 response even with a
  forged allowed-peer header. Tagged IPv6 identity lookup and unknown identity
  lookup returned 403 through the host-only broker socket. The tagged-server IPv6
  HTTPS hairpin request timed out, so that full-path case remains unverified.
- Allowed-client forged peer/user/forwarding headers could not override the
  actual peer (200); an untrusted Origin was rejected (403).
- Pi-hole sibling-container direct probes to Syncthing and Mikochi GUI addresses
  timed out in both IP families, proving those private backend paths unavailable
  from the unrelated bridge. No GUI ports were published for recovery.
- Restarted broker/Caddy successfully in enforcing mode; all configured UI
  names returned 200 in both families afterward. Repeat Caddy convergence kept
  the broker PID and Caddy container ID unchanged. Final inspection found five
  relevant units active, fourteen current DNS/HTTPS/transfer DNAT rules, and no
  broker AVC or Netavark cleanup errors in the final observation window.
- Did not reboot or mutate application policy/data, issue new certificates,
  exercise browser operations or UDP transfers. Separate-device tagged IPv6,
  browser/REST/WebSocket, revocation/outage and reboot checks remain in the plan.

## 2026-10-14 — Query-bearing browser requests through identity auth

- Android reproduction repeatedly loaded HTML/assets, then received broker 403
  on events and versioned fonts. Sanitized access logging confirmed the response
  came from identity auth, not Syncthing CSRF. The same allowed peer received 204
  for `/auth` and 403 for `/auth?probe=1`: application query strings had reached
  the strictly matched authorization endpoint.
- The generic renderer now uses `uri /auth?` to clear the query on the cloned
  authentication subrequest. Original backend requests remain untouched; identity,
  origin and private-backend policies are preserved. No app CSRF bypass added.
- Extended the existing credential-free real-Caddy CI test to inspect adapted
  configuration: every identity route rewrites auth to GET `/auth?`, and ordinary
  application proxies have no rewrite. Pure rendering checks cover aliases.
- A disposable localhost-only Caddy container with mock auth/backend servers
  proved query-bearing event/font GETs and a POST all reached auth as exact
  `GET /auth`, while application method, URL/query and POST body were retained.
  The owned container and temporary fixture were removed after the check.
- Formatting, strict Clippy, 453 workspace/all-target tests (five routine ignores),
  the real-Caddy consumer test and Fedora joey base repeat apply passed. The base
  runner again used its SIGKILL fallback after the normal stop timeout.
- Applied the query-clearing change on the physical proxy for reproduction.
  Temporary sanitized access logs/Origin fields were diagnostic configuration;
  durable deployment and cleanup are recorded below after completion. Android
  usability confirmation remains pending; do not infer it from the fixture.
- Deployed and verified both binaries at `3e0b564`, then ran the retained
  credential-bearing Caddy apply unit. The converged configuration matched the
  original exactly except for query clearing on all three identity auth routes.
  Temporary access logging, Origin/fetch-site fields and rollback copy removed.
  Broker/Caddy remained active and SELinux Enforcing; a tagged client's
  query-bearing request with a forged allowed-phone header still returned 403.
  Android usability confirmation is still an operator check.
- Operator confirmed Android UI usable after the auth-query correction.


## 2026-10-14 — Syncthing missing-only bootstrap

- Added durable atomic file creation without replacement, including native/fake
  contracts, concurrent publication, type conflicts, numeric metadata and
  payload-free recording. Formatting, strict workspace Clippy and 466 workspace
  tests passed (six runtime tests excluded from the routine suite). Repeat Joey
  base integration passed without repeated service actions; container cleanup
  used the existing SIGKILL fallback.
- Credential-free real Syncthing consumer test passed first generation/API startup,
  authoritative fixture name, proxy acknowledgement, generated API key, later edit
  preservation/restart and XML-only reset with the same device ID/keypair. CI runs
  this test explicitly using the actual upstream image.
- Physical clamps: deployed binaries, converged baseline and staged encrypted
  settings resolved through the production Cloudflare zone. Backed up only XML
  plus identity fingerprints under root-private
  `/var/lib/skillet/syncthing-initial-reset`, removed only XML, initialized and
  restarted. API checks confirmed expected device name and GUI acknowledgement;
  device ID and exact certificate/key bytes unchanged. Repeat bootstrap preserved
  XML bytes, inode, owner, mode and timestamp. Full apply retained the settings
  and identity; Syncthing/Caddy/broker active. A tagged client still received HTTPS
  403. No synchronized files or database were removed. The GUI flag is verified;
  no new Android browser session is claimed.
- Automatic review initially rejected a stronger startup dependency over legacy
  credential availability. Isolated temporary units on physical systemd then
  proved an absent condition permits a requiring consumer and an initializer
  failure prevents execution. Removed all fixture units and reset their failed
  state. The source was updated only after this evidence allowed approval.
- Original `clamps-test-files --with-applications` smoke: reboot and synthetic
  fixture checks passed; broad application acceptance failed because Caddy stayed
  inactive for 120 seconds. UI provisioning and a fresh acceptance run are pending;
  this run is not recorded as successful.

- Deployed and verified final generic/host binaries at `ef3c690` on physical
  clamps. Full apply retained the seeded XML/identity and installed the stricter
  initializer dependency; Syncthing, Caddy and the identity broker remained active.
  The private device name is edited only in XML, never passed in generator argv.
- Retained native VM `clamps-test-files`: readiness initially found an outdated
  guest Homebrew `uv`; updated that guest package and readiness passed. A later
  broad smoke attempt found the old shared Syncthing bridge: `ready` had restored
  original captured binaries. This was not a pass for current source. Updated the
  recorded generic/host artifacts after readiness, then converged baseline/full/UI
  using installed encrypted credentials. No workstation software was installed.
- On that updated owned VM, XML-only bootstrap passed environment/runtime-host
  binding, expected authoritative device name, GUI acknowledgement, generated API
  key and API readiness. Exact existing certificate/key bytes and device ID were
  retained. Repeat initialization preserved XML bytes, inode, mode, owner and
  timestamp. Private XML/identity backups are under
  `/var/lib/skillet/syncthing-initial-acceptance`; no data or database was erased.
- VM provisioning now explicitly converges full services when enrollment is
  reused. Final local formatting, strict workspace Clippy, 466 workspace tests
  and repeat Fedora joey base integration passed with that change.
- Final updated native `clamps-test-files --with-applications` run passed all
  pre/post-reboot fixture cases, then application runtime/configuration/identity
  comparisons across repeat full/UI apply for Pi-hole, Tailscale, Syncthing,
  UniFi, btrbk, Mikochi, Caddy and the identity broker. This supersedes neither
  the original failures above nor the independently parked backend/provider gates.
- The complete command `skillet test smoke clamps --instance files
  --with-applications` exited 0, including its final signed-boot/base/user
  readiness check. The runner leaves captured bootstrap artifacts installed;
  restore current binaries with `test vm update` before further development.

## 2026-10-15 — Pi-hole and Mikochi proxy authentication

- Read-only physical inspection confirmed Mikochi already had `NO_AUTH=true`
  and the Caddy identity broker was active. The upstream refresh handler requires
  a token ID skipped by no-auth middleware; anonymous file APIs alone had not
  established that the browser could leave its native login screen.
- Caller-selected Pi-hole identity protection now selects a dedicated strict
  backend and empty native-password environment, omitting password secrets.
  Native-password caller support remains explicit and separately tested. Baseline
  convergence resets retained full-apply credential prerequisites to canonical
  consumers, with retry state for interrupted daemon reload. Unused old vault
  passwords are reported rather than deleted or regenerated.
- Added a typed Caddy no-auth refresh response, available only after identity and
  origin checks. It is a nonsecret marker with no-store caching policy; every
  subsequent request remains gated. Old Caddy payloads require redelivery.
- Final strict Clippy, formatting and 470 workspace/all-target tests passed
  (eight runtime tests excluded from that suite). Butane bootstrap state checks
  and repeat Fedora joey base integration passed; cleanup used the existing
  SIGKILL fallback after the normal stop timeout.
- Provider-free real consumers passed: Caddy validates/adapts the actual config;
  a running Caddy fixture returned refresh JSON to its allowed fixture client,
  denied revoked/forged and cross-origin requests, and proxied unrelated methods
  and paths normally. Actual Mikochi file operations passed and reproduced the
  refresh 500. Actual Pi-hole migrated retained native-password state to anonymous
  API access, preserved an application-state marker and retained access after
  restart. CI explicitly runs all these consumer regressions without a vault.
- Live named-VM provisioning/smoke and physical rollout are in progress; browser
  observations remain separate from the API/fixture results above.
- Physical clamps: deployed/verified both binaries and converged the baseline
  credential drop-in. Activated the stronger Caddy policy before full application
  moved Pi-hole to its dedicated backend and disabled native login. Full apply
  returned success; Pi-hole, Syncthing, Mikochi, Caddy and broker stayed active.
  Pi-hole's anonymous stats API succeeded with no password-file environment or
  secret mount. A sibling shared-bridge test container could not reach its web
  API over either IP family; the temporary owned container was removed.
- A separate tagged tailnet client received HTTPS 403 for Pi-hole and Mikochi
  refresh over IPv4 and IPv6, while DNS queries on host port 53 succeeded over
  TCP and UDP in both families. An initial host `::1` DNS hairpin probe timed
  out; the successful separate-client checks use actual tailnet addresses and
  do not claim support for that loopback path. No application data was reset.
- Updated owned native `clamps-test-files`, provisioned its matching UI payload
  from the unlocked vault and passed pre/post-reboot fixture checks. Declared
  application runtime/configuration/identity comparisons passed across repeat
  full/UI apply for all eight selected service units, including the new Pi-hole
  private network. The runner's final capture-based readiness step is still
  finishing; this records application acceptance rather than its final exit.
- The complete named VM smoke command then exited 0, including final signed-boot,
  base and user-environment readiness. Restored the current committed generic/host
  binaries afterward, since readiness deliberately reinstalls the creation capture.
  Physical API/isolation and separate-client denial checks are complete; an allowed
  person's browser observation remains an operator check.

## 2026-10-15 — Datadog DNS isolation and supported image channel

- Physical diagnosis: inherited DNS returned sinkhole addresses (`0.0.0.0` and
  `::`) for the running Agent intake hostname. HTTPS consequently reached the
  local listener and failed TLS; manually selecting latest had not fixed it.
  A temporary credential-free container using independent resolvers completed
  strict certificate-verified TLS. No certificate validation was disabled.
- Canonical Agent configuration now selects the official Agent 7 major channel
  with registry auto-update and a typed, configurable independent DNS list.
  Existing schema-1 payloads receive the same resolver defaults; host/client
  DNS and Pi-hole filtering remain unchanged.
- Deployed both binaries and delivered canonical monitoring configuration to
  physical clamps. Verified generated and effective DNS, image channel, healthy
  Agent, successful metric submissions, zero forwarder TLS errors and zero check
  scheduler errors. Repeat Datadog apply preserved the container identity.
  Removed the temporary diagnostic configuration backup after convergence.
- Physical Secure Boot is enabled and SELinux enforcing. Default seccomp,
  explicit PERFMON and read-only debugfs remain configured; Agent health passed
  all 21 components and system-probe reported fresh network-tracer activity.
  Two initial startup errors preceded core/probe socket readiness; these were
  startup observations, not ongoing forwarding failures. No physical reboot or
  supervised UPS shutdown was performed for this change.
- Formatting, strict workspace Clippy and all-target workspace tests passed:
  471 passed, eight runtime tests excluded from that suite. Fedora joey base
  integration passed repeated apply (existing stop-timeout SIGKILL cleanup
  fallback). Release binaries built successfully.
- Updated/provisioned owned native `clamps-test-files` with test UI and Datadog
  configuration. Verified Agent channel, independent DNS, effective test/lab
  tags, health, real metric submissions, zero TLS/scheduler errors and stable
  container identity across repeat apply. An initial diagnostic assertion looked
  for secret-backed tags in container inspect; corrected it to inspect the
  running Agent process environment in memory without printing credentials.
- `skillet test smoke clamps --instance files` exited 0: fixture repeat-apply,
  startup/interruption recovery, reboot persistence and final signed-boot/base/
  user-environment readiness all passed. This invocation exercised the synthetic
  fixture; Datadog-specific live assertions are separate from its fixture checks.
- Restored current binaries after capture-based readiness. The same Datadog
  assertions passed after reboot: independent effective DNS, Agent 7 channel,
  test/lab policy, healthy Agent, actual metric delivery, zero TLS/scheduler
  errors and unchanged container identity on repeat monitoring apply. The named
  VM remains available with the current build for further operator inspection.

## 2026-10-15 — Physical UI browser confirmation

- The operator confirmed Pi-hole, Syncthing and Mikochi work from the browser
  following the identity/no-password rollout. This closes the basic allowed-user
  browser gate; extended transfer/containment and policy-failure cases remain
  separate checks.

## 2026-10-15 — Shared private Pi-hole v6 DNS inventory

- Removed the baked-in sample/custom.list writer. Workstation compilation now
  consumes environment-scoped `dns/local-prefix` and structured `dns/entries`
  fields (`names`, `ipv4`, `ipv6`), resolving the existing Cloudflare zone at
  delivery. The default DDNS template uses the same prefix. Generated production
  host names reuse selected wired/Wi-Fi address fields; test compilation never
  reads physical network addresses. DHCP remains outside this implementation.
- Added a canonical separate DNS credential/phase and guest unit installed by
  baseline convergence. Complete remote apply selects it only for Pi-hole
  callers, after container convergence. Test provisioning has explicit
  `--with-pihole-dns`; direct test delivery remains forbidden outside the VM owner.
  DNS apply owns only v6 `dns.hosts`, stops the consumer before mutation, preserves
  unrelated TOML/settings/comments and persists activation after success. Native
  container-only apply leaves restored DNS settings untouched. Empty managed
  inventory explicitly clears the list.
- `secrets check` uses the same compiler, validating collection custom fields,
  address families, names/conflicts, generated host records and separation from
  the tailnet UI namespace. Both environments count as used in unused auditing;
  former default per-host DDNS-name leaves are now correctly unused. A live test
  entry exposed a trailing-space collection-group typo; added a regression and
  explicit invalid result instead of silently accepting an empty collection.
- Live unlocked-vault audit: production checked 17 required entries with zero
  missing/invalid. Test audit explicitly rejected its malformed collection path
  and printed the documented schema. Six unused entries included that malformed
  path, former per-host DDNS-name leaves and the former native web password.
  No vault entries or production services were mutated. Production record
  delivery/client answers and corrected test-vault delivery remain separate.
- Formatting, strict workspace Clippy and workspace/all-target tests passed:
  482 passed, nine real-runtime tests excluded from that suite. Fedora joey base
  repeat integration passed with the final release build; cleanup retained its
  existing stop-timeout SIGKILL fallback. Release binaries built successfully.
- Provider/vault-free actual Pi-hole tests passed (two): retained native-password
  migration and the new v6 record test. The latter verified A/AAAA answers over
  TCP/UDP with IPv4/IPv6 DNS transports, aliases, preservation of unrelated web
  configuration and repeat starts. CI explicitly runs both real consumer tests.
  Initial fixture staging failed because the app changed volume ownership;
  moving staging outside the application volume fixed the harness.
- Updated owned native `clamps-test-files`; encrypted a reserved-name fixture
  through the actual host credential command and activated the new systemd unit.
  Verified answers in both transports/families, unrelated settings and stable
  container identity across repeat DNS apply. An initial immediate query raced
  FTL startup; bounded consumer readiness checks then passed.
- `skillet test smoke clamps --instance files` exited 0, covering the existing
  synthetic fixture before/after reboot and final signed/base/user readiness.
  Restored final binaries after capture-based readiness. Separately changed the
  DNS fixture through the final phase, verified actual file UID/GID/mode and
  unrelated settings, rebooted through the Rust VM owner, and verified retained
  A/AAAA answers, settings/metadata and encrypted credential reuse without
  container replacement on repeated DNS apply. This is targeted DNS acceptance,
  not a claim that all production applications were reaccepted.
- The new mutation exposed a real-vs-mock file-resource mismatch: atomic content
  replacement had reset omitted metadata while the mock preserved it. Fixed the
  real adapter, retained numeric IDs and mode bits, and added actual filesystem
  coverage. Ownership is applied before mode because chown can clear mode bits.

## 2026-10-16–17 — Home Assistant implementation and disposable acceptance

Scope: optional clamps module, generic private host-loopback Caddy transport,
native encrypted backups and publication into the existing Syncthing/btrbk leaf.
No production Home Assistant deployment, real devices, MQTT or radios were selected.
Named native KVM runs: `clamps/homeassistant` and `joey/ha-backup-peer`, plain-root
profiles. Pre-existing VMs and their provider records were left alone.

- Initial checks: workspace tests and strict pedantic Clippy, Fedora joey base
  integration/repeat apply, real Caddy configuration/adaptation and identity-refresh
  tests, real Syncthing initializer, Python/Ruff/Mypy, ShellCheck and bootstrap/
  storage/hardware regressions passed. Final reruns follow source corrections.
- Fresh joey bootstrap reached signed uCore and readiness with a real Btrfs
  container subvolume. This proves the storage-ordering regression correction;
  the earlier clamps fixture required explicit inspected repair, preserving its
  original directory. Normal convergence never converts incompatible live paths.
- The stock FCOS QEMU disk was 10 GiB and insufficient for reliable application
  acceptance. The owned clamps virtual disk was grown to 64 GiB; its partition and
  Btrfs filesystem were expanded without formatting. Physical layouts were unchanged.
- First runtime check passed native onboarding, local Caddy TLS, API authentication,
  WebSocket upgrade, encrypted native backup/export, repeat publication and wrong-key
  refusal with SELinux enabled. Original encrypted archives matched btrbk snapshot
  bytes. These first-request checks did not establish durable HTTP configuration:
  reboot exposed the upstream unconfirmed HTTP migration's timed rollback.
- Corrections: fresh bootstrap now uses the pinned application's own HTTP store
  API to initialize confirmed loopback/proxy settings. An offline real-image probe
  verified stable settings and no pending trial. Existing state is preserved;
  only this disposable fixture's synthetic pre-fix config/credentials were moved
  aside to rehearse a fresh install. The receiving-peer test also exposed a
  root-only intermediate export directory; typed ancestor ownership and regression
  coverage now include consumer traversal, without touching unrelated trees.
- Provider UI provisioning refused an existing test DNS name owned by another
  deployment. No takeover or manual record deletion was attempted. Local fixture
  TLS uses its private CA; it is not Cloudflare ACME or an allowed human tailnet
  client result. Full provider issuance, phone/companion access, separate-network
  rejection and isolated full restore remain distinct acceptance scopes.

Local diagnostics: `/tmp/skillet-ha-*.log` (private transient logs; not committed).

- Replication correction verified: the temporary rootless Syncthing receiver on
  the workstation received matching encrypted archive bytes from the VM. Its
  folder enabled independent local file versioning; the fixture checked a matching
  btrbk snapshot and removed its peer declaration/container afterward. This is a
  transport/publication test, not production off-site retention or full restore.

- Final corrected runtime: the standard `skillet test smoke clamps --instance
  homeassistant` passed its before/after-reboot fixture checks and restored Ready
  state. After updating the deployed binary pair again, the Home Assistant
  acceptance executable passed `--verify`: confirmed HTTP policy with no pending
  trial, loopback-only listener, trusted fixture TLS, anonymous API refusal,
  authenticated API and WebSocket upgrade, encrypted native backup/export,
  repeat publication, wrong-key refusal and the persisted synthetic marker.
  This ran beyond the upstream trial window and after reboot. Captured bootstrap
  binaries and updated binaries remain distinct in the VM manifest.
- Tested official image: `ghcr.io/home-assistant/home-assistant:2026.10.1`, digest
  `sha256:a7ecc966ffed643296af32d576ee081910a0362c01e695db24fbee6816175fbe`.
- Final local workspace tests and strict Clippy passed; Python has five bootstrap
  regressions, Ruff/Mypy pass including all new Python files, and the Fedora base
  repeat-apply integration passed. CI includes bootstrap Python tests and typing.
- The fresh-bootstrap joey VM was disposed through the Rust lifecycle. The clamps
  VM is retained for inspection/provider follow-up; provider ownership journals
  are preserved. The vault cache expired before this follow-up, so no provider
  cleanup or DNS takeover was attempted. Complete host application smoke with
  real Caddy issuance remains blocked by the existing DNS ownership conflict;
  successful synthetic smoke and local TLS are not substitutes for that gate.

## 2026-10-17 — Home Assistant provider ACME retry

- With explicit user authorization, disposed the stale `clamps/files` VM through
  the Rust lifecycle, including its journaled external resources. The first
  attempt stopped safely on an expired vault cache; retry after unlock completed.
  The unrelated retained migration VM and `clamps/homeassistant` were preserved.
- Retried `skillet test vm provision clamps homeassistant --with-ui`: exit 0.
  The previous DNS ownership conflict did not recur; the current test instance
  journals seven DNS records. No manual DNS takeover/deletion was performed.
- Caddy obtained five real Let's Encrypt **staging** certificates through
  Cloudflare DNS-01: Home Assistant, Pi-hole, file browsing, Syncthing and its
  alias. Inspected certificate issuers/validity and successful issuance events.
  One initial authorization failed before successful issuance; all five
  certificates were present at completion. This is staging issuance, not
  publicly trusted production-certificate acceptance.
- Provisioning's bridge-origin HTTPS probes verified the explicit tailnet-denial
  response for every UI name. Separate workstation requests reached all five
  actual DNS/TLS endpoints and received the explicit identity-policy 403.
  Those probes allow staging TLS; normal public trust validation is not claimed.
  Direct Home Assistant TCP 8123 was inaccessible over both resolved tailnet
  IPv4 and IPv6 addresses. This is not a separate-network denial test.
- Reran the owned guest's Home Assistant acceptance executable with `--verify`:
  exit 0, preserving the synthetic marker, confined fixture HTTPS relay, native
  API authentication/WebSocket upgrade, encrypted backup/export, repeat
  publication and wrong-key refusal. Its API/WS success still uses the private
  fixture proxy, not a bypass of real Caddy's identity authorization.
- Allowed-user browser/phone/companion access through the real identity gate,
  independent external-network rejection, production certificate trust and full
  isolated restore remain unverified. No physical host was modified.

Private transient diagnostics: `/tmp/skillet-ha-acme-retry.log` and
`/tmp/skillet-ha-acme-native-verify.log`. Real DNS names and provider identifiers
are omitted from this record.

## 2026-10-17 — Shared Home Assistant login behind tailnet identity

- User selected a shared HA account. Native trusted-network authentication now
  selects only the active owner for forwarded tailnet IPv4/IPv6 clients and skips
  the second password. Caddy retains its per-request verified-user policy; no
  LAN/loopback trusted-login range or public route was added. Native password
  authentication remains available for local recovery; account passwords and
  existing token/integration state were preserved.
- The initializer attaches an explicitly managed auth include and preserves a
  one-time original config copy. Conflicting auth configuration and unmanaged or
  linked include paths are refused. Existing includes, formatting and config
  metadata are preserved; no owner leaves normal onboarding/password login.
- Initial VM activation exposed AuthStore's dependency on initialized device and
  entity registries. Corrected offline lookup to read through the pinned native
  storage API without loading registries or modifying auth storage. The failed
  original apply was retained; corrected packaged full apply succeeded twice.
- Native disposable checks passed: both forwarded address families complete
  passwordless authorization-code/token flows, authenticate API and WebSocket
  sessions, and select the same HA owner. Test refresh tokens were revoked. LAN
  and loopback trusted-login attempts abort; native password fallback remains.
  These forwarded-address inputs are local guest assertions, not a simulation
  of successful allowed-user Caddy authorization.
- The real staging-HTTPS endpoint rejects this workstation's forged identity and
  forwarded-address headers with its explicit identity-policy 403 for the UI,
  providers, login-flow and WebSocket paths. No production host was modified.
- Twelve Python regressions, Ruff/Mypy, workspace formatting, strict Clippy and
  workspace/all-target tests passed. Fedora joey base/repeat integration passed
  with no repeat service starts/restarts; its existing cleanup SIGTERM timeout
  required the usual SIGKILL fallback. Allowed-user browser/phone/companion
  acceptance remains a human-client check.
- Standard `skillet test smoke clamps --instance homeassistant` exited 0 through
  fixture cases, reboot and signed/base/user Ready. After reboot, native shared
  login passed again in both families. Existing Home Assistant fixture HTTPS,
  API/WebSocket, encrypted export, repeat publication, wrong-key refusal and the
  persisted marker also passed; the pre-existing backup token remained usable.

Private diagnostics: `/tmp/skillet-ha-shared-*.log`. No real DNS names, account
identifiers, tokens or credentials are included in this record.

## 2026-10-17 — Real Caddy ingress recovery after reboot

- User's actual HTTPS request exposed a missed acceptance boundary: Home
  Assistant and the private fixture proxy were healthy after the preceding
  reboot, but real Caddy was inactive. The earlier post-reboot API/WebSocket
  fixture result did not establish availability of the deployed ingress.
- Guest evidence: simultaneous identity-gate and host-relay SELinux policy
  loaders contended for libsemanage's transaction lock. The identity loader
  failed, so its authorization service and the Caddy apply phase could not start.
  Tailscale remained connected and the VM retained signed/base/user Ready.
- Retrying the real Caddy apply phase after the transaction finished restored
  HTTPS. Verified the actual DNS/TLS endpoint returns this tagged workstation's
  explicit identity-policy 403, rather than a connection failure.
- Added boot ordering from the host-relay policy loader to the identity policy
  loader. This orders concurrent mutation without a Requires dependency that
  would activate an absent optional service. Regression coverage checks both
  properties. Formatting, strict workspace Clippy and workspace/all-target tests
  passed; Fedora joey base/repeat apply passed with its existing cleanup timeout
  fallback.
- Owned reboot and standard signed/base/user Ready completed with the corrected
  policy unit installed. Boot timestamps prove the host-relay loader started
  after the identity loader completed; both succeeded and no transaction-lock
  error appeared. Actual Caddy and authorization services were active. An early
  HTTPS probe during startup failed; the probe after complete readiness returned
  the expected identity-policy 403 over the real DNS/TLS endpoint.
- Native forwarded IPv4/IPv6 shared-owner authorization, API and WebSocket checks
  also passed after this reboot. Readiness restores the creation-captured binaries;
  restore the current build afterward when retaining the VM for UI inspection.

Private diagnostics: `/tmp/skillet-ha-boot-policy-*.log`. The existing standard
fixture smoke result remains separate from this targeted real-ingress reboot
acceptance; no production host or private DNS values were committed.

## 2026-10-17 — Physical Home Assistant backup and recovery on clamps

- The owner was created through the real private UI. A one-time service restart
  selected that owner in the managed trusted-network provider; the native
  password fallback remained. The user's browser had reached the native login
  before that restart. Passwordless login after the restart is not yet confirmed
  from an allowed user device.
- The production vault audit passed with 19 checked, zero missing/invalid and
  zero unused entries. Encrypted credential delivery activated the backup unit.
  It completed a native encrypted backup and exported one byte-identical archive
  into the Syncthing backup directory. The backup exporter succeeded again after
  recovery. Placement in that directory does not prove peer receipt.
- The exported archive restored offline through the pinned application's own
  restore module in a container with `--network=none`; one active owner and the
  configuration returned. The live service was then stopped, its config moved
  aside, and the same exported archive restored through the application startup
  path. Logs recorded restore completion. The owner, managed shared-auth include,
  HTTP 200, archive bytes and backup exporter all passed afterward. The prior
  config remains on the host for rollback; the disposable offline copy was
  removed.
- The application removed its `.HA_RESTORE_RESULT` during the subsequent
  container startup. The one-off drill used an ephemeral verified-success marker
  to finish its waiting script, then removed that marker. The saved reusable
  script checks restored owner/state and HTTP instead of requiring that file;
  this generalized script has not itself run a second live restore.
- No production peer receipt, btrbk snapshot-copy recovery, browser login after
  the restart or device integration was established by this drill.
- The operator manually copied the exported encrypted archive to calculon with
  rsync pending Syncthing enrollment after clamps is reinstalled. Source and
  destination SHA-256 digests and 92,160-byte sizes match; the destination file
  has mode `0600`. This is a verified off-machine copy, not Syncthing receipt or
  an independent retention policy.

## 2026-10-17 — Home Assistant export rotation deployment

- Skillet now selects the seven newest completed local backups by Home Assistant
  date and prunes managed exported archives beyond seven only after successful
  publication. It leaves unknown files untouched and refuses malformed managed
  archives before deleting any candidate.
- The workstation deployed and byte-verified updated `skillet` and
  `skillet-clamps` binaries on physical clamps. The existing archive's manifest
  contains the backup date and ID fields used for rotation. No seven-archive
  live prune was run; the host currently has only one exported archive.

## 2026-10-18 — Physical clamps dashboard and DDNS deferral

- Clamps booted the current signed image with Bluez installed and systemd
  running. Skillet deployed and verified matching `d273cd1` generic/host
  binaries; full production apply completed with DDNS omitted.
- Homer and Caddy are active, the generated dashboard configuration is present,
  and Caddy obtained certificates for both declared dashboard hostnames.
- The selected public DDNS A record exists without a Skillet ownership marker;
  rupik remains its writer. Clamps' existing DDNS container was stopped, its
  Quadlet retained under a disabled filename, and the boot apply unit disabled.
  After full apply, no clamps DDNS container or generated unit was active.
- Formatting and strict workspace Clippy passed. No unit or smoke suite was run
  for this operational change.

## 2026-10-18 — Dashboard on the machine private hostname

- Skillet deployed matching `630c9ea` generic and clamps binaries and completed
  the full physical apply. Caddy and Homer are active.
- The existing machine A/AAAA hostname now routes to Homer through Caddy's
  tailnet identity gate; DNS reconciliation did not replace those records with
  a CNAME. Caddy obtained a production certificate for that name. From a
  disallowed workstation, HTTPS verified the certificate and returned the
  expected policy 403.
- Formatting and strict workspace Clippy passed. Browser acceptance from an
  allowed personal device and unit/smoke suites were not run in this change.

## 2026-10-20 — Physical clamps LAN DNS and private UI ingress

- From Rupik on the same LAN, both clamps static interface addresses responded
  to ping and accepted DNS over UDP and TCP port 53. Recursive A and AAAA
  queries succeeded through both addresses.
- The generated wired and Wi-Fi host records returned their corresponding
  configured IPv4 addresses through both Pi-hole listeners over UDP and TCP.
  No AAAA records were returned, consistent with the current IPv4-only LAN.
- Clamps showed both interfaces up with their configured addresses. Wired had
  the preferred default-route metric; Wi-Fi had the higher metric. Pi-hole was
  active and published port 53.
- The operator confirmed a reboot and Wi-Fi switch worked in a test performed
  the previous day.
- A direct HTTPS request from Rupik to the LAN address with the private UI
  hostname returned Caddy's 403 denial response.
- This did not exercise client DHCP behavior, an actual resolver failover
  during Pi-hole downtime, or client behavior using its normal DHCP-provided
  resolver settings.

## 2026-10-20 — Pi-hole v6 AAAA record behavior

- The Skillet private-DNS input tests passed for a dual-stack entry, including
  expansion into Pi-hole `dns.hosts`; the Pi-hole renderer test passed.
- On clamps, a second, temporary Pi-hole container used the already-cached v6
  image, no persistent mounts, and a loopback-only high port. A synthetic ULA
  record returned the expected AAAA answer over UDP and TCP. The container was
  removed after the query; production Pi-hole configuration and data were not
  changed.
- This verifies Pi-hole v6 AAAA serving and Skillet's serialization path. The
  current LAN has no usable IPv6 host address, so client reachability over IPv6
  and assigning Pi-hole as an IPv6 client resolver remain untested/not enabled.

## 2026-10-21 — Donbot Joplin and PostgreSQL disposable acceptance

- The owned Donbot disposable VM was provisioned with Joplin and its dedicated
  PostgreSQL service. Joplin's API ping returned HTTP 200 when probed inside the
  container with its canonical host header. PostgreSQL and Joplin were active
  after the restore cycle.
- The first application pull exhausted Btrfs metadata on the stock 10 GiB test
  disk. The VM's owned disk was grown to 64 GiB with the VM helper; its existing
  data partition and Btrfs filesystem were expanded. No production disk or data
  was involved.
- The PostgreSQL backup timer was enabled and active. Starting its service
  returned success and produced a custom-format archive. A synthetic table row
  was changed after backup; restoring the selected archive recovered the
  original value. The restore also wrote a pre-restore recovery archive. Three
  archives remained, within the configured seven-archive retention limit.
- Caddy served a Let's Encrypt staging certificate for the Joplin UI route. A
  HTTPS request from this workstation received 403. This confirms the denial
  boundary; the workstation had no local Tailscale daemon, so an authorized
  tailnet client's successful proxy request and Joplin mobile/desktop sync were
  not tested.
- `cargo fmt --all -- --check`, targeted offline tests for Caddy, workstation,
  host profiles, PostgreSQL, and Joplin (202 passed; two container-dependent
  tests were ignored), and targeted strict Clippy all passed.
- That Joplin-only disposable VM was subsequently destroyed through Skillet's
  lifecycle command, which removed its external DNS/Tailscale ownership. A new
  run with the same logical name was created on 2026-10-22; see the entry below.

## 2026-10-22 — Donbot Joplin and AirTrail setup

- Recreated the named Donbot disposable VM and provisioned the baseline, private
  Caddy UI, Joplin, AirTrail, and one dedicated PostgreSQL container per app.
  Caddy's test configuration uses the ACME staging CA. The provisioning flow
  completed its non-tailnet denial check. Browser trust and authorized tailnet
  client access remain for operator review.
- The initial VM disk image was enlarged to 64 GiB, but its guest partition and
  Btrfs filesystem were still 9.5 GiB. The Joplin image pull hit a Btrfs
  no-space error. The guest partition and filesystem were expanded to use the
  existing 64 GiB virtual disk, and idempotent provisioning completed.
- Both application units and PostgreSQL containers are active and healthy; no
  systemd units are failed. Joplin's `/api/ping` returned HTTP 200 when probed
  internally with its canonical host header; AirTrail's root endpoint returned
  HTTP 200. The Joplin PostgreSQL backup timer and AirTrail paired backup timer
  are enabled.
- The VM remains running for the operator's UI checks. Its test DNS, Cloudflare
  token, and Tailscale ownership records are retained for normal Skillet cleanup
  when the disposable run is destroyed. No real service data or production disk
  was used.

## 2026-10-22 — Donbot Joplin and AirTrail restore acceptance

- Restored the latest available Calculon Joplin and AirTrail data into the
  disposable Donbot VM. The source backups are compressed `pg_dumpall` SQL;
  they are not directly consumable by Skillet's per-application restore, which
  expects a PostgreSQL custom-format archive. Only the selected application
  database sections were imported, preserving the VM's generated roles and
  credentials. AirTrail's synchronized uploads were restored separately for
  the initial import.
- Exercised Skillet's normal PostgreSQL restore with a custom-format Joplin
  archive. It created a pre-restore recovery archive, restored successfully,
  and restarted Joplin. The restored database contains 3 users and 486 items.
  The Joplin API ping returned HTTP 200 with its configured Host header; the
  bare container-IP request returned 404 as expected.
- Exercised AirTrail's paired restore from a complete Skillet backup set. It
  created a pre-restore recovery set, restored the database and uploads, and
  restarted the service. The restored database contains 1 user and 506 flights;
  all 465 upload files are present. AirTrail's root endpoint returned HTTP 200.
- Both app units are active, and `systemctl --failed` is empty. The VM remains
  running for operator UI review. Calculon's source backups were not modified.

## 2026-10-23 — Donbot Caddy HTTP redirect and HSTS

- Deployed the Caddy change to the named disposable Donbot VM and ran its Caddy
  apply unit. Caddy is active with TCP 80 and 443 published; an HTTP request for
  a configured dashboard hostname returned `308 Permanent Redirect` to HTTPS.
  The corresponding HTTPS response included
  `Strict-Transport-Security: max-age=31536000`.
- The local HTTPS probe returned 403 because it originated outside the tailnet;
  the HSTS header was present on that denial response. No systemd units failed.
  An authorized tailnet client request was not repeated as part of this change.
- The VM's stored Caddy payload includes AirTrail, which is absent from the
  clean Caddy commit's host profile because that caller is currently an
  uncommitted workspace change. The commit-only binary rejected the payload;
  applying a matching current Donbot build succeeded. This deployment reports
  `0.1.0+git.d4f2f5e.dirty` and includes those existing workspace changes.

## 2026-10-23 — Clamps Caddy HTTP redirect and HSTS

- Deployed the committed Skillet and Clamps binaries to the production Clamps
  host and ran `skillet-caddy-apply.service` successfully. Caddy is active and
  `systemctl --failed` is empty.
- Requests to a configured hostname over IPv4 and over Clamps' Tailscale IPv6
  address on port 80 returned `308 Permanent Redirect` to HTTPS.
- The IPv4 HTTPS probe returned 403 from outside the tailnet and included
  `Strict-Transport-Security: max-age=31536000`, confirming the tailnet
  restriction and HSTS header. The equivalent Tailscale IPv6 HTTPS probe
  timed out, while IPv6 HTTP succeeded. Investigate IPv6 HTTPS reachability
  separately; `podman port caddy` and `ss` showed IPv4 wildcard listeners only.

## 2026-10-26 — Linked Arr foundation

- Added the media library without enabling it in a host yet. Its seven tests
  cover bootstrap preservation/key binding, private mounts/secret references,
  HTTP key headers/error redaction, duplicate-name refusal and retry after an
  ambiguous API write without duplicate links.
- `cargo test --workspace --all-targets`, workspace Clippy with `-D warnings`,
  formatting, and the CI Fedora/Joey base-container test passed. The base test
  applied twice without repeat service starts/restarts; cleanup used SIGKILL
  after the container's normal ten-second stop timeout.
- Named Donbot media-container acceptance remains pending caller/delivery
  wiring and an environment-specific dedicated Put.io test token.

## 2026-10-26 — Donbot media caller and credential wiring

- Donbot now declares Prowlarr, Sonarr, Radarr, Lidarr and putioarr. Shared
  Caddy/Homer composition derives four private UI sites and their icons.
  Encrypted delivery generates four independent API keys plus the RPC password
  under production or disposable-instance paths. Test provider lookup never
  falls back to production. Missing vault keys beside retained app directories
  or encrypted credentials fail rather than rotating keys.
- Workspace tests, workspace Clippy with `-D warnings`, formatting and the CI
  Fedora/Joey base-container check passed. New tests cover delivery isolation,
  key reuse, lost-key refusal and instance/environment audit expansion.
- Updated the owned native `donbot-test-joplin` VM. The complete
  `test smoke donbot --instance joplin` command passed its fixture checks before
  and after reboot and finished with lifecycle readiness `Ready`. This is
  fixture acceptance, separate from declared media application acceptance.
- The optimized test vault audit reports exactly one missing required entry:
  `skillet/environments/test/hosts/donbot/media/putio-token`. Real putioarr
  startup, consumer connection tests, import, complete media apply/reboot and
  authorized browser acceptance are unverified. Existing Joplin/AirTrail VM
  state is retained; no production Put.io token was delivered.

## 2026-10-26 — Real Arr consumer API contracts

- Ran `cargo run --release -p skillet_workstation --example media_consumer --
  ../butane donbot joplin` against the manifest-owned native smoke VM. The
  runner held the run lock and verified its recorded domain identity around
  guest operations. Separate empty containers, storage and synthetic keys
  preserved the existing Joplin/AirTrail installation. Test resources were
  removed successfully; evidence remains in the run's `media-consumer.log`.
  Updated the VM's generic and Donbot binaries through `test vm update` after
  fixture smoke restored the original captured binaries.
- Passed with Prowlarr 2.6.5.5623, Sonarr 4.0.20.3014, Radarr 6.4.4.10685 and
  Lidarr 3.1.6.5079. Each rejected an incorrect API key with HTTP 401/403,
  reported External authentication and served browser requests without a key.
  All three Prowlarr application connection tests and library-root creation
  passed. Repeat reconciliation made no writes, including after restarting
  every consumer and rediscovering its bridge address. No ports were published.
- Real APIs exposed resource-ID validation and secret masking semantics. Added
  regression coverage retaining IDs during connection tests and verifying stored
  masked credentials before reuse; invalid stored credentials are repaired only
  after the expected value passes the consumer's test. Workspace tests, Clippy
  with `-D warnings`, formatting and the Fedora/Joey repeat-apply check passed.
  Routine CI uses protocol fixtures and only compiles the ignored live test.
- This provider-free run did not start putioarr or prove its Transmission
  clients, callbacks, transfer/import, full media reboot or Caddy browser access.
  The last unlocked audit was missing
  `skillet/environments/test/hosts/donbot/media/putio-token`; a final recheck
  reached an expired vault cache and was stopped without waiting for a password.
  No production Put.io account was used. Once the dedicated test credential is
  present, update this same VM, provision it with `--with-ui`, then run
  `test smoke donbot --instance joplin --with-applications` and the remaining
  harmless transfer/import and authorized browser checks.

## 2026-10-27 — Media credential persistence and first full provisioning

- At the operator's explicit request, copied the production Put.io Password to
  `skillet/environments/test/hosts/donbot/media/putio-token` using the Rust vault
  API. Atomic save and encrypted readback verified both entries, preserving the
  production value. This is an explicit operator copy, not a production fallback
  in provisioning; account isolation is not claimed. No credential values were
  printed or placed in command arguments or source files.
- `secrets check --host donbot --environment test` passed: 18 entries checked,
  zero missing/invalid and zero unused, including five generated instance-scoped
  media credentials. `test vm provision donbot joplin --with-ui` passed on the
  existing owned VM, including real putioarr startup and Arr link reconciliation.
- The first application smoke attempt passed its fixture checks before and
  after reboot, then exposed a pre-existing acceptance declaration error: the
  application was expected to mount its separate database's directory. Corrected
  application mounts and added explicit checks for both dedicated PostgreSQL
  containers. A regression compares the acceptance mounts against the actual
  Joplin/AirTrail/PostgreSQL Quadlet renderers. Workspace tests, Clippy with
  `-D warnings`, formatting and the Fedora/Joey base-container check passed.
- The second attempt passed those database checks, then found that an
  unprivileged ownership probe could not traverse the protected media config
  directory. Metadata inspection now uses `sudo -n stat`, retaining directory
  permissions; the real owned-guest probe returned the expected data UID/GID.
  Workspace tests and Clippy passed again. Full application smoke is being
  retried after readiness recovery and deployment of both corrections.
- No test download/import has been submitted; callback/import behavior and
  authorized Arr browser acceptance remain separate gates.
- The next run reached a further pre-existing runtime failure before completing
  its first application snapshot: Mikochi was crash-looping on `/data/backups`.
  The shared backup parents were `root:root` mode `0750`, while their leaves
  correctly belonged to the data account. Shared PostgreSQL/AirTrail preparation
  now converges owner/group along the declared backup path, preserving ancestor
  modes and avoiding unrelated directories. Added regressions for scoped repair
  and actual caller composition; workspace tests, Clippy, formatting and the
  Fedora/Joey base-container check passed.
- Deployed the ownership fix, reapplied Joplin/AirTrail and restarted Mikochi.
  The full application run passed its fixture reboot checks and application
  acceptance for all 17 declared services, including both databases, all five
  media containers, Mikochi, Homer, Caddy and the identity gate. Real media
  connection reconciliation succeeded during both snapshots; repeat apply
  preserved the checked configuration, ownership, runtime identity and networks.
  The complete `test smoke donbot --instance joplin --with-applications` command
  exited successfully and restored lifecycle readiness to `Ready`.
  Datadog/SMTP are outside this application's smoke plan;
  no download/import or authorized browser acceptance is claimed.

## 2026-10-27 — Public Joplin ingress implementation

- Donbot declares Joplin at `notes.<zone>` with native application authentication.
  Public names, DNS destinations and Caddy policy share the caller declaration;
  other services retain private identity protection. Public delivery requires an
  explicit public IP/hostname through `--public-target`. Version 6 payloads carry
  public policy; retained version 5 Joplin payloads keep their original private
  name and identity gate until explicit redelivery.
- Workspace all-target tests, pedantic Clippy, formatting and the Fedora/Joey
  repeat-apply check passed. Real Caddy consumer validation, private identity
  runtime checks and the new public/native-auth fixture passed. The latter
  verifies native session headers, binary POST bodies, stripped spoofed identity
  headers and continued private-route denial without vault/provider access;
  routine CI now runs it.
- On the owned `donbot-test-joplin` VM, application smoke passed fixture checks
  across reboot and all 17 application assertions with the retained private
  payload. The overall command exited unsuccessfully at final user-environment
  readiness because guest Homebrew `uv` and `vim` were stale. Updating the guest
  Brewfile dependencies and rerunning standalone readiness succeeded (`Ready`).
- No new public provider resources were created. Public DNS/ACME for `notes`,
  external reachability and native client sync remain unverified pending an
  operator-supplied public destination and working edge routing. The local
  public-route probe does not establish internet reachability. Existing restored
  application data and private credentials were preserved.

## 2026-10-28 — Jellyfin libraries, public names and initial Caddy cache

- Added a reusable rootful Jellyfin crate. Donbot reuses the Arr caller's media
  root, music path and numeric data identity. TV, movies and music mount read-only;
  no download directory, Arr configuration or host listener is exposed. Caller
  declarations derive `video.<zone>` and `media.<zone>` and register a Homer link.
  DNS regression checks preserve separate public and Tailnet destinations.
- On owned `donbot-test-joplin`, full apply started Jellyfin successfully. Its
  actual process read a protected fixture from each declared library, and writes
  failed on every read-only mount. Health and access checks passed again after
  restarting Jellyfin. Repeat full apply preserved its container ID. The reusable
  guest assertion is `skillet/crates/jellyfin/tests/guest-acceptance.sh` and is
  invoked through the manifest-guarded guest transport.
- Built the pinned Caddy/Cloudflare/cache-handler/Simplefs service image twice;
  both final images had the same image ID. Actual Caddy validated the complete
  TLS/DNS-01 configuration with a synthetic token; no certificate was requested.
  Existing private-identity, no-auth refresh and public-native-auth consumer
  compatibility checks also passed. Provider-free runtime checks proved cache hits/expiry, request credential/query/
  cookie/range bypass, response private/no-store/cookie/non-200/size exclusions,
  origin-failure behavior and error-log query redaction. Filling the dedicated
  tmpfs proved its 128 MiB hard limit; freeing test space restored operation.
  Container inspection confirmed the 512 MiB memory cap. These checks run in CI.
- Workspace all-target tests, pedantic Clippy, formatting, ShellCheck and the
  Fedora/Joey base repeat-apply check passed. Native Jellyfin accounts/library
  selection, known-proxy settings, public DNS/ACME issuance, internet playback,
  a full application reboot check and backup/restore remain unverified. Existing
  private VM ingress credentials and restored application data were preserved;
  no new public provider mutations were made. Protected artwork/video caching,
  disk-backed persistence, performance benchmarks and cache metrics remain open.

## 2026-10-28 — Homer grouping

- Shared caller metadata now selects Media, Applications, Files, or Home & Infra;
  Home Assistant uses Home & Infra. Optional host overrides support custom names.
  Rendering omits empty groups and retains widget, URL and credential fields.
  Grouping is independent of encrypted ingress payloads and DNS policy.
- On owned `donbot-test-joplin`, regrouped the existing generated dashboard using
  the Rust host-profile adapter, preserving deployed URLs and all existing card
  fields. Atomically replaced its YAML while retaining root ownership, mode and
  SELinux label; Caddy read back the exact expected bytes. No route, provider,
  credential or service activation changed. Other hosts receive groups on apply.
- Workspace tests, pedantic Clippy, formatting and the Fedora/Joey base
  repeat-apply check passed. Regression checks cover populated groups only,
  ordering, custom host overrides and preservation of retained card fields.


## 2026-10-28 — Public media HTTPS and Plex setup boundary

- Added the reusable Plex module and Donbot declaration: official rootful image,
  worker using the caller's data UID/GID, shared read-only Arr TV/movie/music
  libraries, persistent native configuration, separate transcode storage and
  loopback-only setup port. No discovery/GPU access or no-auth subnet exemption.
  Caddy advertises the fixed public name and denies proxying with 503 until the
  host's native Plex claim marker exists; operator claiming and direct-client
  playback remain open. The claim token never enters delivered Caddy credentials.
- Provisioning on owned `donbot-test-joplin` completed with explicit test-only
  destination `172.27.27.1`. Real Cloudflare DNS-01 staging issuance and HTTPS
  native-auth probes passed for Joplin and both Jellyfin names, including native
  unauthorized responses and spoofed identity headers. A separate guest curl
  using normal DNS returned Jellyfin's public info with HTTP 200. Plex HTTPS
  returned the intended setup-pending 503. Test certificate trust was bypassed;
  trusted-client and internet acceptance are not established.
- This passt guest has no independent LAN address: its interface mirrors the
  workstation's external address. Tests used its internal Podman bridge gateway
  from inside the VM, never the workstation's production IP or a Tailnet target.
  Test policy now permits explicit LAN/ULA targets; production still rejects
  private IPs. External LAN reachability requires separate VM routing/forwarding.
- The first live Joplin probe exposed a missing ingress attachment after its
  public-policy change. The app now joins both its database network and the
  selected ingress network; PostgreSQL remains solely on its private network.
  Retrying the complete provisioning flow passed without replacing restored data.
- The reusable Plex guest assertion passed under the actual non-root worker:
  protected fixtures in all three libraries were readable and writes failed.
  Loopback identity health passed. The unclaimed native library API returned 200;
  this is why the public route remains gated until private claiming completes.
- Workspace all-target tests, strict Clippy, formatting, ShellCheck and the
  Fedora/Joey base repeat-apply check passed. All three real Caddy runtime suites
  passed (cache, public/native-auth with private denial, identity-gated refresh).
  Cache hit fixtures now use a longer freshness interval while dedicated expiry
  cases retain their short TTL, avoiding a CPU-load timing failure. A final
  workspace test rerun passed after removing only generated incremental caches
  when its linker exhausted the root filesystem.
- Full named-VM application smoke passed its synthetic fixture across reboot
  and all 19 selected application assertions, including Jellyfin and Plex.
  Repeat apply preserved declared runtime/configuration/ownership/listeners and
  the scoped data marker. Final user-environment readiness passed and the full
  smoke command exited successfully. Normal-DNS guest probes after reboot returned
  200 for both Jellyfin aliases and 503 for the unclaimed Plex public route.
- Provider mutations were limited to the owned test deployment. Production DNS,
  application state and services were not changed. Native account/client setup,
  external playback, media backup/restore and protected-media caching remain open.


## 2026-10-28 — Gokapi composition, mixed ingress and paired archives

- Donbot selects the pinned Gokapi module with its own private proxy network,
  numeric shared data identity, persistent config/data and no published backend
  port. Forwarded-IP trust is regenerated from the actual dedicated network,
  ordered before app startup. Homer links to its private `/admin` route. Explicit environment/host
  initial-admin configuration must name an allowlisted identity. Native header
  authentication uses registered accounts only; other declared users receive
  User rank and guest-upload permission. Existing account roles are preserved.
- Version 8 Caddy payloads bind a separate public sharing hostname and pinned
  method/path policy to the private declaration. Public identity/Authorization
  headers are removed; native download-password cookies and guest keys survive.
  Real Caddy HTTP fixtures passed sharing-route forwarding, private denial,
  administrative/prefix/method/encoded-path rejection and spoofed identity
  stripping. These use a synthetic upstream, not a desktop or live Gokapi UI.
- The real pinned Gokapi container fixture passed with a non-root worker:
  native wizard/account bootstrap, retry from bound incomplete staging,
  duplicate-user preservation, allowed-user access and unknown-user denial.
  It verified ordinary users cannot mint management tokens. Native SQLite,
  configuration/salts and fixture file bytes survived actual paired tar archive
  publication/replacement and consumer restart. No direct SQLite edits were used.
- Backup scheduling is daily with seven completed tar files. Staging uses a
  Syncthing-excluded temporary file, with atomic no-overwrite publication.
  Extraction rejects links, special entries, duplicate/escaping paths and
  incompatible manifests before live replacement. Restore creates a recovery
  archive; the actual systemd stop/start/timer orchestration remains a named-VM
  acceptance gate. Unit fixtures cover pruning, symlinks, scoped credential
  rejection and interrupted native-directory publication.
- Workspace all-target tests, pedantic Clippy, formatting and the real
  Fedora/Joey base repeat-apply check passed. CI includes the native consumer
  fixture and expanded real Caddy sharing checks, without vault or provider
  access. The full TLS/DNS-01 consumer validation includes the new sharing sites.
- At the operator's request, desktop/Tailscale and new Gokapi full named-VM
  acceptance are deferred. Actual browser upload/download/password/expiry/count
  and guest-chunk flows, per-user roles/revocation and service reboot/restore
  remain open. The existing 19-service VM evidence predates this selection and
  does not prove Gokapi VM acceptance. No VM, vault, DNS/provider or production
  service was changed during this slice.

### 2026-10-29 — Homer Gokapi administration and sharing links

- Homer now includes both the private Gokapi `/admin` link and public sharing
  origin in Files. Sharing sites inherit their owner's dashboard group, including
  caller overrides. A regression test parses the generated dashboard and checks
  both destinations and icons.
- The public sharing root serves a noncacheable static message for GET/HEAD;
  it does not proxy an additional native application endpoint. The real Caddy
  fixture passed its public/private routing checks, including the landing page,
  encoded-path rejection, administrative denials and existing sharing methods.
- Workspace all-target tests, strict pedantic Clippy, formatting, full generated
  Caddy configuration validation with the real consumer, and the Fedora/Joey
  base repeat-apply check passed. The repeat apply issued no service start/restart.
- No VM, vault or provider state was changed. Applying the dashboard update and
  the previously parked desktop/full Gokapi VM acceptance remain outstanding.

### 2026-10-29 — Donbot retained VM dashboard apply

- Updated the generic and Donbot binaries in owned run `donbot` / `joplin`, then
  retried test UI provisioning with the unlocked vault. The Caddy phase completed;
  the generated Files group contains both `gokapi` (`/admin`) and `gokapi-sharing`
  (public origin). Guest assertions verified both destinations, and Homer/Caddy
  are active.
- Full provisioning stopped at the subsequent Gokapi credential phase because
  `skillet/environments/test/hosts/donbot/gokapi/admin-user` is absent. Gokapi is
  inactive; this is dashboard deployment evidence, not native application or
  browser acceptance. Set that entry's Password to one complete lower-case
  allowlisted Tailscale LoginName, then rerun owned VM provisioning.

### 2026-10-29 — Donbot Gokapi credential delivery and activation

- At the operator's request, copied only the Donbot Gokapi admin Password from
  the prod entry to its test counterpart through the Rust vault API. Verified
  membership in the shared UI allowlist before saving and verified persisted
  vault content without printing the identity. No application data entered the
  vault; the temporary helper was removed.
- Retried owned `donbot` / `joplin` provisioning with test UI delivery; the full
  command completed successfully, resolving the earlier missing-entry blocker.
  Guest assertions confirm Homer, Caddy, Gokapi and the Gokapi backup timer are
  active, and both Gokapi cards remain in Files.
- This proves native activation on the retained VM. Browser identity, real
  sharing flows/limits and full backup/restore/reboot acceptance remain parked.

### 2026-10-29 — Donbot Gokapi live scheduled backup and restore

- Ran the saved `skillet/integration_tests/gokapi-backup-restore.py` inside owned
  `donbot` / `joplin` using manifest-bound guest operations. The helper checks
  runtime/profile identity, virtualization and actual container state mounts.
- The real `skillet-gokapi-backup.service` completed successfully, published one
  paired archive and restarted Gokapi. The daily timer is active. The archive
  contained native configuration/identity binding, healthy SQLite and synthetic
  file bytes; native APIs created temporary accounts without direct DB writes.
- Changed configuration, accounts and file bytes after the snapshot, then ran
  the actual `skillet gokapi restore` CLI with the service active. It recovered
  the saved config/identity bytes, account IDs/password records/permissions/roles
  (excluding consumer-owned LastOnline) and file bytes. SQLite integrity and
  native admin HTTP readiness passed. A pre-restore recovery archive retained
  the changed configuration and accounts.
- Finally restored an independent original-state archive: original accounts and
  configuration match, synthetic users/files are gone, and Gokapi and its timer
  are active. A root-only safety copy remains outside the pruned backup directory
  in the guest. No vault/provider/production state was changed by this check.
- This closes actual systemd backup/restore acceptance. The file is synthetic
  archive data, not a native uploaded share. Browser/Tailscale authorization,
  public sharing/guest uploads/limits and full repeat-apply/reboot remain open.
- Local validation also passed: Python syntax, Ruff formatting/lint, workspace
  all-target tests, Cargo formatting and strict pedantic Clippy. Routine CI only
  lints the saved helper; its destructive acceptance requires an explicit VM.

### 2026-10-29 — Donbot Takeout utility and personal Syncthing implementation

- Donbot image commit `5ea355c` selects native `gpth` v3.4.3 with an explicit
  x86_64 release/checksum and rsync/tar/parallel. ShellCheck and the actual
  installation/checksum/help script passed in a disposable Fedora container.
  This is not publication or booted-uCore image acceptance.
- Donbot explicitly selects the personal Syncthing role, retaining Chef's
  system-managed container with its worker mapped to the login user's UID/GID.
  Private home state, unit/container identity, peer port 22202, private UI/Homer
  registration and encrypted initial-settings delivery are independent of the
  shared role. Shared bootstrap payload bytes remain compatible; initialization
  and ordinary apply preserve existing application configuration and identity.
  Shared Mikochi and btrbk scopes do not expand to the home tree.
- Workspace all-target tests, strict pedantic Clippy, formatting and the
  Fedora/Joey base repeat-apply check passed. The real upstream offline generator
  preserved identity and user edits. Regressions cover role-bound names and
  credentials, private home storage, listener separation, caller opt-in and
  legacy payloads. Live personal-instance VM/provider acceptance is pending.

### 2026-10-29 — Donbot personal Syncthing live acceptance and Takeout runtime

- Updated/provisioned owned `donbot` / `joplin` with feature commit `40ebbde`.
  Both Syncthing roles initialized independently and are active. The saved
  `syncthing-instances-guest.py` helper passed before and after reboot: shared
  XML/certificate/key hashes match the pre-update baseline, personal certificates
  differ, peer ports are 22000/22202 on TCP/UDP, GUI ports remain unpublished and
  backend networks differ. The personal root is inside the login user's home,
  mode 0700; an actual container worker-created file has that user's host UID/GID
  and is writable by the user. The probe is removed after checking. Mikochi's
  mounts exclude the personal tree; Homer includes its card in Files.
- Canonical `test smoke donbot --instance joplin --with-applications` passed
  synthetic fixture/reboot and all 21 declared application repeat/reboot checks,
  including both Syncthing roles and Gokapi. The command then failed during final
  readiness because Homebrew considered an installed `et` revision outdated.
  Preserve that original result: this was not an entirely successful smoke run.
- Installed-only `brew bundle check --no-upgrade` succeeded on the same guest.
  Fix `4a7b925` applies that readiness policy and retains missing-dependency
  failure tests. Workspace all-target tests and strict Clippy passed. A separate
  live `test vm ready donbot joplin` retry then passed signed/base/user readiness.
  Readiness reinstalls captured bootstrap binaries, so current binaries are
  redeployed afterward rather than leaving the retained VM on the old capture.
- The reviewed/checksummed `gpth` v3.4.3 Linux binary also ran `--help` as the
  ordinary login user on the uCore VM. Its temporary executable was removed.
  The Fedora image installer test passed earlier; Donbot image publication and
  booted-image verification of `/usr/bin/gpth` remain pending. No workstation
  packages were installed and neither repository was pushed during this feature.
- Actual Syncthing peer transfers and allowed-human browser acceptance remain
  separate checks; no production identities, sessions or peers were imported.
- After readiness recovery, redeployed current binaries, converged current base
  units and successfully invoked the personal initializer again. The saved
  post-recovery assertions passed unchanged, and the installed generic binary
  reports source commit `4a7b925` (dirty metadata from acceptance-only working
  changes). The retained VM is Ready with current deployed artifact hashes.
- The saved Python helper passed syntax, Ruff and live guest checks; it only
  writes/removes a synthetic ownership probe. No real peer-transfer or human
  browser result is implied by these checks.

### 2026-10-29 — Donbot Takeout script dependency inventory

- Read both existing download/processing scripts and inventoried external
  commands without running the workflows or accessing the Drive remote.
  Donbot now explicitly selects file/findutils/grep/gzip/jq/parallel/rclone/rsync/
  tar/wget; Bash/coreutils come from the base. A read-only RPM inventory on the
  retained uCore VM confirmed the base already supplies most tools; wget and
  Parallel were absent there (Parallel was already in the pending image recipe).
- Parsed the actual image recipe and installed its complete package list in a
  disposable Fedora container. Every command used by both scripts resolved.
  The checksum-verified GPTH binary parsed their actual options together with
  `--help`, including noninteractive/no-copy flags; an invalid-option control
  failed as expected. No exports were processed and no rclone account was used.
- The scripts still select their bundled `bin/gpth` explicitly. The image guide
  documents selecting `/usr/bin/gpth` or PATH and configuring rclone separately.
  Source scripts and private configuration were not modified. Rebuilt-image
  publication/boot acceptance remains pending; no workstation tools were installed.

## 2026-10-31 — Physical TPM bootstrap authority-event diagnosis

- Operator collected previous/failing initramfs boot reports from the replacement
  SSD using `skillet/scripts/tpm-boot-report.sh`. Both report the same kernel
  version and volume identity, distinct boot IDs/deployments, and the same
  diagnostic arguments `rd.break=initqueue rd.luks=0`. Original reports remain
  outside the repository; no raw firmware log or machine identifiers are copied
  into source.
- Parsed both TCG EFI event logs read-only and replayed SHA256 PCR 7 from zero,
  excluding non-extending events. Both replays exactly match the corresponding
  `tpm2_pcrread` observations. Earlier PCR 7 event types, digests and payloads
  match, including SecureBoot, PK, KEK, db, dbx, SBAT and Fedora authority.
- The failing boot has one additional `EV_EFI_VARIABLE_AUTHORITY` / `MokListRT`
  measurement. OpenSSL decoded its certificate as Universal Blue kernel signing,
  CN `ublue kernel`. Its logged SHA256 digest equals the hash of the serialized
  event payload. Extending the previous boot's PCR with this event exactly
  reproduces the failing boot's PCR.
- This establishes the concrete signing-authority measurement difference.
  Earlier MOK enrollment does not ensure identical boot measurements. No TPM
  binding, firmware state, LUKS slot or disk was modified during analysis.
  Original enrollment-policy verification, clean-install implementation and
  unattended replacement-SSD acceptance are still pending.

## 2026-10-31 — Clean-install TPM transition implementation

- Physical `install prepare --root-profile tpm` now installs a separate
  prerequisite for uCore bootstrap. Rust replays the live firmware log, verifies
  the original TPM public object's SHA256 PCR 7 policy, predicts the supplied
  trusted MOK's authority event, and persists a volume-bound sealed-key journal
  before adding the target keyslot/token. The original binding remains intact.
  Target boot verification completes the journal; completed runs do not
  recreate later-removed slots. Plain-root and retained VM profiles are unchanged.
- The real Fedora pin accepted but ignored a supplied future-PCR option. The
  public-object policy check rejected that result before LUKS mutation. The
  implementation instead constructs standard Clevis envelopes with existing
  TPM/JOSE tools and verifies the actual object policy/attributes. Plaintext is
  confined to memory and private `/run` tmpfs. No workstation packages installed.
- Passed workspace tests, workspace strict Clippy, formatting, Fedora/Joey base
  apply twice, bootstrap/storage/hardware regression scripts, affected ShellCheck,
  and workflow YAML validation. Rust prediction against the operator's private
  boot reports and the official public ublue certificate exactly reproduced the
  measured target PCR. No private reports or machine PCR constants were committed.
- Passed `physical_tpm_payload_passes_real_butane_merge` using strict real
  Butane compilation. The payload retains the embedded base bootstrap unit and
  adds the TPM prerequisite/drop-in plus supplied certificate.
- Passed `real_software_tpm_bootstrap_driver` in a disposable Fedora 44 container
  with external networking disabled, an owned swtpm and a regular sparse LUKS2
  file. Actual native adapters passed initial/future restricted unlock, sealed
  intent persistence, interrupted keyslot-before-token import retry, refusal to
  overwrite an unrelated token, unchanged repeated enrollment, original-token
  preservation, recovery-key enrollment through a working non-first binding,
  and denial of both TPM paths after an additional unapproved PCR extension.
  CI runs the real compiler and software-TPM checks without a vault or hardware.
- Canonical installation parents now permit normal home/source aliases while
  preserving repository exclusion, source-leaf checks and new-output/no-clobber.
  Regression coverage rejects redirected repository output and dangling leaves.
- KVM and native libvirt are available outside the sandbox; the existing Donbot
  VM was untouched. No fresh UEFI VM or replacement-SSD unattended boot was run
  for this new flow. Regenerate the hardware bundle and USB before physical
  acceptance; the previous USB does not contain this enrollment prerequisite.

## 2026-10-31 — First-boot storage failure and installation boundaries

- Operator-provided initramfs report shows failure saving the initial filesystem
  at `/dev/disk/by-label/root`. The root partition is already LUKS2 before that
  boot's Ignition disk stage. The two observed signatures are its normal primary
  and backup headers; no conflicting filesystem signature was established.
- Copied boot metadata has one initial Fedora entry, an empty GRUB environment
  without saved-entry overrides, the first-boot marker and no encrypted-root
  boot arguments. An older listed-deployment selection is excluded. The files
  do not identify what interrupted the preceding conversion; the operator is
  uncertain about intermediate reboot history. The new TPM bootstrap unit was
  not reached in the captured failed boot. Private reports remain outside Git.
- Added a read-only post-install root probe, scoped to the confirmed disk,
  before reporting successful installation. It refuses encrypted/missing/
  duplicate roots, incorrect labels, failed inventory and ambiguous probes.
  Source filesystem signatures are not wiped automatically.
- uCore bootstrap now requires and orders after CoreOS first-boot completion
  before it can switch the image or reboot. A failed completion service stops
  bootstrap; later boots retain the platform service's normal condition checks.
- Bootstrap, storage and hardware regressions and ShellCheck passed. The
  physical retry must show the installer verification line and preserve the
  first failure before any manual reboot. Whole-install hardware acceptance is
  still pending; these guards do not prove the previous interruption's cause.

## 2026-10-31 — Replacement SSD and Bluetooth bus isolation

- Operator's subsequent fresh physical Clamps installation printed the verified
  initial XFS root, booted through the signed uCore image without recovery and
  reported `target boot verified: true`. Base apply succeeded, `/var/lib/data`
  was mounted from the encrypted root's `/data` Btrfs subvolume, and no failed
  units remained. Full credential/application delivery subsequently succeeded.
  Cold power-off/unattended power-on acceptance remains unresolved: the operator
  reported that poweroff did not turn the machine off.
- Reconnected to the replacement installation after the operator explicitly
  authorized accepting its new SSH host key. HA is rootful, BlueZ is active,
  and SELinux is enforcing. A socket connection from the actual HA container
  reproduces EACCES. A read-only libselinux policy query explicitly denies
  `container_t` write access to `system_dbusd_var_run_t:sock_file`; Unix socket
  mode alone does not authorize the connection. Audit-file queries found no
  matching records. Temporary dontaudit suppression was restored after probing.
- Implemented a private, BlueZ-filtering `xdg-dbus-proxy` with its own confined
  process domain, leaving the real host bus unmounted and unmodified. The
  installed extension has a distinct module name to preserve vendor policy.
  Workspace tests, Clippy, formatting, ShellCheck and the credential-free joey
  base integration passed. Policy compilation passed inside a disposable cached
  uCore container with `semodule -N` (no kernel policy reload).
- Created the independently owned `clamps-test-bluetooth` VM on native libvirt,
  SSH port 2207, for enforcing-SELinux assertions without credentials or a radio.
  The VM booted the signed uCore image. Runtime assertions passed with enforcing
  SELinux: real container BlueZ calls succeed, unrelated systemd calls and direct
  host-bus connections fail, broker restart succeeds and the original host socket
  label is preserved. Repeat checks passed after VM reboot, verifying policy and
  broker startup before any repair/reinstallation. This exposed and corrected a
  missing entrypoint permission for the confined readiness helper. Physical HA
  adapter discovery remains unverified.
- Standard `test smoke clamps --instance bluetooth` passed its fixture cases,
  repeat apply, reboot and final base/user readiness checks. Synthetic guest
  snapshots/journals are exported to `/tmp/skillet-bluetooth-smoke-evidence.tar`;
  focused broker results are in `/tmp/skillet-bluetooth-vm-reboot-assertions.log`.
  The image recipe explicitly declares the already-installed proxy package;
  YAML parsing and image-repository whitespace checks passed. No image was
  pulled onto physical Clamps, and no secrets were needed for these tests.
  The owned Bluetooth VM was disposed after exporting evidence and repeating
  the broker checks after the standard smoke reboot; the existing Donbot VM
  was untouched.
- Automatic approval review rejected installing the new SELinux module on
  physical Clamps because it changes a production security boundary. No broker
  policy or replacement HA container has been deployed there; approval is still
  required for that specific deployment.

## 2026-10-31 — Authenticated HA integration links

- The private HA backend returns HTTP 200 for
  `/_my_redirect/config_flow_start?domain=hue`. The deployed proxy's cross-site
  guard rejects the external documentation navigation before identity lookup,
  matching the reported 403 despite a working main UI.
- The shared renderer now permits only that exact HA landing path for GET
  `navigate`/`document` requests without Origin. Tailnet source and per-request
  identity checks remain required. Other services retain their existing guard.
- A real-Caddy regression checks both Homer and non-Homer declarations,
  preserved application queries, cleared auth-subrequest queries, denied
  identities/forged user headers, POSTs, iframes, fetches, unrelated API paths,
  path suffixes and foreign Origins. It runs in routine CI without vault/provider
  access. The generated production Caddyfile also validates with Caddy itself.
- The isolated HTTP fixture passed on `donbot-test-joplin` through the locked,
  ownership-checked guest adapter. Its first attempt exposed host-domain Unix
  socket restrictions in the fixture; loopback-only TCP stubs now exercise the
  HTTP policy without weakening SELinux. Production Unix transport has separate
  acceptance. No declared Donbot service was reapplied or restarted; the
  uploaded assertion binary and fixture containers were removed.
- A read-only libselinux query confirms enforcement is enabled and rejects
  container-to-host `unconfined_t` Unix-stream connections, accounting for the
  initial fixture's 502. No SELinux policy was installed or relaxed for this
  HTTP test. Workspace tests, pedantic Clippy, formatting, base integration and
  all Caddy CI consumer checks passed locally.
- Physical renderer deployment and an allowed-client browser check remain
  pending. The new shared binary also contains the separately reviewed Bluetooth
  policy, whose production activation still awaits the requested approval.

## 2026-11-01 — UniFi LAN firewall and production adoption

- On physical Clamps, UniFi 10.0.162 was healthy and listening on host TCP 8080,
  but the host firewall rejected LAN inform traffic. Added source-scoped rich
  rules for TCP 8080, UDP 3478 and UDP 10001 to runtime and permanent interface
  zones without reloading firewalld or restarting the controller. Rupik reached
  TCP 8080 over both wired and Wi-Fi addresses; management TCP 8443 remained
  blocked from that LAN client. The operator confirms both APs appear in the UI.
- UniFi now owns its device-port declaration and requests the shared injectable
  firewall capability before container activation. The concrete adapter observes
  active hardware-backed private IPv4 subnets, resolves interface zones, and
  converges permanent-before-runtime rich rules through D-Bus. No private CIDRs
  appear in recordings or source configuration. Rules are additive; retirement
  requires explicit cleanup rather than deleting potentially shared grants.
- Regression tests cover subnet/mask eligibility, deduplication, no-op retries,
  interrupted activation, runtime/permanent drift, preserved unrelated rules,
  recorder outcomes and preventing controller activation after firewall failure.
- `cargo test --workspace --all-targets`: 591 passed, 19 environment-dependent
  tests ignored. Pedantic workspace/all-target Clippy, formatting and diff checks
  passed. The Fedora Joey base integration passed both applies with no repeat
  service starts/restarts.
- The ignored real-firewalld test passed on the existing named disposable
  `donbot-test-joplin`, using the locked ownership-checked guest transport. Its
  public-only NIC initially failed the private-scope prerequisite as intended;
  a temporary private secondary address supplied the LAN fixture. Actual D-Bus
  queries/additions, no-op apply and repair of both drift types passed. Temporary
  rules, address and uploaded binary were removed; applications were not
  reapplied/restarted. Routine CI runs fake-backed regressions without privileged
  firewall/provider access.
- Physical full apply and a new controller/reboot smoke were not performed during
  adoption. Persistent configuration verification is not reboot evidence. Final
  production WLAN/Site Manager/reboot checks remain in the cutover plan.


## 2026-11-01 — Production DDNS handover to Clamps

- The operator stopped Rupik DDNS; read-only inspection confirmed its unit is
  masked and not running. Clamps' fresh installation initially had no DDNS
  credential or active updater. Its canonical caller now enables production
  delivery; normal remote apply will include the DDNS phase.
- Normal provisioning refused the existing unmarked public A record. A read-only
  preview confirmed the selected record, and the operator explicitly approved
  its takeover after automatic approval review required confirmation. A temporary
  Clamps-only template override enabled explicit adoption through the normal
  protected delivery path. The shared template was restored byte-for-byte;
  takeover remains false in committed source. UI/foreign-owner protections were
  retained. The persistent scoped token is in the vault, not source or logs.
- Narrow credential delivery/activation passed using the installed guest binary;
  no full application apply, binary deployment or controller restart was needed.
  Cloudflare readback with the scoped credential verified the public A address
  against Clamps' independently observed egress IPv4, the Clamps DDNS ownership
  marker and the configured proxy policy. IPv4 is enabled, IPv6 and unknown-record
  purging remain disabled. Strict repeat delivery after removing the adoption
  override succeeded. The container is running, the service active and its
  credential apply unit enabled at boot. A new production reboot was not performed.
- Workspace/all-target tests passed: 591 passed, 19 ignored. Pedantic Clippy and
  the Fedora Joey base integration passed; both applies succeeded without repeat
  service starts/restarts. Profile and CLI regressions now allow Clamps production
  DDNS while retaining caller opt-in and the independent production hold policy.


## 2026-11-01 — Physical ET, locale and firmware audit

- ET is enabled/running and listens on both TCP 2022 address families. From
  Calculon, the resolved tailnet IPv6 address accepts SSH TCP 22 but rejects
  TCP 2022. The host default firewalld zone permits SSH and has no ET grant;
  tailscale0 has no explicit zone. A source-scoped tailnet ET firewall fix is
  awaiting explicit approval after automatic review rejected policy changes.
  No production firewall change was made during this audit.
- Physical `locale -a` contains only C, C.utf8 and POSIX; the image lacks
  glibc-langpack-en despite clients/login configuration requesting en_US.UTF-8.
  Added the English locale package to the shared image recipe. Runtime acceptance
  awaits a rebuilt image and reboot; no host package installation was attempted.
- Firmware metadata refresh is already enabled. Read-only fwupd inventory offers
  Secure Boot dbx updates, not a system BIOS update. Current root bindings use
  SHA-256 PCR 7; firmware/database changes can require recovery and re-enrollment.
  No firmware was staged/installed and no BIOS settings were changed. Console
  maintenance and automation follow-up are tracked in CLAMPS-FIRMWARE.md.


## 2026-11-01 — ET tailnet firewall repair accepted

- The operator explicitly approved live and shared-image ET firewall changes.
  Added runtime and permanent TCP 2022 rich rules for standard Tailscale IPv4
  and IPv6 source ranges in the default zone. No global firewall reload or ET
  restart was performed; no LAN/public-source grant was added.
- From Calculon, direct TCP 2022 connections to both physical Clamps tailnet
  address families passed. A bounded authenticated `et -c` command returned its
  expected marker and exited successfully. This establishes the missing host
  firewall rule as the cause of the earlier rejected ET connection.
- The common image ships an ET systemd drop-in requiring/ordering firewalld,
  persisting both source-scoped grants before activating runtime grants. Tested
  its exact startup commands in a temporary oneshot under real systemd/firewalld
  on the owned disposable `donbot-test-joplin` through the locked verified guest
  helper. Unit verification, both rule sets and repeated startup passed. Existing
  rules were preserved; added rules, unit and uploaded file were removed, and
  the original VM firewall state was verified restored. No application restarted.
- All image recipe YAML parsed and diff whitespace checks passed. No Rust source
  changed. Shared-image build and next physical boot adoption remain pending;
  the live persistent rules already repair the production connection.
- Firmware/database installation remains untouched. Follow-up research for
  strict TPM policy preservation across firmware updates is recorded in
  CLAMPS-FIRMWARE.md; no unattended firmware mechanism has been enabled.


## 2026-11-01 — Derived ET LAN access and independent SSH recovery

- The operator requested LAN ET access derived from existing networking and
  source-unrestricted SSH independent of Tailscale. On Clamps, derived the private
  IPv4 subnet from up hardware NIC addresses/netmasks and each interface zone;
  added/verified TCP 2022 grants in permanent and runtime firewalld state without
  reloads, network activation or service restarts. No extra vault entry is needed.
- From Rupik, direct TCP 22 and TCP 2022 connections to both Clamps LAN interfaces
  passed. Route observation selected the physical LAN NIC, not Tailscale. SSH
  listens on IPv4/IPv6; the default zone includes source-unrestricted SSH in
  runtime and permanent state. SSH key authentication remains required. Tailscale
  was not stopped while the operator lacks console access.
- Shared baseline now requests the existing injectable LAN firewall capability
  for ET. An explicit Skip policy permits public-only/no-LAN baselines without
  contacting firewalld, while UniFi retains Reject. Other errors still propagate;
  neither policy widens a grant to public subnets or scopes SSH to private sources.
  Recorder policy fields preserve default Reject for retained recordings.
- Workspace tests: 593 passed, 19 ignored. Pedantic all-target Clippy, formatting,
  image recipe YAML parsing and diff checks passed. Fedora Joey base integration
  succeeded twice without repeat service starts/restarts, covering a container
  without eligible hardware LANs or a system D-Bus.
- Updated Rust scoped-firewall convergence passed in the owned disposable
  `donbot-test-joplin` with a temporary private address: real D-Bus rule creation,
  no-op repeat and runtime/permanent drift repair. Temporary address, binary and
  rules were removed, and cleanup verified. Its application services were not
  reapplied/restarted.
- Physical live rules are installed and persistent. Automatic convergence uses
  the new baseline code after the next controlled Skillet deployment; no guest
  binary or unrelated policy was deployed during this change. Shared image
  comments/guidance now distinguish static tailnet grants from derived LAN
  grants. Full image/physical reboot acceptance remains separate.

## 2026-11-01 — Routine deployment after sudo finalization

- Replaced the passwordless-only workstation transport assumption. Deploy,
  remote apply, selected credential delivery and physical recovery share an
  interactive sudo adapter. SSH key authentication stays with OpenSSH's agent;
  the sudo password is independently prompted, reused only within this invocation,
  and zeroized on channel teardown. Noninteractive calls retain `sudo -n` and
  give an authentication error rather than weakening policy or blocking on input.
- A minimal static Rust askpass artifact bootstraps independently of the installed
  guest Skillet. Cargo reports its path; upload bytes are verified inside a private
  uniquely named guest directory. A private SSH Unix-socket reverse forward carries
  only askpass responses; normal command/credential/binary stdin is unchanged.
  Passwords never enter command arguments, environment values, files or the vault.
  The helper/server impose message bounds, protect local sockets and re-prompt
  when sudo rejects an answer. Forward processes cannot detach through SSH config;
  their subprocess group and owned files are cleaned without application changes.
- The same ownership wrapper guards guest operations and reverse forwarding.
  Tests cover explicit agent scoping, ownership loss, broker caching/re-prompt,
  redaction, strict cleanup paths, socket permissions and bounded helper replies.
  Routine CI needs no passwords, vault, sudo/PAM, provider or VM access.
- Reusable live acceptance: `cargo run --release -p skillet_workstation --example
  sudo_acceptance -- BUTANE HOST INSTANCE` with an explicit owned host/instance. On `donbot-test-joplin`, an encrypted newly
  generated SSH key was unlocked through an isolated agent. A dedicated temporary
  account demonstrably required sudo authentication; the first synthetic wrong
  password was rejected, the next succeeded, repeated root commands reused it,
  and binary stdin (including NUL/non-UTF8/CRLF bytes) was preserved exactly.
  No-password sudo did not prompt or consume payload bytes. Noninteractive sudo
  failed closed. The original agent and application services were untouched.
- The runner verifies that its account/sudoers file are gone and helper-directory
  inventory matches the original. One intermediate live run returned a bounded
  Timeout while the VM remained running/responding. Nonsecret phase diagnostics
  were added; the final complete run passed, including cleanup. The timeout was
  not established as an authentication defect and is retained as failed evidence.
- Final local checks: 599 workspace tests passed, 19 environment-dependent tests
  ignored; pedantic all-target Clippy, formatting and diff checks passed. Fedora
  Joey base integration passed both applies without repeat service starts/restarts.
  No real Clamps password was requested and its sudo policy was not changed;
  operator execution of the updated deploy command remains the physical check.


## 2026-11-01 — shared, bounded remote sudo cache

- Generic workstation `CredentialCache` / `KernelCache` owns purpose-separated
  Linux keyrings, hashed context names, mandatory expiry, scoped eviction and
  namespace clearing. Vault storage reuses it with its retained names/payloads
  and three-hour lifetime. Same-user permissions allow independent named caches
  to coexist without depending on which session ring a thread currently possesses.
- Every existing `SudoTransport` consumer shares the thirty-minute fixed-expiry
  policy. Only a successful operation which actually requested the password can
  persist it. Reuse does not renew expiry; failures evict without replaying commands.
  Cached credentials can serve noninteractive calls. Kernel failures fall back to
  bounded invocation memory. `skillet auth lock` clears only sudo cache entries.
- Cache binding hashes effective local SSH configuration and pinned trust bytes.
  Dynamic/ambiguous trust disables persistent caching; changed binding aborts
  further privileged operations. Unit coverage includes user/host/trust separation,
  changed identity, rejection, expiry, explicit locking, unavailable kernel fallback,
  protected stdin and CLI parsing. Routine CI needs no vault/provider/VM access.
- A real-kernel ignored test passed: an independent process read a synthetic key,
  remembering the same value did not extend six-second expiry, clearing an expired
  namespace succeeded, and another namespace retained its key. Initial runs exposed
  and corrected cross-namespace permissions and expired-child enumeration behavior.
- Formatting, all-target pedantic Clippy and Fedora Joey base integration passed;
  both container applies succeeded without repeated service starts/restarts.
- Final workspace checks passed: 608 tests, 21 environment-dependent tests ignored;
  final all-target pedantic Clippy and formatting passed. Extracting the runner's
  inventory helper resolved its function-size lint; the final example compiled.
- Live acceptance passed on `donbot-test-joplin`: an isolated agent unlocked a
  generated encrypted SSH key, sudo rejected a synthetic wrong answer then accepted
  the correct one, a new transport reused the kernel credential with no terminal,
  explicit eviction stopped unattended reuse, NOPASSWD did not cache/prompt, and
  binary stdin remained unchanged. No production password or vault was needed.
- An earlier run passed authentication but failed final account-removal verification.
  The runner now explicitly closes only its generated account's sessions and checks
  bounded removal; the repeated live run passed helper and account cleanup. The
  earlier leftover synthetic account was separately identified and removed through
  the same locked, ownership-checked VM transport. The initial cleanup failure's
  exact cause was not established; production apps/agents were not changed.


## 2026-11-02 — Replacement-SSD plan reconciliation

- Reconciled active plans against the successful 2026-10-31 fresh installation
  and subsequent operator confirmations. The replacement 1 TB SSD is installed;
  final disk selection and another reinstall are not pending. The operator chose
  no restore from the stock SSD. Preserved superseded trial/rollout instructions
  in `CLAMPS-BEFORE-SSD-RECONCILIATION.md` without rewriting original evidence.
- Marked application delivery, replacement Syncthing pairing, UniFi restore/AP
  visibility, production DDNS handover and sudo finalization as completed in their
  actual scopes. Kept sustained device/client checks and off-machine receipt
  distinct from pairing, container activity and bootstrap success.
- Current-volume independent recovery/header verification, cold power-off/on,
  replacement-installation update/rollback, pending Bluetooth policy activation,
  backups/restore and supervised UPS/firmware work remain unverified. Earlier
  stock-disk reboot/update/recovery results do not close those checks.
- Documentation reconciliation only; no SSH, production mutation, reinstall,
  recovery enrollment or new live acceptance was performed.


## 2026-11-02 — Replacement-SSD cold power-on confirmed

- The operator confirms cold power-on works on physical Clamps after replacement
  SSD installation. This closes unattended physical cold-start acceptance.
- No new agent-run check was performed. Networkless boot, current-volume recovery,
  rollback and individual service/monitoring recovery are not implied by this
  confirmation. The earlier poweroff observation remains historical; no BIOS or
  firmware fix is inferred.


## 2026-11-02 — Deferred image-ownership roadmap

- Added `IMAGE-OWNED-CONFIGURATION.md`, explicitly sequenced after Clamps
  production acceptance. Slices cover pure rendering/image artifacts, a static
  service pilot, retained-state ownership migration, digest-pinned releases,
  smaller runtime apply and eventual daily staggered normal reboots.
- Researched upstream uCore staging defaults, OSTree finalization, systemd kexec/
  soft-reboot and kernel signature/lockdown behavior. Kexec can start a new kernel;
  no deployed-uCore fast-update/TPM acceptance was established. Kept it a separate
  optional UEFI/TPM VM-first experiment with later supervised physical testing.
- Documentation only. No image/runtime policy, container pin, update timer,
  reboot schedule, production deployment or firmware/TPM state was changed.
  Local Markdown targets and diff whitespace checks passed; runtime tests do not
  apply to this planning change.


## 2026-11-02 — Physical uCore kexec capability investigation

- Read-only SSH access to Clamps succeeded through the existing operator agent.
  Deployed kernel/systemd/kexec versions and kernel flags establish kexec support;
  Secure Boot and integrity lockdown are active, kexec loading is enabled and no
  kexec kernel is armed. The command/configuration details are retained in the
  image-ownership plan without private boot arguments or volume identifiers.
- Observed one staged deployment and two existing BLS entries, neither resolving
  to it. The deployed OSTree unit finalizes in ExecStop. Systemd v259 source loads
  a default entry before shutdown: this does not directly select the unfinalized
  staged update. Explicit correct target selection and ordering need integration.
- ESP is unmounted and no runtime boot-entry export exists. Unprivileged bootctl
  discovery and explicit ESP inspection failed; no privileged kexec attempt was
  made. Root privileges were unavailable via sudo -n, and no password was sought.
- No kernel loading, reboot, mount or production mutation occurred. End-to-end
  signed handoff, TPM unlock, kernel-update activation and hardware recovery remain
  unverified. The conclusion is available primitives, not a ready drop-in update
  mechanism. Normal reboot policy remains unchanged pending disposable tests.


## 2026-11-02 — Native Secure Boot/TPM kexec acceptance

- Stopped the previously running local `donbot-test-joplin`. Graceful libvirt
  shutdown did not finish; a subsequent forced stop preserved its disks and
  retained provider state. Created only the dedicated owned `clamps-test-kexec`
  on native `qemu:///session`, q35 UEFI Secure Boot, separate swtpm/NVRAM,
  LUKS2/Btrfs and native Clevis SHA256 PCR 7. No production credentials or provider
  enrollment was needed. Physical Clamps was untouched.
- Normal creation booted the signed Clamps image on kernel `7.2.9-201.fc44.x86_64`.
  Interrupted the long standard readiness wait to inspect bootstrap progress via
  the locked/ownership-checked `guest_command` adapter; no full application/user
  readiness is claimed. All guest test operations used that adapter and pinned SSH
  trust. Created only random synthetic data and a host+TPM encrypted test credential.
- A modified PE kernel section caused `kexec -s -l` to fail with key rejection;
  the genuine kernel loaded successfully. Graceful same-kernel `systemctl kexec`
  changed the boot ID, unlocked root unattended and preserved the test-data hash.
- Pinned signed upstream images used for different-kernel tests:
  `ghcr.io/ublue-os/ucore@sha256:34f0df38269a8cb5e80710c5de6cd4bcd6e1d2bb28999db437569635004d4462`
  (`stable-20261028`, kernel `7.2.7-200.fc44.x86_64`) and
  `ghcr.io/ublue-os/ucore@sha256:d1bb5bcae9592bff6483d3a0e13cb23132919fe695b26786b7b50651b276b0a1`
  (`stable-20261030`, kernel `7.2.9-201.fc44.x86_64`). Registry inspection needed
  `--no-tags`; unrestricted tag enumeration stalled and was stopped.
- Initial ordinary boot into the older release was redirected by the bootstrap
  dependency graph back through unsigned/signed Clamps. Disabling the bootstrap
  unit was insufficient because other units require it. Preserved its original
  unit and masked it in this disposable VM; also fenced automatic update/apply.
  Retried the pinned transition successfully. These were test-isolation retries,
  not evidence of a kexec/TPM failure.
- Successful tested activation: stage the signed digest, explicitly finalize
  with `ostree admin finalize-staged` while the test state is quiescent, resolve
  the exact target checksum through its generated BLS entry, and load that entry's
  kernel/initramfs/options using `kexec -s -l`. Then invoke graceful
  `systemctl kexec`. No forced handoff, signature bypass or PCR rebinding was used.
- Passed: different-kernel kexec to `7.2.7`; forward staged update to `7.2.9`;
  explicit OSTree rollback and kexec back to `7.2.7`; subsequent full firmware
  reboot with no kernel armed. Each verified a new boot ID, intended kernel and
  deployment checksum, automatic encrypted-root unlock, enabled Secure Boot and
  integrity lockdown, unchanged PCR 7 binding and identical synthetic data hash.
- Synthetic encrypted credential decrypt/hash checks and an actual systemd
  `LoadCredentialEncrypted=` oneshot consumer passed after different-kernel,
  forward, rollback and final firmware boots. Plaintext remained in process/
  systemd credential memory, not logs. Private assertions, command logs, boot
  journals and final state are retained in the run's `kexec-acceptance/` directory.
- This accepts the native VM mechanism, not a production activation implementation,
  physical device recovery, benchmark, full host application smoke, scheduler,
  fault fallback or Flatpak equivalence. Production must serialize/quiesce config
  writers around early finalization so late `/etc` changes are not lost. A later
  supervised physical trial remains required. No image, runtime provisioning,
  firmware, TPM policy or production reboot scheduler was changed.
- Final native libvirt inventory verifies both `clamps-test-kexec` and the previous
  `donbot-test-joplin` are shut off. Test artifacts/disks are retained for inspection;
  no domain was undefined. Documentation local targets and whitespace checks pass.
  No Rust/runtime implementation changed, so no new workspace test result is claimed.

## 2026-11-05 — opt-in kexec service and abrupt power-loss recovery

- Installed the actual host CLI's `skillet-kexec-activate.service` in the owned
  native UEFI/Secure Boot/swtpm `clamps-test-kexec` VM. A service start completed
  same-kernel kexec with a changed boot ID. The service installs no timer and
  rejects pending deployments; staged-update/configuration coordination is pending.
- Final worker: a blocking shutdown inhibitor prevented handoff; independent
  ownership-checked cleanup unloaded the kernel and removed its `/run` marker.
  Separately stopped the parent while its loader child armed the kernel, then
  sent SIGKILL; the actual service's cleanup again cleared kernel and marker.
- Forced `virsh destroy` after service acceptance, then started through UEFI.
  Unattended boot returned on kernel `7.2.7-200.fc44.x86_64` with Secure Boot and
  integrity lockdown, PCR7 binding, Btrfs root, expected deployment and verified
  synthetic credential/data fixture. `/sys/kernel/kexec_loaded` was `0`.
  This does not prove application database recovery or staged-update recovery.
- Fixture-only Rust load/hold worker also passed SIGKILL cleanup and a same-kernel
  handoff. Execution from `/var/tmp` was rejected by enforcing SELinux; installing
  in the guest's executable directory and running `restorecon` fixed execution
  without weakening policy. No physical host or production schedule was changed.

## 2026-11-05 — installed staged-update activation and failed-handoff recovery

- The owned native UEFI/Secure Boot/swtpm VM staged signed uCore digest
  `d1bb5bcae9592bff6483d3a0e13cb23132919fe695b26786b7b50651b276b0a1`.
  Its installed activation service finalized the selected deployment, copied a
  deliberately late `/etc` fixture and booted the expected checksum via kexec,
  changing the kernel from `7.2.7-200.fc44.x86_64` to `7.2.9-201.fc44.x86_64`.
  Secure Boot/integrity lockdown, PCR7 automatic unlock, synthetic data and
  encrypted credential verification passed after boot.
- Verified interoperability with installed OSTree: holding the sysroot's native
  locking protocol caused `ostree admin finalize-staged` to wait and time out
  before performing finalization. Production uses nonblocking OFD locks with
  inode-link validation; plain BSD flock is not substituted for this protocol.
- Staged retained signed digest
  `34f0df38269a8cb5e80710c5de6cd4bcd6e1d2bb28999db437569635004d4462` for
  failure recovery. A shutdown inhibitor blocked the actual service's handoff
  after finalization. Kernel and ownership marker cleared, the staging daemon's
  runtime mask was removed, and a subsequent apply was refused by the retained
  finalized-configuration gate.
- Forced `virsh destroy`, then started through UEFI. The expected finalized older
  deployment booted unattended with kernel `7.2.7`; the same synthetic data,
  encrypted credential and late `/etc` fixture verified. The write gate cleared
  on boot and base apply succeeded. This accepts the tested failed-handoff and
  cold-boot sequence, not arbitrary application-database or mid-finalization
  power-loss recovery. No physical Clamps changes or timer enablement occurred.
- Workspace formatting, pedantic Clippy, workspace tests and Joey base container
  integration passed; its repeated apply issued no service start/restart.

## 2026-11-05 — caller-selected kexec crate and apply-time installation

- Extracted rendering, convergence and runtime into `skillet_kexec`. Clamps
  declares the capability; Joey and Donbot opt out. Both base and full apply
  install/update the unit with the canonical host-binary path. Apply never
  starts activation, and no timer is installed. The separate installation
  command was removed; the shared guest CLI delegates worker/cleanup to the crate.
- Resource tests verify no start/restart, a no-op repeated installation, and
  recovery after an injected systemd reload failure. Profile tests verify opt-in
  isolation and actual Clamps base dispatch installing the inactive unit.
- Workspace formatting, pedantic Clippy, all workspace tests and Joey base
  container integration passed. The secrets catalogue includes the no-secret
  module and regenerated checklist. No live host or VM reboot was performed
  for this extraction; earlier native activation evidence retains its scope.

## 2026-11-06 — public image bundles and exact-source image CI

- Audited ownership in `IMAGE-OWNERSHIP-INVENTORY.md`. The first artifact allowlist
  is two `/usr/bin` executables and `/usr/share/skillet/release.json`; existing
  mutable delivery, boot references and service definitions retain ownership.
- Exporter source `b09429d4358d35e83a2d90c186393b5e4ad1f739` was committed, then
  generic/Clamps/Joey/Donbot release binaries were built from that clean checkout.
  All three bundles passed real export, identical repeat, normalized tar creation,
  extraction and verification by the transported executable. Source/version,
  hashes, permissions and the public manifest agreed. A restrictive receiving
  umask was correctly rejected until extraction explicitly preserved permissions.
- Built isolated `FROM scratch` images for every bundle and ran generic/caller
  `--version` with networking disabled. All reported the expected clean source
  revision without host libraries. Removed the temporary images afterward.
  This is executable/artifact acceptance, not uCore boot acceptance.
- Workspace formatting, pedantic Clippy, workspace tests and Joey base container
  integration passed. Pure tests cover deterministic output, dirty/mismatched
  versions, unknown hosts, dynamic/invalid ELF, repeat export and conflict
  preservation on the real filesystem.
- Prepared ucore-images to consume that full source commit, build all matching
  artifacts once, preserve/verify archive modes and copy the selected tree into
  each host image. Common-before-host ordering and signing remain. Explicit
  checkout plus `skip_checkout` preserves generated trees. Source pin existence,
  YAML/job graph, Bash syntax and ShellCheck passed locally.
- BlueBuild is not installed locally; no workstation installation was attempted.
  Hosted image build/signing and fresh/retained-state image VM acceptance remain
  unverified until the source commit and image changes are pushed. No production
  host, timer, service ownership or container pin was changed. btrbk migration is
  the next pilot after artifact/image acceptance.

## 2026-11-06 — physical Clamps kexec failure and power-cycle recovery

- Operator reported a failed staged kexec: no ping, blank display, no usable
  keyboard observation; power cycling restored access. Read-only SSH diagnostics
  confirmed finalization and the old boot's kexec shutdown target completed at
  14:48:32. No intervening boot journal exists before the 14:54 cold boot, and
  pstore contains no retained crash evidence. Failure location remains unresolved
  between final shutdown, kernel handoff and early boot; no cause is assigned.
- Current boot is the intended signed image built 2026-11-06, kernel
  `7.2.11-200.fc44.x86_64`. The finalized gate and ownership marker are absent,
  no kernel is armed and rpm-ostreed is unmasked. Zero failed units; Pi-hole,
  Syncthing, Caddy, Mikochi, Homer and Tailscale report active. These observations
  do not establish application-data integrity or full client-path health.
- Both image-owned `/usr/bin` executables report source `b09429d4358d`, accepting
  their presence/version on this physical image. Mutable runtime delivery remains
  active; no executable-precedence or service-owner migration is accepted here.
- An earlier physical attempt reached a new boot successfully; this repeated
  failure keeps unattended physical kexec acceptance open. No further reboot,
  firmware/TPM mutation or production change was performed by the agent.

## 2026-11-06 — btrbk image ownership pilot, native retained VM

- Tested source `3c485f872abe5fb5d87672888c78767af99cc3c9`. All three host bundles
  rendered without private inputs and passed normalized archive extraction and
  re-verification using their transported executable. Six artifact hashes/modes
  plus the release manifest cover binaries and selected btrbk vendor files.
- Local OCI images were built from the cached public common image
  `68aa32dbcb86…` with the supplied clean bundle. The legacy baseline included
  binaries only; the vendor candidate included all btrbk artifacts. Actual OSTree
  commits: baseline `ffe586e63e68…`, vendor `c554a0bafeab…`. Local imports were
  explicitly unsigned; this does not accept publication/signature enforcement.
- Owned native `clamps-test-kexec`: UEFI Secure Boot, independent swtpm, encrypted
  Btrfs root and `/data` mount. Its disk was expanded to 30 GiB for local OCI input
  and OSTree storage. Bootstrap/update owners remained fenced for this test.
  No provider credentials, production networking or application state were delivered.
- Passed fresh **module** state on the vendor image, retained legacy upgrade,
  preservation/refusal of an administrator edit, and refusal while an actual
  oneshot worker was `activating`. Recovery from a fixture stopped after the first
  legacy file relocation retired the remainder and activated the vendor timer.
  This partial-state fixture is not a process-kill or power-loss injection test.
- Repeated apply kept the active timer timestamp and receipt unchanged. Effective
  unit fragments/enablement moved to `/usr/lib/systemd/system`; retired copies
  retained legacy bytes. Actual `ExecStartPre=/usr/bin/skillet-clamps btrbk prepare`
  and btrbk execution succeeded. A real snapshot was restored to a separate
  disposable subvolume, compared, then only that restored test copy was removed.
- Normal reboot retained vendor units, data and a synthetic encrypted credential.
  A missing data mount was refused inside a private mount namespace. Unit syntax
  verification passed with the real generated mount-unit search paths included.
- Actual `rpm-ostree rollback` returned to the baseline. The retained caller
  reconciled the shared `/var` receipt with its legacy `/etc` units, enabled the
  correct timer and created a snapshot. Synthetic data and credential hashes
  remained correct. Final boot: Secure Boot enabled, no armed kernel, zero failed
  units. VM shut down normally; both recorded local VMs are now off.
- Initial archive import exceeded the bounded SSH client; the daemon continued.
  Target staging and transaction completion were independently checked before
  reboot. Directory-based OCI import initially needed public cache permissions
  for its unprivileged helper; the final candidate imported only two new layers.
- Final local checks: formatting, pedantic workspace Clippy, workspace tests
  (635 passed, 21 existing ignored), Joey base container integration (two applies,
  no repeat start/restart), and image workflow actionlint passed. Shared real/mock
  resource contract tests additionally cover regular reads and verified retirement.
- Private reproducibility inputs/logs are under the owned run's
  `image-btrbk-acceptance/` (assertions, Containerfiles, release/input manifests and
  case logs). Fresh Ignition/whole-host acceptance, hosted signed pilot image and
  production migration remain open. Physical Clamps and its kexec policy were unchanged.

## 2026-11-06 — semantic Skillet source releases

- Local annotated tag `skillet-v0.1.0` peels to
  `02ced894cbbd907ab50dd4d544b2afb63a6da05c`. Every Cargo member inherits the
  workspace version. ucore-images replaces the commit-only file with
  `skillet-release.json`, selecting version `0.1.0` and that exact commit.
- Nine independent Git/metadata tests passed: tag/version/commit consistency,
  actual retag drift, lightweight-tag refusal, dirty/untracked source, inherited
  versions, strict lock schema, binary identity and published-release metadata.
  They require no vault, provider account or pre-existing workstation Git identity.
- Local fmt, pedantic workspace Clippy, workspace tests (635 passed, 21 existing
  ignored), Joey base integration, Ruff check/format and Mypy passed. Both repos'
  complete workflows passed pinned actionlint/ShellCheck, including the reusable
  CI full-check input and release publication job.
- Built every release binary from the clean tagged commit. The validator accepted
  real generic/caller versions and the consumer's generated lock. All three host
  bundles rendered, survived normalized tar transport and re-verified using their
  transported binaries. Temporary public artifacts are in
  `/tmp/skillet-v0.1.0-acceptance/`.
- Published-release response validation additionally passed with an explicitly
  labelled JSON fixture. No hosted release workflow or real publication is accepted
  by this result. An anonymous remote tag query found no existing Skillet release
  tags. Neither commits nor the new tag were pushed; no GitHub settings changed.
- The tag workflow reuses full CI before publishing; image CI requires the matching
  published release before compiling its locked source. Repository-side release
  immutability and first hosted publication/build acceptance remain unverified.
  Production hosts, runtime configuration and local VM power state were unchanged.

## 2026-11-06 — cargo-release preparation

- Pinned the already available cargo-release `0.25.16`. The launcher checks its
  version before delegation, uses explicit isolated configuration, and permits
  local preparation only. `master` is required; crates.io publication and automatic
  Git pushes are disabled. The GitHub source-publication gates remain unchanged.
- Actual tool acceptance passed in a cached uCore container using read-only
  existing Rust/tool mounts. The native executable requires glibc newer than this
  Rocky 9 workstation provides; nothing was installed or replaced on the host.
  Upstream still needs read-only crates.io name lookups with publishing disabled;
  Cargo dependency resolution in the fixtures was offline.
- A temporary monorepo workspace with two dependent inherited-version crates
  successfully cut `0.1.1` and `0.1.2-rc.1`: exactly one commit and annotated tag
  each, matching lockfiles/source validation and unchanged local bare-remote refs.
  Dry-run and forbidden-branch refusal preserved repository state. The fixture
  is now an explicit CI job using the same tool pin and no provider/vault access.
- Twelve Python unit tests, Ruff check/format, Mypy, all workflow actionlint and
  embedded shell validation passed. Rust formatting, pedantic workspace Clippy,
  workspace tests (635 passed, 21 existing ignored) and Joey base integration
  passed; its second apply issued no service start/restart.
- No real workspace version was bumped, release tag changed, commit pushed or
  release published. Existing `skillet-v0.1.0` and the consumer lock remain intact.
  Hosted CI/tool installation and first release publication remain unverified.

## 2026-11-06 — Mikochi empty directory table diagnosis and broker fix

- Read-only physical Clamps inspection confirmed populated Syncthing data,
  matching Mikochi bind mount/identity and successful directory creation.
  Verified HTTPS requests returned 200 with 15 folders for `/api/browse/`,
  403 from the identity broker for `/api/browse/?`, and 200 for populated query
  forms. Chromium reproduced the empty table and failing bare-query request.
- Caddy's auth rewrite clears query contents but preserves Go's `ForceQuery`
  marker. The broker now accepts exactly GET `/auth` and `/auth?`; both retain
  fresh policy/WhoIs checks. Nonempty queries, other paths/methods, missing or
  duplicate peer headers, forged identity and revoked users remain denied.
- `cargo fmt --all -- --check`, workspace Clippy with `-D warnings`, and
  `cargo test --workspace --all-targets` passed with the explicit native target
  `--target x86_64-unknown-linux-gnu`: 635 passed, 22 ignored. Unix-socket broker
  regression checks observed both exact request targets and revocation.
  Sandbox socket restrictions required running tests outside the sandbox.
- Real Podman/Caddy tests `real_caddy_authorizes_empty_queries_and_preserves_backend_uri`
  and `real_caddy_no_auth_refresh_stays_behind_identity_gate` passed with that
  native target. The new CI case checks absent, bare-empty and populated queries,
  original backend URI preservation, and denial after authorization revocation.
- A separate Chromium diagnostic rewrote only its own bare browse queries to
  add a harmless parameter: all 15 root folders and navigation into a folder
  rendered successfully. This confirms the query-specific diagnosis, not
  deployment of the broker fix. No production configuration or data was changed.
- Configured static-musl builds, Joey base integration and
  `cargo run --release -p skillet -- test smoke clamps --instance mikochi-empty-query`
  could not complete: `x86_64-linux-musl-gcc` was absent, including at the
  documented `/opt/x86_64-linux-musl-cross/bin` path. Those checks remain
  unverified; no toolchain was installed and no VM was created by these attempts.
- Production activation remains pending: this session has no sudo on Clamps.
  Deploy the updated generic Skillet binary and restart
  `skillet-tailnet-ui.service`, then verify ordinary browser listing/navigation.
  Retain all other browser, containment and reboot gates in the active UI plan.

### Follow-up: available development-container musl toolchain

- The running Ubuntu development container provides
  `/usr/bin/x86_64-linux-musl-gcc`; the earlier host-only toolchain search missed
  it. No compiler installation was needed. Cargo commands ran as the existing
  `giacomo` account in the shared Skillet checkout.
- `cargo build --release -p skillet -p skillet-clamps` passed with the workspace's
  default musl target. Both artifacts were verified as static PIE executables,
  and their version commands ran successfully on the host.
- Default-target formatting, strict workspace Clippy and all workspace tests
  passed: 635 passed, 22 ignored. Joey's Fedora base integration passed both
  applies; the repeat apply issued no service start/restart.
- The default-musl real Caddy empty-query regression passed. The changed CI
  workflow passed the same pinned actionlint container used by CI.
- The freshly built static CLI reached VM smoke artifact validation, but the
  named `mikochi-empty-query` instance has no recorded VM artifacts
  (`VM artifact I/O: No such file or directory`). VM smoke and production
  activation remain unverified; this build attempt did not create a VM or
  deploy to Clamps.

## 2026-11-06 — physical Home Assistant backup credential recovery

- A credential-redacted native WebSocket probe confirmed that the installed
  backup API token was rejected. The operator replaced the token in KeePassXC
  and delivered it through the existing encrypted credential path.
- The physical backup unit exited successfully at 23:55 CET, publishing one new
  encrypted archive. The hourly exporter timer was enabled and active, and the
  host reported zero failed units. Temporary diagnostic files were removed.

## 2026-11-07 — standalone credential delivery SSH defaults

- `secrets deliver HOST SERVICE` now defaults its SSH destination to the selected
  host alias, matching remote apply and deploy. Optional `--target` still accepts
  a bare alias or `USER@HOST` without changing the selected host profile.
- CLI regression coverage passed for two host/service selections with default
  and explicit destinations. Actual command help shows the target as optional.
  Workstation instructions and the host-application design were updated.
- Musl formatting, pedantic workspace Clippy and all workspace tests passed
  (636 passed, 22 existing ignored). Joey base container integration passed both
  applies with no repeated service starts/restarts; cleanup used its normal
  SIGKILL fallback after the container ignored SIGTERM.
- This changes workstation argument handling; no production deployment or
  credential delivery was performed for this slice.

## 2026-11-07 — Quantum replacement: local slice and base VM

- On `feat/filebrowser-quantum`, the shared Syncthing composition selects the
  reusable Quantum module instead of Mikochi. The official `2.0.2-stable` image
  uses native proxy login, the existing identity header/backend, mapped file
  ownership and separate SQLite/cache state. Newly rendered Caddy payloads
  disable the old frontend refresh mode; retained payload readers still support it.
- The actual pinned container passed proxy login, missing-identity refusal,
  browse/upload/download/rename/delete, mapped ownership and refusal of a source
  symlink into the private SQLite database. A synthetic PDF returned correct
  partial bytes for a Range request. No mobile rendering claim follows from this.
- Legacy retirement checks the completed receipt, preserves the Quadlet in a
  recovery file and stops its service. Tests covered missing receipts and modified recovery content,
  retained file data and an interrupted retirement/reload retry.
- Local fmt, pedantic Clippy, workspace tests (638 passed, 22 existing ignored),
  Joey base integration, Ruff/Mypy and pinned workflow actionlint passed.
- Created owned `clamps` / `quantum` with SSH port 2203. Its first and signed
  uCore rebases completed and base/user-environment readiness passed. Creation's
  waiting CLI was interrupted to inspect bootstrap through the owned logs command,
  then resumed with the normal ready command; the VM was retained throughout.
- Full application/HTTPS provisioning, reboot smoke and actual phone approval
  remain pending vault unlock. Production hosts and existing VMs were unchanged.

## 2026-11-07 — Quantum disposable VM acceptance

- Full test provisioning passed for owned `clamps` / `quantum`. Expanded the
  plain-root source disk to 64 GiB using the ownership-checked helper. This
  workstation's public-address passt backend needed a disposable private LAN
  fixture before UniFi/full apply; the fixture persists across reboot.
- The first application smoke failed after reboot: the temporary LAN address
  vanished and Quantum lacked independent boot activation. Added its explicit
  boot target, covered the directive and recorded the general service rule.
- After recovery through normal readiness and verified binary update, the full
  smoke passed: fixture phases, declared applications, repeat apply, persistence,
  Quantum dual-stack health and sibling-container backend isolation.
- HTTPS certificate covers the files hostname and uses the intended staging CA.
  The tagged workstation received the expected 403. Authorized phone/browser
  acceptance remains pending; this does not establish mobile PDF rendering.
- Repeated workspace tests: 638 passed, zero failed, 22 ignored. Pedantic Clippy
  and formatting passed. Earlier real pinned-container file/PDF tests passed.
- Production was unchanged. The disposable VM remains for operator inspection.

## 2026-11-07 — Quantum inline PDF preview

- Added a per-service exact `GET /api/resources/view` exception to Caddy's
  browser cross-site guard. It accepts only an absent or same-service Origin;
  foreign Origins remain denied and every request keeps tailnet authorization.
  Older Caddy payload readers remain compatible.
- Updated the disposable `clamps` / `quantum` VM. The generated Caddyfile
  validates with its running Caddy container, the service is active, and the
  declared route is present. The operator confirmed PDF preview succeeds in
  the phone browser; PDF downloads were already working. Upload and multipage
  PDF checks remain open.
- `cargo fmt --all -- --check` and pedantic Clippy for `skillet_caddy` and
  `skillet_hosts` passed. Their relevant tests passed (28 Caddy tests and 40
  host-profile tests). Three Caddy Unix-socket tests were filtered because this
  sandbox denies socket creation. The local Podman validation test could not
  start because `/run/user/4000/libpod` is read-only; the actual Caddy parser
  validation above ran inside the disposable VM.
- Production was unchanged; no real domain, zone ID, or credential was recorded.


## 2026-11-08 — optional maintenance/collector vendor units

- Image bundles now include kexec activation/normal-reboot service/timers, HA
  backup export/freshness service/timers and NUT collector service/timer under
  `/usr/lib/systemd/system`. Disabled presets cover every optional unit, and the
  release manifest hashes all output. Rendered commands use `/usr/bin/skillet`.
  Caller selection and successful credential-gated monitoring retain activation.
- Shared ownership reconciliation preflights each complete vendor group and
  exact known `/etc` overrides. Kexec/NUT also require their retained receipts;
  old HA installers had none and are recognized by exact generated content.
  Recovery copies are preserved; partial/mismatched image groups and custom
  edits are refused. Tests cover interruption before reload completion and retry,
  busy consumers, repeat apply and runtime metric-input changes. Rollback fallback
  repairs timer enablement when `/etc` becomes the definition owner again.
- HA export freshness now allows 36 hours, consistent with daily publication.
  Runtime metric sockets and NUT UPS selection stay in root-only environment
  files rather than public image output. Older images keep legacy installation.
- Local workspace tests passed: 646 passed, 22 existing ignored. Workspace
  pedantic Clippy and formatting passed. Initial socket tests required execution
  outside the socket-restricted sandbox. An intermediate repeat ran out of
  `/tmp` space; the generated debug cache was relocated to the workspace disk
  and the final full checks passed. No workstation packages were installed.
- Scoped native systemd acceptance used owned `clamps-test-kexec` via the
  manifest/domain-checked transport. The fixture used an ephemeral `/usr`
  overlay and harmless runtime action overrides: no reboot, real backup,
  Datadog or UPS action was exercised. Legacy override retirement, preservation
  of recovery copies, unchanged timer activation timestamps on repeat apply,
  refusal/preservation of a custom edit, effective `/usr/lib` fragment paths,
  and real systemd syntax validation passed. Verification includes CoreOS's
  generated mount-unit search paths. Fixture timers are stopped/disabled before
  teardown. Command: `cargo run -p skillet_workstation --example
  vendor_units_acceptance -- ../butane clamps kexec`.
- A separate fresh `clamps-test-image-units` was created without provider
  credentials. SSH became unreachable while waiting for signed bootstrap;
  serial inspection produced no output, and a forced power cycle did not
  complete readiness. It was destroyed. Fresh signed bootstrap, published-image
  persistence/rollback and physical rollout remain unverified; retained VM unit
  acceptance does not replace those gates. Production Clamps and the running
  Quantum trial were not changed.
- Final teardown confirmed `clamps-test-kexec` shut off and the existing Quantum
  trial still running. Native fixture output is retained at
  `butane/runs/clamps-test-kexec/vendor-units-acceptance.log` (ignored local data).


## 2026-11-08 — connected NUT USB permission repair

- Operator logs from physical Clamps show `usbhid-ups` failing to open USB HID
  devices with insufficient permissions; full apply then stops at driver
  activation. Source inspection found the scoped udev rule only created the
  alias/hotplug trigger and did not grant the consumer group USB-node access.
- Added `GROUP="nut", MODE="0660"` for the caller-selected USB vendor/product
  pair. Existing rule hashing/reload/retrigger converges already-connected
  devices before driver activation. The fix does not weaken service privileges
  or alter SELinux policy.
- NUT tests: 13 passed, one existing real-container test ignored. Pedantic
  module Clippy and formatting passed. Regression coverage includes upgrading
  the old rule with a connected device and idempotent subsequent apply.
- Live SSH authentication was unavailable, so actual device ownership/labels,
  driver/collector recovery and physical USB acceptance remain unverified.
  Deploy/apply the fix and verify native `upsc` plus collector status.
- Subsequent physical verification after operator apply passed: the USB node is
  root:nut mode 0660; driver, server and monitor are active. `upsc` reports online
  mains, 100% charge and current electrical readings. Full apply and the metric
  collector both completed with status 0; the collector timer is firing every
  30 seconds. Cloud ingestion and battery/shutdown behavior were not exercised.
  The connected device identifies as BR1000ELCD, differing from the descriptive
  CP1500 AVR label; its configured USB vendor/product IDs match.

## 2026-11-08 — release dependency PR automation

- Added a stable-only job after successful release publication. It checks out
  the tested source commit and ucore-images main, revalidates the tested lock
  against the published release, then creates/updates a version-specific PR
  changing only `skillet-release.json`. It does not auto-merge or push main.
- Cross-repository permission uses the CI-only `UCORE_IMAGES_PR_TOKEN` secret,
  restricted to ucore-images Contents/Pull requests write access. Setup is in the
  release guide and generated secrets checklist; no vault entry is required.
  Missing credentials fail the proposal job without undoing publication.
- Cached actionlint container passed workflow/shell validation using an isolated
  labeled copy of the workflows; the source checkout was not relabeled.
  Release-tool tests: 12 passed. Secret-catalogue tests: 15 passed, including
  generated-document equality. Live release/PR creation remains unverified until
  the GitHub secret is configured and the workflow runs on a published release.

## 2026-11-08 — preserve annotated release tags in Actions checkout

- Run 42524933281 failed annotation validation for `skillet-v0.1.1`. GitHub's
  remote ref is an annotated tag. Runner logs show checkout fetching all tags,
  then force-fetching the event's peeled commit SHA into the local tag ref,
  replacing its annotation. Cargo-release created the correct remote tag.
- Identity and build jobs now select the event commit explicitly, preserving
  the fetched annotated refs and the existing strict validator. Publication and
  proposal jobs already select explicit tested commits.
- A real-Git regression reproduces the destructive refspec, verifies refusal,
  and validates commit-only checkout with the annotated ref retained. Release
  tests: 13 passed; actionlint passed. Hosted confirmation requires a new release
  containing this workflow fix; rerunning the old tag uses its old workflow.

### 2026-11-11 — NETGEAR collector implementation checks

Native GNU workspace Clippy and all-target workspace tests passed. Updated
core/Datadog Clippy and 15 Datadog tests passed, including explicit-empty
inventory handling, invalid journal refusal and repeat secret cleanup. Four
Python collector tests and Ruff passed. The locally built collector image
passed non-root import/snapshot acceptance after fixing copied-file permissions.
VM lifecycle acceptance remains pending: the named `clamps switches` creation
command was started, but successful guest lifecycle execution is not established.
No production collector or Datadog alert has been deployed. Image publication,
actual Agent parsing, switch attribution and physical acceptance remain open.

### 2026-11-11 — Switch collector reboot and generic kexec dispatch

Disposable `clamps-test-switches` completed dummy-credential Datadog apply and
normal reboot. Post-reboot boot ID was
`4ce422c0-0c2b-45d4-9252-2f48345debf3`; collector and Agent were both active,
and loopback metrics returned collection failure with no fabricated port data.
The real Agent discovered the OpenMetrics instance but emitted zero metric
samples: ingestion acceptance remains failed/pending investigation, not passed.
Rotation, removal and successful synthetic switch observations remain pending.

The VM's kexec failure was an unrecognized `kexec` subcommand in the generic
image binary. Generic CLI dispatch now exposes the shared runtime; formatting,
Clippy and CLI/Datadog tests pass. This source fix has not been deployed in an
image or exercised as a kernel handoff on this VM.

### 2026-11-11 — Collector OpenMetrics ingestion correction

The zero-sample result was corrected by declaring metric family types explicitly.
The locally rebuilt collector was restarted in `clamps-test-switches`; the actual
Agent OpenMetrics check then emitted two gauge samples (collection success and
last-success timestamp), versus zero before the change. The unreachable dummy
switch intentionally produced no port readings. This proves local Agent parsing,
not Datadog backend ingestion or successful physical-switch polling.
Five collector unit tests, Ruff and commit-hook Mypy passed.

### 2026-11-13 — Rust 1.100 release preflight

The 0.1.8 release failed on three Rust 1.100 Clippy Option-combinator lints;
local validation had used Rust 1.99. Replaced the expressions without changing
fallback semantics. Rust 1.100 workspace Clippy and all-target musl unit tests
passed, as did the Fedora repeat-apply integration, private UI Caddy tests,
pinned cache build/tests, Gokapi, Syncthing, Quantum, NUT runtime, installation
scripts, real Butane TPM payload and isolated software-TPM driver tests.

The initial full run stopped at a Pi-hole restart assertion. An isolated retry
and the complete two-test Pi-hole CI step both passed. Cause remains unproven;
fixture assertions now retain Podman stderr for recurrence. This was not an
uninterrupted green suite run.

CI and local release preparation now consume the same 13 Skillet command
entries from `tools/ci-checks.json`. Executed launcher releases run every entry
before delegating release mutation; dry-run previews remain quick. Tests cover
failure stopping mutation, CI/manifest parity and fail-fast execution. All 19
release-tool tests, Python lint/type checks and pinned workflow lint passed.
Real pinned cargo-release fixture acceptance passed in the existing Ubuntu
container; the host cargo-release binary requires a newer glibc. No host tools
were installed and no real tag or remote reference was changed.

## 2026-11-13 — Explicit OS staging schedule

Kexec opt-in now converges rpm-ostreed-automatic.timer to 06:30 Europe/Paris,
clearing vendor boot-relative intervals and random delays. Persistent catch-up
is disabled to avoid an immediate activation during boot/apply. A receipt retries
interrupted reload/activation and avoids restarting an unchanged timer.
All 15 kexec library tests and all-target Clippy passed on Rust 1.100 using the
GNU target. systemd-analyze calendar confirmed the next 06:30 CET occurrence.
No live timer mutation or reboot was performed: remote noninteractive sudo
requires authentication. Physical activation remains to be verified after apply.

## 2026-11-13 — Nested Cargo build cache stability

Shared artifact builds now remove inherited Cargo package/invocation metadata
before launching Cargo, preserving user cache, target, linker and toolchain
configuration. This prevents `cargo run` metadata from alternating dependency
fingerprints between workstation and nested guest/helper builds.
Workspace all-target tests and pedantic Clippy passed on Rust 1.100 with the
musl target. Six artifact tests passed separately, including an offline real
Cargo fixture: builds with two differing parent identities and then no parent
identity reused fresh library/build-script artifacts after the first build.
No remote apply or VM/service mutation was performed; no container resources
changed. The first build after this fix may rebuild old contaminated artifacts.

## 2026-11-13 — Scoped Home Assistant MCP machine access

Identity-protected HA routes now select a separate broker scope for exactly
/api/mcp. Fresh LocalAPI WhoIs permits the exact tag:ha-assistant tag there;
all other paths/sites retain human-only access. Tagged identities without a
human UserProfile are supported. Native HA Authorization passes unchanged and
machine identity is not copied to HA as a human identity header. Browser
cross-origin guards and private backend isolation remain in force.

Musl workspace all-target tests and workspace pedantic Clippy passed on Rust
1.100. Caddy tests passed (33 ordinary tests, six runtime tests normally ignored).
The real Caddy container validate/adapt test additionally passed with the scoped
route. Unix-socket broker tests cover exact scope, tag removal/prefix rejection,
forged identity headers and malformed auth paths/queries. No live deployment or
HA MCP token authentication acceptance was performed. Activation requires the
new image-owned broker binary plus regenerated Caddy configuration; Tailscale
connectivity grants and assistant HA token remain operator-managed. Already-open
MCP streams are not continuously reauthorized.

## 2026-11-13 — UniFi native backup exporter

Operator changed native backup creation to Thursday 01:30 with seven copies and
reports a new `.unf` is available. UniFi callers now select a daily 03:30
Europe/Paris exporter using their shared Syncthing files root and owner. On
Clamps the destination is `/var/lib/data/syncthing/data/backups/unifi`. Native
backup creation/retention is unchanged. Export retains seven managed copies,
never source backups or unrelated files. Units are image-owned with disabled
presets and activated only by the selected caller. Generic and host CLIs share
`unifi export`; no vault entries or controller API credentials are introduced.

Musl workspace all-target tests and pedantic Clippy passed on Rust 1.100.
Filesystem tests cover stable/fresh/temporary files, private ownership/modes,
idempotent publication, seven-copy retention, conflicts and symlink refusal.
Host-profile tests verify caller-selected storage and absent optional selection;
image tests verify deterministic unit packaging and disabled presets. Runtime
export uses atomic no-replacement publication, source/copy hashing and metadata
checks, plus a guest export lock and activation/writer coordination.

SSH to physical Clamps succeeds, but noninteractive sudo requires authentication.
No live export, timer activation, Syncthing peer receipt or restore is claimed.
Verify the existing `.unf` after the new image boots with its authoritative
export command. Operator separately confirms HA backups replicate via Syncthing;
that does not establish UniFi peer receipt.

## 2026-11-13 — Shared host Ethernet negotiation metrics

Datadog opt-in now installs a module-owned physical NIC collector timer every
30 seconds. Static service/timer units ship disabled in every image; only
successful credential-gated Agent convergence enables the timer. It is included
in the Agent's systemd check. Generic and host binaries share `metrics nic`.
Sysfs hardware associations discover Ethernet NICs without per-host inventory;
virtual devices and both Wi-Fi sysfs markers are excluded. Valid carrier loss
reports speed zero. Unknown speed is omitted and collection success becomes zero.
Metrics use the existing private Unix DogStatsD socket and `interface` tags;
Agent host/environment tags and credentials remain unchanged.

Musl workspace all-target tests and pedantic Clippy passed on Rust 1.100. Four
focused collector tests passed after final formatting: physical discovery,
unknown/disconnected speed semantics, recovery, tag safety, idempotent timer
activation and exact image override migration. Image packaging and Agent config
regressions also passed. Static release binary built successfully.

A SHA-256-verified temporary binary ran unprivileged `metrics nic --dry-run` on
physical Clamps: enp1s0 link_up=1, speed=1000 Mbps, collection_success=1;
enp2s0 link_up=0, speed=0, collection_success=1. The temporary binary/directory
were removed. Installed binaries, services and cloud telemetry were unchanged.
Actual timer recovery and Datadog ingestion remain post-image rollout checks.

## 2026-11-13 — physical kexec reliability failure

Operator reports kexec hung and required forced power-off. Previous-boot logs
show successful deployment finalization and accepted kexec shutdown at 16:35;
no persisted boot is recorded until the 16:47 power-cycle boot. The new signed
image is active with Skillet 0.1.11 and no failed units. Recovered-boot i915
VBT/port warnings and empty pstore do not identify the hang's cause. Keep physical
kexec reliability open despite previous successful VM/physical attempts.
Read-only diagnostics only: remote sudo requires a password; no mask, reboot,
firmware change or graphics workaround was applied. Investigation is tracked
in CLAMPS-I915.md.

## 2026-11-13 — Containerized local UniFi API readiness

General rule saved separately in b9f68e5: new operational helpers use Rust/musl
and minimal container delivery, published by devmachine CI, without new Python
helpers. The readiness binary is a dedicated workspace crate; its multi-stage
build produced a scratch image of 5,370,548 bytes, user 65532:65532, containing
only its static executable. The helper polls the literal-loopback /status API,
rejects startup HTML/redirects/non-ready JSON, limits bodies and request times,
and stops after at most 180 seconds. No controller credentials are consumed.

An image-owned on-demand oneshot runs the host-network, read-only, capability-
free container with newer-pull/cached-image fallback and a 210-second total
startup limit. Cleanup removes its reserved container on every stop path. HA
gets Wants/After only when its caller also selects local UniFi; it can start
after readiness failure and receives no restart/stop propagation. First apply
converges the local provider before its consumer, preserving earlier bootstrap
services. Dropping the dependency retires only the known drop-in and retries
an interrupted reload. Installing the dependency does not restart running apps.

Musl workspace all-target tests and pedantic Clippy passed on Rust 1.100.
Readiness parser/loopback/deadline and real HTTP startup-transition tests passed.
The actual scratch container passed HTML-to-ready and hung-response timeout
fixtures. The pinned CI actionlint container accepted the new publishing
workflow; PR builds/test do not publish, while default-branch and daily builds
publish after runtime acceptance. No workstation packages were installed.

The same container successfully probed Clamps' real HTTPS controller through a
short-lived SSH tunnel; the tunnel was closed. No production services, tracking
state, configuration or images were changed. GHCR publication/visibility,
disposable systemd boot ordering and physical first-boot presence recovery
remain rollout acceptance; see CLAMPS-UNIFI.md. No reboot was attempted.

## 2026-11-15 — physical normal reboot and update activation

Operator initiated an ordinary systemctl reboot. Confirmed a changed boot ID and
active November 14 signed image. Wired and Wi-Fi addresses answered from Rupik;
SSH through the LAN jump and subsequently direct tailnet SSH succeeded. Operator
also confirms Tailscale and LAN access. All six checked core application services
are active. Datadog's first startup healthcheck failed, then recovered to healthy
31 seconds later and stayed healthy on the following check. No healthcheck reset
or service restart was performed. The runtime kexec mask cleared with reboot;
agent did not re-mask or trigger further activation. This successful normal boot
does not establish physical kexec reliability or eliminate intermittent hangs.

## 2026-11-15: Clamps normal reboot selection

Clamps now opts into `NormalReboot`; successful daily 06:30 Europe/Paris staging
invokes `skillet-reboot-activate.service`, including no-update runs. The service
uses the existing normal reboot worker with automatic kexec/soft-reboot disabled.
Legacy independent timers remain disabled. Existing `ucore-kexec` monitoring
selection is preserved. Installation does not start activation.

Passed: workspace all-target tests, pedantic Clippy, and the Clamps base container
check (two applies; second emitted no start/restart). Regression checks cover
mode replacement, interrupted daemon-reload retry, host opt-in, image rendering,
and explicit firmware-reboot command environment. Container fixture now accepts
the already-used timer-disable operation.

No live apply or reboot performed for this implementation. Operator deployment:
`cargo run --release -p skillet -- apply clamps`, then inspect the staging
OnSuccess hook and the next scheduled normal reboot. Earlier physical normal
reboot success is recorded separately; automated physical acceptance remains
pending deployment.

## 2026-11-15: Operator confirms production backup replication

Operator inspected HA and UniFi exports under the shared Syncthing backups
folder and confirmed actual mirrored copies on other machines. Scheduled backup
export and off-machine receipt are accepted, not merely inferred from pairing.
HA listing contains seven daily archives dated November 9–15, exported at 04:00.
UniFi listing contains the November 1 native archive. Its export and replication
are accepted; newer weekly native generation is not demonstrated by that file
listing and remains a narrowly scoped freshness check. No new restore was run;
independent received-copy restore remains separate from earlier live/local
restore evidence. Reconciled migration, parity, HA, UniFi and companion plans.

## 2026-11-15: NETGEAR traffic and PoE telemetry

Added Agent allowlist coverage for existing cumulative RX/TX MB gauges. Extended
the existing collector with per-port RX/TX/IO MB/s rates, upstream switch-wide
rates and interval volumes, plus available PoE watts, volts, milliamperes,
temperature, class, enabled/delivery/fault indicators and fixed status labels.
Per-port labels are preserved; missing/invalid readings are omitted and failed
polls retain the existing stale-data suppression. All families are explicitly
allowed by the Agent configuration. Decimal MB conversions and PoE fields were
checked against pinned py-netgear-plus source commit
`7db2f70847a94955eea1666760beed9da592a8f6`. CRC remains deferred because that
version's formatter exposes only the final port's CRC interval delta.

Passed: full workspace all-target tests, pedantic Clippy, ten collector tests
on the workstation and inside the built non-root collector image; actual image
imports its pinned library and renders typed aggregate/per-port OpenMetrics.
No live switch changes, production deployment or extended cloud ingestion were
performed. Publish the collector, let its selected image update/restart, and apply
the new Agent configuration before checking Datadog. No OS reboot is required.

## 2026-11-16: Donbot parallel ingress and Jellyfin bootstrap

Public preparation/cutover code is committed separately in 275f9434. Preparation
serves temporary machine-specific and final TLS names while publishing temporary
DNS only; explicit final publication retains existing ownership checks. An
accidental preparation retry refuses to delete already-active final records.
Joplin uses caller-declared canonical-origin redirects; other public aliases
retain their existing proxy policy, including Gokapi's restricted sharing routes.

Jellyfin now initializes native system/network XML only when absent: server name,
dual-stack caller-selected proxy subnets, TLS at Caddy and UPnP disabled. Later
application edits are preserved. Its native wizard is reachable only through
loopback port 18096/SSH; public proxying returns 503 until the host observes
native wizard completion. No application passwords or sessions are migrated.

Passed: workspace all-target tests, pedantic Clippy, Donbot base container
convergence (two applies; second emitted no start/restart), actual Caddy
preparation/active alias adaptation, existing real static-cache hit/expiry and
credential/media-bypass checks, and native Jellyfin image initialization. The
native test waits beyond the early startup response before checking server name
and incomplete wizard state; both IPv4/IPv6 proxy entries remain in native XML.
Real consumer checks are included in CI without vault/provider dependencies.

Local fleet cleanup: kexec and switches VMs disposed through Skillet; Quantum
and the old Donbot are stopped, with provider cleanup retained pending vault
unlock. Fresh owned `donbot/media` completed signed-image/base/user readiness.
Its creation capture predates the final code; update is required before app
provisioning. Full provider/app/ACME and playback checks remain unrun while the
vault cache is unavailable. Calculon and production DNS remain unchanged.

### 2026-11-16 — Current-source disposable provisioning

All four previous local VMs were disposed through the lifecycle owner, including
Cloudflare and Tailscale cleanup after vault unlock. Only fresh `donbot/media`
remains. Signed-image/base/user readiness and synthetic smoke with normal reboot
passed. A first application attempt exposed execution-authority drift: uploaded
current binaries did not change image-owned apply-unit execution, so the older
image rejected the new Caddy payload.

Provisioning now reuses one verified temporary remote runner for declared apply
consumers, including implicit starts inside credential installation. Payload stdin
and ownership checks are retained; runtime overrides and the runner are cleaned
on success/failure. Personal Syncthing initialization retains its instance flag.
Workspace all-target tests and pedantic Clippy passed; regression tests cover
activation, failure cleanup, payload preservation and implicit consumer starts.
Live current-code provisioning is being retried. This does not establish reboot
compatibility with an older image; new persistent behavior requires a release.

The current-source retry passed Caddy activation/initial HTTPS checks, then
exposed a transitive helper still using image code: Gokapi initialization parsed
the new payload with the older binary. Temporary activation now wraps the native
initializer/reconciler dependency as well as its outer apply unit; SMTP preparation
uses the same boundary. Regression coverage proves dependency setup precedes
activation and both overrides are removed after success/failure. Workspace tests
and pedantic Clippy passed. Exact token-bound override cleanup is batched and no
longer creates absent directories during retirement.

The fresh VM's stock disk also exhausted Jellyfin's native free-space threshold.
The owned disk, partition and Btrfs filesystem were expanded to 64 GiB through
`guest_command`; blank pre-current-code Jellyfin configuration was moved aside.
Current-source provisioning is being retried against the expanded filesystem.

Fresh provisioning then passed Gokapi and reached Joplin. Podman correctly
rejected its database Quadlet because its dedicated network had previously been
created only as a side effect of private ingress. Joplin/AirTrail application
activation now independently converges the configured database bridge through
the shared isolated-network renderer. Caddy uses the same renderer, retaining
existing definitions and keeping database and public ingress attachments distinct.
A fresh public-Joplin composition test requires the database network definition
and proves PostgreSQL is not attached to shared ingress. Workspace all-target
tests, pedantic Clippy, and Donbot's two-apply base container check passed.

Live Jellyfin assertions passed on `donbot/media`: native info reports Donbot,
Jellyfin 12.4.0 and incomplete setup; both proxy CIDRs are present; all three media
mounts are read-only; port 18096 binds only 127.0.0.1. Public HTTPS setup-gate
probes passed earlier in the same run. AirTrail activation also passed.

Arr reconciliation revealed that a native helper fragment can be created inside
its parent transaction. Its bounded override may now be staged only after an
explicit not-found observation; an existing mismatched command remains rejected.
Cleanup is unchanged. Regression tests cover strict/deferred modes and missing
versus existing units. Workspace all-target tests and pedantic Clippy passed.
Complete provisioning is being retried; no application reboot claim is made for
the older image currently booted in this VM.

The deferred override successfully launched the newly created Arr reconciler,
but the authoritative generic CLI rejected `media`; only host binaries exposed
that shared command. Generic Skillet now dispatches media reconciliation and the
existing PostgreSQL/AirTrail backup/restore handlers. Parser tests cover the
actual scheduled command forms and explicit restore arguments, without opening
credentials. Backup guides use the image-owned entry point. Workspace all-target
tests and pedantic Clippy passed. The next retry uses this generic CLI; the host
binary is no longer used as evidence of generic-entry-point command coverage.

### 2026-11-16 — Fresh Donbot provisioning completed

`test vm provision donbot media --with-ui --public-target 172.27.27.1` completed
successfully after the fixes above. Declared containers are running; Jellyfin,
Plex and both PostgreSQL instances report healthy. The native Arr reconciler
ran from the temporary generic executable and reported successful connections,
links and library roots. The apply lock, temporary executable and runtime
overrides are absent after cleanup. The unused blank pre-current-code Jellyfin
configuration was removed.

Public Joplin native probes and all declared Jellyfin setup-gated HTTPS names
passed inside the VM. The explicit destination is the guest bridge gateway;
this is VM-local ingress acceptance, not routed LAN/public internet acceptance.
ACME uses staging; clients do not normally trust that CA. Final production DNS
is unchanged. Native Jellyfin account/library selection, actual client playback,
GPU access, native configuration backup/restore and protected media-cache parity
are not established by these checks. The older booted image also does not prove
new application behavior across reboot; publish a matching image first.

Evidence is retained privately under the owned `donbot-test-media` run. All code
is committed in focused changes, with no push. Calculon production is unchanged.

Caddy journals additionally confirm successful staging certificate issuance for
`notes`, `video` and `media` names. Native `virsh -c qemu:///session list --all`
shows only the running `donbot-test-media` domain.

### 2026-11-17 — Provider-free Donbot SABnzbd

Implemented optional caller-selected download backends; Donbot selects both
putioarr and SABnzbd. SABnzbd starts paused without provider/indexer accounts,
has private Caddy/Homer declarations, and shares only its download subtree
with the Arr applications. Its generated API key is saved in the test-instance
vault scope and delivered separately as an encrypted systemd credential. Native
settings and existing keys are preserved; missing retained keys refuse rotation.

Workspace all-target tests, formatting, pedantic Clippy, Donbot/Joey isolated
two-apply container tests and pinned actionlint passed. The actual LSIO
SABnzbd image reported 5.1.3-ls281, digest
`sha256:12300233b215d40063e99c7f8a1804096f542981059cbc573150443ca11fa334`.
Its native contract verified paused startup, missing/incorrect-key rejection,
forwarded browser compatibility and settings/key persistence after restart.

The provider-free native consumer fixture passed in owned `donbot-test-media`
in 231.58 seconds: four real Arr applications, all three native SABnzbd client
connection tests, Prowlarr links, roots, API-key enforcement, repeat convergence
and container restart persistence. It used isolated synthetic credentials and
cleaned its containers/network. No provider subscription or real transfer was
used; NNTP TLS, repair/unpack, downloading and import remain unverified.

Canonical provisioning exposed an older image base prerequisite overwriting the
new credential declaration. Temporary execution now scopes configuration-writing
base prerequisites to the same runner, with success/failure cleanup regression
coverage. Workspace tests and pedantic Clippy passed after that fix. Full live
`test vm provision donbot media --with-ui --public-target 172.27.27.1` then
completed successfully. Its actual media reconciler reported successful
connections, links and roots. SABnzbd is running with paused startup/preservation,
only `/config` and `/data/downloads/usenet` mounts and no published host port.
Local unauthenticated HTTPS returned 403; this is fail-closed ingress acceptance,
not an authorized personal-browser check. The test vault audit reported 28 entries
checked, zero missing/invalid and zero unused. The remote-apply lock and runtime
unit overrides are absent after cleanup.

Evidence is retained privately in the owned run under `acceptance-2026-11-17`.
A matching released image is still required for new-feature reboot acceptance.
No production host was changed and no code was pushed.

### 2026-11-23 — Fedora 45 Postfix startup compatibility

Clamps' Fedora 45 packaged Postfix unit uses `User=postfix` and root credential
prefixes for its administrative commands. Skillet's unprefixed additional
`postfix check` failed as that worker user, before the mail daemon could start.
The drop-in now uses the same command-scoped credential override, retaining the
vendor user, sandbox, capability restrictions and relay configuration. The
operator applied that exact live repair; SSH observations confirmed Postfix
3.11.7 running and successful preflight. No message was sent by this check.
The old image's SMTP apply can restore the old drop-in until a matching release
is deployed; a live edit is not image persistence acceptance.

Workspace all-target tests, pedantic Clippy and formatting passed. The existing
native SMTP fixture was updated to the current local-apply CLI and a literal
loopback sink address, removing a DNS dependency in its network-isolated test.
Its Fedora 45 production-policy run passed credential preparation, worker map
access, unchanged PID on repeat apply, queue preservation on restart and refusal
to authenticate/deliver without STARTTLS. CI now runs this real packaged worker
identity contract without a vault/provider. The capture-policy fixture also
passed real local delivery. Queue persistence waits for the same queued message
ID after restart rather than treating a transient queue observation as data loss.
Actionlint and Python lint passed.
Actual Fedora 44-to-45 unattended TPM unlock remains a separate unresolved gate.

### 2026-11-23 — Fedora 45 TPM decryptor regression and image fix

The operator measured identical SHA-256 PCR 7 values on Fedora 44 and manually
unlocked Fedora 45. Both initramfs images include the Rust TPM PIN. Fedora 45
slot 0 fails parsing the unsealed JWK; slot 1 fails policy authorization. Older
executables with current shared libraries also fail, which does not isolate the
old library stack or establish that slot 1 was usable previously. No enrollment,
keyslot, recovery key or firmware policy was changed during this investigation.

Upstream [issue #46](https://github.com/latchset/clevis-pin-tpm2/issues/46)
records this PCR-bound JWK regression and the packaged fix in
`clevis-pin-tpm2-0.5.5-2.fc45`. It fixes a policy-session/library interaction,
rather than weakening the selected PCR policy. Clamps has `0.5.5-1.fc45`.
The fixed package is available in normal Fedora 45 repositories.

The existing isolated software-TPM driver passed on Fedora 44 (112.74 seconds)
and Fedora 45 (93.90 seconds), including exact future-PCR sealing, interrupted
import/retry and policy-denial paths. The Fedora 45 test image contains
`clevis-pin-tpm2-0.5.5-2.fc45` and `tpm2-tss-4.2.2-1.fc45`. CI now runs both
versions using an explicitly selected, version-tagged test image. Actionlint and
shell syntax checks passed. No KVM, vault or production disk is used by this test.

The ucore-images common recipe requires the fixed package floor and runs the
BlueBuild initramfs module. Actual BlueBuild recipe validation passed; a complete
image build/publication and unattended physical boot are not established by
that validation. A temporary patched decryptor from the test image was staged
on Clamps with a verified transfer hash and resolved runtime dependencies for a
read-only retained-token check. The operator reported `patched-clevis exit=0`
for existing slot 0 on Fedora 45, with decrypted output discarded. This confirms
the patched PIN can decrypt the retained token on the physical TPM without
reenrollment. It does not establish boot from a rebuilt image: root had already
been unlocked manually. Keep automatic updates paused and the independent
recovery path until unattended physical boot acceptance.

### 2026-11-24 — Encrypted-root trial timeout and GRUB fallback

On the owned UEFI/Secure Boot/swtpm VM `clamps-test-tpm-fallback`, manually
armed a separate BLS entry using the same deployment and a rebuilt initramfs.
Only the trial entry masked Clevis, leaving encrypted root awaiting a
passphrase. The installed bootupd GRUB config loads `custom.cfg` and has no
stock attempt counter. The trial hook persisted its own counter in an ext4
boot-partition environment block.

The serial console logged deadline-triggered reboots at 181.13 and 181.23
seconds. With the attempt counter at zero, GRUB selected the known-good
entry. Clevis unlocked root at 5.91 seconds and verified SSH returned with
encrypted Btrfs mounted at `/var/lib/data`. No console input or TPM changes
were needed. Evidence is in the owned run's `fallback-acceptance` directory.
The manually installed boot fixtures were removed after verification.

This verifies the initramfs deadline and GRUB fallback when automatic unlock
is unavailable. Automated arming and success recording, a distinct staged
deployment, a candidate-only PCR mismatch and physical recovery remain open.

### 2026-11-24 — Skillet firmware trial completion controls

The normal staging hook now has explicit VM opt-in for arming the validated
candidate and fallback BLS entries. A completion service records the accepted
image digest after checking the data mount and SSH. Exhausted attempts record
the rejected digest and block scheduled staging until explicit review.

On the owned TPM VM, a healthy manually marked entry unlocked and returned to
SSH. The new completion command recorded its digest and removed the GRUB trial
files. A separate synthetic exhausted state on the known-good deployment
recorded the rejected digest, removed the environment block and tolerated
repeat completion. The fixture was cleared after verification.

The controls invoked completion directly. They did not run a distinct staged
image through automatic arming or run pending-deployment cleanup after a real
fallback. Power loss between native finalization and GRUB arming remains a
production blocker. No physical host opted into this implementation.

### 2026-11-24 — Power cut after native finalization

On `clamps-test-tpm-fallback`, staged a deployment with a different OSTree
serial and a harmless identifying kernel argument. Finalized it using
`ostree admin finalize-staged`, verified it was the unbooted default and
verified that the GRUB trial environment was absent. Cut power through
libvirt, then started the owned domain again. It booted the new serial with
the identifying argument, with the trial environment still absent. Clevis
unlocked and encrypted Btrfs mounted. This reproduces the unarmed candidate
selection window without requiring a TPM failure.

This test used the same OCI image digest in both deployments. The separate
healthy and failing signed-image automatic activation tests still require
images that bundle the new trial assets and Skillet worker. Evidence is under
the owned run's `fallback-acceptance/finalize-interruption.log`.

### 2026-11-24 — Guarded power cut after native finalization

On the same encrypted VM, staged another deployment serial with a unique
kernel argument. Installed the GRUB hook and loader-directory marker before
native finalization. Finalization switched loader directories and put the
candidate first. Hard-powered off the VM before arming and started it again.
Early SSH probes timed out. A subsequent SSH command verified the retained
deployment was booted, the candidate kernel argument was absent and encrypted
Btrfs was mounted. Pending-deployment cleanup then restored the boot order.
Evidence is in the owned run's `fallback-acceptance/prearmed-power-cut.log`.

The test prepared the guard directly and used two deployment serials of one
signed OCI image. Automatic arming and completion across two distinct signed
images containing the new boot assets and worker remain open.

### 2026-11-24 — Automatic trials with two signed OCI images

Built two distinct uCore images with the Skillet trial worker, GRUB hook and
initramfs deadline. Signed both with a disposable Cosign key and imported them
through the VM's signed OSTree path. The VM trusted that key only for the
isolated loopback repository. Captured a powered-off checkpoint of A with
its disk, UEFI variables and swtpm state.

- Healthy update: Skillet activated B and recorded its exact digest. SSH and
  the encrypted Btrfs mount returned. The GRUB trial environment was cleared
  and B stayed the default across power-off and restart.
- Failed unlock: masked Clevis only for B's trial entry. The two attempts
  reset after 181.3 and 181.0 seconds. A unlocked unattended and restored SSH
  and the encrypted data mount. Skillet quarantined B's digest, automatic
  staging was skipped, and the completion service removed B from the boot
  order. A candidate-only PCR mismatch remains untested.

Image digests, signature verification and transcripts are in the local
`signed-trial` acceptance directory.

- Power cut: paused the Skillet worker after native finalization of signed B.
  Verified the GRUB guard still held zero armed attempts and the trial entry
  was absent, then cut power through libvirt. GRUB selected A, which unlocked
  and returned over SSH with encrypted Btrfs mounted. Skillet removed B from
  the boot order, recorded its digest and cleared the GRUB trial environment.
  A remained the default on the next cold boot.

### 2026-11-24 — Home Assistant network Zigbee companion

Workspace tests passed, including a repeat apply that preserved the existing
Zigbee2MQTT configuration. Local Podman tests verified that Mosquitto accepts
the two configured identities, rejects anonymous access and an out-of-scope
publish, and restores a retained discovery message after restart. Zigbee2MQTT
loaded its configuration and Podman secret and tried the expected dummy TCP
endpoint. Its persisted configuration retained the secret reference. Physical
radio startup, pairing and Home Assistant discovery remain pending.

### 2026-11-25 — Private Zigbee2MQTT frontend

The workstation test verified that the optional Zigbee site targets the host's
tailnet DNS name and requires verified tailnet identity. A local Caddy
container accepted a WebSocket upgrade with a matching origin and an authorized
identity, and returned 403 for a mismatched origin or denied identity. The
fixture used an HTTP authorization stub and a loopback backend. Live tailnet
access and certificate issuance on Clamps remain unverified.

### 2026-11-25 — Apply dependencies and encrypted staging

The planner tests cover dependency ordering, cycles and failure propagation.
The transport test verified that a wave with distinct consumers sends a single
deferred guest command. On the fresh `clamps-test-apply-graph` VM, the temporary
runner encrypted two synthetic credentials in one call. Both decrypted to the
expected values, and a repeat call preserved their ciphertext. The fixture
removed the synthetic entries. Workspace tests and pedantic Clippy passed.

The same VM completed provisioning and repeat provisioning with the same
Tailscale device ID. The passt interface inherited a public IPv4 address, so
the test added a dedicated private subnet to exercise the UniFi LAN firewall
rule and expanded the disposable disk for application images. The first
application smoke run passed its reboot fixtures but missed Pi-hole TCP/53
because Podman published it through DNAT. Direct DNS queries on TCP and UDP
both succeeded. The updated probe checks the Podman mapping and the listener
inside the container network namespace when no matching host socket exists.

The VM then provisioned disposable UI credentials and completed application
smoke across another reboot and repeat apply. The Home Assistant probe now
allows a bounded HTTP startup delay after its container reports active.
Pi-hole, Tailscale, Syncthing, Home Assistant, UniFi, btrbk, File Browser,
Homer, Caddy and the tailnet identity service passed. The VM returned to Ready.
Evidence is in the owned run's `application-smoke-health-retry.log`. The
workstation graph and cross-service collection are covered by local tests.
The guest batch command and disposable Caddy delivery were exercised live.

### 2026-11-26 · Skillet Zigbee Datadog probes

Workspace tests, strict workspace Clippy, and the final focused Datadog and
Home Assistant tests passed. Fresh disposable Clamps instance
`zigbee-datadog` reached signed uCore and passed the real-systemd fixture smoke
through reboot. The Home Assistant unit test verified generation of the Zigbee Agent check
configuration using a documentation-only coordinator address. The VM smoke
did not provision the physical coordinator, send Datadog telemetry, or exercise
PagerDuty routing. Read-only production endpoint checks observed HTTP 200 for
the local frontend and HTTP 401 for the coordinator management endpoint.

### 2026-11-26 · Donbot mirrored physical profile

Prepared the two-disk install bundle from the Fedora CoreOS stable ISO and
installed it with the live helper in a legacy-BIOS libvirt guest. Both disk
prompts were exercised. Signed `ucore-donbot` booted with both mdraid arrays
healthy. The dedicated data filesystem reported RAID1 for data, metadata and
system allocations. The Podman graphroot was `/var/lib/data/containers/system`.

The first degraded boot attempts reached the root and boot arrays but waited
for the absent Btrfs filesystem label device. Replayed the revised Butane mount
unit and member selector on the installed guest and verified a healthy reboot.
Two independent overlays of the cleanly stopped mirrors then cold-booted
signed uCore, one with each disk absent. Both showed degraded mdraid and Btrfs,
matched the healthy data marker's checksum, and ran a disposable Alpine
container. The final complete destination Ignition compiled with strict Butane.
Workspace tests, strict Clippy and bootstrap shell scenarios passed. Scaleway
hardware and a physical install remain untested.

### 2026-11-29 · Donbot dual-access pilot cutover

Android reached Files through Tailscale restricted DNS. A Mac browser
completed Google sign-in using a temporary hosts override before the cutover.
Validated and activated the HTTPS redirect, moved private CNAMEs to a
dedicated tailnet target, verified the new records, and waited out the previous
120-second TTL before switching the public apex. The authoritative public
answers and Pi-hole's dual-stack answers matched their intended routes.
The short Files URL returned HTTP 308 through ordinary DNS. Direct probes
confirmed the public Files and Google start redirects, and forced public
requests for all private UIs were denied. The public address is recorded in
KeePassXC for future reconciliation. Post-cutover browser acceptance and
Clamps resolver failover remain pending.

### 2026-11-29 · Dotfiles update reporting

Local Git fixtures passed successful installation, unchanged and dirty skips,
failed installation followed by retry, and divergent-branch refusal. Bash
syntax, updater ShellCheck, workspace formatting, workspace tests, and strict
Clippy passed. The Datadog fixture checks the user-unit and summary filters
and journal mount. Disposable `clamps-test-dotfiles-update` reached SSH and
received the captured binaries. Creation timed out while importing the uCore
image and the VM was disposed. Signed-boot smoke and live Datadog ingestion
remain unverified.

### 2026-11-29 · Home Assistant Google relay

Workspace tests and strict Clippy passed. The Clamps and Donbot Caddyfiles
generated for a fixture zone both adapted successfully in their cached deploy
images. Tests cover the tagged peer name check, OAuth-before-upstream routing,
both Homer links, and publication of both relay DNS names. Production apply
and browser login over the real tailnet remain unverified.

### 2026-11-30 · Boot-trial completion lock contention

Clamps logged EAGAIN after a 45-second lock wait on two boots. On the
November 29 boot, the full and Datadog applies started alongside boot-trial
completion and finished 64 and 66 seconds later. A manual restart completed
the trial. The bounded-wait tests cover retrying contention, failing promptly
for other errors, and stopping at the deadline. Workspace tests, strict
Clippy, and the Joey Podman smoke test passed. The longer wait has not been
verified on a new Clamps boot.

### 2026-11-30 · Donbot and Clamps production confirmation

The operator confirmed that Donbot's AirTrail migration, Joplin, Jellyfin
playback and client reconfiguration, Gokapi, Arr stack, Eternal Terminal, and
reboot work. SABnzbd live provider adoption and advanced Jellyfin caching remain.

On Clamps the operator confirmed boot and reboot, Home Assistant and UniFi
restores, public HA through Donbot, DDNS, Datadog, Zigbee2MQTT sensors, and UPS
operation. JetKVM is on order. This confirmation does not establish deliberately
induced boot, power, or provider failure recovery.

### 2026-11-30 — Manual Home Assistant companion backup

A disposable Mosquitto 2.0.22 container stayed online and published a fresh
database inode on each USR1 signal. The native file header matched the
capture check. Focused Rust tests verified fresh database selection, Zigbee
archive scope and required state, link refusal, and encrypted publication with
a checksum manifest. A backup on Clamps, Syncthing peer receipt, and isolated
restore with the real coordinator remain to be verified.

### 2026-11-30 — Scheduled Home Assistant companion backup

The image ships a daily 04:30 Europe/Paris timer. Successful Zigbee convergence
activates it, and the service uses the existing encrypted Home Assistant backup
credential. systemd-analyze verified the unit syntax and calendar. Regression
tests cover restart-marker ownership and retry after restart failure. The
first production timer run and Syncthing peer receipt are still pending.

### 2026-12-01 — Magiusstaff Syncthing on Donbot

The legacy hostname, Google client and tenant allowlist were imported into
KeePassXC with a new tenant-only cookie key. All five entries were verified on
readback. Donbot's proposed account IDs and peer port had no existing occupant.
With synthetic inputs, Donbot's Caddy image adapted the tenant route and the
pinned OAuth2 Proxy image accepted its configuration. The disposable VM run is
unverified on this workstation because native libvirt tools and the Flatpak
fallback are unavailable. Production sign-in, peer transfer and DNS cutover
remain pending.
Formatting, strict workspace Clippy, workspace all-target tests and the
Joey/Fedora base repeat-apply check passed. The local Zig debug build used
`CFLAGS_x86_64_unknown_linux_musl=-fno-sanitize=all` to avoid its implicit UBSan
runtime dependency, and the container check used the user-owned Podman store.

### 2026-12-02 — Same-host vault-backed Skillet provisioning

Formatting, strict workspace Clippy, workspace all-target tests and the
Joey/Fedora base integration passed. CLI tests covered SSH flag exclusion and
explicit guest phase compatibility. The local process adapter round-tripped
binary stdin larger than a pipe buffer. Both commands refused a different
host profile on Donbot before accessing the vault. A privileged production
credential delivery and apply were outside this validation.

### 2026-12-02 — Joey on stock MicroOS

The official x86_64 MicroOS Container Host image passed its published checksum
and booted under UEFI/KVM. QEMU ran in a rootless Podman container. Disposable
Combustion inputs enabled key-only SSH and set a test hostname. Snapshot
`20261130` had a read-only Btrfs root, writable `/etc` and `/var`, and Podman
6.2.0. A systemd unit loaded and verified a synthetic encrypted credential.

Skillet `0.3.0+git.58ea65cd6e34` initially stopped because stock MicroOS
lacked firewalld. After a transactional package install and reboot, two Joey
base applies passed. The separate `/data` mount and its test file survived,
and a hand-written Pi-hole Quadlet started on boot and answered a synthetic
A query over UDP and TCP. It listened only on guest loopback.

A second transaction installed `/usr/bin/skillet` in the next snapshot. After
reboot, systemd ran the version check and Joey base phase from that path with
SELinux enforcing. The probe under `/var/lib` had failed with an execution
permission error. Rolling back to the earlier snapshot removed the installed
binary from the running system. Selecting the newer snapshot restored it.
The data marker and Pi-hole fixture worked after both reboots.

Full apply with dummy credentials stopped at the storage guard. `/var` and
`/var/lib/data` reported the same Btrfs filesystem UUID but distinct mount
device numbers. The generated base unit required the absent
`ucore-bootstrap.service`. Full service convergence, provider credentials,
and Raspberry Pi 5 boot with the NVMe HAT remain unverified. Boxy stayed in
production throughout.

### 2026-12-02 — ARM64 Skillet executable probe

The generic `skillet` and `skillet-joey` debug binaries cross-compiled for
`aarch64-unknown-linux-musl` on x86_64 without Skillet source changes. The
temporary build used Zig for the C dependency and Rust's LLD for final linking,
preserving the target's Cortex-A53 linker option. Both binaries were confirmed
to be statically linked AArch64 ELF executables and returned their expected
versions and command help under QEMU user-mode emulation.

The official aarch64 MicroOS Container Host VM image passed its published
checksum. QEMU used TCG on the x86_64 workstation, with the generic `virt`
machine, AAVMF firmware, and a writable overlay. A one-boot GRUB edit enabled
early serial diagnostics. The guest completed Combustion, switched to its
Btrfs root, and started MicroOS systemd, which confirmed the ARM64 architecture
and test hostname with SELinux enforcing. SSH verified MicroOS `20261201`,
kernel `7.3.6-2-default`, a read-only Btrfs root, Podman 6.2.0 and zero failed
units. Both ARM64 binaries returned their versions inside the guest.
ARM64 release builds, architecture-aware deployment, full Joey apply and
physical Raspberry Pi acceptance remain pending.

### 2026-12-02 — Joey MicroOS Combustion profile

The x86_64 stock guest accepted the Combustion config drive, installed both
binaries into the transactional snapshot, and mounted `/data` at
`/var/lib/data`. First boot exposed a race between the firewalld process
starting and its D-Bus name becoming available. With firewalld ordered on its
D-Bus name, the automatic base apply succeeded after reboot with SELinux
enforcing. Repeat base apply succeeded, and a marker on the Btrfs data mount
survived. A clean disk independently completed the Combustion transaction and
passed base apply on its next boot. That guest was restarted before its
original boot reached Skillet.

Full apply passed the shared filesystem guard with distinct mount device
numbers. The actual generated Pi-hole Quadlet answered on the guest's published
port 53 over UDP and TCP and survived reboot. The empty synthetic Tailscale
input stopped full apply before enrollment. This check made no provider
changes. The stock repositories did not provide btrbk in the guest.
Encrypted systemd credential delivery through the Pi-hole DNS apply unit
accepted a synthetic A/AAAA pair on repeat apply. Both record types resolved
through the published port over UDP and TCP.
The same records resolved after another reboot, with the base unit running
automatically before the check.

The ARM64 QEMU guest booted directly from the stock image with the same
Combustion config-drive profile and cross-built binaries. SSH verified
`aarch64`, both executable versions, the expected Btrfs data mount, and
the firewalld D-Bus readiness configuration. The automatic and repeated base
phases completed with SELinux enforcing and zero failed units. Full ARM64 service
convergence and Raspberry Pi hardware acceptance remain pending.

Formatting, strict workspace Clippy, workspace all-target tests, Joey/Fedora
base repeat-apply integration and ShellCheck passed. Workspace tests were rerun
from a private scratch cache after the first run exhausted the root-backed
target directory.

### 2026-12-03 — Donbot mirrored home bootstrap

The mirrored installation fragment compiled with strict Butane validation.
Bootstrap, storage and hardware fixtures passed, including a failed home copy
followed by a retry, an existing home left intact, and a conflicting plain
directory refused. A disposable two-disk Fedora CoreOS VM used the mirrored
partition layout and accepted the Ignition SSH key on its first login with
`/var/home` mounted from `skillet-data[/home]` and SELinux enforcing.
The same SSH key and a new home file survived reboot with the Btrfs home
mounted. The successful repeat used scratch disks on Btrfs after RAID resync
exceeded the tmpfs quota on the initial fixture.
The physical reimage and uCore rebase remain separate checks.

### 2026-12-04 — Clamps iDRAC recovery enablement

The rootless Quadlet generator emitted the dedicated SELinux process type and
loopback configuration. The rendered system service passed
`systemd-analyze verify`. A disposable Fedora 45 policy store accepted
`skillet-idrac-recovery` as a CIL module with the packaged container policy
loaded. This validates compilation and module identity. Kernel enforcement
of the mounted API socket, boot activation and access denial for other
containers still require runtime acceptance. The local VM backend requires
`/dev/kvm`, which was absent on the workstation.

The standalone manual image publisher passed ShellCheck and a fixture test
that selected an older Git commit, excluded later files, and used only the
`:latest` destination. The fixture intercepted the registry push.

Workspace formatting, strict Clippy, and all-target tests passed (747
passed, 28 ignored). Joey/Fedora base integration passed both applies with
no service starts or restarts on repeat apply.

### 2026-12-04 — iDRAC recovery tunnel reconciliation

Workspace formatting and strict Clippy passed. All-target tests passed (750
passed, 28 ignored), including fixture transport checks for both protected
routes, the fallback ingress, and conflicts on either DNS name. Joey/Fedora
base integration passed both applies. The Clamps vault audit reported 31
checked, zero missing or invalid, and zero unused. The Podman Quadlet generator
emitted the connector token-file argument, which the actual cloudflared image
recognizes. The manual recovery image build passed locally, but GHCR rejected
the push with HTTP 403. Production tunnel reconciliation, enforcing SELinux
socket access and browser console operation remain unverified.

Disposable `clamps/idrac-tunnel-acceptance` reached SSH and booted the signed
uCore image. Base readiness stopped at `dotfiles-install.service` because
Homebrew ran out of guest disk space extracting Zig. The full VM smoke remains
unverified. Production recovery credentials were never delivered to the VM.

Clamps reached the iDRAC apply phase, where the controller unit failed at
`208/STDIN` before running `semodule`. The unit now opens the decrypted
credential only for the Podman secret import, before switching to the
rootless account. A transient systemd test with a dummy credential confirmed
that the preceding command starts and the importer reads the expected bytes.
The corrected unit has yet to run on Clamps.

The next live apply passed the credential redirection and reached rootless
Podman. Podman inherited Clamps' rootful storage paths and refused access to
`/run/containers/storage`. Skillet now gives the recovery account a private
storage configuration shared by the importer, Quadlet, and Podman API.

After the GHCR package became public, Clamps pulled the image, started the
controller and connector, and completed apply. Logind stopped the recovery
account's user manager after the transient session ended, taking both services
offline. The supervisor now enables lingering for the dedicated account.
Recheck service survival after logout and reboot on Clamps.

### 2026-12-05 — Donbot operator acceptance

The operator confirmed Donbot's production private UIs work. The operator
also reached the Donbot login in the iDRAC browser console and confirmed Stop
worked. Further iDRAC operational verification is deferred. Current Jellyfin
playback meets the operator's needs and advanced caching is parked.

### 2026-12-05 — Joey Raspberry Pi media preparation

Skillet downloaded the official Raspberry Pi Container Host image, verified
the published SHA-256, and built a Combustion bundle from the published
`skillet-v0.4.0` ARM64 archive. Both packaged binaries were static AArch64
ELFs and matched the generated seed checksums. The seed copy fixture verified
all files and refusal of a wrong label or existing destination. Flash
refused noninteractive execution. No physical disk was flashed and no Pi was
booted. Formatting, strict Clippy, workspace tests, ShellCheck and the Joey
Fedora base repeat-apply check passed.

The Combustion copy command also accepts a confirmed block device for ext4
formatting, temporary mount, copy and unmount. CLI tests covered both target
modes and rejected missing or conflicting target flags. Formatting, strict
Clippy, all-target workspace tests and Joey/Fedora base integration passed.
The format-and-mount sequence remains unverified on physical media.

### 2026-12-06 — Joey CoreOS device-tree handoff preparation

Fedora Server on the rescue microSD recognized the Raspberry Pi 5 RP1 PCI
device and brought up the wired interface. The spare NVMe's Fedora CoreOS
45.20261118.3.1 reached login on kernel `7.3.4-300.fc45.aarch64` but logged
`Missing of_node for device` from the RP1 driver. Neither USB nor wired
Ethernet was usable in that boot.

The signed Fedora kernel RPM supplied two Pi 5 DTBs with the RP1 PCI endpoint
node absent from the firmware trees used in the initial setup. From the
rescue boot, the staging helper checked the installed BLS kernel and copied
both DTBs to the spare NVMe ESP's `dtb/broadcom/` directory. Byte comparison
and repeat staging passed, and the spare disk's partitions were unmounted.

The operator then booted the spare NVMe and logged in as `core` over wired
SSH. The keyboard appeared unresponsive initially and worked when the
operator retried. Both staged DTBs declare both RP1 USB controllers enabled
in host mode. The fresh installation and deployment-specific update and
rollback checks remain pending.

The `ucore-joey-pi5` recipe adds an ARM64 CI build. The operator confirmed
`raspberrypi,5-model-b` on Joey. An extraction fixture used the signed Fedora
Koji kernel RPM and produced the same device tree as the working spare NVMe.
The GRUB source RPM for the installed CoreOS release confirmed that `blscfg`
reads `devicetree`. A temporary OSTree sysroot generated per-entry paths for
two kernels and preserved each pairing after reordering the deployments.
YAML parsing, pinned-container actionlint, Bash syntax and ShellCheck passed.
Hosted image publication and the GRUB handoff, update and rollback on Joey
remain pending.

### 2026-12-07 — Joey spare reinstall and ARM64 bundle validation

The operator reinstalled the spare NVMe and logged in as `core` over SSH on
stock Fedora CoreOS 45.20261118.3.1. The first `ucore-joey-pi5` workflow
compiled both ARM64 Skillet binaries, then failed bundle rendering because
its ELF check accepted only x86-64. Skillet now accepts static AArch64 pairs
and rejects mixed architectures before writing the bundle. Formatting, strict
Clippy, workspace tests and the Fedora container's Joey base repeat-apply
check passed.

A fresh workflow published the signed ARM64 Joey image. The operator booted
it on the spare NVMe with kernel `7.3.4-300.fc45.aarch64` and an OSTree
`devicetree` boot entry. Offline logs showed wired DHCP, USB host controllers
and a USB enumeration timeout after the warm reboot. The subsequent cold
boot restored wired SSH and enumerated the USB hub. Keyboard input on signed
uCore, activation of a different kernel and rollback still need verification.
The stock CoreOS fallback remains pinned. The test Ignition needed the
shared NetworkManager resolver configuration before the signed rebase.

The spare NVMe was subsequently reflashed from the Fedora Server rescue
microSD using the signed pinned CoreOS image. Strict Butane compilation
produced the private rehearsal Ignition with Btrfs storage, NetworkManager
DNS, the verified uCore image digest and the Skillet boot units. The
installer verified the initial EFI device trees and unmounted the spare.
The first-boot rebase sequence and vault-backed full service apply remain
pending for this install.

The fresh install reached signed uCore after setting the boot clock. Full
apply exposed a credential transport assumption because the rehearsal has
the image host binary but has no legacy bootstrap host binary. Delivery
now prefers the image executable. Regression checks cover single and batch
selection, retained bootstrap compatibility and propagation of launched
installer errors without replaying payloads. Full service apply on the Pi
passed over the verified SSH tunnel from Donbot with the signed image
binaries. Pi-hole answered a recursive query. Tailscale, File Browser and
Datadog reported healthy, and Syncthing, Homer and Caddy were running. Postfix and
the Skillet btrbk timer were active, with no failed units. Joey's DDNS service
was inactive. Reboot persistence and a human browser check are pending.

### 2026-12-07 — Home Assistant YAML dashboard permissions

Formatting, strict Clippy, workspace tests, the Home Assistant directory
metadata regression test, and the Joey base repeat-apply check passed.
An isolated Fedora container verified that a wheel user could create
dashboard YAML with inherited group ownership. The user could not write
to the configuration parent or read a root-only file, and a non-wheel
user could not traverse the dashboard directory. Live Clamps and an
enforcing guest were not tested. This workstation lacks `/dev/kvm`.

### 2026-12-07 — Joey native networking opt-in

Formatting, strict Clippy, workspace tests and the Fedora container base
repeat-apply check passed. The profile and vault audit tests cover Joey's
production Ethernet and Wi-Fi selection and its separate preparation phase.
Vault delivery and post-reboot connectivity on the Pi remain unverified.

### 2026-12-07 — Joey Pi 5 production Ignition

Strict Butane compilation passed with a fixture NVMe identifier and fresh
private bootstrap hash. Bootstrap regression tests exercised clock-gated
initial and signed rebases, timeout without a reboot, and offline startup of
an already signed deployment. Storage bootstrap regression tests passed.
A cold boot on the Pi from a stale clock remains pending.

On the Pi, Chrony left its pool addresses unresolved even though system DNS
resolved the configured pool. Adding a numeric address returned by the pool
synchronized the stale clock over NTP. The Ignition bootstrap now tries
system DNS and submits deduplicated numeric addresses if the initial wait
does not synchronize. Regression tests cover fallback success, missing DNS
and refusing a registry pull without synchronization. Unattended cold-boot
acceptance remains pending.

### 2026-12-07 — Home Assistant Companion relay

Formatting, strict Clippy, workspace tests and the Fedora container base
repeat-apply check passed. The Skillet Caddy image adapted both new routes.
An isolated Caddy runtime with synthetic peer and HA endpoints preserved the
bearer header, replaced spoofed client/relay headers and denied public MCP
and foreign-origin requests. Production apply and Companion sign-in, token
refresh and background updates over cellular remain unverified.

The named Clamps smoke VM reached signed uCore, then readiness failed while
starting `dotfiles-install.service` through guest sudo. Skillet disposed
the owned VM. Named Clamps and Donbot runtime smoke acceptance remains open.

### 2026-12-07 — Workstation binary promotion

An isolated Fedora container ran both real `/usr/bin` entry points and
verified argument forwarding to the selected pair, automatic retirement on
a descendant, continued retirement after an older image ancestry was restored,
and fallback after selector removal. The transport fixture verified atomic
publication of one selector and no publication for temporary-only runners.
The uCore checkout workflow passed pinned actionlint and YAML validation.
A signed image rollout, enforced SELinux, and production SSH/apply and reboot
acceptance remain pending.

Final formatting, strict Clippy, workspace tests and the Joey base smoke
passed. The launcher fixture also verified that both commands use the image
pair when one promoted executable is missing. A clean local Joey release bundle
exported all 1,586 commits from the build revision and reverified from the
transported bundle paths.

### 2026-12-08 — Joey user bootstrap

The live Pi 5 was missing both user bootstrap units. Installing the shared
units completed Homebrew 7.0.20 and all 18 core Brewfile dependencies.
The dotfiles install recorded its installed Git revision and linked
`.bashrc` to the checkout. The enabled units completed without rebooting.
Strict Butane compilation confirmed future physical Joey Ignition includes
the same two enabled units, their dependency ordering and the prefix
directory. Bootstrap and storage tests passed. A fresh physical reimage
with the restored fragment remains unverified.

### 2026-12-08 — Roberto DHCP profile and ARM64 image recipe

Formatting, strict Clippy, workspace tests, and both Joey and Roberto Fedora
container base repeat-apply checks passed. The profile test verifies shared
service selection, DHCP, tailnet-only Pi-hole DNS and private UI policy.
Actionlint passed for both repositories. The signed ARM64 image build and
Pi 4 hardware acceptance are pending.

### 2026-12-08 — Raspberry Pi Ignition preparation

The workstation CLI's `install prepare-pi` command compiled both physical
profiles through strict Butane using synthetic whole-disk IDs. The resulting
private files contained the selected disk, hostname, Skillet profile, image
reference, clock gate and enabled base/Homebrew/dotfiles units. The image-owned
binary path was preserved. The CLI refused an existing output and a partition
ID. No block device was opened. Formatting, strict workspace Clippy, workspace
all-target tests, Joey Fedora base repeat apply and the bootstrap regression
script passed. Physical Pi boot with this generated media remains unverified.

### 2026-12-08 — Roberto firmware bundle and disk installer

A manual Fedora CoreOS write to Roberto's SSD left the Pi 4 EEPROM reporting
`Firmware not found`. The workstation found Fedora's ARM64 EFI loader on the
SSD but no Pi 4 firmware in the EFI partition root.

Skillet preparation with a synthetic disk ID strictly compiled Roberto's
Ignition, downloaded the pinned pftf v1.54-rc ZIP, and verified its SHA-256
against the release digest. ZIP integrity, bundle permissions, no-clobber
output, refusal of a mismatched disk ID, and Joey's standalone Ignition
compilation passed. The published CoreOS Installer container accepted the
documented architecture, stream and Ignition options in its help. Formatting,
strict workspace Clippy, workspace all-target tests on the native GNU target
and bootstrap regressions passed. The Joey Fedora base repeat-apply check
also passed with a musl guest binary. Podman removed the test container after
SIGTERM timed out and it used SIGKILL. The automated physical disk write and
Pi 4 boot remain unverified.

### 2026-12-09 — Roberto Argon One and CPU temperature

Roberto booted in DeviceTree mode and reported 7.6 GiB usable RAM. The EFI
setting `dtparam=i2c_arm=on` exposed the declared `/dev/i2c-1` adapter after
reboot. The physical controller accepted a targeted 100% fan duty write at
`0x1a`. A temporary static ARM64 Skillet executable ran the automatic fan
command under systemd with device access confined to that adapter. It also
read 56.478 °C and sent the CPU temperature gauge through the real Agent's
Unix socket. With SELinux enforcing and the temporary executable labeled
like the image entry point, Agent counters showed one new Unix datagram and
one new metric with no parse errors. An earlier test from a default-labeled
temporary path was denied. Recurring production timers, visual fan response
and Datadog cloud ingestion remain unverified.

Formatting, strict workspace Clippy, workspace all-target tests, the Joey
Fedora base repeat apply with a musl guest binary and a static ARM64 Skillet
build passed.

### 2026-12-09 — Remote apply version preflight on Roberto

The signed image uses root-only promotion state. The unprivileged launcher
returned EACCES as both SSH accounts even for `--version`; the same path
reported the installed version under sudo. The corrected workstation CLI
printed both image versions through the normal `giacomo` SSH target before
stopping at the deliberately absent vault. The probe did not deploy or
apply anything. Formatting, strict workspace Clippy, workspace all-target
tests on GNU and the Joey Fedora base repeat apply with a musl guest passed.

### 2026-12-09 — Shared CLI tracing

The generic CLI integration test exercised default INFO, verbose DEBUG and
quiet WARN filtering. An unavailable NUT fixture emitted only its expected
service-check packet on stdout, while stderr held filtered command tracing
and the existing failure diagnostic. The fixture's socket argument was
absent from tracing. Both CLI entry points use the shared logging setup.
Formatting, strict workspace Clippy, workspace all-target tests on GNU and
the Joey Fedora base repeat apply with a musl guest binary passed.

### 2026-12-09 — Opt-in remote apply journal

The CLI parser accepted `--follow-journal` for remote apply and refused it
for local guest phases and promotion rollback. Roberto's unprivileged
`giacomo` SSH account followed a new transient unit after a fresh journal
cursor. The follower stopped on disconnect, and no production apply ran.
Formatting, strict workspace Clippy, workspace all-target tests on GNU and
the Joey Fedora base repeat apply with a musl guest binary passed.

### 2026-12-09 — CLI local-time tracing

The CLI test verified a numeric `+03:00` offset under an explicit test time
zone. The workstation reported `+01:00` and the Fedora smoke guest reported
`+00:00`, matching each emitting environment. Formatting, strict Clippy,
workspace all-target tests on GNU and Joey's musl Fedora repeat apply passed.

### 2026-12-09 — Final non-Calculon Chef parity audit

The operator reported that the Chef hosts are retired. Reviewed the Boxy and
Rupik role include paths and common server cookbooks against the canonical
Clamps, Joey and Roberto profiles and shared uCore recipe. Private Chef
overrides and historical runtime state were unavailable. Calculon was omitted.

- **Implemented or replaced:** Btrfs data and system Podman storage, Pi-hole,
  Tailscale, Syncthing, btrbk, Eternal Terminal, private web ingress and basic
  Datadog host monitoring. Caddy, DNS-01 and tailnet identity replace the
  legacy nginx, certificate and OAuth path for these hosts. Signed OS updates
  and Podman auto-update replace Chef and Debian update scheduling. Clamps is
  the selected DDNS writer and UniFi host. Roberto retains the Argon One fan
  curve and adds CPU temperature reporting.
- **Unported or conditional:** The shared Chef Pi-hole cookbook could schedule
  Nebula Sync hourly when configured with a primary and replica. Skillet's
  declarative custom DNS inventory has no equivalent replication of gravity,
  groups, clients, leases or wider Pi-hole settings. Chef's cross-host ICMP
  checks and optional extra TCP targets have no equivalent in the default
  Agent configuration. The Agent retains local SSH, Btrfs, network and
  systemd checks. Legacy nginx status is replaced by Caddy process monitoring.
  Broader Chef OS hardening is not reconciled against uCore defaults. Fleet
  bootstrap and sudo finalization do not carry the generic Chef per-account
  creation/removal policy. Chef's per-user Podman graphroot, per-target Wake-on-LAN
  shortcuts, and legacy Vim plugin bootstrap were not carried over as fleet
  behavior. The public Wake-on-LAN target map was empty. Confirm historical
  need before porting private settings or routes.
- **Intentional scope:** Argon One GPIO power-button and shutdown handling
  were not ported. The unused-by-default Rupik NAT and alternate DDNS cron
  recipe was not ported. Avoid creating a second writer or broadening access
  merely to reproduce an inactive recipe.
- **Live checks:** Read-only SSH confirmed signed uCore, the Btrfs data mount,
  and active Eternal Terminal, Tailscale, Pi-hole, Syncthing, File Browser,
  Caddy, Datadog and btrbk timers on all three hosts. The latest inspected
  btrbk starts recorded success. Clamps also had active UniFi and DDNS.
  Joey and Roberto had no failed units. Roberto's fan and temperature timers
  were active with recent successful runs. Cloud metric ingestion, client DNS,
  browser login, peer transfers and restores were outside this check.
- **Clamps exceptions:** Scheduled Home Assistant companion backups failed on
  successive days through December 9 with the Zigbee2MQTT quiescence check
  refusing capture. Zigbee2MQTT was active when inspected. The boot-trial
  completion unit retained a December 4 failure because a boot entry did not
  identify exactly one matching deployment. The host was reachable on its
  signed image during the audit. No remediation or reboot was performed.

### 2026-12-09 — Roberto Argon One power integration

Skillet now watches Roberto's BCM GPIO4 input and decodes the documented short
reboot and long poweroff pulses. A Roberto-only image hook sends the case's
power-cut notification only during final poweroff or halt. Formatting, strict
workspace Clippy, workspace all-target tests, ShellCheck, and an ARM64 musl
static build passed. Joey's Fedora base repeat-apply smoke passed. On live
Roberto, a three-second transient run with the production GPIO device policy
successfully claimed GPIO4 in observe-only mode; no button or power action was
triggered. The running signed image has not yet been rebuilt with the hook.
Button-initiated reboot/shutdown and OS poweroff remain physical acceptance
steps for a supervised maintenance window after that image is installed.

### 2026-12-09 — Roberto HDMI console login

Live inspection found the framebuffer console working but `getty@tty1.service`
disabled and inactive. Enabled and started it on Roberto; systemd reported the
unit enabled and active without a reboot. The Roberto host profile now retains
that setting on base apply. The selected-profile/getty test, formatting, strict
workspace Clippy, workspace all-target tests, and Joey Fedora base repeat-apply
smoke passed. The attached display was not available for visual confirmation.

### 2026-12-12 — Operator acceptance closeout

- The operator confirmed Roberto was checked and closed its deployment plan.
- The operator confirmed Joey works and completed warm and cold boots, closing
  its deployment follow-up.
- The operator confirmed Clamps services checked out, private UIs were checked,
  and image-owned configuration was satisfactory. These confirmations close the
  corresponding acceptance queues.

The closeout records operator confirmation at the stated scope. Individual
fault, provider, restore and hardware scenarios retain their original evidence
in the archived checklists. The native Home Assistant Companion relay and the
separately tracked companion backup workflow remain open.

### 2026-12-12 — Clamps follow-up

- The operator confirmed the native Home Assistant Companion relay, Clamps
  networking and TPM root work in production. This closes their active
  production acceptance entries at operator-confirmed scope.
- Read-only SSH inspection found successful 04:30 CET companion captures on
  December 10, 11 and 12 under
  `/var/lib/data/syncthing/data/backups/home-automation`. Mosquitto and
  Zigbee2MQTT were active. Peer receipt and independent-copy restore remain open.
- Datadog Agent was active. Both switch collectors hit their restart limits
  after crun failed to open `/run/secrets/switch_config`, leaving ports 9500
  and 9501 without listeners and failing Datadog apply.
- The CyberPower UPS was visible over USB. Its NUT driver repeatedly reported
  `Can't chdir to /run/nut: Permission denied`. The NUT server and monitor
  were inactive. UPS metrics got connection refused, and full apply had failed
  while starting the driver.

### 2026-12-12 — Home automation backup replication

The operator confirmed Syncthing receipt of the home automation companion
backups. Restore from the independently received copy remains open.

### 2026-12-12 — Clamps monitoring repair validation

Podman 6.2.1 with crun failed to start the read-only collector with an absolute
secret target. The relative target mounted and exposed a synthetic secret at
`/run/secrets/switch_config` as UID/GID 65534 on the published collector image
with networking disabled. No switch credential was needed for this test.

The packaged Fedora NUT test passed with the generated runtime-directory
preparation applied after vendor tmpfiles. Formatting, strict workspace Clippy,
workspace all-target tests, and the Joey Fedora base repeat-apply smoke passed.
The named Clamps smoke failed before guest startup because `/dev/kvm` is absent
on the workstation. Live Clamps activation and reboot validation remain open.
The SSH session on Clamps requires interactive sudo for changes.

### 2026-12-12 — Donbot Arr manager access validation

The caller selects Sonarr, Radarr, Lidarr, Prowlarr and SABnzbd for machine
access. Workspace tests covered the exact tag, a missing or revoked tag,
scope separation, non-tailnet peers and WhoIs failure. The real Caddy Arr
fixture verified that a client-supplied scope is stripped, the selected route
sets its own scope, and application method and query survive authorization.
The broker's temporary deployment override is covered on success and failure.
Formatting, strict workspace Clippy, workspace all-target tests, Joey Fedora
base repeat apply, generated Caddy configuration validation, and pinned
workflow lint passed.

The named Donbot VM smoke could not start because this workstation lacks
`/dev/kvm`. Donbot requires interactive sudo for the production apply.
Tagged-device end-to-end access and tailnet policy connectivity remain open.

Two broader Caddy fixtures also failed on the unchanged revision in separately
built baseline runs. The static cache fixture did not report a hit, and the
public native-auth fixture timed out waiting for readiness.

### 2026-12-14 — Operator plan reconciliation

The operator reported that the shared service with Pi-hole Double was
delivered, Donbot home directories are on Btrfs, switch monitoring is
delivered, the Donbot iDRAC recovery console works, and Donbot Arr manager
access works. The operator canceled further Jellyfin cache work because
current playback is satisfactory. Cross-host ICMP and TCP monitoring are
already covered through Datadog outside the default Skillet Agent
configuration and are closed as parity follow-ups. These are operator
confirmations at the stated scope.

### 2026-12-14 — Clamps confined UI relay startup

The physical boot journal showed SELinux denying launcher access to the
promotion directory for the Home Assistant and Zigbee2MQTT relays. The relay
restart limit blocked Caddy apply. The corrected relay policy requires the
shared label loader and permits the root-owned launcher selection and re-exec.

Formatting, strict workspace Clippy, workspace all-target tests, and Joey
Fedora base repeat apply passed. The named disposable Clamps VM reached signed
readiness after retrying the image pull and expanding the stock virtual disk.
The standard VM smoke passed across reboot. Under enforcing SELinux both
relays served disposable HTTP backends through the deployed Caddy image before
reboot with the image launcher and with a selected promoted executable. After
reboot the promoted relays and Caddy started automatically, both HTTP routes
responded, and the shared label loader completed before the relay policy
loader.

The operator confirmed the new signed image booted cleanly on physical Clamps.
SSH verified the 22:07 CET boot, successful base and Caddy apply jobs running
Skillet `0.5.3+git.42f39c837bc1`, active Caddy and both UI relays, and zero
failed systemd units. Production HTTPS from a client remains unverified.

### 2026-12-14 — Isolated Home Assistant native restore

The owned KVM guest `clamps-test-ha-restore` ran the rehearsal on stock
Fedora CoreOS while its signed uCore rebase was still downloading. Home
Assistant Container generated an encrypted synthetic native backup with a
known recorder database marker. The same image's native restore function
rejected missing and incorrect keys, preserved the source archive bytes,
and restored configuration and the database marker with the correct key.
The restored container served its loopback UI before and after a container
restart. Source, restore and validation containers used Podman's
`--network none` and no live devices. The first attempt required moving
validation from the guest's absent host Python to the image's Python.
The owned VM was disposed after the successful retry.

The workstation had received native and companion archives. Production
archive decryption, independent-copy recovery, companion state, a btrbk
snapshot restore, full uCore activation and guest reboot remain unverified
by this rehearsal.

### 2026-12-14 — Isolated Mosquitto restore fixture

In the owned Fedora CoreOS VM `clamps-test-mqtt-restore`, Mosquitto 2.0.22
wrote a synthetic retained message to its native persistence database. An
independent broker restored the copied database with no network or device
access and returned the same retained message before and after restart.
The source database bytes were unchanged. The newest received companion
archive was copied and byte-compared against Syncthing. Its decryption
requires the Clamps recovery password from the locked vault, so no
production Mosquitto database has been restored yet. The disposable VM
and private rehearsal inputs were retained for the production-copy test.

### 2026-12-14 — Clamps Mosquitto restore from Syncthing

Decrypted a private copy of the received Clamps companion archive with the
vault recovery password. Verified the Mosquitto database size and SHA-256
against the versioned manifest and matched the broker image ID. In the owned
VM, a broker with networking disabled returned the same 92 retained topic
and payload records before and after restart. The input database and received
encrypted archive were byte-identical to their pre-restore copies. The
decrypted working copy was removed and the owned VM disposed. Zigbee2MQTT,
guest reboot and snapshot-copy recovery were outside this test.

### 2026-12-13 — Double Pi-hole dashboard compatibility

Dashboard branch `feat/proxy-auth-single-instance` at `2c6eb51`, based on
upstream `9437b6f`. Node validated the inline script and exercised the
one-instance configuration, native SID handling, proxy mode without a SID,
denial and recovery. No real Pi-hole, browser, dashboard image or Tailscale
Service was used in this check. See the [rollout plan](../DOUBLE-PIHOLE.md).

### 2026-12-13 — Double Pi-hole Donbot preflight

Public GHCR manifest inspection verified
`ghcr.io/gbagnoli/dobbelt-pi-hole:sha-d010fc433f16902db4e08d5b48e73ff01238a9bd`
at index digest `sha256:1d1a8e2f44eb91df8a3f7542fb3c3afa86fd54042d36a08f4d5fc6b76e5530f5`
with Linux AMD64 and ARM64 entries. Read-only SSH found that Donbot is
AMD64 and its Tailscale, Caddy, Skillet identity broker and Pi-hole units
are active. The dashboard unit was absent. Noninteractive sudo required a
password. The [pilot plan](../DOUBLE-PIHOLE.md) records the remaining
implementation, verification and activation.

A local Podman smoke used the pinned AMD64 image with a temporary read-only
index override. It served the three named members with proxy authentication
enabled, loaded Chart.js, and returned 404 for the bare container API path.
This verifies packaging and configuration injection. The smoke did not
exercise a Pi-hole API, tailnet authorization or Donbot deployment.

### 2026-12-13 — Double Pi-hole pilot implementation checks

The pinned AMD64 dashboard served the three labels and enabled proxy mode
through the read-only nginx configuration. Generated dashboard and peer
Caddy configurations validated with the packaged consumer. The real Caddy
fixture forwarded a query and the permitted exact-domain methods, denied
managed writes and an encoded separator, and denied requests after fixture
authorization was withdrawn. A separate disposable native Pi-hole v6
container accepted exact-domain creation and deletion.

Formatting, strict workspace Clippy, workspace all-target tests, pinned
workflow lint and Joey Fedora base repeat apply passed. The retained Donbot
Caddy payload also decoded without creating the new dashboard route. The
initial Donbot smoke invocation had no named VM manifest. The sandbox
hid `/dev/kvm`, which is available with host access. Production browser
access and peer ingress remain unverified.
The workstation did not observe `tag:pihole-home` on Donbot at inspection.

### 2026-12-13 — Donbot VM host-access retry

Host-side execution opened `/dev/kvm` read-write. The initial named smoke
had no run manifest. Skillet then created `donbot-double-pihole-pilot` on
the Flatpak backend, booted Fedora CoreOS and established SSH. The guest
failed before signed boot while importing uCore because the 10 GiB source
disk hit OSTree's minimum free-space threshold. The test-scoped Donbot
vault audit reported no missing or invalid entries. A separate
`double-pihole-roomy` run uses a 48 GiB derivative of the same source
image, prepared in an owner-private directory.

The 48 GiB run reached signed uCore and completed base and user readiness.
`skillet test smoke donbot --instance double-pihole-roomy` passed the
credential-free fixture before and after reboot and returned the run to
Ready. The fixture evidence remains under `/var/lib/skillet-smoke` in the
owned guest. The undersized first run was disposed after recording its
failure. Test UI provisioning with the disposable bridge gateway stopped at
the expired workstation vault unlock. The authenticated dashboard and peer
API checks remain open, and the 48 GiB VM is retained for them.

### 2026-12-13 — Donbot disposable private ingress

After vault unlock, test UI provisioning completed on `double-pihole-roomy`.
The private dashboard returned 502 from the workstation. The container
and nginx were running, and Caddy logged a lookup failure for the dashboard
hostname. Quadlet had created the container under its systemd-prefixed
default name. The native private Pi-hole route reported blocking enabled,
while the dashboard API returned a Pi-hole 401. Foreign browser origins
were denied with 403.

The correction explicitly registers the dashboard container name and
sets the native Pi-hole Host and Origin on the local and receiver hops.
Formatting, strict workspace Clippy, workspace all-target tests, Joey
Fedora base repeat apply and the packaged Caddy/nginx configuration checks
passed.

The corrected disposable origin resolved to the expected guest. A workstation
HTTPS client using the staging certificate exception received the dashboard
with all three labels and proxy authentication enabled. Donbot's local
blocking status and a query-bearing read succeeded. The native API created
and deleted a unique exact deny entry under `.invalid`, with inventory
readback after each operation. A foreign Origin and a configuration PATCH
were denied with 403.

The application smoke initially stopped during fixture upload because
the 48 GiB guest filesystem was full. The owned disk and its existing
Btrfs partition were expanded in place to 96 GiB, leaving 48 GiB free
before the retry.

The retry passed both fixture phases and Pi-hole's IPv4/IPv6 TCP/UDP
listener and blocking checks. The host application smoke stopped at
`syncthing-magiusstaff` because its network attachment differed from the
acceptance plan. The dashboard container was active after reboot, but the
booted signed image's Skillet (`b7fa848e1c0e)) rejected the new UI
declaration and Caddy did not start. The temporary workstation runner
had been removed as intended at the end of provisioning. This run does
not establish automatic dashboard ingress recovery or a full host repeat
apply. The application smoke log remains in the owned VM run directory.

Starting Caddy with its retained configuration restored the dashboard on
the same boot. A workstation retest confirmed the page, local blocking
and query reads, foreign-origin denial, and configuration-write denial.

### 2026-12-13 — Donbot Magiusstaff smoke expectation

The Donbot acceptance plan now derives Magiusstaff's dedicated bridge from
the same selection as runtime setup. Formatting, strict workspace Clippy,
workspace all-target tests and Joey's Fedora base repeat apply passed.
Workspace tests ran on the host because the sandbox denied the NUT tests'
loopback sockets.

The application smoke on `double-pihole-roomy` passed both fixture phases,
the native Pi-hole listener and blocking checks, and the Magiusstaff runtime
checks. The fixture evidence remains under `/var/lib/skillet-smoke` in the
owned guest.
The application smoke stopped at `gokapi.service`, which stayed inactive
for 120 seconds after reboot. Full host repeat apply and dashboard ingress
recovery remain unverified.

### 2026-12-14 — Donbot blocking control

Live Donbot had active Caddy and Double Pi-hole units. The deployed Caddy
expression allowed blocking reads and denied the dashboard's blocking POST.
The pinned client sends a JSON boolean. The corrected real Caddy fixture
forwarded the exact POST and denied DELETE and a longer path. A separate
disposable Pi-hole v6 accepted the client payloads, with readback of disabled
and then enabled. Production blocking state was untouched.

### 2026-12-14 — Donbot Service and Homer-style dashboard entry

Formatting, strict workspace Clippy, workspace all-target tests, packaged
Caddy/nginx configuration checks and the Joey Fedora base repeat apply passed.
Fixtures covered Service creation, reuse and host approval, the short DNS
alias, v13 address validation, retained credentials and authorization before
dashboard API dispatch. The generated systemd unit passed systemd-analyze
verify with simulated dependencies. The nftables filter and dual-stack local
routes installed and cleaned up twice in an isolated Linux network namespace.

The named Donbot VM passed both reboot fixture phases and returned to Ready
before the pause. It was powered off at the later packaged-client check.
The fixture excludes production Service management. The workstation saw all
three live hosts carrying the home and server tags. Donbot lacked the new
Service unit. Live OAuth scopes, Service creation and approval, end-to-end
TUN forwarding, public redirect and Google login, peer writes and automatic
ingress recovery require deployment and verification.

## 2026-12-14 — Double Pi-hole client management and Homer

Workspace formatting, Clippy with warnings denied, all-target tests, packaged
Caddy dashboard tests and the Joey Fedora base repeat apply passed. A disposable
Pi-hole resolved both IPv4 and IPv6 PTR queries for a synthetic MagicDNS record.
Fork `cd06393` passed JS syntax, mocked Combined writes including partial
failure and duplicate clicks, dual-stack Known names and local image checks.
Live inventory refresh, browser actions and deployed Homer links remain unverified.

Donbot's native API removed 52 approved single-address public devices last
queried November 27–28. All 19 other records remained and the sampled address
was absent from suggestions. Configured clients and query history were untouched.
Public IPv4 TCP and UDP DNS probes from this workstation got no DNS answer.

The named Donbot VM `double-pihole-roomy` passed pre-reboot and post-reboot
fixture checks and returned to Ready. This excludes live provider access.

## 2026-12-14 — Rolling Double Pi-hole image

The initial Donbot pilot selected fork `d010fc4` at
`sha256:1d1a8e2f44eb91df8a3f7542fb3c3afa86fd54042d36a08f4d5fc6b76e5530f5`.
Fork workflow `408cf44` passed actionlint, tag selection checks and GitHub
Actions. GHCR served `latest` for AMD64 and ARM64. The pulled AMD64 image
reported the expected revision and served HTML identical to the fork.
Generated nginx and Caddy configurations passed container validation.
The local Quadlet generator emitted the newer pull policy and registry label.
Donbot's update timer was enabled and active.

Formatting, workspace Clippy, all-target tests, Joey base repeat apply and
the named Donbot VM `double-pihole-roomy` reboot fixtures passed. The VM uses
captured guest binaries. Production migration and timer-driven replacement
remain unverified.

### 2026-12-15 — Home Pi-hole dashboard replicas

Formatting, strict workspace Clippy, workspace all-target tests, and Joey
Fedora repeat apply passed. Caddy accepted the generated Clamps and Joey
replica configurations, nginx accepted the dashboard configuration, and the
real Caddy API boundary fixture passed. The named Clamps relay VM passed its
fixture before and after reboot. Its application phase timed out after 120
seconds waiting for inactive `pihole.service`. Full replica runtime, physical
Service approval and failover remain unverified.

### 2026-12-15 — Clamps replica credential ordering

Physical Clamps rejected the version 14 Caddy payload before activation.
The workstation emitted Double Pi-hole before the optional Zigbee UI.
The guest reconstructed those sites in reverse order. A regression test
now passes that combination through the production guest parser.
Formatting, strict Clippy, workspace all-target tests and Joey Fedora
repeat apply passed. Existing Caddy and Pi-hole remained active on Clamps.
Physical retry and Service advertisement remain unverified.

### 2026-12-15 — Home Pi-hole short dashboard hostname

Workspace formatting, strict Clippy, all-target tests, generated Caddy and
nginx configuration validation, and Joey Fedora repeat apply passed. Before
rollout all three physical resolvers still returned public ingress for
`pihole.<zone>` and the Service VIP for the original dashboard hostname.
Physical TLS, private DNS cutover and public Google sign-in remain unverified.

### 2026-12-15 — Dedicated private Home dashboard hostname

Formatting, strict Clippy, workspace all-target tests, generated Caddy and
nginx configuration validation, and Joey Fedora repeat apply passed. Regression
checks cover the private route on every replica, Donbot's public redirect,
and retained version 15 behavior. The Service unit was active on all three
hosts before rollout. Physical deployment requires interactive sudo, so the
new DNS answers, TLS and both sign-in paths remain unverified.

### 2026-12-15 — Refresh the Home dashboard identity brokers

The three physical hubs loaded the new Home peer routes, while their running
identity brokers predated the rollout. Requests from Donbot to the Clamps
and Joey peer APIs returned HTTP 403. The broker activation revision now
forces one restart when upgrading from the old scope. The retained revision
regression, formatting, strict Clippy, workspace all-target tests and Joey
Fedora repeat apply passed. Physical retry requires interactive sudo.

### 2026-12-16 — Dreeve container runtime declarations

A local rootless Podman fixture exercised the pinned AMD64 app image with
synthetic credentials and shared bind mounts. The web container served HTTP
on port 8080 and the daemon saw the shared SQLite database. The pinned Garmin
connector's CLI reported its login, one-shot sync and background commands.
Workspace formatting, strict Clippy, all-target tests and Joey Fedora repeat
apply passed. The fixture used isolated local containers. The Donbot smoke command could
not load a manifest for `donbot-dreeve-smoke` (VM artifact I/O, os error 2).
Quadlet boot, host activation, provider identity routing and live enrollment
remain open.

### 2026-12-16 — Dreeve account selection

Tests verified that a missing primary account fails before unit creation and
an absent secondary account creates no units. The explicit Donbot vault audit
reports the absent secondary account as informational. The real-runtime smoke
could not load the `donbot-dreeve-smoke` VM manifest (VM artifact I/O, os error 2).

### 2026-12-16 — Donbot Dreeve application wiring

The versioned Caddy payload was validated with the actual containerized
Caddy adapter. Regression checks cover the compatible payload reader,
optional second backend and per-account route declarations. Workspace
formatting, strict Clippy, all-target tests and Joey Fedora repeat apply
passed. The pinned app container created a native backup, restored it into
isolated fixture state and served HTTP after restart. Live provider sign-in,
Garmin enrollment and Donbot reboot remain open.

The Donbot apply-phase regression verified that primary web, daemon and
backup units converge before Garmin enrollment, the connector is gated by
its enrollment receipt, and an absent secondary creates no units. Two
isolated native Dreeve containers each imported one distinct synthetic GPX,
and each SQLite database contained only its own activity.

### 2026-12-17 — Signed Donbot VM Dreeve runtime

The owned `donbot-dreeve-smoke` VM ran the signed Donbot image with SELinux
enforcing. Its disposable disk was grown to 30 GiB after the image pull
filled the original filesystem. The real credential installer accepted
`dreeve_application` and the captured Skillet binary applied the synthetic
primary account. The web and daemon started, and the backup unit wrote a
native archive. A changed boot ID verified a reboot. Without a fresh apply,
the web and daemon started, HTTP responded, the timer was active and the
archive remained present. A peer on the private bridge resolved and reached
`dreeve-primary:8080`. The general host smoke remains unverified. The guest
reported an unrelated failed Plex apply unit. Production activation and
live provider sign-in and Garmin sync remain open.

The workstation now reads KeePassXC's standard Username field and retains
compatibility with the legacy key. The live Donbot vault audit checked 39
entries with zero missing or invalid. Provider fallback and the optional
secondary account were reported without displaying vault values.

### 2026-12-17 — Dreeve Google admin single sign-on

The pinned Dreeve image served its single sign-on option with synthetic
Google client settings and an empty native password hash. The real Caddy
adapter accepted the account-scoped callback configuration. Formatting,
strict Clippy, workspace all-target tests and Joey Fedora repeat apply
passed. The signed Donbot VM passed the general fixture checks across
reboot. Live Google sign-in and the production password cutover require
the application OAuth client registration and credentials.

### 2026-12-18 — SSH compression and image package minimum

Skillet and ucore-images de70e39 SSH templates matched byte for byte.
OpenSSH 10.5p1 locally and 10.6p1 in a disposable Fedora 45 container
reported compression disabled for both client and server. DNF installed
all three requested packages and the updated client listed the stable
hybrid signature type. BlueBuild validated the common, Roberto and Joey
Pi 5 recipes. Formatting, strict workspace Clippy, all-target workspace
tests and Joey Fedora repeat apply passed. Fleet image build, reboot and
live negotiation with updated packages remain unverified.

### 2026-12-18 — Initial OS hardening slice

Explicit kernel restrictions and systemd coredump suppression are implemented in
Skillet and ucore-images 8aa6612. Formatting, strict workspace Clippy and all-target
workspace tests passed. BlueBuild validated the common, Roberto and Pi 5 recipe
expansion. Physical activation and compatibility with Datadog and containers under
the stricter live sysctls remain unverified. Remaining implementation is tracked
in plan/HOST-HARDENING.md.

### 2026-12-19 — Datadog Linux audit log collection

Agent configuration includes the built-in Linux Audit Logs source and a dedicated
read-only configuration mount. Existing credentials and host log mounts are reused.
Agent 7.86.3 configcheck accepted the source in a network-isolated disposable
container. Agent status reported 69 bytes read and Status OK after a synthetic
audit event was appended. No real credentials or host logs were used.
Formatting, strict workspace Clippy, all-target workspace tests and Joey Fedora
repeat apply passed.
The named Donbot VM smoke resolved retained generic/host binaries, so it was
stopped and is unverified for this change. SELinux-confined access to the actual
root-owned host audit log and cloud ingestion remain unverified. Custom audit
rules are still pending in the host hardening plan.

### 2026-12-19 — Self-update release publication foundation

The release workflow now packages both native musl architectures with all
validated executables and version/commit identity, then generates GitHub build
provenance and attaches the offline attestation bundle. Pinned CI Actionlint
passed. Executing the packaging step against isolated fixture executables
verified archive inventory, executable modes and normalized ownership/timestamps.
All ten release metadata tests passed. Real OIDC attestation issuance and GitHub
release attachment require a release event and remain unverified. Host polling,
activation and the VM failure matrix remain in SKILLET-SELF-UPDATE.md.

### 2026-12-19 — Release verification and shared staging failure acceptance

The release verifier restricts stable patch channels and checks archive provenance
with gh against repository, workflow, tag and commit before executing candidates.
Private staging and bounded download/subprocess output are implemented. Positive
verification against an actual newly published Skillet release is unverified.
Prebuilt release pairs now enter the existing deployment staging owner.

The ownership-checked release_update_acceptance fixture ran on the retained
clamps/ui-relay-boot disposable VM through native libvirt. Live-lock contention
was refused, a completed owner released its lock for reuse, a failed real systemd
oneshot preserved the selected pair, and its temporary ExecStart override was
removed. The fixture removed its unit and executable. This does not establish
power-loss recovery, automatic activation, rollback or image takeover.

Formatting, strict workspace Clippy, workspace all-target tests and Joey Fedora
repeat apply passed. The first workspace run timed out in the nested Cargo
freshness test during a competing fixture build; the isolated rerun passed.

### 2026-12-20 — Release updater lifecycle and monitoring

The updater now has explicit stable-patch policy, image-owned timer definitions,
retained-input activation, durable staging and recovery ownership, verified
promotion selection and persistent outcome metrics. The image verifier package
is recorded in ucore-images c02677e. Formatting, strict workspace Clippy,
all-target workspace tests and Joey Fedora repeat apply passed. BlueBuild
validated the common, Roberto and Pi 5 recipe expansion.

The owned clamps/release-updater VM passed missing verifier and encrypted input
checks, failed activation refusal, recovery with preserved selection, interrupted
staging/application/selection/cleanup, duplicate counter prevention and corrupted
candidate refusal. The fixture uses synthetic release executables and a writable
factory-CoreOS overlay. It intentionally excludes live provider access. An actual
systemd journal publication race was corrected by retrying bounded positive
completion observations; the delayed-journal regression and VM rerun passed.
The corrected fixture then passed a real reboot of a durable interrupted
activation, persisted outcome counters, successful recovery clearing the gauge,
explicit image rollback counted separately, simulated descendant-image recovery,
and ancestry retirement without revival after image rollback. The reboot booted
a previously staged uCore image; the fixture preserved and restored its image
files through an overlay. This is native activation acceptance with synthetic
candidates, not signed-image publication acceptance. The initial cleanup of the
bootstrap unit attempted a cross-filesystem rename; the fixture now copies its
saved bytes and removes the backup only after the copy succeeds. Real published
attestation verification, signed bootstrap image and Datadog intake remain
deployment gates.

### 2026-12-21 — Magiusstaff production cutover

Pre-copied 148 GiB from Calculon directly to an isolated Donbot staging tree,
using restricted SSH rsync with numeric ownership, ACL and hard-link
preservation. Retried the interrupted parallel batch successfully. Stopped and
masked the source Syncthing and File Browser units, then copied the final data
delta and 170 MiB configuration/database. The source and staged certificate,
private key and configuration SHA-256 hashes matched. Promoted the staged
tenant while retaining the original empty Donbot tenant for recovery. The
source data remains intact. The operator confirmed Chef is stopped on Calculon.

Donbot Syncthing and its tenant OAuth proxy are active. The Syncthing API
reported all four original folder IDs and modes. Three folders were idle with
zero errors; the documents folder retains its original paused setting. An
existing trusted peer connected successfully. External TCP port 22201 was
reachable. Both legacy Cloudflare CNAMEs were updated to Donbot with proxy
settings, TTL and record metadata preserved. Public DNS resolved the sync name
to Donbot, and the proxied browser entry returned HTTP 302 to OAuth. Temporary
SSH migration access was removed and password-required sudo restored and
verified on both hosts. Authenticated browser allow/deny, new peer file
transfer, and production repeat apply/reboot remain unverified.

### 2026-12-21 — Calculon migration closeout

The operator confirmed the shared and personal Syncthing instances, media
files, Plex and Magiusstaff on Donbot and closed the Calculon migration.
Previous confirmations covered AirTrail, Joplin, Gokapi, Jellyfin, the Arr
stack and private UIs. This records operator acceptance of the migration;
earlier individual test observations retain their recorded scope. AdventureLog,
Wanderer and OpenClaw remain outside the agreed migration scope.

The operator started the Google Photos rclone/GPTH Takeout download on Donbot
and will address any remaining workflow issues there. The Usenet provider
trial remains independent future work. The original source data was retained.

### 2026-12-22 — Donbot Google Photos sync

The operator confirmed the Google Photos synchronization completed successfully
on Donbot following the rclone/GPTH Takeout download. This closes the remaining
Google Photos migration follow-up.

### 2026-12-23 — Partiu feature image and Skillet integration

The operator's fork published the calendar-subscriptions feature image in
GitHub Actions run 51187808219. The branch and immutable commit tag
`sha-10af2aa609d1be17184af22e3c79dfea87c4f979` resolved anonymously to the
same amd64 digest
`sha256:9c0ad166c80323f721b58b565ebd243ae732f5138292232eb0e0a0a70b1d66f6`.
An isolated native container passed non-root startup, SQLite initialization,
account and subscription creation, GET/HEAD, ETag 304, management denial
and revocation checks. The Caddy container adapted the full Donbot config
using the selected cache image. Separate real-proxy matcher checks verified
method/raw-path restrictions, nearby denials and removal of supplied identity
and browser credentials.

Formatting, strict workspace Clippy, workspace all-target tests and Joey
Fedora base repeat apply passed. The owned `donbot-test-partiu-check` VM
required recovery after the bootstrap service reached its 45-minute timeout;
its underlying rebase finished successfully, and restarting bootstrap
completed signed boot. An initial base readiness retry encountered the
effective temporary ExecStart check, then filesystem exhaustion on the 10 GiB
guest disk. The ownership-checked resize to 48 GiB and Btrfs expansion resolved
the capacity failure. The standard real-systemd/Podman smoke test completed
successfully, including reboot and readiness. Native Partiu activation from
synthetic encrypted settings confirmed the application and backup timer active,
no published host port, native account/subscription creation and feed access,
repeat apply preserving container identity, deletion, and restoration from
the consistent archive. The committed runtime pair (`73c1cbc4`) was then
promoted through the normal deployment owner. A real reboot changed the boot
ID, and the application started without a reapply. The application returned
HTTP 200, preserved the restored subscription count, kept its private backend
without published ports, regenerated proxy trust state, and activated the
backup timer. The promoted launcher reported the expected committed revision.
The named VM was disposed successfully after preserving its smoke snapshots
and logs in `/tmp/skillet-partiu-evidence-20261223`. The production OAuth
callback, browser and calendar-provider tests remain open.
The production vault was locked during the credential check. An earlier VM
creation intent (`donbot-test-partiu`) has no domain and retains its incomplete
prepared manifest for recovery.

### 2026-12-23 — Stale apply lock and Tailnet UI broker

Donbot refused recovery of a stale apply lock because the persistent Tailnet
UI authorization broker was still executing a removed temporary runner. No
systemd apply jobs were active. The operator restarted the broker and live
inspection confirmed it was active using the persistent selected binary.
The workstation recovery check now permits the exact read-only temporary
broker command while retaining refusal for unknown temporary commands and
apply/credential operations. Regression fixtures verified recovery with the
broker alone and refusal with a concurrent credential writer. Formatting,
strict workspace Clippy, workspace all-target tests and Joey Fedora base
repeat apply passed. Production apply retry remains operator-owned.

The next retry reached the guest process probe and stopped again. Donbot was
also the workstation invoking the remote apply, so its process listing included
the invoking Skillet command. Live SSH inspection confirmed matching kernel
boot identity and namespaces, and a read-only probe confirmed the invoking
process's PID and start time through the guest. The recovery probe now includes
PIDs and excludes the invoking process only after verifying all of these
identity fields. Tests cover same-host recovery, mismatched and missing identity,
malformed process listings and another concurrent writer. Formatting, strict
workspace Clippy, workspace all-target tests and Joey Fedora base repeat apply
passed again. Production recovery remains pending operator retry.

### 2026-12-27 — Partiu shared administrator

Feature image workflow 51972088085 succeeded. Anonymous registry inspection
resolved the branch and pinned revision to the same linux/amd64 manifest.
Upgrading a synthetic native account with an existing calendar subscription
preserved the administrator and feed. Both permitted identities selected that
account. Missing, unknown and conflicting identities failed with a retained
session. Real Caddy with simulated Google and Tailscale responses passed all
three Partiu runtime checks, including forged headers, origin and feed scope.

Skillet formatting, strict workspace Clippy, workspace all-target tests
(813 passed, 36 ignored) and the Joey Fedora base repeat apply passed. The
Donbot production secrets audit found the optional mapping and reported
43 checked, zero invalid or missing. This audit checks the vault schema.
The existing production admin and provider sessions still need live validation.

The owned `donbot-test-partiu-shared` guest exhausted its initial disk during
provisioning. After growing its disposable disk and filesystem, readiness
passed. The systemd and Podman fixture passed failure injection, recovery,
repeat apply, reboot and post-boot convergence.

The first Partiu activation refused the missing Syncthing subvolume. Creating
that storage prerequisite in the disposable guest allowed activation. With the
temporary runner, the real Quadlet migrated a synthetic existing admin, accepted
both logins, denied a retained cookie alone, an unknown identity and a missing
admin, and preserved the subscription across repeat apply. After reboot both
identities still reached that admin and calendar on the private container, but
the image-owned apply unit rejected the new settings. This boot requires a
compatible promoted runner or an updated image. Nine fixture snapshots were
retained in `/tmp/skillet-partiu-shared-acceptance/snapshots.tar`.

The normal promotion selector published the clean generic and Donbot pair
from `5d0eebfe` after Partiu activation. On a second guest reboot, the journal
confirmed that revision ran the boot apply successfully. Partiu and its backup
timer were active, Podman reported no published port, both synthetic logins
selected the same existing administrator and subscription, and an anonymous
account request was denied. The production mapping still requires a full
apply with compatible boot binaries and live client checks.


## 2026-12-29 — Release-update credential list resets

Corrected retained-credential preflight to apply ordered empty
`LoadCredentialEncrypted=` assignments before validating and observing the final
list. Regression tests cover cleared/replaced declarations, accumulated inputs,
absent files, invalid effective paths and failed file observations. No credential
files are modified by preflight. Replaced an existing deployment test mock's
unstable `Option::map_or_default` call with its stable equivalent to enable tests.

Rust 1.96.0 native x86_64 validation passed `cargo fmt --all -- --check` and
`cargo test --workspace --all-targets --target x86_64-unknown-linux-gnu`: 816 passed,
36 ignored across 61 test targets. Workspace all-target Clippy with configured
pedantic lints completed with existing warnings; `-D warnings` fails on existing
style findings, including duration units and PostgreSQL documentation. No new
warnings point to the changed credential check or regression tests. Logs are
`/tmp/skillet-credential-preflight-{tests,clippy,clippy-normal}.log`.

The installed Rust 1.93 could not build the locked dependencies; Rust 1.96 was
installed alongside it without changing the default toolchain or lockfile. Neither
the host nor the existing Ubuntu container supplied the documented musl compiler,
so this run does not establish musl delivery. Runtime smoke and physical recovery
were not run: this checkout has no VM manifests and system libvirt lists no VMs.
No host deployment, credential rotation or pending-transaction cleanup occurred.

## 2026-12-29 — CI boolean lint compatibility

CI job `52550914882/162592718770` uses Rust 1.101.0 and rejected the Partiu
shared-admin environment check under `clippy::ifs_as_logical_ops`. Replaced its
boolean `if/else` with short-circuit `&&`; nonproduction policies still skip the
vault lookup and production lookup errors still propagate.

With the same Rust 1.101.0 compiler, formatting, strict workspace all-target
Clippy (`-D warnings`) and workspace all-target tests passed on native x86_64:
816 passed, 36 ignored across 61 test targets. Logs are retained at
`/tmp/skillet-ci-clippy.log` and `/tmp/skillet-ci-clippy-tests.log`. The dependency
`proc-macro-error2` emitted an existing Cargo future-compatibility notice. Musl CI
and physical Roberto recovery were not rerun here; no runtime behavior or container
resources changed in this lint correction. No image was built or deployed.

## 2026-12-29 — Partiu rolling image and flight email extraction

The fork's GitHub Actions run 52549519513 published `latest` for `b851ecb`.
Anonymous registry inspection and the pulled image's revision label matched
the pushed commit. An unprivileged, network-isolated container initialized
SQLite, served the public configuration endpoint and frontend, and reused
synthetic planner settings for an opt-in flight extraction. With the HTTP
transport mocked, a full scan made no model request, an incremental sync
inserted one flight and a repeated sync made no further request. Upgrade
tests preserved calendar feeds across both historical database layouts.

The fork passed Ruff, ty, 3,270 backend tests with 94.24% coverage, frontend
lint, the production build and 874 frontend tests. The browser suite passed
166 cases with one skip and a touch-drag failure. The six touch and integration
cases passed together on the serial retry. Skillet passed workspace formatting,
strict Clippy, workspace all-target tests and both Joey base applies.

The disposable Donbot guest `partiu-openai` hit the bootstrap timeout while
downloading the OS. Restarting bootstrap reattached to the existing rebase.
After signed boot and an ownership-checked disk and Btrfs expansion, Skillet
passed readiness, the systemd/Podman fixture, reboot and readiness again.
The image-owned runner selected the previous Partiu build. Applying with the
current temporary runner upgraded the existing database to the verified
`latest` image. The native service and backup timer ran without publishing
a host port. The guest reused the synthetic planner secret via Podman and
reported hosted parsing. Its isolated SQLite import passed incremental
extraction and duplicate checks with the model request mocked. A repeat apply
retained the container, then a systemd restart passed HTTP and provider checks.
This tests the current runner. Boot persistence of the new Partiu declaration
needs a promoted runner or a host image containing it. Thirteen fixture records
and boot diagnostics were captured in `/tmp/partiu-openai.yIPCvPO5`.
The owned test VM was destroyed after validation.

Production mail, paid inference and the Donbot rollout remain unverified.

## 2026-12-29 — Tailscale exit node firewall selection

All four production exit hosts enabled IPv4 and IPv6 forwarding but logged a
legacy iptables error creating `ts-input`. On Roberto the daemon advertised
both default routes with SNAT enabled, yet the host nftables ruleset contained
no Tailscale forwarding or postrouting chain. Firewalld allowed forwarding
toward the default uplink. No live service was restarted.

Formatting, strict workspace Clippy, workspace all-target tests (817 passed)
and both Joey base applies passed. The rootless container could not open TUN.
The stable image's daemon (1.104.7) started in two isolated network namespaces
with separate memory-only state and no control connection. The default chose
iptables and the generated environment selected native nftables. This checks
backend selection only. The Donbot `partiu` smoke invocation stopped at the
readiness check because the owned domain was absent and its manifest was
still preparing. Real Quadlet activation, live client egress and DNS remain
unverified for this change.

The approved Roberto-only canary subsequently loaded the generated environment
setting through a temporary Quadlet override in `/run`. A six-minute systemd
rollback timer protected the restart over Tailscale. The same image and node
identity returned online, the daemon selected native nftables, both default
routes remained advertised, and the router health error cleared. IPv4 and
IPv6 forwarding and postrouting rules were present. Overlay SSH was reachable
on both families. The host resolved names and returned HTTP 200 over IPv4.
The host had no upstream IPv6 default route. The recovery timer was disarmed
after verification. The on-disk Quadlet was unchanged. No client IPv4 NAT
traffic was observed during the check. Live client browsing and DNS, reboot
persistence and rollout to other hosts still require verification.

The operator then selected Roberto and confirmed the expected Italian public
address from a client. The host counted 6,622 IPv4 packets entering the
forwarding chain from Tailscale and 106 new masqueraded IPv4 flows. The daemon
remained online with zero router health errors and no automatic restarts.
This confirms live IPv4 exit traffic on the temporary override. IPv6 internet
egress, reboot persistence and the other three hosts remain unverified.

After operator approval, Roberto moved the tested setting from the runtime
override to `/etc/containers/systemd/tailscale.container.d/90-skillet-native-firewall.conf`.
The first comparison of live systemd execution metadata triggered a rollback.
Comparing the generated commands and settings directly passed after removal
of the runtime copy and a daemon reload. The original managed Quadlet, node ID,
container ID and service activation time were unchanged. A fresh SSH connection
confirmed the service remained active with no router health errors. The test
timer and temporary files were retired. Persistence was checked by regeneration
without a host reboot. The remaining three hosts required interactive sudo.

## 2026-12-30 — Workstation sudo reuse during remote apply

The worker lookup followed by caller verification reproduced the kernel expiry
failure before the fix. All three live kernel cache tests passed afterward,
including cross-process reuse, fixed expiry and namespace isolation.

The sudo acceptance flow used a disposable Fedora SSH container with a local
endpoint adapter. A rejected password prompted again. The corrected answer
survived an absent promotion selector and a fresh noninteractive transport.
Explicit eviction prevented reuse. Binary stdin, passwordless sudo and account
cleanup passed. Donbot was not applied during this check.

Workspace formatting, strict Clippy and all-target tests passed (819 passed,
37 ignored). The Joey Fedora base check passed both applies with no repeat
service starts or restarts.

## 2026-12-30 — Syncthing dependencies during release recovery

Joey's journal showed a successful explicit initializer followed by refusal
when Syncthing pulled it in again during full apply. The operator recovered
Joey and Clamps with a volatile systemd override. Both hosts later reported
successful initialization without that override. Joey returned to its static
wired address and its next scheduled release check succeeded.

The host-aware runner uses the manifest or canonical profile supplied by each
caller. Tests cover override ordering, selected instances, success and failed
start cleanup on Clamps, Joey and Donbot. An isolated Fedora systemd container
passed explicit initialization and full activation with a failing persistent
initializer command and no leftover temporary overrides. The container used
synthetic units. Physical update and recovery with the corrected coordinator
remain pending.

Formatting, strict workspace Clippy, all-target tests (821 passed, 37 ignored)
and both Joey Fedora base applies passed.

## 2026-12-30 — Home Assistant collector startup

The existing service orders startup after the Datadog Agent. A managed
drop-in pulls the Agent into the collector's startup transaction on both legacy
and image-owned installations. A Fedora systemd container with a mock Agent
passed inactive-Agent activation and withheld the collector when Agent startup
failed. Unit tests cover reload retry and repeat convergence. Clamps reported
a successful sample after the Agent became active. Physical timer activation of the new
dependency remains pending.

## 2026-12-30 — Independent container startup

On physical Clamps, Caddy, Homer, Mosquitto, Tailscale and Zigbee2MQTT
reported an empty WantedBy. Zigbee2MQTT already required its broker, networks
and data preparation. The operator recovered the boot prerequisites and the
live host subsequently reported no failed units. NUT returned online power
and the metrics job succeeded after reconnection of the UPS USB device.

The owned Clamps VM `recovery-boot` used the retained boot link from its
original ignition. The smoke removed the link before reboot. The synthetic
Podman fixture used the default installation rule. After reboot, systemd showed
the fixture active and wanted by multi-user.target, with full apply inactive,
no reverse boot target and no start timestamp. Repeat apply preserved container
identity and data. The real systemd and Podman smoke passed, including injected
startup failure, retry and interrupted activation. The guest required a 36 GiB
test disk for first-boot Homebrew installation.

SHA-256 evidence from /var/lib/skillet-smoke in that guest

| Evidence | Digest |
| --- | --- |
| pre-reboot.snapshot | b345aa3bc376b69d185da0ff4491e0b5ebe9bb9750641f70b0aed55dd746496a |
| post-reboot.snapshot and post-apply.snapshot | dbff1d2dadb19aee63c914798ae53d3f89446f7cf1bb98d076dda73014cf90b0 |
| interrupted.systemd and startup-failure.systemd | 9159e3a78fe7b6391c3d30392b92ad8a568c38007a240981f7bfbdac3c7c87df |

A rootless Fedora systemd container created the private Tailscale runtime
directory as root with mode 0700 before a mock listener started and recreated
it on restart. The signed VM exercised a synthetic workload. Credentialed
application and physical reboot acceptance remain pending.

Formatting, strict workspace Clippy, workspace all-target tests (824 passed,
37 ignored), Joey Fedora base repeat apply, Butane bootstrap checks and
ShellCheck 0.10 passed. Local ShellCheck 0.12 flags an existing SC2337 warning
in butane/bin/install-hardware. The changed smoke script passed both versions.

## 2026-12-30 — Donbot and Joey independent reboot checks

Disposable runs `donbot-test-native-boot` and `joey-test-native-boot` exercised
the host-specific binaries from 9ece24c4 with real systemd, Podman, and the
namespaced smoke fixture. Joey was saved and powered off while Donbot finished.
Donbot was removed before Joey resumed. Each guest used a 36 GiB disk.
Slow OS image downloads required transient bootstrap timeout overrides.
The first Homebrew bundle attempt failed on each guest and the retry succeeded.

Both runs passed startup failure injection, interruption recovery, configuration
and secret rotation, repeat apply and a real reboot. Each guest reported the
fixture active and wanted by multi-user.target. Full apply had no boot link
or start timestamp. The persistent marker survived reboot. Post-reboot and
repeat-apply snapshots were byte-identical on each guest. This validates the
shared container boot behavior. Credentialed application startup and physical
host reboots remain separate checks.

| Guest | SHA-256 before reboot | SHA-256 after reboot and repeat apply |
| --- | --- | --- |
| donbot | c835477999374b65d29355fcc7e536c542b1808ade0a760b136f917d1f59649d | c6734851c9e11a752a3d6e18b30daf8cf5e86680384ea71eba83ee19435f871d |
| joey | 4ae0d89e70cb5fdb00cea8fdb76cd98eef1ce7de2f296afe8cbb00b4ea692074 | e5e0413d006c7365eba2c171075092885678cd19177a86e3791196437f56d2a9 |

Both injected failures recorded ActiveState=failed and Result=exit-code.

- donbot `interrupted.journal` SHA-256 `caf31b078f07564d7f224ab07f535370d7955b6168c9757758bc77f6d62fdbaf`
- donbot `startup-failure.journal` SHA-256 `88ee5c02c2501c1b542ba6f2d6f697ac5fa7b0c7521dc9cb229170ff110416ce`
- joey `interrupted.journal` SHA-256 `188572f33fa24058bb948978ec3b10a4ec4e3caf374453792fd9b998a24c31dd`
- joey `startup-failure.journal` SHA-256 `d47d8766d4082e7c05e210e3d2f0a72a8b7ce8ab10ecbe8991d894ca0a31257d`

Both named guests were destroyed after evidence collection. The final session
libvirt inventory and Skillet test instance list were empty.

## 2026-12-31 — Tailnet web ingress with exit-node forwarding

On Roberto, the published proxy saw a Podman gateway as its IPv6 client.
Applying the Caddy nftables table live restored the requesting node's IPv4
and IPv6 addresses inside the proxy namespace. The tagged test server reached
the identity gate and received a denial. The operator confirmed that the
dashboard opened from a user device. After the same live repair on the other
three hosts, the operator confirmed all four dashboards worked. A tagged
server requesting the dual-access host over the tailnet reached the identity
gate (403), while the public IP still selected the sign-in path (401).
These live checks precede persistent deployment and physical reboot testing.

An isolated Linux router fixture marked forwarded packets for masquerading
and destination-translated TCP connections to a separate web namespace.
After loading the shipped table twice, the receiver saw the client's address
on tailnet HTTP and HTTPS, and the router address for an unrelated port and
a public HTTPS destination. All eight IPv4 and IPv6 cases passed. Table
removal succeeded. This fixture simulates exit forwarding and port publishing.

Workspace formatting and strict all-target Clippy passed. Workspace tests
passed (825 passed, 37 ignored), including 51 Caddy tests (16 ignored).
The Joey base container passed both applies with no repeat service starts
or restarts. Container cleanup needed SIGKILL after the stop timeout.

The named Joey guest `tailnetfix` completed signed bootstrap on retry and
reached Ready after growing the 10 GiB disk to 24 GiB. Its offline internal
`tailnet-ready` snapshot predates smoke and provider enrollment. Synthetic
smoke passed both applies and the reboot check. An isolated rootful Caddy
Quadlet using the shipped rules and service directives installed the table
on start, removed it on stop, recreated it on restart and came up active
with both chains after a further reboot. No live providers were provisioned.
The guest was shut down for reuse. Offline `qemu-img check` passed, the
snapshot inventory contained one entry and the run occupied 13 GiB.

## 2026-12-31 — Partiu email review, diagnostics, samples and covers

The published amd64 `latest` revision `2b2b4b6c98cc`
matched the fork's deploy branch at inspection. The tested registry digest
was `sha256:650084e12e68ac7af732b38b27a42cbf321d47586a29dd31430369479362ffc1`.
The revision included the approved local-cover feature. Compared the generated settings
names against that revision's example environment. A clean archive of the
deploy branch passed 156 selected tests with network access isolated and
temporary state. Coverage included mailbox diagnostics and routing, private
parser samples, structured email review, shared provider configuration,
Unsplash and trip image handling. No production mail or provider calls were
used for those checks. The operator separately confirmed daily Syncthing
backup replication. A synthetic archive round trip covered rotating logs,
a sanitized sample and a local cover, including refusal of a mismatched key.

Rust formatting, strict workspace Clippy and workspace all-target tests
passed (825 passed, 37 ignored). The production credential fixture read only
the Unsplash password, a disposable fixture omitted the entry, and the
generated vault checklist matched its source. The Joey Fedora base container
passed both applies with no repeat service start. Container cleanup needed
SIGKILL after the stop timeout.

The named Donbot guest `partiureview` passed synthetic smoke through reboot.
Signed bootstrap completed on the original guest after a temporary timeout
extension. The disk was grown to 24 GiB and the user-environment apply passed
on retry. One internal `partiu-ready` snapshot was taken before smoke.

The captured current host runner and synthetic encrypted settings activated
the Skillet Partiu Quadlet with the verified fork image and a private test UI
inventory. The guest used the rolling tag attached to the verified digest.
The image initialized the database and consent table. Review settings showed
OpenAI configured, user consent false and zero calls and tokens. Unsplash was
enabled with a synthetic key. The diagnostic event persisted without its
synthetic subject. A repeat apply preserved the Quadlet and container ID.
Restart retained the user, review settings and diagnostics. The app fetched
its public airport dataset on startup. Live mail, paid extraction, personal
provider settings and interactive photo selection remain deployment checks.

## 2026-12-31 — Rolling dashboard images and Donbot kexec policy

The Dreeve application, daemon and Garmin connector and the private OAuth2
Proxy renderer passed tag regressions. Registry inspection found amd64
manifests for all three upstream `:latest` tags. OAuth2 Proxy's tag resolved
to the previously configured release. Both major-only aliases were absent.

Workspace formatting and strict Clippy passed. Workspace all-target tests
passed (837 passed, 37 ignored). The Joey Fedora base container passed both
applies without repeat activation. Cleanup forced container exit at the stop
timeout.

Read-only inspection of physical Donbot confirmed kexec-tools, the signed
file-loader kernel configuration, loading enabled, no armed kernel and one
staged update. The previous firmware service had a local manual reboot hold
and interactive users were logged in. All four vendor kexec definitions matched
the image templates. The physical machine was neither reconfigured nor
rebooted. Keep hardware handoff and recovery as a supervised deployment gate.

The retained Donbot instance `partiureview` pulled all three rolling images in
rootful Podman. Named release smoke passed the synthetic fixtures before and
after its ordinary reboot and returned Ready. The post-smoke update restored
the current generic and host test builds. Two base applies passed without
rewriting the kexec policy on the second. The weekly timer targeted the kexec
worker and remained disabled and inactive with neither marker present. The
firmware timer stayed disabled, daily staging had no success trigger and
`kexec_loaded` stayed zero. The effective weekly timer and kexec service passed
systemd verification. The wider staging-unit verification lacked vendor manual
pages. Provider authentication and sync remain untested.

The updated test runners deferred the read-only check with no eligible update.
The older image-owned generic runner rejected the check subcommand, leaving
the service gate closed. Verify the default runner after promotion. No kernel
was loaded or handed off. The guest was shut off with one retained internal
snapshot and a clean offline disk check.

## 2027-01-01 — Immediate supervised Donbot kexec

Workspace formatting and strict Clippy passed. All-target tests passed
(846 passed, 37 ignored), including generic and host CLI parsing, login
policy, force scope, deployment diagnostics and backup deferrals. The Joey
Fedora base container passed both applies without repeat activation. Cleanup
required a forced stop after the container stop timeout.

The retained Donbot guest exercised the transient service properties with
harmless substitutes. Failure and success returned 1 and 0 respectively.
Both ran the cleanup hook. A missing-file probe with `--pipe` returned 2,
showed stderr in the terminal and ran cleanup. The guest was shut off with
one retained snapshot and passed the offline disk check. This exercised
systemd supervision only. Signed loading and a physical handoff remain open
under the [supervised trial](../../skillet/crates/kexec/README.md#supervised-trial).

## 2027-01-01 — Slow kexec handoff

Donbot's journal showed both 120-second workers timing out. The second started
at 15:04:02, requested kexec at 15:05:11 and hit cleanup at 15:06:02. The
system reached kexec.target at 15:07:03. Kernel unload and the final handoff
were not visible in the journal. Keep the physical console trial open.

The 30-minute bound passed transient command, daily and weekly convergence,
vendor migration, edited-file refusal and interrupted reload checks.
After a base apply with the updated executable, systemd in the retained
Donbot VM reported `RuntimeMaxUSec=30min` with the original cleanup command.
Activation was never requested. Workspace formatting, strict Clippy and
all-target tests passed (848 passed, 37 ignored). The Joey Fedora base check
passed both applies with no repeated activation. The container required a
forced stop after its normal cleanup timeout.

## 2027-01-01 — Ordered Podman application jobs

On physical Donbot, the three affected apply jobs started within 102 ms and
failed on Podman secret reads during a locked database transaction. Their
subsequent manual runs succeeded. All-profile generation tests checked the
ordering of selected jobs, credential conditions and absence of peer requirements.

On the retained Donbot guest, a base apply with the updated executable
installed the six changed definitions. The live manager exposed all 21
ordering edges across seven jobs, with no peer requirements or wants.
Six isolated oneshots sharing a nonblocking file lock ran to completion in
order across a seventh condition-skipped job. The fixture copied the rendered
application ordering and used no application credentials. Standalone unit
verification needed mount generators to resolve `var.mount`. With generators
enabled, verification returned success and the guest's existing Plex Quadlet
reported a missing network. Application startup with production credentials
and a physical boot remain unverified.

The retained `donbot/partiureview` release smoke passed the synthetic Podman
fixture before and after the guest reboot, including repeated convergence,
recovery from injected failure, persisted data and stable container identity
on reapply. Guest snapshots and injected failure diagnostics remain in
`/var/lib/skillet-smoke`. This was a fixture run without provider activation.

## 2027-01-01 — Release updater on pre-AVX2 x86_64

Donbot's installed 0.7.6 trapped in the reqwest worker at ELF offset
`0xadbcd7`, a 256-bit broadcast in the generic ring X25519 implementation.
The host supports AVX and lacks AVX2. The attested x86_64 0.7.7 archive had
the same instruction. On the physical CPU in separate user and mount namespaces
with disposable update state, the image and published 0.7.7 CLI both exited
132 on `update check`. The updated optimized musl CLI reached the GitHub
releases API and returned success. The release guard rejected the broken
binary and accepted the rebuild. The loopback ClientHello regression passed
in both debug and release builds.

Workspace formatting, strict Clippy, tests (849 passed, 37 ignored) and the
Joey Fedora base check passed; repeat apply issued no additional activation.
Container cleanup required forced stop after the stop timeout. Actionlint
passed for the release workflow. The next published build and host activation
remain unverified. No update was applied on the physical host.

## 2027-01-01 — Pi-hole Gravity acceptance without public feeds

[Skillet job 164624095892](https://github.com/gbagnoli/devmachine/actions/runs/53161889721/job/164624095892#step:15:38)
failed after a Gravity refresh. Its two authentication tests passed. The old
live-feed check passed locally, leaving the failing upstream unidentified.
The replacement used the Pi-hole v6 list API with four file subscriptions in
a network-disabled Podman container. All four returned status 1 and one entry
each in the isolated probe. The focused case and the three-test CI invocation
passed, including repeat reconciliation, retained metadata and no new clients.
This exercised real Gravity import with fixtures. External feed availability
remains an operational observation.

Workspace formatting and strict Clippy passed. All-target tests passed
(850 passed, 37 ignored), including the unusable-list diagnostic. Actionlint
passed. The Joey Fedora base check passed both applies without repeat activation.
The test container needed forced cleanup after its stop timeout.
