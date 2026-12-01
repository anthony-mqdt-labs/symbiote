//! Snapshot + log: the log grows with every write, so a checkpoint folds it into a
//! compact snapshot and truncates it. Reads and restarts see snapshot, then log.

use crate::compact::compact;
use crate::log::replay;
use crate::record::Record;
use std::io;

/// Both files of the store, held in memory so tests can inspect and "restart" them.
#[derive(Debug, Default, Clone)]
pub struct Store {
    /// One record per live key, as of the last checkpoint.
    pub snapshot: Vec<u8>,
    /// Every write since the last checkpoint, in order.
    pub log: Vec<u8>,
}

impl Store {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn put(&mut self, key: &str, value: &[u8]) {
        let rec = Record {
            key: key.to_string(),
            value: value.to_vec(),
        };
        self.log.extend(rec.encode());
    }

    /// Append a tombstone (an empty value).
    pub fn delete(&mut self, key: &str) {
        self.put(key, b"");
    }

    /// What a reader sees: the snapshot with the log applied on top, newest write wins.
    pub fn live(&self) -> io::Result<Vec<Record>> {
        let mut all = replay(&self.snapshot[..])?;
        all.extend(replay(&self.log[..])?);
        Ok(compact(&all))
    }

    pub fn get(&self, key: &str) -> io::Result<Option<Vec<u8>>> {
        Ok(self
            .live()?
            .into_iter()
            .find(|r| r.key == key)
            .map(|r| r.value))
    }

    /// Fold the log into the snapshot and truncate the log. `live()` must return the
    /// same records before and after, and the snapshot holds one record per live key.
    pub fn checkpoint(&mut self) -> io::Result<()> {
        // TODO: this folds only the log. What happens to keys the snapshot already held?
        let tail = compact(&replay(&self.log[..])?);
        self.snapshot = tail.iter().flat_map(Record::encode).collect();
        self.log.clear();
        Ok(())
    }
}
