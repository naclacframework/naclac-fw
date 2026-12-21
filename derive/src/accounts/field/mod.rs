//! Per-field Accounts codegen: attribute parsing, checks, init, realloc,
//! close, load order, and builtin constraint namespaces.

pub mod builtin_namespaces;
pub mod checks;
pub mod close_account;
pub mod init_cpi;
pub mod load_order;
pub mod parser;
pub mod realloc;
