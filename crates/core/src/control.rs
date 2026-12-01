//! Typed control (ARCHITECTURE-NEXT §2): one validator for the in-app assistant, the operator,
//! and external agents (`symbiote control …`). Applies to an in-memory overlay only.
//!
//! CONTRACT STUB — Agent B implements the bodies; signatures are fixed by the shared contract.

use crate::model::{Aid, Config, ControlOp, ControlSource};

/// File config plus the runtime overlay; `effective` is what the daemon and UI use.
pub struct Live {
    pub file: Config,
    pub effective: Config,
}

pub enum Outcome {
    /// Effective config after the op (unchanged for `Get`).
    Config(Config),
    /// Validated aid to push (dev `InjectAid`).
    Aid(Aid),
}

impl Live {
    pub fn new(file: Config) -> Self {
        Self { effective: file.clone(), file }
    }

    /// A new good file replaces the base; the overlay is re-applied on top.
    pub fn reload_file(&mut self, file: Config) {
        self.effective = file.clone();
        self.file = file;
    }
}

/// `dev` is true only in debug builds; it unlocks dev-tier ops.
pub fn apply(live: &mut Live, _source: ControlSource, op: ControlOp, _dev: bool) -> Result<Outcome, String> {
    match op {
        ControlOp::Get => Ok(Outcome::Config(live.effective.clone())),
        _ => Err("not implemented".into()),
    }
}
