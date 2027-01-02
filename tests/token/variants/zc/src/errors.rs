//! The errors the program gives to keys of `mint` and `token`.

use naclac_lang::prelude::*;

#[error_code]
pub enum TokenSuiteError {
    /// The mint has other decimals.
    WrongDecimals,
    /// The mint has another mint authority.
    WrongMintAuthority,
    /// The mint can be closed.
    ClosableMint,
    /// The token account is of another mint.
    WrongMint,
    /// Someone else can spend from the token account.
    DelegatedAccount,
}
