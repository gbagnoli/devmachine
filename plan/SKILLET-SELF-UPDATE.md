# Skillet release self-update

## Scope and order

1. CI publishes immutable, matching x86_64 and ARM64 executable archives, release
   identity and GitHub build attestations after full release checks.
2. Implement opt-in polling and verification in Rust. Trust the exact repository,
   release workflow, tag and commit, not a checksum downloaded beside an archive.
   Permit stable patch updates within the configured minor channel only. Reject
   prereleases, downgrade, incompatible architecture and mismatched host pairs.
3. Activate from retained host credentials using canonical apply ordering with no
   vault access or secret delivery. Reuse shared deployment locking, temporary
   execution scopes and promotion ownership. Journal interrupted activation and
   refuse subsequent writes until explicit recovery. Preserve rollback evidence.
4. Verify success, atomically select the pair, and let signed image ancestry
   retire the promotion. Configuration and persistent data are not automatically
   rolled back by selecting an older executable.
5. Named disposable VM acceptance covers invalid provenance, corrupted archive,
   failed preflight, absent credentials/packages, activation failure, interrupted
   staging/activation/selection, concurrent workstation apply, reboot recovery,
   rollback, repeat polling and signed image takeover.

## Status

CI archive and provenance publication are implemented in source. Pinned Actionlint, local archive packaging validation and release metadata
tests passed. Actual GitHub issuance requires the
next release event and remains unverified. Host polling, activation and the VM
failure matrix are pending. No update timer is enabled.
