# Skillet source releases

Skillet has one workspace version and annotated `skillet-vX.Y.Z` tags, independent
of other devmachine content. Executables retain `X.Y.Z+git.<revision>` provenance.
The compatibility contract covers CLI commands, credential payloads, image bundles
and retained-state migrations. The workspace is released as one component.

Cargo-release owns version/lockfile edits, the consolidated release commit and
annotated tag. The Bash `release` script runs workspace Clippy and unit tests
before its push/release commands. CI keeps its full independent workflow.
CI exercises cargo-release directly in disposable repositories. Identity validation and
GitHub publication remain separate gates.

During `0.x`, compatible fixes increment the patch; features or intentional
compatibility breaks increment the minor. Breaking changes require documented
migration/rollback behavior. Starting at `1.0.0`, follow normal
[SemVer](https://semver.org/) major/minor/patch compatibility rules. Prereleases
use explicit identifiers such as `0.2.0-rc.1`.

ucore-images checks out the current devmachine `master` commit once per build.
Its host bundles share the exact source revision and workspace version. The
bundle manifest records provenance and artifact hashes. Scheduled image builds
advance independently of release tags.

Tag pushes reuse full CI, build matching binaries on native x86_64 and ARM64
runners, and validate the x86_64 uCore bundles. The release includes a
`skillet-aarch64-unknown-linux-musl.tar.gz` asset with `skillet` and
`skillet-joey` for stock MicroOS. Published versions
are never replaced. GitHub release immutability is a repository setting.
Hosts receive Skillet through the signed OS image and can still use temporary
workstation applies.

Release identity/build jobs check out the event commit explicitly with full
history. The fetched annotated tag remains a separate object to validate; a
checkout fallback must not replace that ref with its peeled commit SHA.

Operations: [release guide](../skillet/crates/workstation/docs/releases.md).

Cargo-release is not version-pinned. CI tests the current tool in disposable
repositories to catch behavior changes.

## Release archives for host updates

The x86_64 musl artifacts must also run on hosts without AVX2. Native
dependencies need the same baseline as Rust, even on a runner whose GCC
defaults to x86-64-v3. The workspace lock selects `cc` 1.11.0, which passes
`-march=x86-64` to GCC for generic Linux x86_64 builds. Release validation
checks the optimized CLI's generic ring X25519 routine separately from
runtime-dispatched paths. A version probe cannot exercise the updater's TLS
handshake.

Release CI packages every validated generic/host executable pair for each native
musl target, plus the version/commit identity. The archive is attested by the
release workflow using GitHub OIDC after the full check job succeeds. Both the
archive and offline Sigstore bundle are attached during release creation. The
existing ARM64 asset name remains compatible, with additional host executables
and identity metadata. x86_64 now has the equivalent asset.

Host-side consumption is planned in
[the self-update plan](../plan/SKILLET-SELF-UPDATE.md). It must verify provenance
against the exact repository, workflow, tag and commit before executing an asset.
Artifact verification is defensive supply-chain validation using an established
verifier. An attached checksum alone is insufficient to authorize execution.
The implemented verifier uses the established GitHub CLI verifier and constrains
repository, workflow, tag and commit. Asset and subprocess output sizes are
bounded. Only fixed archive members are read after provenance verification;
arbitrary archive paths are never unpacked. Generic and host binary identities
must agree with the attested source. Prebuilt staging reuses the remote deployment
owner. Host scheduling, durable activation recovery and automatic activation are
implemented behind an explicit caller policy and signed-image protocol marker.

## Host activation and recovery

A bootstrap image provides protocol v1 and the GitHub CLI verifier. Explicit host
policy selects stable patch updates within the running minor channel. The native
hourly timer uses randomized delay. Checks and activation never unlock the vault
or deliver secrets. Canonical apply ordering reuses retained encrypted inputs;
optional units without inputs remain inactive. Credential preflight applies ordered
`LoadCredentialEncrypted=` list resets before validating and checking the retained
files, matching the generated application drop-ins. OS package installation stays in
the image lifecycle, and incompatible activation stops for recovery.

The shared deployment lock excludes workstation apply. A root-owned, synced
receipt is published before staging mutates paths. It freezes unrelated apply and
credential writers until recovery. The coordinator authorizes only the verified
temporary executable while it is alive; existing writers drain before application.
Failed/interrupted transactions remain durable across reboot. Recovery validates
candidate hashes and resumes, or removes only token-owned incomplete staging.
Selection is atomic and cleanup is retryable, including interruption immediately
after publication. Receipts retain the previous generation for exact retirement.

A booted descendant image can complete pending configuration with its own code.
Explicit image rollback follows the same recovery path and is bound to the
recorded image ancestry. Both require an update-capable booted image. Application
data and configuration schemas are not restored by selecting an older executable.

The temporary executable scope covers every selected one-shot dependency that
systemd can start during the transaction, including dependencies started again by
a consumer's `Requires=`. Each invocation uses the coordinator-authorized
candidate until its transaction completes. The override is token-bound and
removed on success or failure. Recovery must not depend on a persistent
image-owned helper passing the pending-update guard.

The updater owns persistent success/failure/rollback totals and timestamps plus a
recovery-required gauge. Its minute collector uses the existing local Agent socket
and no provider credentials. Live coordinator identity prevents an active update
from raising a recovery alarm; failed or exited coordinators require recovery.
Unknown/corrupt observations fail collection. The optional MINOR monitor template
uses a warning threshold and P4 priority, without notification recipients.
