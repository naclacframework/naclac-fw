use quasar_lang::prelude::*;

#[error_code]
pub enum EscrowError {
    InvalidMint = 6000,
    ZeroAmount,
}
