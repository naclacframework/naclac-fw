//! Helpers shared by several macros: the zero-copy read of one instruction
//! argument (`arg_read`), the per-layout `#[cfg(feature = ..)]` gates
//! (`cfg_gates`), attribute/warning diagnostics (`diagnostics`) and
//! `#[derive(...)]` lookup (`derive_attrs`).

pub(crate) mod arg_read;
pub(crate) mod cfg_gates;
pub(crate) mod derive_attrs;
pub(crate) mod diagnostics;
