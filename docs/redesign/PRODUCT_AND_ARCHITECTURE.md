# SyncTClient Next — product and architecture discovery

## Status

Exploration baseline for a clean redesign. The product direction is a minimal tray-first client with balanced safety, performance, and usability. The architecture must support multiple operating systems, with Windows as the first delivery target. This document does not prescribe a final crate layout, UI framework, database schema, or wire protocol.

## Product intent

Build a lightweight Syncthing-compatible client focused on reliable file synchronization, selective folder participation, on-demand file access where supported, and transparent local storage/cache behavior.

The new implementation is designed from product requirements and explicit invariants. The existing C# application is a behavioral reference and a source of compatibility fixtures—not an architecture template.

## Cross-platform direction

- Shared Rust core for domain logic, Syncthing protocol, replication, durable metadata, and operation recovery.
- Native platform adapters for filesystem virtualization, hydration/dehydration, pinning, credentials, IPC, notifications, tray/menu-bar integration, and packaging.
- Windows is the first complete experience. Linux and macOS are planned targets, not excluded platforms.
- Feature availability is capability-driven. A platform must not advertise on-demand access, pinning, or safe cache reclamation until its adapter proves the required semantics.
- Platform-specific APIs and types must not leak into the shared domain or replication layers.

## Product principles

1. **User data wins.** Never discard the only verified copy. When safety cannot be established, keep local bytes and report why reclamation was skipped.
2. **Offline is a normal state.** The UI and engine must explain what remains available locally and what requires a peer.
3. **No hidden state transitions.** Pinning, hydration, dehydration, conflicts, ignored paths, and cache reclamation must be observable and explainable.
4. **Recoverable operations.** Interrupted downloads, writes, database updates, and shutdowns must converge safely after restart.
5. **Protocol honesty.** Advertise only content and versions that have actually been verified and durably committed.
6. **Platform integration is isolated.** Native filesystem and shell integration must not leak platform handles or unsafe details into the synchronization domain.
7. **Test the dangerous boundaries.** Deterministic tests are necessary, while real platform integration and multi-device fault tests are mandatory before release.

## Initial functional scope to validate

- Pair and manage Syncthing-compatible devices while preserving identity and interoperability expectations.
- Add, pause, resume, and remove synchronized folders.
- Select folders and files for participation (selective sync).
- Browse placeholders/virtual files and hydrate content on demand where supported.
- Keep selected content available offline where supported.
- Reclaim cache space without losing the only valid copy or racing local writes.
- Detect and surface concurrent edits and conflicts.
- Recover interrupted transfers and reconcile state after restart.
- Provide understandable progress, peer availability, errors, and diagnostics.
- Integrate with native filesystem and desktop capabilities on each supported OS.

These are discovery targets, not a claim that the first milestone implements all of them. Confirm exact user-visible workflows and platform capabilities before freezing scope.

## Non-goals for the first milestone

- Replacing or modifying the existing C# release.
- Automatically migrating or rewriting existing device certificates, IDs, databases, or sync-root contents.
- Delivering Linux and macOS at the same time as the first Windows preview.
- Reimplementing unrelated Syncthing server functionality.
- Shipping a UI before core state transitions and recovery semantics are clear.

## Architecture qualities and invariants

### Data integrity

- Every downloaded block is verified against trusted index metadata before it can be committed as valid content.
- File replacement is staged and committed atomically where the filesystem permits; incomplete data is never announced as complete.
- A cache-eviction decision is based on a stable content/version identity and sufficient verified remote availability—not merely a path or stale index.
- Local writes, hydration, dehydration, and index publication have explicit ordering and cancellation semantics.
- Database state is rebuildable/reconcilable against durable filesystem state.
- Shutdown and crash recovery are designed as normal execution paths.

### Concurrency

- Per-file operations have explicit ownership/serialization rules.
- Network work has bounded queues, bounded concurrency, deadlines, and cancellation.
- Lock ordering is documented; UI work never blocks protocol or filesystem callback threads.
- Backpressure is end-to-end rather than implemented as isolated task limits.

### Security

- Device private keys are protected using each OS's supported credential facilities and restrictive data-directory permissions; secrets are never written to logs.
- Network identity and trust transitions are explicit and auditable.
- Inputs from peers are size-limited and validated before allocation or persistence.
- Native unsafe code and FFI are confined behind safe platform interfaces.

### Observability

- Structured logs include operation and correlation identifiers but exclude secrets and file contents.
- The UI can explain why a file is online-only, locally available, pinned, conflicted, or not safe to evict.
- Diagnostics can be exported without exposing private keys or sensitive data.

## Candidate subsystem boundaries (not yet a committed crate layout)

- Domain model: device, folder, file identity, version, availability, conflict.
- Protocol adapter: Syncthing BEP messages, framing, compression, TLS and transport adapters.
- Replication engine: indexes, version reconciliation, block scheduling, verification, retries and conflict handling.
- Storage engine: durable metadata, operation journal, content staging and recovery.
- Platform capability API: stable interfaces for hydration, pinning, reclamation, filesystem events, credentials, and lifecycle.
- Platform adapters: Windows Cloud Files; Linux filesystem/on-demand integration; macOS File Provider/platform integration.
- Application services: lifecycle, settings, device/folder commands and events.
- Platform UI shells: tray/menu-bar views and user workflows, consuming application-service APIs only.

The dependency direction, process boundaries, and whether some of these become separate crates or processes remain open design questions. Platform-specific types must not cross into shared domain APIs.

## Design questions to resolve before implementation

1. Which existing workflows are essential on day one, and which can wait?
2. Must the new client reuse existing device certificates and database state, or is a separately paired identity acceptable during preview?
3. What are the exact semantics of selective sync, placeholders/virtual files, pinning, always-local, and cache limits on each platform?
4. What remote availability rule is required before local cache reclamation?
5. What is the source of truth after a crash: journal, filesystem scan, peer index, or a reconciled combination?
6. Which Syncthing protocol version/features must interoperate?
7. What minimum Windows, Linux, and macOS versions are required?
8. Which platform-native file virtualization capabilities can be supported safely?
9. How should upgrades, rollback, and eventual migration from the old client work?

## Proposed delivery gates

- **Gate 0 — Product and threat model:** workflows, invariants, failure matrix, compatibility requirements, and cross-platform capability matrix agreed.
- **Gate 1 — Domain and protocol fixtures:** protocol primitives pass differential tests against the existing client and compatible Syncthing peers; no filesystem mutation yet.
- **Gate 2 — Durable shared engine:** restartable index and transfer state, verified block pipeline, bounded concurrency, and fault-injection tests.
- **Gate 3 — Windows filesystem prototype:** isolated VM integration tests for hydration, local writes, dehydration, offline peers, process termination, reboot, and disk pressure.
- **Gate 4 — Usable Windows preview:** tray UI, diagnostics, upgrade/rollback story, and multi-device soak testing.
- **Gate 5 — Linux/macOS platform adapters:** capability-specific integration tests, packaging, lifecycle, and recovery behavior on supported OS versions.
- **Gate 6 — Migration/release:** explicit opt-in migration plan and proven rollback; old client remains usable until the new client is trusted.

## First implementation rule

Do not start by porting classes. First agree the product specification, state machine, threat model, platform capability matrix, and failure/recovery matrix. Then choose Rust crates, persistence technology, process boundaries, and native UI frameworks.
