# SyncTClient Next — Technical Architecture

**Status:** Proposed architecture for review, not an implementation commitment.  
**Constraints:** Rust-first, Windows-first, tray-first; balanced safety/performance/usability.

## 1. Architectural goals

- Keep protocol, replication, durable storage, Windows filesystem integration, and UI independently testable.
- Give every file operation an explicit lifecycle and recovery path.
- Isolate unsafe Windows FFI and callback constraints.
- Keep UI responsive and disposable; engine remains authoritative.
- Prefer a small number of clear process boundaries over premature microservices.

## 2. Proposed runtime shape

Initial recommendation: one background engine process plus a lightweight tray/UI process, communicating over a versioned local IPC protocol.

### Engine process owns
- device identity and peer sessions;
- folder configuration and replication;
- transfer scheduling and block verification;
- durable operation journal and metadata;
- Windows Cloud Files registration/callback coordination;
- cache policy and reconciliation;
- structured local diagnostics.

### Tray/UI process owns
- tray icon, compact dashboard, settings surfaces, notifications;
- user command submission;
- rendering engine state/events.

It does not own file truth, peer trust decisions, transfer state, or cache eligibility.

### Why two processes

UI restart/crash should not stop synchronization or invalidate Cloud Files operations. Engine dependencies stay independent of UI. A single-process prototype is acceptable for early domain/protocol experiments, but production boundaries must be validated before Cloud Files integration.

Open question: Windows service, per-user background process, or startup task. Prefer a per-user process for MVP unless cross-session/background requirements prove service semantics necessary; Cloud Files and user-profile access make session behavior important.

## 3. Logical components and dependency direction

Suggested workspace boundaries; names are provisional:

- domain: IDs, folder/file identity, versions, availability, pin intent, conflicts, invariants. No Windows or network dependencies.
- protocol: Syncthing BEP types, framing, compression, validation, TLS/session adapters and transport abstractions.
- replication: peer indexes, version reconciliation, block planning, scheduling, verification, conflict policy.
- storage: SQLite-backed metadata, operation journal, staged content writes, startup reconciliation.
- filesystem-windows: Cloud Files API adapter, placeholder lifecycle, hydration/dehydration callbacks, safe path/handle wrappers.
- engine: application services, lifecycle, command/event boundary, coordination.
- ipc: versioned local RPC/event protocol with authorization and bounded messages.
- tray-app: tray, dashboard, notifications and settings UI.
- test-support: deterministic clocks, fake peers, fault injection, filesystem simulators and fixtures.

Dependency direction:

tray-app → ipc → engine → domain, replication, storage, protocol, filesystem-windows

Core crates do not depend on UI. Domain remains dependency-light. Platform-specific types do not cross into domain APIs.

## 4. Persistence model

SQLite is the leading candidate for transactional metadata and journal state, subject to workload and crash-consistency benchmarks. Large file content stays in the filesystem, not database blobs.

Persistence responsibilities:
- configuration and schema version;
- devices and trust metadata references;
- folder roots and policies;
- remote/local version metadata;
- block availability/verification metadata;
- active operation records and checkpoints;
- pin/availability intent;
- conflict records and recovery markers.

Rules:
- schema migrations are versioned and tested;
- transactions remain short and never wrap network I/O;
- durable state is committed before externally visible success;
- database records are reconciled against filesystem reality after crashes;
- do not assume SQLite and NTFS can participate in one atomic transaction.

## 5. File content pipeline

1. Resolve stable file/version identity from trusted index state.
2. Plan missing blocks.
3. Fetch with bounded concurrency and strict message-size limits.
4. Verify each block against expected hash.
5. Write to a staging file on the target volume where possible.
6. Flush according to the durability policy.
7. Revalidate target identity, parent path, and operation ownership.
8. Atomically replace/commit where filesystem semantics permit.
9. Commit metadata and publish availability only after durable content commit.
10. Clean abandoned staging artifacts during recovery.

For partial hydration, maintain explicit ranges and never mark the whole file available until the complete-file invariant is satisfied. Cloud Files callbacks and placeholder metadata require a separate Windows-specific state machine.

## 6. Protocol and transport

- Syncthing interoperability is a compatibility contract, not an assumption.
- Keep BEP framing and message validation independent of transport.
- Apply limits before allocation/decompression; bound decompression output.
- Enforce deadlines, cancellation, per-peer quotas, and global concurrency caps.
- Separate authenticated peer identity from transport connection identity.
- Do not advertise blocks or versions until verified and durably committed.
- Build golden fixtures from the existing client and supported Syncthing peers; compare wire behavior rather than copying implementation structure.

TCP/QUIC/relay support should follow explicit interoperability and operational requirements. Do not add a transport merely because a Rust crate exists.

## 7. Windows filesystem boundary

filesystem-windows is the only layer allowed to expose Cloud Files FFI and raw platform handles.

Boundary requirements:
- callbacks are short, bounded, and non-blocking with respect to UI;
- callbacks hand off work to a bounded engine queue and return according to documented API constraints;
- cancellation and callback completion are explicit;
- handle/path validation protects against rename, reparse-point, and TOCTOU races;
- dehydration is denied when file identity/version changed, file is dirty/open/in-flight/pinned/conflicted, or remote safety cannot be proven;
- FFI calls have typed wrappers and explicit ownership/lifetime rules;
- integration tests run on supported Windows builds and real Cloud Files sync roots.

Core domain APIs express intent (Hydrate, Pin, Reclaim), not Cloud Files flags or callback structures.

## 8. IPC and security boundary

- Local IPC uses a versioned schema and bounded frame sizes.
- Authenticate/authorize local clients using Windows user/session security; do not trust a process solely because it can reach a named pipe.
- Commands are idempotent where possible and carry request IDs.
- Events include monotonic sequence numbers so UI reconnect can request a fresh snapshot.
- IPC carries metadata and progress, not file contents.
- Validate every command at the engine boundary; UI validation is convenience only.

## 9. Concurrency and scheduling

- Per-file operation coordinator serializes conflicting mutations.
- Global and per-peer bounded queues provide backpressure.
- Separate latency-sensitive hydration from background index/scan work, with fairness controls.
- Avoid holding database transactions or locks across network, disk, or FFI calls.
- Document lock order and ownership.
- Cancellation is cooperative and has a persisted terminal outcome.
- Shutdown stops admission, checkpoints, drains within a deadline, then leaves recoverable operations.

## 10. Observability

Structured events include operation ID, correlation ID, peer/folder IDs (redacted in exports), state transition, duration, retry count, result category, resource counters, and queue depth.

Logs are not a source of truth. Journal and durable filesystem state are authoritative. Export redacts secrets and minimizes paths.

## 11. Technology decision register

| Area | Leading candidate | Decision rule |
|---|---|---|
| Language | Rust stable | Pin toolchain; audit unsafe boundaries |
| Metadata | SQLite | Benchmark write patterns, WAL/recovery, migrations |
| UI | Minimal Windows tray + compact dashboard | Prototype after IPC and UX flows |
| IPC | Windows named pipes with versioned messages | Verify ACL/auth, reconnect, bounded framing |
| Windows integration | Cloud Files API via isolated Rust FFI wrapper | Prove callback/lifecycle behavior on target Windows |
| Async runtime | One selected runtime in engine | Benchmark; avoid mixing runtimes |
| Serialization | Explicit versioned schema | Compatibility, bounded decoding, fuzzability |

No crate is selected solely by popularity. Check maintenance, license, unsafe surface, Windows support, MSRV, and security history before adoption.

## 12. Build and test strategy

- Unit tests for domain invariants and state transitions.
- Property/fuzz tests for protocol framing, lengths, decompression, paths, and version reconciliation.
- Golden interoperability tests against captured fixtures and real peers.
- Storage tests with process-kill points around every durable transition.
- Windows VM integration tests for Cloud Files callbacks, hydration, dehydration, reboot, and disk pressure.
- Multi-device soak tests with packet loss, peer restart, clock skew, concurrent edits, and partial failures.
- Performance tests for idle CPU/wakeups, memory ceilings, hydration latency, large-file throughput, and scan cost.

## 13. Decisions deliberately deferred

Exact crate names/dependency versions, UI framework, service versus per-user packaging, database schema/file layout, transport feature matrix, and migration/identity-reuse design are deferred until workflows, Windows prototypes, and compatibility fixtures are validated.
