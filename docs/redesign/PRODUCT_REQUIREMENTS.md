# SyncTClient Next — Product Requirements

**Status:** Draft for review  
**Direction:** Minimal Windows tray client; balanced safety, performance, and usability  
**Implementation:** Greenfield Rust design. The existing C# client is a behavioral and interoperability reference, not an architecture template.

## 1. Product statement

SyncTClient Next is a lightweight Windows companion for Syncthing-compatible file synchronization. It stays out of the way during normal operation while making file availability and synchronization states understandable. Its defining experience is a small tray-first control surface backed by a reliable, restartable synchronization engine.

It is a Windows client that manages local participation in synchronized folders and provides dependable on-demand access to remote content, not a replacement Syncthing server.

## 2. Target users and jobs

- Everyday user: wants folders to stay synchronized without managing a large application window.
- Selective-sync user: chooses which folders/files participate and understands what is currently local.
- Storage-constrained user: reclaims disk space while retaining safe access to remote content.
- Troubleshooter: identifies which peer or operation blocks progress and exports useful diagnostics.

Primary jobs:
1. See whether the client is healthy, syncing, paused, or needs attention.
2. Open a file that is not hydrated and retrieve it safely.
3. Keep chosen content available offline.
4. Pause/resume a folder or device without corrupting in-flight work.
5. Understand conflicts, unavailable peers, and skipped cache reclamation.
6. Recover predictably after app termination, Windows restart, or network loss.

## 3. Product principles

1. Protect user data first. If reclamation safety cannot be proven, retain local data.
2. Balance resource use. Avoid unbounded tasks, polling, memory growth, and needless wakeups; never trade integrity for speed.
3. Quiet by default, clear when needed. Normal sync is unobtrusive; actionable problems are visible.
4. Offline-aware. Local availability and remote dependency are explicit.
5. No surprise deletion. Removing a folder/device or changing cache policy explains what happens to local bytes.
6. Recoverable by design. Interrupted operations are journaled or safely rediscovered.
7. Compatibility is tested, not assumed. Protocol and identity behavior are verified against supported Syncthing peers.

## 4. MVP scope

### P0 — first usable preview

- Tray icon states: healthy/idle, syncing, paused, attention required, disconnected.
- Compact tray menu: open dashboard, pause/resume all, diagnostics, exit.
- Small dashboard: global status, folders, active transfers, actionable errors.
- Add/configure a folder with local path and remote folder identity.
- Device list with connection state and explicit trust/approval.
- Folder pause/resume and per-folder status.
- Basic selective folder participation.
- On-demand hydration through Windows Cloud Files placeholders, gated by a supported Windows integration prototype.
- Explicit Keep offline / Online only intent for supported files or folders.
- Conservative cache policy; never evict the only verified copy.
- Durable transfer progress and restart reconciliation.
- Conflict detection and non-destructive conflict presentation.
- Structured, privacy-conscious logs and diagnostic export.
- Bounded concurrency, network deadlines, cancellation, and backpressure.

### P1 — after MVP stability

- Per-folder bandwidth and concurrency limits.
- Per-device and per-folder advanced settings.
- Better conflict-resolution workflow.
- Search/filter across folders and transfer history.
- Notifications with quiet hours and severity controls.
- Optional Explorer context-menu actions, if they preserve tray-first simplicity.
- Health checks and guided recovery for common configuration problems.

### Explicitly out of MVP

- Full multi-page management suite or always-open window.
- Linux/macOS support.
- A new server implementation or unrelated Syncthing features.
- Automatic migration of old databases, certificates, device IDs, or sync roots.
- Silent deletion or automatic conflict resolution.
- Cloud-only operation with no local durable state.
- Explorer shell extensions as a prerequisite for core functionality.

## 5. Core workflows and acceptance criteria

### W1 — First launch and pairing
1. App creates or loads a protected local identity.
2. User sees identity/fingerprint and pairing instructions.
3. Remote device is not trusted until explicitly approved.
4. Pairing result and trust state are visible.

Acceptance: unapproved peers cannot exchange folder content; restart preserves identity; secrets never appear in logs.

### W2 — Add and sync a folder
1. User selects a local folder and remote folder identity.
2. App validates path, permissions, and folder ownership.
3. User chooses initial participation policy.
4. Sync begins with visible progress and conflict/ignore warnings.

Acceptance: existing local content is not overwritten without a verified conflict-safe plan; pause/restart does not lose committed data.

### W3 — On-demand file access
1. User browses a placeholder in Explorer.
2. Windows requests hydration.
3. Engine resolves the requested file version, fetches verified blocks, stages bytes, and commits the file.
4. Placeholder becomes locally available only after durable commit.

Acceptance: interrupted hydration never exposes partial bytes as complete; offline/unavailable peer produces a clear error while preserving placeholder and local data.

### W4 — Keep offline
1. User marks a file/folder as Keep offline.
2. Engine hydrates required content and records durable pin intent.
3. Cache reclamation excludes pinned content.

Acceptance: pin intent survives restart; UI distinguishes pin requested, downloading, and available offline.

### W5 — Reclaim disk space
1. User sets a cache target or requests cleanup.
2. Engine selects candidates using stable file/version identity, pin state, active-operation state, and verified remote availability.
3. Each candidate is revalidated immediately before dehydration.
4. Successful reclamation is recorded and surfaced.

Acceptance: no pinned, dirty, open/in-flight, conflicted, or sole-copy content is reclaimed; uncertain candidates are skipped with a reason.

### W6 — Pause, resume, and shutdown

Acceptance: pause prevents new work and safely checkpoints/cancels current work; resume is idempotent; graceful shutdown has a deadline; forced termination is recoverable on next launch.

### W7 — Conflict

Acceptance: concurrent versions are not silently discarded; recoverable versions remain available until explicit user action or a documented Syncthing-compatible conflict policy applies.

## 6. Tray-first interaction model

- Tray icon is the persistent entry point; no mandatory always-open main window.
- Single click opens a compact status dashboard.
- Menu items are short and action-oriented.
- Notifications are reserved for actionable events, not every file.
- Dashboard hierarchy: overall health → folders → active transfers → attention items.
- Advanced configuration is secondary and progressively disclosed.
- Every status uses plain language and explains why an action is blocked.

The UI never owns synchronization state. It sends commands to application services and renders authoritative engine state/events.

## 7. Non-functional requirements

### Integrity and reliability
- Verify every received block before it can be committed.
- Stage writes and publish completion only after durable commit.
- Use crash-safe metadata transitions and startup reconciliation.
- Never evict the only verified copy.
- Do not claim sync completion based only on queued or in-memory work.

### Performance and resource use
- Bounded worker pools and queues with end-to-end backpressure.
- Idle state avoids busy polling and unnecessary disk scans.
- Stream large files; do not require whole-file buffering.
- Apply per-peer and global limits to prevent resource monopolization.
- Measure CPU, memory, disk I/O, wakeups, hydration latency, and scan cost before tuning.

### Security and privacy
- Explicit peer trust and identity lifecycle.
- Protect private keys with Windows-supported facilities and restrictive ACLs.
- Validate lengths, paths, and protocol input before allocation or filesystem access.
- Redact secrets and file contents from logs/diagnostics.
- Diagnostic export is opt-in and previews included categories.

### Usability
- Core status and pause/resume are reachable from the tray.
- Every destructive or data-affecting action explains its effect.
- Errors identify the affected folder/file/peer and the next safe action.
- Dashboard supports keyboard access, system theme, and high contrast.

## 8. Diagnostics and telemetry

No mandatory cloud telemetry. Local diagnostics include app/build and OS version; redacted peer/folder identifiers; operation IDs and phase transitions; retry counts and durations; categorized failures/recovery decisions; conservative resource metrics.

Never include private keys, raw file contents, credentials, or unredacted sensitive paths by default.

## 9. Release gates

1. Product workflows and data-safety invariants reviewed.
2. Protocol interoperability fixtures pass against supported Syncthing versions.
3. Durable engine survives deterministic crash/fault injection.
4. Windows Cloud Files prototype passes VM integration and reboot tests.
5. Multi-device soak test passes network loss, disk pressure, and concurrent edits.
6. Preview installer, upgrade/rollback plan, diagnostics, and user documentation are ready.

## 10. Open decisions

- Minimum supported Windows version/build.
- Exact semantics and UI for per-file selective sync versus folder-level participation.
- Whether preview uses a separate device identity and data directory.
- Default cache target and remote redundancy threshold for reclamation.
- Whether compact dashboard uses WinUI 3, WPF, or another Windows-native shell.
- Notification defaults and advanced-settings scope.

Resolve these before decisions affect persistent formats, identity, or user data.
