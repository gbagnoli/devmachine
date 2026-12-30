# Workstation provisioning

Run Cargo commands from `skillet`; replace `HOST` and `USER@ADDRESS`.

## Logging

Both Skillet entry points show INFO progress by default. Use `--verbose`
(`-v`) for DEBUG diagnostics and command timing, or `--quiet` (`-q`) for
warnings and errors. Tracing writes to stderr with the local UTC offset of
the machine running Skillet. A remote journal stream uses the guest time zone.
Command results, dry-run metric packets, and other data output use stdout.

## Vault setup

Use a KeePassXC KDBX4 database at `$XDG_DATA_HOME/skillet/secrets.kdbx`, defaulting
to `~/.local/share/skillet/secrets.kdbx`. A symlink can point to a synced vault:

```sh
mkdir -p "${XDG_DATA_HOME:-$HOME/.local/share}/skillet"
ln -s /path/to/synced-vault.kdbx \
  "${XDG_DATA_HOME:-$HOME/.local/share}/skillet/secrets.kdbx"
cargo run --release -p skillet -- secrets unlock
cargo run --release -p skillet -- secrets check --host HOST --environment production
```

Use group path + entry title from the [secret checklist](../../../SECRETS.md).
Unless documented otherwise, values belong in Password, not Username.
CLI environments are `production`/`test`; vault environment groups are `prod`/`test`.
`--database PATH` and `--key-file PATH` override vault inputs.
Missing vault files fail before the password prompt.

Unlock uses a terminal prompt and caches the password in the Linux kernel
keyring for three hours. Run `skillet secrets lock` to clear it early. If kernel
expiry is denied, unlock reports that caching failed. Passwords must never be
passed through chat, command arguments or environment variables.

Close KeePassXC before Skillet may create/update entries. Atomic saves require
a writable vault **and parent directory**. Preserve service ownership on synced
stores; resolve Syncthing conflict copies before retrying.

`secrets check` reports required missing/invalid fields and advisory unused
`skillet/` entries. Required checks follow the selected hosts/environment;
unused checks cover all declared hosts and both environments. It prints no
values and makes no provider calls. Optional/generated entries may be absent.
Terminal links use OSC 8 when supported; `FORCE_HYPERLINK=0` disables them.
`FORCE_HYPERLINK=1` overrides detection on terminal stdout; pipes keep plain text.

## Apply a production host

After signed bootstrap, data/identity migration preparation and the vault audit:

```sh
cargo run --release -p skillet -- apply HOST
```

Run this once on each existing host to install the systemd boot dependencies.
After a successful full apply, Skillet disables the old boot link for
`skillet-full-apply.service`. Persistent Quadlets start through their systemd
targets. To inspect a service after reboot, use `systemctl list-dependencies
--reverse UNIT` and `journalctl -b -u UNIT`. For example, on Clamps
`systemctl show zigbee2mqtt.service -p Requires -p After -p WantedBy` shows
the broker dependency and boot target.

Add `--follow-journal` to stream each applying unit's current-boot journal to
stderr while it runs. The stream starts at a fresh cursor and uses the same
verified SSH target. The SSH account needs journal read access. Credential
delivery and unit activation use their existing transport even if display fails.

Remote apply prints the current generic and host-specific versions and stages
a verified workstation runner. On a promotion-capable image, a successful
apply makes the clean workstation build the host default for both binaries.
The first rollout needs a signed image containing the promotion-aware
`/usr/bin` entry points. Earlier images use the temporary runner.

- `apply HOST --no-promote` uses the new runner for this apply only. Use this
  for a dirty checkout.
- `apply HOST --no-deploy` uploads nothing and uses the selected host default.
- `apply HOST --rollback-promotion` selects the booted image immediately
  without opening the vault or applying services.

Ordinary restarts and reboots use the selected pair. A signed image that
includes the promoted revision switches back to its bundled binaries.
Build new vendor units and image dependencies into uCore as usual.

Remote privileged operations support password-required sudo after access
finalization when run from an interactive terminal; see
[sudo authentication](#sudo-authentication). Stop old DNS writers and restored
controller identities before activating their replacements. Apply does not
migrate service data. It verifies host identity before vault access and again
before credential delivery. The temporary binary's hash and version are checked;
a host-wide runtime lock serializes workstation applies. Each unit removes its
own temporary override on stop. If Skillet verifies an interrupted lock owner
has exited, retry the same command with `--force`. Skillet also checks for guest apply
work before suggesting or performing recovery. A lock from another workstation
session or an older Skillet without owner metadata requires manual verification.
A new transaction clears idle, orphaned Skillet runtime overrides before staging.
The SSH MOTD includes the temporary runner version once its guest binary is
verified. Apply cleanup removes the runtime line; an interruption can leave it
visible until recovery or reboot.

The positional host is mandatory and also the default SSH alias: `apply HOST`
connects as the equivalent of `ssh HOST`. OpenSSH reads its
normal configuration, including HostName, User, Port, IdentityFile and known-host
settings; otherwise its standard defaults apply. `--target OTHER_ALIAS` or
`--target USER@ADDRESS` overrides the destination while retaining the selected
host profile. `--port`, `--identity` and `--known-hosts` override only those settings.
Guest units keep `apply --host-file /etc/skillet/host --phase PHASE`; for an
explicit local invocation use `apply HOST --local --phase PHASE`.

### Provision the current host without SSH

Use the login account with the vault and sudo access. Local provisioning
checks `/etc/skillet/host` and uses the installed image binaries. Stage and boot
the image with the required service support before using these commands.

```sh
skillet secrets deliver HOST syncthing --local
skillet secrets deliver HOST caddy --local --public-target PUBLIC_IP_OR_HOSTNAME --publish-public-aliases
skillet apply HOST --local --public-target PUBLIC_IP_OR_HOSTNAME --publish-public-aliases
```

Delivery stages one service's credentials. Add `--activate` to start its
consumer. Full apply delivers and activates the declared services, so use it
on its own for a full run. Public DNS options have the same meaning as for
SSH apply. Hosts without public ingress can omit the public DNS options.
Keep `--phase` for direct guest invocations using credentials already loaded.

SSH key authentication uses OpenSSH and its agent with strict host verification.
Follow
[SSH-agent setup](#ssh-agent) for password-protected keys. SSH failures are
reported separately from guest identity mismatches. Verify the host fingerprint
at the server console and establish trust with SSH; unknown/changed keys are
refused.

Failure stops later phases. Repair the reported prerequisite and repeat apply.
Installed Tailscale enrollment and persistent Cloudflare child tokens are reused.
Networking preparation does not switch the live connection; follow its module
README for reboot adoption. Monitoring runs after selected workloads.

## SSH agent

Run these commands on the workstation, not inside the remote SSH session.
Check for a reachable agent and loaded keys:

```sh
ssh-add -l
```

If it cannot connect to an agent (or `SSH_AUTH_SOCK` is unset), start one in the
current shell:

```sh
eval "$(ssh-agent -s)"
```

Load the private key used for your host alias; replace the example path:

```sh
ssh-add ~/.ssh/operator_key
cargo run --release -p skillet -- apply HOST
```

Enter the SSH-key passphrase at the terminal prompt. Keep using that same shell
so Skillet inherits `SSH_AUTH_SOCK`. This unlock is separate from KeePass and its
three-hour cache. Do not start another agent when an existing one is reachable.
List configured key paths when needed (use the override destination if supplied):

```sh
ssh -G HOST | sed -n '/^identityfile /p'
```

An advertised socket alone does not establish a working agent or a loaded key.
If authentication still fails, verify the configured destination/user/key and
server authorized keys. Skillet does not automatically start an agent or unlock
private keys. For an agent you started solely for this shell, `ssh-agent -k`
stops it when finished; do not stop a shared desktop/session agent.

## Deliver one service

```sh
cargo run --release -p skillet -- secrets deliver HOST SERVICE
```

The host also selects the default SSH alias, as with `apply`.
Use `--target HOST` or `--target USER@ADDRESS` to override only the connection.

Delivery stages by default. Add `--activate` to start its consumer. Pi-hole and
Tailscale share full apply; activating either can configure other declared
applications. Caddy staging also issues/reuses tokens and reconciles DNS.
For test policy, use an [owned VM](../vm/README.md), not manual production delivery.

The host stores encrypted credentials under
`/etc/credstore.encrypted/skillet/<credential>.cred`. Redeliver from the same
vault after changing workstations; restore existing entries before reprovisioning
an existing host. Deliberate vault edits plus redelivery perform rotation.

## Other guides

- [Cloudflare issuer and zone setup](docs/cloudflare.md)
- [TPM profiles and recovery](docs/tpm.md)
- [Host and module index](../host-profiles/README.md)
- [Configuration-template format](../../../design/configuration-templates.md)

Designs: [secret delivery](../../../design/secrets.md),
[host application](../../../design/host-application.md).

## Sudo authentication

Remote `apply`, credential delivery and physical recovery commands
support password-required sudo from an interactive terminal. Commands remain the
same after `access finalize`. First unlock an encrypted SSH key through your
normal SSH agent (`ssh-add`); then Skillet prompts separately for the remote sudo
password when sudo requests it. The KeePassXC password and cache are separate.

After a successful authenticated operation, Skillet caches the sudo password in
the local Linux kernel for at most 30 minutes from entry. Reuse across apply,
delivery and recovery commands does not extend expiry. It is bound to the
effective SSH configuration and pinned host trust; changes can require a new prompt.
Dynamic/unavailable trust or kernel caching falls back to bounded invocation memory.
A rejected password prompts again interactively. No-password sudo does not prompt.
Noninteractive commands can use a valid cache entry; otherwise they fail with guidance.

Clear sudo credentials without affecting the vault or SSH agent:

```sh
cargo run --release -p skillet -- auth lock
```

Skillet builds a small musl askpass helper using the existing Cargo artifact
selection, verifies its upload in a private `/var/tmp/skillet-sudo-*` directory,
and opens a private Unix-socket SSH reverse forward. SSH stream-local forwarding
must be permitted by the server. Passwords use this channel, not command stdin,
argv, environment variables or files; credential/binary stdin remains unchanged.
The helper, sockets and forwarding process are scoped to the command and cleaned
up afterward. An interrupted network connection may leave a helper directory,
but it contains no password and cannot obtain one after the forward closes.
This interactive path needs the source checkout, Cargo and musl toolchain just
like the temporary apply runner; the active image binary remains untouched.

Provider-free live authentication acceptance uses only generated disposable state:

```sh
cargo run --release -p skillet_workstation --example sudo_acceptance -- \
  ../butane HOST INSTANCE
```

Use an existing owned disposable VM with temporary passwordless administration.
The runner creates/removes its own password-required account and an encrypted
SSH key in an isolated agent; it preserves the operator's agent and VM apps.
