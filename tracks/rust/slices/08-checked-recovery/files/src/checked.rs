//! Checksummed frames, `[crc32(record): u32 LE][record]`, and opening a log by
//! rebuilding the in-memory index from every frame that verifies.

use crate::index::Index;
use crate::record::{Record, HEADER_LEN};
use crate::recover::MAX_RECORD;

/// Bytes of checksum in front of each record.
pub const CRC_LEN: usize = 4;

/// CRC-32 (IEEE), bit at a time. Detects every 1- and 2-bit error in a frame.
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

/// Encode `rec` with its checksum in front.
pub fn frame(rec: &Record) -> Vec<u8> {
    let body = rec.encode();
    let mut out = crc32(&body).to_le_bytes().to_vec();
    out.extend(body);
    out
}

/// The store as it stands after a restart.
#[derive(Debug)]
pub struct Opened {
    /// Newest value per key, tombstones applied.
    pub index: Index,
    /// End of the last frame that verified; truncate the file here.
    pub valid_len: usize,
    /// True when damage sits before the end of the log, not just a torn last frame.
    pub corrupt: bool,
}

/// Replay every frame whose checksum matches into a fresh index. A damaged or short
/// *last* frame is a torn write: drop it. A damaged frame with bytes after it is
/// corruption: stop and flag it. A length over `MAX_RECORD` is corruption before
/// anything is sliced.
///
/// TODO: this version trusts every frame — it never compares the checksum and never
/// caps the declared length.
pub fn open(buf: &[u8]) -> Opened {
    let mut out = Opened {
        index: Index::new(),
        valid_len: 0,
        corrupt: false,
    };
    let _ = MAX_RECORD;
    while buf.len() >= out.valid_len + CRC_LEN + HEADER_LEN {
        let Ok((rec, used)) = Record::decode(&buf[out.valid_len + CRC_LEN..]) else {
            break; // torn tail
        };
        if rec.value.is_empty() {
            out.index.remove(&rec.key);
        } else {
            out.index.insert(rec.key, rec.value);
        }
        out.valid_len += CRC_LEN + used;
    }
    out
}
