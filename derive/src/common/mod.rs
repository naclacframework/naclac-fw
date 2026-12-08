//! Helpers shared by several macros: the per-layout `#[cfg(feature = ..)]`
//! gates (`cfg_gates`), attribute/warning diagnostics (`diagnostics`) and
//! `#[derive(...)]` lookup (`derive_attrs`).

pub(crate) mod cfg_gates;
pub(crate) mod derive_attrs;
pub(crate) mod diagnostics;
