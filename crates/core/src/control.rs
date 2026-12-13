//! Typed control (ARCHITECTURE-NEXT §2): one validator for the in-app assistant, the operator,
//! and external agents (`symbiote control …`). Applies to an in-memory overlay only — never a
//! file write. Errors name the key, never the value.

use crate::model::{Aid, AidBody, Config, ControlOp, ControlSource};
use serde_json::Value;

/// Release-tier writable keys. Anything else — notably `llm.endpoints` (no new destinations)
/// and `version` — is denied for every source.
const WRITABLE: &[&str] = &["flags.generative_aids", "flags.architecture_map", "flags.education", "llm.compile_timeout_s", "ui.font", "ui.look"];
// `log_level` is file-only: a socket client must not be able to silence the audit log.
// `llm.selected` is file-only (operator decision 2026-12-01): a socket client must not be able
// to reroute prompts to another configured endpoint. The Settings card's "Use" edits the file.

/// File config plus the runtime overlay; `effective` is what the daemon and UI use.
pub struct Live {
    pub file: Config,
    pub effective: Config,
    /// Accepted sets in order; re-applied on top of every new file.
    overlay: Vec<(String, Value)>,
}

pub enum Outcome {
    /// Effective config after the op (unchanged for `Get`).
    Config(Config),
    /// Validated aid to push (dev `InjectAid`).
    Aid(Aid),
}

impl Live {
    pub fn new(file: Config) -> Self {
        Self { effective: file.clone(), file, overlay: vec![] }
    }

    /// A new good file replaces the base; the overlay is re-applied on top. Entries that no
    /// longer validate against the new file are dropped for good.
    pub fn reload_file(&mut self, file: Config) {
        let mut effective = file.clone();
        self.overlay.retain(|(k, v)| match with_key(&effective, k, v.clone()) {
            Ok(c) => {
                effective = c;
                true
            }
            Err(_) => false,
        });
        self.effective = effective;
        self.file = file;
    }
}

/// `dev` is true only in debug builds; it unlocks dev-tier ops.
pub fn apply(live: &mut Live, source: ControlSource, op: ControlOp, dev: bool) -> Result<Outcome, String> {
    match op {
        ControlOp::Get => Ok(Outcome::Config(live.effective.clone())),
        ControlOp::Set { key, value } => {
            if !WRITABLE.contains(&key.as_str()) {
                return Err(format!("{}: not writable", short(&key)));
            }
            if key.starts_with("flags.") && source != ControlSource::Operator {
                return Err(format!("{key}: operator only"));
            }
            live.effective = with_key(&live.effective, &key, value.clone())?;
            live.overlay.retain(|(k, _)| *k != key);
            live.overlay.push((key, value));
            Ok(Outcome::Config(live.effective.clone()))
        }
        ControlOp::Reload => {
            let file = crate::config::load(&crate::config::path())?;
            live.overlay.clear();
            live.effective = file.clone();
            live.file = file;
            Ok(Outcome::Config(live.effective.clone()))
        }
        ControlOp::InjectAid { aid } => {
            if !dev {
                return Err("dev-only".into());
            }
            check_aid(&aid)?;
            Ok(Outcome::Aid(aid))
        }
    }
}

/// `base` with one allowlisted key replaced, fully validated. `base` is never mutated.
fn with_key(base: &Config, key: &str, value: Value) -> Result<Config, String> {
    let mut v = serde_json::to_value(base).map_err(|_| "internal: serialize".to_string())?;
    let slot = v.pointer_mut(&format!("/{}", key.replace('.', "/"))).ok_or_else(|| format!("{key}: unknown"))?;
    *slot = value;
    // serde errors quote the offending value; report the key only.
    let c: Config = serde_json::from_value(v).map_err(|_| format!("{key}: wrong type"))?;
    if let Some(sel) = &c.llm.selected {
        if !c.llm.endpoints.iter().any(|e| &e.id == sel) {
            return Err(format!("{key}: no such endpoint"));
        }
    }
    // config::validate messages are value-safe by contract (no URLs, no key_env values).
    crate::config::validate(&c)?;
    Ok(c)
}

pub fn check_aid(aid: &Aid) -> Result<(), String> {
    let len = |s: &str| s.chars().count();
    if len(&aid.id) > 64 || len(&aid.title) > 120 {
        return Err("aid: id or title too long".into());
    }
    match &aid.body {
        AidBody::Steps(s) if s.len() > 12 || s.iter().any(|x| len(x) > 400) => Err("aid: too many or too long steps".into()),
        AidBody::Drill(q) if !(2..=6).contains(&q.options.len()) || q.answer_index >= q.options.len() => Err("aid: drill needs 2-6 options and an in-range answer".into()),
        AidBody::Diagram(g) if g.nodes.len() > 200 || g.edges.len() > 400 => Err("aid: graph too large".into()),
        // Map ids are root-relative paths, so ids get more room than labels.
        AidBody::Diagram(g) if g.nodes.iter().any(|n| len(&n.id) > 256 || len(&n.label) > 120) || g.edges.iter().any(|e| len(&e.kind) > 24) => Err("aid: graph text too long".into()),
        _ => Ok(()),
    }
}

/// Unknown keys come from the caller; cap what we reflect back.
fn short(key: &str) -> String {
    key.chars().take(64).collect()
}
