//! Platform-independent logic shared by the Rust SyncTClient rewrite.
//!
//! This crate deliberately contains no Windows APIs, networking, persistence,
//! or UI code. Those boundaries will be introduced in separate crates.

use std::collections::BTreeMap;

/// Syncthing's minimum block size (128 KiB).
pub const MINIMUM_BLOCK_SIZE: u32 = 128 * 1024;
/// Syncthing's maximum block size (16 MiB).
pub const MAXIMUM_BLOCK_SIZE: u32 = 16 * 1024 * 1024;
const DESIRED_BLOCKS: u64 = 2_000;

/// Selects the exact Syncthing block size for a file.
///
/// The comparison is strictly less-than: at exactly 2000 * block_size,
/// the next block size is selected. The result is capped at 16 MiB.
#[must_use]
pub fn block_size_for(file_size: u64) -> u32 {
    let mut size = MINIMUM_BLOCK_SIZE;
    while size < MAXIMUM_BLOCK_SIZE {
        if file_size < DESIRED_BLOCKS * u64::from(size) {
            return size;
        }
        size *= 2;
    }
    MAXIMUM_BLOCK_SIZE
}

/// One device counter in a Syncthing version vector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counter {
    pub device_id: u64,
    pub value: u64,
}

/// A version vector. Duplicate device IDs are tolerated and reduced to
/// their maximum counter, matching the existing C# implementation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VersionVector {
    pub counters: Vec<Counter>,
}

/// Relative ordering of two versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionOrder {
    Equal,
    Newer,
    Older,
    Concurrent,
}

impl VersionVector {
    fn normalized(&self) -> BTreeMap<u64, u64> {
        let mut result = BTreeMap::new();
        for counter in &self.counters {
            result
                .entry(counter.device_id)
                .and_modify(|known: &mut u64| *known = (*known).max(counter.value))
                .or_insert(counter.value);
        }
        result
    }

    fn contains(a: &BTreeMap<u64, u64>, b: &BTreeMap<u64, u64>) -> bool {
        b.iter()
            .all(|(device_id, value)| a.get(device_id).is_some_and(|known| known >= value))
    }

    /// Compares this vector (self) with other.
    #[must_use]
    pub fn compare(&self, other: &Self) -> VersionOrder {
        let left = self.normalized();
        let right = other.normalized();
        let left_contains_right = Self::contains(&left, &right);
        let right_contains_left = Self::contains(&right, &left);

        match (left_contains_right, right_contains_left) {
            (true, true) => VersionOrder::Equal,
            (true, false) => VersionOrder::Newer,
            (false, true) => VersionOrder::Older,
            (false, false) => VersionOrder::Concurrent,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: u64 = 0x1122_3344_5566_7788;
    const B: u64 = 0x99AA_BBCC_DDEE_FF00;

    fn vector(entries: &[(u64, u64)]) -> VersionVector {
        VersionVector {
            counters: entries
                .iter()
                .map(|(device_id, value)| Counter {
                    device_id: *device_id,
                    value: *value,
                })
                .collect(),
        }
    }

    #[test]
    fn block_size_boundaries_match_syncthing_rule() {
        assert_eq!(block_size_for(0), 128 * 1024);
        assert_eq!(block_size_for(1), 128 * 1024);
        assert_eq!(block_size_for(262_143_999), 128 * 1024);
        assert_eq!(block_size_for(262_144_000), 256 * 1024);
        assert_eq!(block_size_for(2000 * 256 * 1024 - 1), 256 * 1024);
        assert_eq!(block_size_for(2000 * 256 * 1024), 512 * 1024);
        assert_eq!(block_size_for(u64::MAX), MAXIMUM_BLOCK_SIZE);
    }

    #[test]
    fn version_vectors_compare_equal_newer_older_and_concurrent() {
        let same_a = vector(&[(A, 3), (B, 7)]);
        let same_b = vector(&[(A, 3), (B, 7)]);
        assert_eq!(same_a.compare(&same_b), VersionOrder::Equal);

        let newer = vector(&[(A, 4), (B, 7)]);
        let older = vector(&[(A, 3), (B, 7)]);
        assert_eq!(newer.compare(&older), VersionOrder::Newer);
        assert_eq!(older.compare(&newer), VersionOrder::Older);

        let concurrent_a = vector(&[(A, 4), (B, 7)]);
        let concurrent_b = vector(&[(A, 3), (B, 8)]);
        assert_eq!(concurrent_a.compare(&concurrent_b), VersionOrder::Concurrent);
    }

    #[test]
    fn missing_device_counter_is_zero_and_empty_vector_is_oldest() {
        let empty = VersionVector::default();
        let populated = vector(&[(A, 1)]);
        assert_eq!(empty.compare(&empty), VersionOrder::Equal);
        assert_eq!(populated.compare(&empty), VersionOrder::Newer);
        assert_eq!(empty.compare(&populated), VersionOrder::Older);
    }

    #[test]
    fn duplicate_device_entries_use_maximum_counter() {
        let duplicates = vector(&[(A, 2), (A, 5)]);
        let canonical = vector(&[(A, 5)]);
        assert_eq!(duplicates.compare(&canonical), VersionOrder::Equal);
    }
}
