# Donbot dual-access web UI

Pilot Homer and File Browser with the same HTTPS URLs on and off the tailnet.
Keep existing public app endpoints and other private UIs unchanged.

1. Derive the pilot hostnames from Donbot's Caddy site declarations. Include
   Homer at the host suffix apex and its in-suffix canonical name, plus Files.
   Reserve `auth.<host>.<ui-domain>` for the Google callback. Keep out-of-suffix
   aliases tailnet-only. Reject login-host collisions.
2. Add an opt-in private OAuth2 Proxy container and credential delivery. Store
   the Google client secret and generated session secret in the existing vault
   and encrypted delivery pipeline. Use verified email, exact email allowlist,
   and the same backend identities as WhoIs. Scope Secure, HttpOnly session
   cookies and validated redirect destinations to the pilot suffix. Keep the
   auth service and app backends off public ports.
3. Add explicit per-hostname Caddy access policy. Choose WhoIs or Google from
   the actual connection peer, with no fallback on WhoIs rejection/error.
   Strip inbound identity headers, set the backend identity only after auth,
   keep existing origin checks and no-store behavior, and isolate login routes
   from app routes. Preserve the tailnet-only policy of out-of-suffix aliases.
4. Add exact local A/AAAA overrides on Donbot Pi-hole and configure Tailscale
   restricted DNS only for the Donbot UI suffix. Verify UDP/TCP 53 over
   Tailscale and that public ingress cannot reach the resolver. Add Clamps
   redundancy through a tailnet-only resolver view or instance, keeping
   ordinary LAN DNS on public answers.
5. Before changing the public Homer apex record, repoint every nonpilot
   tailnet CNAME using that target to a separate tailnet-only address record.
   Repoint out-of-suffix Homer aliases as well. Take inventory of existing
   dependencies and verify them again after the switch. Stage public DNS-only
   A/AAAA answers only for pilot and login names after Caddy denies anonymous
   requests on the direct public listener. Keep ACME DNS-01 unchanged. Rollback
   restores tailnet answers and retires public pilot DNS before removing auth.

Acceptance on a disposable deployment covers both address families, exact DNS
answers with Tailscale on and off, working Google login on the same URL,
denied unknown emails and tailnet peers, identity header spoofing, backend
isolation, and auth outages. Verify Homer assets and dashboard links
(off-tailnet nonpilot services remain tailnet-only), and confirm Files uses the
same account and supports previews, downloads and writes on both paths. Repeat
on Donbot after explicit production activation. Check home Wi-Fi with
Tailscale disabled and resolver failover before adding more services.

The production pilot is live. The short Files name redirects to the canonical
UI, and normal apply preserves the published DNS using the vault's
`public-addresses` field. Donbot answers restricted DNS over the tailnet.
Remaining acceptance is a post-cutover browser sign-in without a hosts
override, a repeat normal apply from the updated release, and the optional
Clamps tailnet-only resolver for failover.

On 2026-11-29 the production policy expanded from Homer and Files to every
Donbot tailnet-identity UI under the Donbot UI suffix. Live probes verified
public Google login redirects, the Pi-hole and Gokapi native landing paths,
and dual-stack split DNS for all twelve UIs. Browser acceptance for the
expanded set remains pending. Putioarr's RPC has no UI route.
