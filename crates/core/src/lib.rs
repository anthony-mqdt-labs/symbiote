//! Symbiote core: the `.symbiote/` control plane, Tier 0 engine, and Tier 1 client.
//! No UI code lives here; the GPUI app is a socket client of `daemon`.

pub mod aid_emit;
pub mod capstone;
pub mod challenge;
pub mod config;
pub mod control;
pub mod daemon;
pub mod graph;
pub mod home;
pub mod llm;
pub mod model;
pub mod reference;
pub mod sandbox;
pub mod shell;
pub mod srs;
pub mod store;
pub mod track;
pub mod util;
pub mod verify;
