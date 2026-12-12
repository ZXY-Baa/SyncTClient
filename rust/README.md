# SyncTClient Rust rewrite

This is an incremental, side-by-side rewrite, not a replacement of the
existing C# application. The current Windows client remains the reference
implementation until the Rust components have demonstrated protocol and
filesystem compatibility.

## Non-negotiable compatibility and safety requirements

- Preserve Syncthing BEP wire compatibility and device identity. Never silently
  regenerate or migrate an existing device certificate/ID.
- Preserve version-vector semantics, block boundaries, block hashes, empty-file
  behavior, and honest index announcements.
- Never evict local content without proving that the required number of peers
  hold the exact current version and content.
- Treat hydration/dehydration, local writes, and process interruption as
  data-integrity boundaries. A successful unit test is not proof of correct
  Windows Cloud Filter behavior.
- Keep Windows-specific unsafe code isolated in a small platform crate with
  explicit safety invariants and integration tests.
- Do not change the existing C# application, release pipeline, or main branch
  as part of this experiment.

## Workspace

- crates/synctclient-core: platform-independent deterministic logic. The
  first port covers Syncthing block-size selection and version-vector ordering.

## Planned migration sequence

1. Protocol primitives: DeviceId/base32/check digits, framing, LZ4,
   block-list/hash calculation, protobuf compatibility. Differential-test
   against the C# implementation and Syncthing.
2. BEP transport: TLS identity/certificate handling, Hello, TCP, QUIC,
   relay, discovery, bounded concurrency, reconnect behavior.
3. Index and persistence: SQLite schema compatibility, resumable indexes,
   version vectors, conflict/version retention semantics.
4. Transfer engine: block fetch, range validation, verification, retry and
   cancellation behavior.
5. Windows VFS: Cloud Filter API registration, callbacks, hydration,
   dehydration, pin states and cache accounting. This phase requires real
   Windows VM tests; do not ship based on mocks alone.
6. Shell and UI: Explorer integration, thumbnails, tray, settings and
   management UI. Keep this separate from the synchronization core.

## Development

From this directory:

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```

The Rust workspace is not yet a usable sync client. No files are transferred,
no Windows sync root is registered, and no existing user data or identity is
read or modified.
