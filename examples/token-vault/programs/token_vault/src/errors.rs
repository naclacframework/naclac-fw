use naclac_lang::prelude::*;

#[error_code]
pub enum VaultError {
    /// Insufficient funds to perform this withdrawal.
    InsufficientFunds,
    /// The mint has a Token-2022 extension that can change what a transfer delivers.
    UnsupportedMintExtension,
    /// The amount must be greater than zero.
    ZeroAmount,
}
