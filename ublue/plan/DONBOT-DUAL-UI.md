# Donbot dual-access follow-up

Donbot's dual-access policy is live for the twelve tailnet-identity UIs under
its UI suffix. November 29 probes verified public Google login redirects,
native landing routes and dual-stack split DNS. The operator confirmed
production private UI acceptance on December 5. The rollout sequence and
original test scope are in the [archived pilot](archive/DONBOT-DUAL-UI.md)
and [acceptance log](archive/ACCEPTANCE.md).

- Repeat normal apply from the updated image and verify public DNS, restricted
  tailnet DNS and both access paths persist. Use the archived test scope for
  fault and browser cases that lack evidence, including home Wi-Fi with
  Tailscale disabled.
- If resolver redundancy is selected, add a tailnet-only Clamps resolver view
  and verify failover without changing ordinary LAN DNS.
