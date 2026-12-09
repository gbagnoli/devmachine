# Fleet host declarations

Rupik is replaced by clamps, boxy by joey and calculon by donbot. Canonical callers
own service/UI/credential/boot/acceptance selection; shared recipes own behavior.
Baseline services are common policy, optional workloads require explicit selection.

Names agree across profile, binary/package, Butane and image. The identity rename
provides no aliases and does not silently rewrite retained manifests, provider
journals or vault entries. Historical evidence retains tested identities; existing
resources require explicit owned cleanup/migration before new identities are used.

Generic units read /etc/skillet/host independently of runtime VM hostname. Activation
units must load the complete credential set for their caller's capabilities.
Shared storage/layout does not establish live source parity or private route policy.

Joey will reuse Boxy's Raspberry Pi 5 and NVMe HAT. The target is stock
openSUSE MicroOS with Skillet installed into the transactional system snapshot.
This keeps Pi boot and OS image updates on the distribution's supported path.
The host profile still owns Joey's service selection and persistent service
paths. Native bootstrap and update handling are pending in the
[Joey plan](../plan/JOEY-MIGRATION.md).

The selected resolver topology has clamps and joey colocated, plus donbot at
another site. The local pair covers individual-host failure but shares power
and internet failure; a remote resolver adds a distinct site failure domain.
This is independent of Cloudflare publication of private UI names.

[Current profiles and module guides](../skillet/crates/host-profiles/README.md).
Pending host work: [clamps](../plan/CLAMPS-MIGRATION.md),
[joey](../plan/JOEY-MIGRATION.md), [donbot](../plan/DONBOT-MIGRATION.md).

Roberto is a fresh identity for the Raspberry Pi 4 formerly named Rupik. It
runs Joey's application profile with DHCP, tailnet-only Pi-hole DNS and private
UIs. The ARM64 uCore recipe uses the shared fleet modules. The physical boot
plan uses Pi 4 EDK2/ACPI so kernel updates need no manually supplied device
tree. Skillet prepares private Ignition for both Pi profiles from the shared
physical template. The selected profile binds the hostname, runtime profile
and signed image. Roberto preparation includes verified EDK2 firmware.
The install command writes CoreOS and adds the bundled firmware after
explicit disk confirmation.
[Roberto installation guide](../butane/ROBERTO-PI4.md).


Roberto explicitly selects Argon One cooling. DeviceTree and the enabled
header I²C adapter are physical prerequisites. Fan control uses the selected
adapter and controller address with the legacy temperature curve. A failed
temperature observation requests full cooling and reports failure. The
read-only temperature collector runs independently after Datadog convergence.
Roberto also enables and starts the virtual-console getty on `tty1` for local
HDMI login.
Roberto's GPIO listener checks the declared controller and decodes complete
BCM GPIO4 pulses using kernel edge timestamps. The double-tap and long-press
requests go through native systemd shutdown ordering. A Roberto-only image
hook notifies the case over I²C during final poweroff or halt, after writers
have stopped. It sends no power-cut command for reboot or kexec.
