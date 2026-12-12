# SyncTClient Next — State, Operations, and Recovery

**Status:** Design proposal. Define safety semantics before implementation.

## 1. Separate intent from observed availability

A single boolean such as is_local is insufficient. Track at least two independent dimensions.

### User intent
- OnlineOnly: user permits local content reclamation when safe.
- KeepOffline: user requests durable local availability.
- Default: folder policy decides.

### Observed content state
- Absent: no verified local content.
- Placeholder: metadata/placeholder exists, content is not fully local.
- Hydrating: content retrieval or local materialization is in progress.
- Partial: verified ranges exist, but complete file is not committed.
- Available: complete content is verified and durably committed.
- Dirty: local changes exist and are not yet safely replicated.
- Conflict: concurrent versions require preservation and resolution.
- Unavailable: required remote content cannot currently be reached.

These are conceptual states; implementation may normalize them into orthogonal fields. Do not conflate requested offline with currently available offline.

## 2. File operation lifecycle

Every mutating operation has:
- stable operation ID;
- target folder/file identity and expected version;
- operation kind and requested intent;
- durable phase/checkpoint;
- cancellation request and terminal result;
- timestamps and diagnostic correlation.

Suggested common phases:
1. Planned
2. Admitted
3. Running
4. Staged
5. Verified
6. CommitPending
7. Committed
8. FailedRecoverable
9. Cancelled
10. AbandonedNeedsReconcile

Persist before crossing a boundary where losing the operation makes recovery ambiguous. Compact terminal records only after their effects are reflected in durable metadata.

## 3. Hydration state machine

Placeholder → Hydrating → Staged → Verified → CommitPending → Available

Failure paths:
- Network loss: retain placeholder and checkpoint; retry when a peer is available.
- Invalid block/hash: discard corrupt staged data, mark peer/source failure, retry another source.
- Disk full: retain recoverable metadata, report insufficient space, never publish complete.
- Cancellation: stop admitting blocks, safely close staging resources, preserve resumable checkpoint if valid.
- Process crash: reconcile staging file, journal, and Cloud Files state before continuing.

Invariant: a file is reported fully available only after all required bytes are verified and durable commit is complete.

## 4. Local write and replication

A local write must not race hydration or dehydration invisibly.

Proposed sequence:
1. Detect/serialize mutation for the file identity.
2. Mark local content dirty and invalidate stale remote assumptions.
3. Preserve the user's committed local bytes.
4. Compute/verify content blocks and version metadata.
5. Persist local index state.
6. Advertise only after local content and metadata are durably committed.

If a write occurs during hydration, hydration detects identity/version change before commit and aborts/replans rather than overwriting newer local content.

## 5. Cache reclamation state machine

A candidate is eligible only if all checks pass at decision time and immediately before dehydration:
- intent is OnlineOnly or folder policy permits reclaim;
- file is not dirty, conflicted, open/in-use, pinned, or part of an active operation;
- content/version identity matches the candidate snapshot;
- required remote availability is verified under configured policy;
- Windows filesystem reports target eligible for dehydration;
- no local mutation or replacement occurred since candidate selection.

Suggested sequence:
Candidate → Revalidated → DehydrationRequested → Dehydrated → MetadataCommitted

Any uncertainty transitions to Skipped(reason), not deletion.

MVP default is conservative. Remote index presence alone is not enough evidence of a valid recoverable copy. Define and test the exact redundancy/availability threshold before enabling automatic reclamation.

## 6. Conflict handling

- Preserve each conflicting version according to Syncthing-compatible behavior.
- Never silently choose a winner based only on timestamp or arrival order.
- Surface conflict identity, version, and recovery location.
- User resolution is explicit, with a recoverable backup/undo window where feasible.
- Do not reclaim conflicted content.

## 7. Startup reconciliation

On every engine start:
1. Acquire per-user engine lock and verify data-directory ownership.
2. Load schema and journal; apply only safe, versioned migrations.
3. Enumerate non-terminal operations.
4. Inspect staging artifacts and final paths using stable file identity where available.
5. Query Cloud Files state for registered sync roots/placeholders.
6. Compare journal, filesystem, and metadata; classify discrepancies.
7. Complete only transitions whose invariants can be proven.
8. Roll back or quarantine ambiguous staging artifacts without deleting user data.
9. Rebuild derived indexes and schedule bounded background verification.
10. Publish a fresh authoritative snapshot to the tray process.

The journal is not the sole source of truth. Recovery reconciles journal intent with durable filesystem state and platform state.

## 8. Crash/failure matrix

| Failure point | Required behavior |
|---|---|
| Before operation admission | No side effect; command may be retried |
| After admission, before staging | Resume or safely cancel from journal |
| During network transfer | Retain only verified resumable ranges; reject corrupt blocks |
| After staging, before verification | Re-verify before reuse |
| After verification, before commit | Revalidate target identity, then commit or discard staging |
| After file commit, before metadata commit | Detect committed file on restart and reconcile metadata |
| After metadata commit, before UI event | UI reconnect obtains authoritative snapshot |
| During dehydration callback | Preserve data unless platform confirms safe completion |
| After dehydration, before metadata update | Reconcile Cloud Files state and remote safety before publishing result |
| During shutdown | Stop new work; checkpoint; leave unfinished work recoverable |

## 9. Idempotency and ordering

- Replaying a command with the same request ID must not duplicate destructive effects.
- Later intent supersedes earlier queued intent only after earlier operation reaches a safe cancellation point.
- Folder removal is multi-step: stop admission, resolve active operations, explain local data disposition, unregister platform integration, then remove configuration.
- Device removal revokes trust and closes sessions; it does not implicitly delete synced files.
- Pause is not delete; offline is not missing; placeholder is not a complete local file.

## 10. Safety properties to test

1. No incomplete or unverified file is reported as available.
2. No dirty, pinned, conflicted, open, or in-flight file is reclaimed.
3. No local write is overwritten by stale hydration.
4. A crash at any durable transition converges without loss of the only verified copy.
5. Peer input cannot force unbounded allocation, decompression, task creation, or disk use.
6. Duplicate commands and events are safe.
7. UI disconnect/restart does not alter engine truth.
8. Ambiguous recovery preserves data and reports a reason.

## 11. Unresolved policy choices

- Remote redundancy threshold for cache reclamation: one peer, multiple peers, or configurable quorum.
- Retention period for conflict backups and operation history.
- How partial hydration maps to Cloud Files capabilities on supported Windows builds.
- Which file identity primitive is reliable across rename/replace scenarios.
- Whether recovery may automatically finish a verified commit or require user confirmation in ambiguous cases.

Do not implement automatic cache reclamation until these choices have explicit, testable answers.
