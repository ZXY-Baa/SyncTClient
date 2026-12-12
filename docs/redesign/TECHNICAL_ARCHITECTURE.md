# SyncTClient Next — Technical Architecture

**Status:** Proposed architecture for review, not an implementation commitment.  
**Direction:** Rust-first, cross-platform core, Windows-first delivery, minimal tray-first UX; balanced safety/performance/usability.

## 1. Architectural goals

- Share domain, protocol, replication, and durable-storage behavior across supported operating systems.
- Keep operating-system filesystem integration, shell UX, notifications, credential protection, and packaging behind platform adapters.
- Give every file operation an explicit lifecycle and recovery path.
- Isolate unsafe FFI and platform callback constraints.
- Keep UI responsive and disposable; the engine remains authoritative.
- Avoid forcing every platform into identical capabilities when their filesystem APIs differ.

## 2. Platform strategy

The product is cross-platform by architecture, Windows-first by delivery.

Planned platform sequence:
1. Windows: first complete product, including tray UX and on-demand file access through Windows Cloud Files.
2. Linux: add a native background integration and tray/dashboard experience; implement on-demand access using the best-supported filesystem mechanism rather than emulating Cloud Files.
3. macOS: add a native integration based on supported File Provider/platform capabilities and platform-specific packaging/security requirements.

Linux and macOS are intended targets, but exact minimum OS versions and feature parity are not yet committed. A platform capability must be demonstrated by a working adapter and integration tests before the UI advertises it.

## 3. Proposed runtime shape

Initial recommendation: one background engine process plus a lightweight platform UI process, communicating over a versioned local IPC protocol.

### Shared engine owns
- device identity and peer sessions;
- folder configuration and replication;
- transfer scheduling and block verification;
- durable operation journal and metadata;
- platform adapter coordination;
- cache policy and reconciliation;
- structured local diagnostics.

### Platform UI owns
- system tray/menu-bar indicator where available;
- compact dashboard, settings surfaces, and notifications;
- user command submission;
- rendering engine state/events.

The UI does not own file truth, peer trust decisions, transfer state, or cache eligibility.

### Why separate processes

UI restart/crash should not stop synchronization or invalidate filesystem operations. Engine dependencies remain independent of UI and shell frameworks. A single-process prototype is acceptable for early domain/protocol experiments, but production boundaries must be validated before filesystem integration.

The engine lifecycle is platform-specific: Windows per-user background process/service decision, Linux user service/session integration, and macOS login item/launch agent behavior must be evaluated separately. Do not assume a Windows service model maps to other systems.

## 4. Logical components and dependency direction

Suggested Rust workspace boundaries; names are provisional:

- domain: IDs, folder/file identity, versions, availability, pin intent, conflicts, invariants. No OS, UI, or network dependencies.
- protocol: Syncthing BEP types, framing, compression, validation, TLS/session adapters and transport abstractions.
- replication: peer indexes, version reconciliation, block planning, scheduling, verification, conflict policy.
- storage: transactional metadata, operation journal, staged content writes, startup reconciliation; SQLite is a leading candidate.
- platform-api: capability model and stable interfaces for filesystem virtualization, file hydration, pinning, notifications, credentials, and lifecycle.
- platform-windows: Cloud Files API adapter, Windows credential protection, named-pipe IPC adapter, tray integration and packaging.
- platform-linux: Linux filesystem/on-demand access adapter, credential-store integration, IPC and desktop-shell integration.
- platform-macos: File Provider/platform adapter, Keychain integration, IPC and menu-bar integration.
- engine: application services, lifecycle, command/event boundary, coordination.
- ipc: versioned local RPC/event protocol with authorization and bounded messages.
- platform UI shells: compact tray/menu-bar UI, dashboard, notifications and settings.
- test-support: deterministic clocks, fake peers, fault injection, filesystem simulators and fixtures.

Dependency direction:

platform UI → platform IPC → engine → domain, replication, storage, protocol, platform-api

Platform adapters implement platform-api; core crates must not depend on platform-specific crates. Platform types and handles do not cross into domain APIs. Conditional compilation belongs at adapter and packaging boundaries, not throughout core logic.

## 5. Capability model

Do not expose a universal boolean such as supports_on_demand. Platforms may support different subsets and semantics.

The engine queries a versioned capability set, for example:
- placeholder/virtual-file support;
- partial-range hydration support;
- pin/always-available semantics;
- safe dehydration/reclamation support;
- filesystem notifications and stable file identity;
- atomic replace and durability guarantees;
- secure credential storage;
- system tray/menu-bar and notification support.

Each capability includes implementation status and relevant constraints. UX adapts to the capability set: if a platform lacks safe dehydration, the app must not offer automatic cache reclamation there. If it lacks placeholder support, the app may still provide ordinary fully-local sync without pretending that on-demand files work.

## 6. Persistence model

SQLite is the leading candidate for transactional metadata and journal state, subject to workload and crash-consistency benchmarks on every supported OS. Large file content stays in the filesystem, not database blobs.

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
- schema migrations are versioned and tested on all supported platforms;
- transactions remain short and never wrap network I/O;
- durable state is committed before externally visible success;
- database records are reconciled against filesystem reality after crashes;
- do not assume SQLite and any platform filesystem can participate in one atomic transaction;
- data-directory permissions and backup/restore behavior are platform-specific and tested.

## 7. File content pipeline

1. Resolve stable file/version identity from trusted index state.
2. Plan missing blocks.
3. Fetch with bounded concurrency and strict message-size limits.
4. Verify each block against expected hash.
5. Write to a staging file on the target volume where possible.
6. Flush according to the platform durability policy.
7. Revalidate target identity, parent path, and operation ownership.
8. Atomically replace/commit where filesystem semantics permit.
9. Commit metadata and publish availability only after durable content commit.
10. Clean abandoned staging artifacts during recovery.

For partial hydration, maintain explicit ranges and never mark the whole file available until the complete-file invariant is satisfied. The platform adapter owns native placeholder/provider callbacks and maps them to engine operations.

## 8. Protocol and transport

- Syncthing interoperability is a compatibility contract, not an assumption.
- Keep BEP framing and message validation independent of transport and OS.
- Apply limits before allocation/decompression; bound decompression output.
- Enforce deadlines, cancellation, per-peer quotas, and global concurrency caps.
- Separate authenticated peer identity from transport connection identity.
- Do not advertise blocks or versions until verified and durably committed.
- Build golden fixtures from the existing client and supported Syncthing peers; compare wire behavior rather than copying implementation structure.

TCP/QUIC/relay support should follow explicit interoperability and operational requirements. Do not add a transport merely because a Rust crate exists.

## 9. Platform filesystem boundary

Platform adapters are the only layers allowed to expose native filesystem virtualization APIs, callbacks, raw handles, and platform-specific file identity primitives.

### Windows
- Isolate Cloud Files API callbacks and handle lifetimes.
- Keep callbacks short and bounded; hand off work through bounded engine queues.
- Explicitly model callback completion and cancellation.
- Revalidate paths/handles against rename, reparse-point, and TOCTOU races.
- Deny dehydration if identity/version changed, file is dirty/open/in-flight/pinned/conflicted, or remote safety cannot be proven.
- Test on supported Windows builds and real Cloud Files sync roots.

### Linux
- Select an on-demand/virtual-file strategy only after validating kernel, filesystem, desktop, and distribution support.
- Do not assume FUSE availability or identical semantics on every installation.
- Keep mount lifecycle, permissions, and crash/unmount recovery within the Linux adapter.

### macOS
- Evaluate File Provider capabilities and entitlement/distribution constraints before committing to feature parity.
- Keep provider callbacks, coordination, and security-scoped resource handling inside the macOS adapter.
- Test provider lifecycle, app restart, sleep/wake, and OS-version compatibility.

Core domain APIs express intent (Hydrate, Pin, Reclaim), not Cloud Files flags, FUSE details, or File Provider callback structures.

## 10. IPC and security boundary

- Local IPC uses a versioned schema and bounded frame sizes.
- Authenticate/authorize local clients using the platform user/session security model; named pipes, Unix domain sockets, and macOS launch/IPC mechanisms have different trust boundaries.
- Commands are idempotent where possible and carry request IDs.
- Events include monotonic sequence numbers so UI reconnect can request a fresh snapshot.
- IPC carries metadata and progress, not file contents.
- Validate every command at the engine boundary; UI validation is convenience only.

## 11. Concurrency and scheduling

- Per-file operation coordinator serializes conflicting mutations.
- Global and per-peer bounded queues provide backpressure.
- Separate latency-sensitive hydration from background index/scan work, with fairness controls.
- Avoid holding database transactions or locks across network, disk, or FFI calls.
- Document lock order and ownership.
- Cancellation is cooperative and has a persisted terminal outcome.
- Shutdown stops admission, checkpoints, drains within a deadline, then leaves recoverable operations.

## 12. Observability

Structured events include operation ID, correlation ID, peer/folder IDs (redacted in exports), state transition, duration, retry count, result category, resource counters, and queue depth.

Logs are not a source of truth. Journal and durable filesystem state are authoritative. Export redacts secrets and minimizes paths. Log paths and OS-specific error codes in normalized form while retaining the original platform code for diagnostics.

## 13. Technology decision register

| Area | Leading candidate | Decision rule |
|---|---|---|
| Language | Rust stable | Pin toolchain; audit unsafe boundaries |
| Metadata | SQLite | Benchmark write patterns, WAL/recovery, migrations on each OS |
| UI | Minimal native tray/menu-bar shells | Keep UX consistent without forcing one toolkit |
| IPC | Platform local IPC adapters | Verify ACL/auth, reconnect, bounded framing |
| Windows filesystem | Cloud Files API adapter | Prove callback/lifecycle behavior on target Windows |
| Linux filesystem | To be evaluated | Validate distribution/kernel/filesystem support and safe recovery |
| macOS filesystem | File Provider/platform adapter | Validate entitlements, provider lifecycle, and distribution |
| Credentials | OS credential protection adapters | No plaintext key storage; test backup/restore and ACLs |
| Async runtime | One selected runtime in engine | Benchmark; avoid mixing runtimes |
| Serialization | Explicit versioned schema | Compatibility, bounded decoding, fuzzability |

No crate is selected solely by popularity. Check maintenance, license, unsafe surface, OS support, MSRV, and security history before adoption.

## 14. Build and test strategy

- Unit tests for domain invariants and state transitions, run on every target.
- Property/fuzz tests for protocol framing, lengths, decompression, paths, and version reconciliation.
- Golden interoperability tests against captured fixtures and real peers.
- Storage tests with process-kill points around every durable transition on each OS.
- Platform-specific VM/device integration tests for hydration, dehydration, reboot/restart, sleep/wake, and disk pressure.
- Multi-device soak tests with packet loss, peer restart, clock skew, concurrent edits, and partial failures.
- Capability contract tests ensure unsupported features are never advertised.
- Performance tests for idle CPU/wakeups, memory ceilings, hydration latency, large-file throughput, and scan cost on representative hardware/OS versions.

## 15. Decisions deliberately deferred

Exact crate names/dependency versions, UI framework, per-OS process packaging, database schema/file layout, transport feature matrix, minimum OS versions, exact Linux on-demand mechanism, macOS File Provider scope, and migration/identity-reuse design are deferred until workflows, prototypes, and compatibility fixtures are validated.
