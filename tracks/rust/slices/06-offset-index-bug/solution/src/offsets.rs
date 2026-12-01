//! Offset index: key → where its newest record starts in the log, so reads decode one
//! record on demand instead of holding every value in memory.

use crate::record::{DecodeError, Record};
use std::collections::HashMap;

/// Byte offset of the newest live record for each key.
pub type Offsets = HashMap<String, usize>;

/// Scan a clean log once. Invariant: every offset points at the *start* of that key's
/// newest record; tombstoned (empty-value) keys are absent.
pub fn build_offsets(log: &[u8]) -> Result<Offsets, DecodeError> {
    let mut offsets = Offsets::new();
    let mut pos = 0;
    while pos < log.len() {
        let (rec, used) = Record::decode(&log[pos..])?;
        if rec.value.is_empty() {
            offsets.remove(&rec.key);
        } else {
            offsets.insert(rec.key, pos);
        }
        pos += used;
    }
    Ok(offsets)
}

/// Read the value for `key` by decoding the record at its offset.
pub fn read_at(log: &[u8], offsets: &Offsets, key: &str) -> Option<Vec<u8>> {
    let &at = offsets.get(key)?;
    let (rec, _) = Record::decode(log.get(at..)?).ok()?;
    (rec.key == key).then_some(rec.value)
}
