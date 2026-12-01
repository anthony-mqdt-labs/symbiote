//! Admission control for writes: reject a put before it reaches the log, and say exactly why.

use crate::key::MAX_KEY_LEN;
use crate::recover::MAX_RECORD;
use std::fmt;

/// Why a put was refused. Each variant carries what the caller needs to fix the request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PutError {
    EmptyKey,
    /// Key is `len` bytes; the limit is `MAX_KEY_LEN`.
    KeyTooLong {
        len: usize,
    },
    /// Key contains `\n` at byte offset `at`.
    NewlineInKey {
        at: usize,
    },
    /// Key + value would be `len` bytes; recovery treats anything over `MAX_RECORD` as corruption.
    RecordTooLarge {
        len: usize,
    },
}

impl fmt::Display for PutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PutError::EmptyKey => write!(f, "key is empty"),
            PutError::KeyTooLong { len } => write!(f, "key is {len} bytes, max {MAX_KEY_LEN}"),
            PutError::NewlineInKey { at } => write!(f, "key has a newline at byte {at}"),
            PutError::RecordTooLarge { len } => {
                write!(f, "record is {len} bytes, max {MAX_RECORD}")
            }
        }
    }
}

impl std::error::Error for PutError {}

/// Check a put against every limit, in this order: empty key, key length, newline,
/// total record size. Return the first violation.
pub fn check_put(key: &str, value: &[u8]) -> Result<(), PutError> {
    if key.is_empty() {
        return Err(PutError::EmptyKey);
    }
    // TODO: the other three limits. Today an oversized value goes straight to the log,
    // and recovery will later call that record corruption.
    let _ = value;
    Ok(())
}
