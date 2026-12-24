//! Must FAIL to build: user error codes end at 9999. Checked by
//! `tests/diagnostics.rs`.
use naclac_lang::prelude::*;

declare_id!("6queAeH2Cq6WPuq6tpgRFBtFBanSNW3zdc9Y8dm4g7oF");

#[error_code(offset = 12000)]
pub enum High {
    A,
}
