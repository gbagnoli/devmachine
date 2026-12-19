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
not yet implemented or enabled.
