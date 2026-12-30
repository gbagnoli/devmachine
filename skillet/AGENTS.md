# Skillet Project Constraints & Structure

This document defines the architectural mandates and project structure for `skillet`, a Rust-based idempotent host configuration tool.

## Core Mandates

### 1. Error Handling & Safety
- **Libraries MUST use `thiserror`** for custom error types.
- **Libraries MUST NOT use `anyhow`**. `anyhow` is reserved for the CLI binary only.
- **NEVER use `unwrap()` or `expect()`** in library code. All errors must be propagated and handled.
- **Prioritize Crates over Shell-out**: Use Rust crates (e.g., `uzers`, `nix`) for system interactions whenever possible instead of executing shell commands.
- Dependency security fixes must remove affected versions from the resolved graph. Prefer maintained replacements when no patched release exists; validate consumer semantics and distinguish vulnerabilities from maintenance warnings. Do not suppress advisories to claim a fix.
- **Never embed shell scripts in Rust string constants or construct shell programs inside Rust.** Use Rust APIs and focused subprocess calls for work owned by Skillet. If a shell script is truly needed, keep it in a standalone script file with its own interface.

### 2. Idempotency
- All resources (files, users, groups, etc.) must be **idempotent**.
- Before performing an action, check the current state (e.g., compare SHA256 hashes for files, check existence for users).
- Actions should only be taken if the system state does not match the desired state.
- Use the normal blocking `systemctl start` or `restart` command and inspect its
  result. Do not pass `--wait`: it waits for a started unit to stop and can hang
  on long-running services or `RemainAfterExit=yes` oneshot units.

### 3. Testing Strategy
- **Unit Tests**: Place unit tests in a `tests` submodule within each module's directory (e.g., `src/files/tests.rs`).
- **Separation**: Never put tests in the same `.rs` file as the implementation code. Reference them using `#[cfg(test)] #[path = "MODULE/tests.rs"] mod tests;`.
- **Abstractions**: Use Traits (e.g., `FileResource`, `SystemResource`) to allow for mocking in higher-level library tests.

### 4. Quality Control & Validation
- **Formatting & Linting**: Always run `cargo fmt` and `cargo clippy` after making changes to ensure code quality and consistency. **Clippy MUST be run with `pedantic` lints enabled (configured in `Cargo.toml`).**
- **Verification**: Always run both:
    - **Unit Tests**: `cargo test --workspace --all-targets`.
    - **Runtime Smoke**: Run `cargo run --release -p skillet -- test smoke <HOST> --instance <INSTANCE>` against an explicitly named disposable VM with real systemd and Podman for affected container resources. Record the guest state snapshots and failure diagnostics.
- Acceptance checks distinguish transient staging from durable state, and
  successful oneshot completion from persistent service activity. Compare
  identities only after the consumer reaches its stable state.
- Tests for host-dependent observations must inject or simulate those
  observations. Do not require a particular workstation port, account, service,
  or external resource to happen to be available for a unit test.

- Nested Cargo invocations must remove parent package/invocation metadata inherited
  from `cargo run`, while preserving user toolchain, target, cache and compiler
  settings. Share this boundary across artifact builders to avoid cache churn.

## Local musl toolchain

- On this workstation, the musl cross compiler is installed under
  `/opt/x86_64-linux-musl-cross/bin`. Before compiling musl binaries, run:
  `export PATH=/opt/x86_64-linux-musl-cross/bin:$PATH`.
- Ensure this PATH is inherited by Cargo and its child build commands. Check
  the installed Rust target and compiler before reporting musl as unavailable;
  a missing binary artifact alone does not indicate a missing toolchain.
- If the host lacks that compiler, inspect the existing Ubuntu development
  container: it provides `/usr/bin/x86_64-linux-musl-gcc`. Run Cargo there as
  `giacomo` with the workspace as its working directory; the host and container
  share the checkout and build artifacts.

- Machine API access must use an explicit service/path scope, independently of
  human UI access. Preserve application authentication and never reinterpret a
  device tag as a human identity or inject shared administrative credentials.

## Architecture and refactoring rules

The rules below are the current architecture contract. Implementation history
is [archived](../plan/archive/README.md); remaining backend/runtime acceptance
is tracked in [the refactor plan](../plan/SKILLET-REFACTOR.md). Preserve each
unverified scope while following the active user-authorized work.

Keep the workspace README as a build/test/install entry point. Module operation
belongs in crate guides; rationale in design; tasks/history in plan/archive.
Maintain the [module index](crates/host-profiles/README.md) and shared secret
checklist links when documentation moves.

- Route effectful observations and mutations through the same explicit
  boundary. Recipe and orchestration code must not bypass an injected resource
  interface to inspect the live filesystem, account database, process
  environment, or runtime. Concrete adapters own those operations; load
  credentials and ambient configuration at the entry point and pass them in.
- Keep account lookup, subordinate-ID reads, and account changes injectable.
  Select one explicit mapping policy and report missing or invalid host
  identity data instead of silently substituting IDs.
- Define traits around cohesive capabilities needed by consumers. Add an
  operation to the capability that owns it, not an unrelated omnibus trait.
  Use ordinary data and functions for pure validation, rendering, and static
  recipe composition; do not introduce a trait for every recipe.
- Keep one authoritative host capability declaration. Application composition,
  UI exposure, credential requirements, and provisioning eligibility must agree
  with it. Reject unknown profiles for profile-dependent operations.
- Keep synthetic smoke/test fixtures outside production host identity and profile
  dispatch. Invoke them through an explicitly test-scoped command or target.
- Keep binary entry points thin. Host composition, guest runtime adapters,
  workstation provisioning, and test fixtures have distinct responsibilities.
  Extract modules first and crates where dependency or deployment boundaries
  justify them; production dispatch must not include synthetic test profiles.
- Keep workstation vault, provider-client, and host-provisioning dependencies
  behind workstation libraries. Guest apply and credential commands must not
  require a workstation vault, interactive unlock flow, or provisioning-only
  API client.
- Share delivery and lifecycle workflows across environments. Supply explicit
  policy and target inputs rather than duplicating algorithms or branching on
  particular deployment names. Keep secret values off command lines and out of
  manifests, recordings, and errors.
- Credential-capable transport keeps stdin and captured output in memory.
  Use the shared verified guest transport for production and VM delivery; pass
  executable names and arguments as separate values rather than assembling
  remote command strings in callers.
  Drain stdout/stderr concurrently with stdin, bound the complete operation
  including stream completion, and zeroize owned payload copies after transfer.
- Use a common ownership representation for named and numeric identities.
  Model application identity, host filesystem ownership, and namespace mapping
  separately. Existing numeric ownership must not require a named host account.
- Render machine configuration with the target format's escaping rules;
  disable HTML escaping for non-HTML templates. Test literal directives
  through both the renderer and the actual downstream consumer.
- Match bind-mount sources to the resource helper's convergence contract.
  A helper that creates directories cannot manage a socket or regular-file
  source; use an appropriate typed resource or mount its existing directory
  without changing application-managed metadata. Verify this on the real runtime.
- Give common configuration fields one authoritative representation. Reject
  conflicts between typed fields and extension directives; preserve ordering
  where repeated directives are semantically ordered. Global runtime policy
  belongs to the host baseline, not an arbitrary container resource.
- Diagnose container kernel-feature failures against the effective capability,
  seccomp, mount and LSM policy before declaring the host kernel unsupported.
  Match syscall allow rules to explicitly selected capabilities; test the
  smallest policy change and retain restrictions unrelated to the feature.
- Validate trust-store paths against the deployed OS. A rendered strict TLS
  directive does not prove the consumer can initialize its TLS engine.
- Restrict credential-file access to the identities that actually consume them.
  Test access under the worker identity, rather than inferring it from a
  successful privileged preparation command.
- Regenerate volatile credential files before their consumers start. Validate
  persisted environment policy during both apply and boot preparation; retained
  queues or application data must not silently cross deployment policies.
- Authentication-only startup modes may skip later preference flags. Converge
  persisted preferences through supported consumer commands after readiness,
  without reusing enrollment credentials or relying solely on initial startup.
- Discovery acceptance must cover concurrent boot startup as well as steady
  state. Derive startup ordering from existing caller declarations and keep
  ordering separate from dependencies that activate optional services; an
  active observer alone does not prove it discovered the intended workloads.
- State what every convergence result means. Distinguish definition changes,
  activation, recovery, and no-op outcomes. Persist applied state only after the
  consuming operation succeeds and retry pending activation after interruption.
- Define whether omission means leaving a resource unmanaged or ensuring its
  absence. Deactivation must be explicit and must preserve application data
  unless its deletion is authorized.
- Diagnostic recording must survive apply failures and describe operation
  outcomes without exposing payloads. Do not treat an attempted operation as
  proof of a change, success, or idempotence.
- Fakes and command stubs must honor production contracts for state, metadata,
  identities, and error/exit semantics. Unsupported behavior must fail explicitly
  rather than silently succeeding. Use shared contract checks for important
  adapters and fakes; a mocked runtime does not prove real runtime acceptance.
- Acceptance declarations must follow actual consumer boundaries. Check each
  dependency's mounts and runtime on its own container rather than attributing
  dependency storage to the application that connects to it.
  Inspect protected metadata with the required privilege instead of weakening
  application directory permissions to accommodate a probe.
- Select build artifacts from Cargo's reported outputs and honor its target,
  profile, and configured target directory. Do not discover the new build by
  scanning potentially stale binaries at conventional paths.
- Compilation and artifact lookup belong to one operation. Consumers use
  that operation's reported executables and reject incomplete or ambiguous
  results; do not rebuild in one path and rediscover binaries in another.
- Reading retained state must not implicitly migrate it. Import legacy formats
  explicitly, preserve original evidence, and use atomic creation that cannot
  overwrite a concurrently created authoritative manifest.
- Serialize lifecycle mutations per run. A successful runtime query must
  establish absence; transport failure is not absence. Revalidate ownership
  around each bounded remote operation and after long external calls; do not
  continue with later operations when an ownership check fails. Address
  destructive runtime actions by the recorded immutable identity, not only a
  reusable name.
- Every VM guest-operation entry point uses the same per-run lock and validates
  recorded UUID/disk ownership before and after each remote operation. Guest
  assertion scripts may inspect application state, but lifecycle orchestration,
  SSH, reboot, retries, and readiness remain with the Rust owner.
- Persist external cleanup intent before provider mutations. Bind each
  ownership journal to the complete typed host, environment, and instance
  identity; reject mismatches on retry and preserve journals when cleanup is
  incomplete.
- Verify deployed artifact bytes and required metadata before recording delivery
  success. Keep original capture evidence distinct from subsequent deployments;
  a partially successful transfer must remain safely retryable.
- Readiness verifies authoritative boot and application evidence, not only a
  marker or successful connection. Supply profile expectations explicitly, keep
  probes bounded and retain private failure diagnostics without replacing the
  original error. Refuse further guest contact after ownership is lost.
- Compatibility entry points obtain identity from validated recorded fields;
  do not reconstruct independent identity parsers from composite resource names.
- Remove recovery metadata only after owned artifact deletion succeeds, too.
  A recursive directory deletion must not erase its own retry journal before
  discovering that a later child cannot be removed.
- Keep subprocess adapters focused: construct executable arguments and
  environments directly, observe results, and bound waits with diagnostics.
  Preserve supported workstation backends and static guest builds without
  installing tools as part of a refactor.
- Validate isolation policies before importing sensitive application state.
  Prove management connectivity across activation and reboot, respect kernel
  hook ordering, and prepare recovery while the guest is still empty. Cancel
  any automatic policy rollback before restoring production state; a recovery
  mechanism must not silently reconnect a restored test copy to live services.
- CI must cover executable helpers regardless of filename extension and must
  run relevant checks when their shared inputs change. Keep routine CI free of
  private credentials and external API access; record live acceptance separately.

## Testing Philosophy

Confined services using image-owned Skillet entry points must account for
launcher selection before command dispatch. Order them after the policy that
defines and applies the shared promotion labels, and verify startup with both
an absent selector and a selected promoted executable under enforcing SELinux.

Skillet uses a multi-layered testing approach to ensure reliability and idempotency:

1.  **Trait-based Abstraction**: Core resources (`FileResource`, `SystemResource`) are defined as traits. This allows for easy mocking using `MockFiles` and `MockSystem` in unit tests.
2.  **Diagnostic Recorder**: `apply --record PATH` can capture attempted resource operations for investigation. Recording equality is not an acceptance check.
3.  **Real Runtime Smoke**: `test smoke` exercises the namespaced synthetic fixture; `--with-applications` additionally checks the actual services selected from the canonical host profile. The Rust lifecycle owner guards SSH, upload, reboot, retry, and readiness. Application mode compares managed configuration and metadata, runtime identity, declared network/listeners, and a data marker across repeat apply and reboot.

## Project Structure

The project is organized as a Cargo workspace:

```text
skillet/
├── Cargo.toml          # Workspace configuration
├── AGENTS.md           # Project mandates
└── crates/
    ├── core/           # Effect interfaces and idempotent primitives
    ├── host-profiles/  # Canonical host capabilities and composition
    ├── vm/             # Manifest, backend, transport and lifecycle
    ├── workstation/    # Vault, provider, delivery and enrollment
    ├── podman/         # Typed Podman configuration/runtime model
    ├── btrbk/          # Caller-selected Btrfs snapshot configuration
    ├── caddy/          # Private UI routes and reverse proxy configuration
    ├── pihole/         # Pi-hole service configuration
    ├── syncthing/      # Syncthing service configuration
    ├── unifi/          # UniFi service configuration
    ├── hardening/      # Shared baseline configuration
    ├── test-fixture/   # Synthetic smoke-only host binary
    ├── cli-common/     # Shared guest apply/credential handling
    ├── cli/            # Workstation and guest CLI entry point
    └── hosts/
        ├── clamps/     # skillet-clamps host entry point
        ├── donbot/     # skillet-donbot host entry point
        └── joey/       # skillet-joey host entry point
```

## Module Design
- **Service Modules**: Service crates compose shared primitives and own their application configuration. Supporting libraries own cohesive runtime, host-profile, or workstation responsibilities.
- **Binary per Host**: Host binaries select a shared canonical profile. Keep their behavior consistent with the generic entry point; do not duplicate recipe composition between binaries.
- **Core Primitives**: Found in `skillet_core`, providing the building blocks for all modules.

## Build identity


- Release metadata has one authoritative workspace version. Image dependencies
  lock an exact version and commit, verifying the annotated tag, publication and
  built artifact identity. Never reuse a published version or weaken commit pins
  to moving refs; release checks must run independently of changed-path filters.
  Delegate release mutations to the installed upstream tool, verify compatibility
  before mutation and test both preview and execution in disposable repositories.
  Keep local preparation separate from remote publication.

- Keep release and source identity shared across generic and host binaries.
  Version metadata must refresh after Git or tracked-source changes without
  requiring a clean build; report unavailable provenance explicitly.

- Remote application deploys its matching artifacts before consumer activation
  unless reuse is explicit. Share artifact selection and verified replacement
  across physical and disposable targets while retaining target-specific trust
  guards; stop application after incomplete deployment.

- Identity-protected UI aliases, backend network selection and runtime acceptance
  must derive from the same caller declaration. Do not leave a shared backend
  attachment that bypasses the proxy's authentication decision.
- Match the proxy's backend hostname to the container's actual registered
  name. Preserve the native consumer's Host and Origin requirements and
  verify the page and API through the deployed proxy.
- Ingress naming, DNS destinations and proxy access must share the caller's
  explicit exposure declaration. Never infer public routing from private
  addresses or UI prefixes. Retained payload migration must preserve its private
  protections until an explicit public payload is delivered.
- When validating Caddy payloads against host declarations, reconstruct
  optional sites in the workstation's emission order. Exercise the guest
  parser with the actual combination of profile and credential-selected sites.
- Advance the broker activation revision when its authorization protocol
  changes, so an already-running broker reloads before Caddy uses the new scope.

- Omitted SSH overrides must preserve native alias configuration rather than
  invent user/port/key/trust defaults. Keep explicit VM connection fields and
  profile identity separate; distinguish transport/authentication failure from
  a successfully observed guest identity mismatch.

- Application bootstrap must publish complete consumer-generated configuration
  only while absent. Preserve later application edits and identity keys; keep
  durable, bound staging for interrupted publication. Order bootstrap before
  normal startup and use the same declared namespace/ownership policy as the
  long-running consumer.

- Reusing enrollment or credentials must not skip convergence of declared
  workloads. Keep credential enrollment state separate from application
  activation so updated units and network declarations apply on retries.

- No-auth acceptance must exercise the browser's session/bootstrap endpoint as
  well as anonymous backend APIs. Confine compatibility responses behind the
  same identity/origin checks, keep them nonsecret and noncacheable, and reject
  configurations that enable them without their required authorization boundary.

- Monitoring and recovery paths must have explicit prerequisites independent of
  the services they observe. For apparent TLS failures, check the resolved target
  and actual verified connection before changing certificate or protocol policy;
  prove end-to-end delivery rather than relying only on an active process.

- Collection-based vault configuration must use the same compiler for auditing
  and delivery, with environment-scoped enumeration and cross-entry conflict
  checks. Derive generated values from canonical configuration and keep private
  inputs outside images, source templates and diagnostics.

- Verify atomic replacement metadata with the real filesystem adapter, not only
  mocks. Omitted ownership/permission fields on existing regular files must be
  preserved through content changes as well as no-op writes.
- Ownership migrations preflight every retained definition and applied receipt
  before retirement. Relocate verified regular files without replacement, retain
  recovery copies and recheck after relocation; never delete concurrently edited
  content. Test enablement/precedence changes and explicit rollback reconciliation
  through the real consumer, as well as interrupted retries.

- Shared response caches require consumer-tested request and response eligibility.
  Keep protected content uncached until authorization/revocation on hits is proven;
  reject credential-bearing requests and cookie/private/no-store responses, bound
  total storage independently of entry counts, and preserve certificate state.

- Keep application ingress attachments separate from database networks. Changing
  access policy must preserve proxy-to-upstream DNS and connectivity without
  attaching the database to a shared ingress network. Application activation must
  create its own declared database network independently of proxy policy; verify
  fresh composition as well as the real route.
  Derive runtime attachment and acceptance expectations from the same
  service network selection, including private services without a UI declaration.
- Public applications requiring a native ownership claim must retain a private
  initial setup path. Derive public readiness from host-owned application state, never a
  workstation-supplied credential flag, and deny routing until setup is complete.

- Multiple instances of an application must bind service/container identity,
  storage, listeners, bootstrap credentials and runtime checks to the same caller
  declaration. Preserve retained default-instance payloads and keep each initializer
  scoped to its selected instance. Adding an instance must not implicitly broaden
  another service's file access or snapshot scope.

- Readiness validates installed prerequisites against declared requirements. Keep
  availability checks separate from package freshness and upgrade policy, so an
  upstream release cannot invalidate an otherwise satisfied installation.

- Unattended executable updates use the same staging, exclusion and promotion
  owner as workstation apply. Persist recovery ownership before staging mutations.
  VM acceptance must identify the exercised candidate binaries; retained image
  binaries alone cannot verify a new source change.
- A temporary executable scope for a systemd parent must also cover declared
  one-shot dependencies that systemd may start again through `Requires=`.
  Derive the dependency set from the canonical caller declaration, retain the
  same update coordinator guard, and remove token-bound overrides on failure
  and recovery. Test repeated dependency execution during recovery.
- Stale apply-lock recovery checks process executables and argument boundaries.
  Exempt only explicitly declared long-running read-only helpers by exact
  executable arguments. Exempt the current same-host apply process only after
  verifying its PID, boot ID, PID and network namespaces, and process start
  time through the guest. Unknown temporary runners remain active writers.

- Preflight systemd list directives after applying ordered empty-assignment
  resets. Validate and observe only effective credential declarations; a reset
  clears inherited declarations without deleting retained credential files.
