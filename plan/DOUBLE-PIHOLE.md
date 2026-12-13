# Double Pi-hole rollout

Follow the [bubble design](../design/double-pihole.md). Home targets Donbot,
Clamps and Joey. Italy is a separate Roberto-only deployment.

## Implemented slice

The dashboard branch `feat/proxy-auth-single-instance` adds a single-instance
layout and explicit proxy authentication for a manually served dashboard.
It probes the Pi-hole API without sending a password or session ID in that
mode. Native app-password behavior remains the default. The branch is local
and has no published build yet.

## Remaining work

1. Pin and package the dashboard assets for AMD64 and ARM64. Validate a real
   browser against a disposable Pi-hole v6 behind the identity proxy. Verify
   both native and proxy auth, individual and per-member write results, and
   the one- and three-instance layouts.
2. Add caller-selected bubble membership and stable slot routing, with
   read-only Tailscale discovery for approved node identities. Bind each
   private API route to its intended target and authorize the actual human
   or replica on each hop. Keep the port private and block writes that would
   modify Skillet-managed settings.
3. Add Service host convergence for `svc:pihole-home`, including readiness,
   scoped advertisement, drain and recovery. Validate trusted client identity
   preservation over the actual ingress before production exposure. Define
   the Service and its grants in the tailnet admin console for the first rollout.
4. Exercise denial and recovery, failed dashboard and host failover, wrong
   bubble, stable slot mapping across replicas, and native recovery access
   before accepting Home. Roll out Roberto independently after single-member
   runtime acceptance.
