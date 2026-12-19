# Host hardening

Implement and validate these slices in order. Public SSH remains available for
recovery. Eternal Terminal is intended for Tailscale only. Preserve IPv6,
forwarding, user namespaces, module loading and current password lifecycle.

1. Explicit kernel protections and coredump suppression, then staged SSH
   configuration validation with recovery on consumer rejection.
2. Administrative umask and reviewed unused filesystem module restrictions.
3. Firewall review and migration of retained ET grants in runtime and permanent
   policy. Preserve public SSH, remove exact owned public/LAN ET grants, retain
   Tailscale ET and verify IPv4/IPv6 reachability in disposable VMs before rollout.
4. Focused audit rules and Datadog delivery, with bounded volume, rotation,
   permissions and actual ingestion acceptance. Agent file collection is now
   implemented using the existing read-only host log mount and credentials.
   Custom audit rules, confined host file access and cloud ingestion acceptance
   remain pending.
5. Hybrid host/user authentication after the image OpenSSH upgrade.

Kernel settings and coredump configuration are implemented in source. Remaining
slices and live acceptance are pending. Do not equate additive firewall changes
with removal of retained grants. No production activation is authorized implicitly
by a successful local fixture.
