use naclac_lang::prelude::*;

#[error_code]
pub enum EscrowError {
    InvalidMint,
    ZeroAmount,
}
