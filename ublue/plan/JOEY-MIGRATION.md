# Joey: Raspberry Pi 5 and MicroOS rehearsal

Status (2026-12-02). Reuse Boxy's Raspberry Pi 5 with its NVMe HAT. Rehearse
Joey on stock openSUSE MicroOS with Skillet on top, while Boxy stays in
production. The x86_64 VM proved basic MicroOS compatibility. Stock aarch64
MicroOS also booted to SSH under QEMU. Full Joey provisioning and the physical
aarch64 boot remain pending.

The Joey host profile and binary exist. The existing uCore image and Butane
describe the earlier Fedora VM path. Boxy's live inventory confirms NVMe boot,
Btrfs OS/data subvolumes and Tailscale routing flags. Reconcile application
state with the Chef inventory before choosing what to copy.

## Source parity

| Boxy behavior | Target / remaining work |
| --- | --- |
| One Btrfs filesystem, separate data subvolume; rootful/rootless Podman stores | Shared root + `/var/lib/data`; rootful overlay graphroot; retain rootless storage only for workloads that need it |
| Pi-hole; resolved disabled | Shared Pi-hole, bridge DNS policy and encrypted v6 custom DNS delivery. Verify MicroOS resolver and port ownership, Joey settings and DNS/LAN access |
| File Browser Quantum file browsing | Already included with Syncthing, identity-protected with no app login; joey-specific file operations and isolation acceptance pending |
| Syncthing data `/var/lib/data/sync`, dedicated account and ACLs | Shared `/var/lib/data/syncthing` leaf, declared host ownership/user mapping; transfer folder definitions, identity and ACLs explicitly, never copy live identity into smoke |
| btrbk snapshots `sync` only | Caller opts in for `syncthing` only; preserve leaf-only snapshots and settle production retention/off-machine backup |
| nginx/OAuth/ACME, local and cross-host routes | Generic Caddy, declared Pi-hole/Syncthing UIs and service alias policy; Cloudflare credentials and tailnet ingress reused; inventory needed cross-host routes before omitting them |
| Host-network Tailscale, exit node, LAN subnet advertisement, accept routes, SNAT disabled | Shared host-network persistent Tailscale/exit-node selection; **subnet advertisement, route acceptance and SNAT policy are not yet implemented** |
| Cloudflare DDNS | Shared selected updater/template; joey will use a distinct record from clamps; configure the host override and verify independent ownership |
| Datadog host/process/network checks and private cross-host probes | Shared selected Agent, production region `ftwo`, test `lab`/`env:test`; private remote probes not yet ported |
| ET and server baseline | MicroOS package and unit prerequisites plus shared hardening and user environment. SMTP remains a shared fleet service |

Native static networking is not selected for Joey. Select the shared module
once the production interface and addressing are confirmed. Keep the UPS,
UniFi and Home Assistant selections specific to their existing hosts.

Clamps and joey will each update a different DDNS record. Keep the shared
environment default for callers that use it and configure joey's distinct name
through its host template override/private leaf. Verify each updater owns only
its intended record; the shared default alone does not implement this decision. Static Pi-hole DNS inventory
does not synchronize gravity, groups or leases. Add settings synchronization only
if the current source actually uses it and it is explicitly retained.

UniFi is absent from boxy's default recipe; joey does not select it.
No private addresses, domains, keys or effective Chef overrides belong here.

## Implementation order and exits

1. **MicroOS bootstrap and storage:** use a reproducible stock MicroOS VM
   with disposable Combustion inputs. Install the host prerequisites and
   Skillet through a MicroOS transaction. Manual package and binary staging
   passed, including repeated base apply and systemd execution after reboot
   with SELinux enforcing. Make that setup reproducible and supply native boot
   readiness and update handling.
   The Fedora boot units currently require the uCore bootstrap. The shared
   storage guard also rejects the two distinct mount device numbers that
   MicroOS reports for `/var` and `/var/lib/data`. Compare the actual Btrfs
   filesystem identity while retaining exact mountpoint and subvolume checks.
   Check for resolver conflicts before Pi-hole activation. Keep baseline
   service selection in the canonical Joey profile.
   Keep stock MicroOS on both test and production paths. Use its aarch64
   Container Host QCOW2 with UEFI and QEMU's `virt` machine. On an x86_64
   workstation, use TCG for ARM64 and keep x86_64 KVM for fast iteration.
   Reserve the aarch64 Raspberry Pi image for the spare-media hardware gate.
   CI and tagged releases now declare native ARM64 builds for the generic CLI
   and Joey binary. Verify the hosted build and the published ARM64 archive
   on the first release containing these changes. Select deployment artifacts using the verified
   guest architecture, independent of host profile or OS family. Validate
   ARM64 ELF metadata before upload and confirm the installed and temporary
   runners in the ARM64 guest.
2. **Tailscale routing parity:** add explicit shared caller-selected routing
   policy and private delivery for subnet values. Preserve existing enrollment
   compatibility, converge preferences after authentication, and force disposable
   policy to omit production advertisements and route acceptance. Test rendering,
   validation, repeat convergence and no production routes on smoke machines. Do not publish the LAN subnet.
3. **Private Pi-hole configuration:** shared encrypted v6 delivery is implemented
   using environment `dns/local-prefix` and `dns/entries`. Complete private
   inventory migration and joey-specific runtime/production acceptance. The DNS
   phase owns the complete custom-host list; container-only apply leaves it
   untouched. Empty inventory removes managed entries. Preserve source state
   before import and validate repeat apply/reboot and actual client answers.
4. **Complete the ARM64 MicroOS service VM before taking Boxy offline:** use host
   `joey` and a separate VM instance with isolated networking and SSH.
   Recreate the guest from the official image and documented bootstrap.
   Audit test secrets and provision all selected services with synthetic data
   and independent identities.
   Explicitly opt into UI/private DNS, disposable DDNS and Datadog checks; SMTP
   uses isolated capture unless a real test recipient is authorized. Default
   application smoke omits some services: run their owning module checks too.

   **Exit checklist:**

   - Base readiness, Btrfs data mount, users, SSH/sudo/ET and binary identity pass.
   - Every selected unit starts; repeated provisioning/apply and reboot preserve state.
   - Pi-hole answers synthetic A/AAAA records on TCP/UDP; repeated/empty DNS
     delivery preserves unrelated v6 settings.
   - Syncthing transfers harmless data only between disposable peers. File Browser Quantum
     upload/read/delete preserves ownership; source identities are never reused.
   - Trusted HTTPS and browser/API flows work for an allowed human-owned tailnet
     client. Tagged/denied clients, forged headers, identity lookup outages and
     direct backend access fail closed. A tagged VM cannot prove human authorization.
   - btrbk snapshots only the selected leaf and restores a sample into isolated state.
   - Datadog receives test/lab metrics without production paging; SMTP capture passes.
   - Synthetic routing checks pass; no production LAN routes, networking credentials,
     source peers or Pi-hole replication are activated in smoke.
   - Owned DNS/token/node cleanup passes. Keep the VM for iteration if useful,
     then recreate once to prove fresh provisioning; record unavailable checks honestly.

5. **Raspberry Pi 5 rehearsal:** boot the official aarch64 image from spare
   media with the production NVMe preserved. Check EEPROM/PCIe/NVMe boot, wired
   Ethernet, storage layout and service image pulls on ARM64. Keep the VM and
   physical disk selections separate. Confirm Syncthing folders/ACLs, Pi-hole
   settings, private monitoring/UI needs, account mapping, snapshot retention,
   off-machine backup and a return path to Boxy.

   **Exit:** disk/root profile selected, recoverable backups verified, native
   networking staged and explicitly activated. Real LAN clients, resolver failover,
   subnet return paths/approvals, exit-node access and remote management pass.
   These gates do not block the full-service smoke VM.

6. **Production cutover:** stop relevant source writers for the final consistent
   copy. Import real Syncthing identity/folders and Pi-hole settings only into the
   intended production host. Activate joey's distinct DDNS record and production
   monitoring, validate DNS/private UIs/routing, and preserve the source for rollback.
   Finalize password/sudo policy after provisioning completes. Never snapshot all
   `/var/lib/data` or synchronize raw database clusters as a backup strategy.

The [VM guide](../skillet/crates/vm/README.md) covers the existing uCore
lifecycle. Add a MicroOS backend to that owner when the standalone rehearsal is
repeatable. Keep guest identity and the connection target explicit. Use the
[official MicroOS image](https://get.opensuse.org/microos/) and its published
checksum.

Evidence: [ACCEPTANCE.md](archive/ACCEPTANCE.md).
