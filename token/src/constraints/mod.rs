//! The `token::`, `mint::`, and `associated_token::` account constraints used by
//! `#[derive(Accounts)]`, one file each, and the target trait and owner checks they share. Kept
//! out of preludes so module names do not shadow user modules.

use {
    crate::{
        prelude::{
            Account, Address, InterfaceAccount, NaclacError, Signer, UncheckedAccount,
            TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID,
        },
        token::{Mint, TokenAccount},
    },
    alloc::boxed::Box,
};

#[cfg(feature = "bytemuck")]
use crate::{prelude::Loaded, wrappers::HoldsBorrow};

/// The field types `token::` and `associated_token::` (`D = TokenAccount`) and `mint::`
/// (`D = Mint`) can go on: `D`'s own account types, and types that claim no data type, which the
/// constraint checks at runtime. On any other type, such as a program's own account, its bytes
/// would be read as `D`.
#[diagnostic::on_unimplemented(
    message = "Naclac Error: `{Self}` can't take this constraint. Put `token` on a token account (or `associated_token`), `mint` on a mint (`Account`/`InterfaceAccount`), or use `UncheckedAccount`."
)]
pub trait ConstraintTarget<D> {}

impl<D> ConstraintTarget<D> for UncheckedAccount {}
impl<D> ConstraintTarget<D> for Signer {}
impl ConstraintTarget<TokenAccount> for Account<TokenAccount> {}
impl ConstraintTarget<TokenAccount> for InterfaceAccount<TokenAccount> {}
impl ConstraintTarget<Mint> for Account<Mint> {}
impl ConstraintTarget<Mint> for InterfaceAccount<Mint> {}
impl<D, T: ConstraintTarget<D>> ConstraintTarget<D> for Box<T> {}
#[cfg(feature = "bytemuck")]
impl<D, T: HoldsBorrow + ConstraintTarget<D>> ConstraintTarget<D> for Loaded<T> {}

/// Binds `$info: UncheckedAccount` and `$data: &[u8]`; returns early on borrow failure.
macro_rules! account_data {
    ($account:expr => $info:ident, $data:ident) => {
        let $info = $crate::wrappers::ToUncheckedAccount::to_unchecked_account($account);
        let $data: &[u8] = match $crate::wrappers::NaclacAccount::held_data($account) {
            Some(held) => held,
            // SAFETY: the checks that use this macro only read the bytes.
            None => unsafe { $info.read_data() }
                .map_err(|_| $crate::prelude::NaclacError::AccountBorrowFailed)?,
        };
    };
}

/// Fails with `ConstraintOwner` unless `info` is owned by Token or Token-2022.
#[inline(always)]
fn require_token_program_owner(info: &UncheckedAccount) -> core::result::Result<(), NaclacError> {
    let owner = crate::prelude::Owner::program_owner(info);
    if owner != TOKEN_PROGRAM_ID && owner != TOKEN_2022_PROGRAM_ID {
        return Err(NaclacError::ConstraintOwner);
    }
    Ok(())
}

/// Fails with `ProgramIdMismatch` when `token_program` is given and does not own `info`.
/// Must run before data or generic Token-owner checks.
#[inline(always)]
fn require_owned_by(
    info: &UncheckedAccount,
    token_program: Option<&UncheckedAccount>,
) -> core::result::Result<(), NaclacError> {
    if let Some(token_program) = token_program {
        let expected = crate::wrappers::ToAddress::address(token_program);
        if crate::prelude::Owner::program_owner(info) != expected {
            return Err(NaclacError::ProgramIdMismatch);
        }
    }
    Ok(())
}

/// Returns `token_program`'s address if it is Token or Token-2022, else `ProgramIdMismatch`.
#[inline(always)]
fn token_program_address(
    token_program: Option<&UncheckedAccount>,
) -> core::result::Result<Address, NaclacError> {
    let Some(token_program) = token_program else {
        return Err(NaclacError::ProgramIdMismatch);
    };
    let address = crate::wrappers::ToAddress::address(token_program);
    if address != TOKEN_PROGRAM_ID && address != TOKEN_2022_PROGRAM_ID {
        return Err(NaclacError::ProgramIdMismatch);
    }
    Ok(address)
}

/// `token::mint` / `token::authority` / `token::token_program` constraint for token accounts.
pub mod token;

/// `mint::decimals` / `mint::authority` / `mint::freeze_authority` / `mint::token_program`.
pub mod mint;

/// `associated_token::mint` / `authority` / `bump` / `token_program` / `associated_token_program`.
pub mod associated_token;

/// The extension keys of `mint` and `token`.
pub mod extensions;

#[cfg(test)]
#[path = "../../tests/unit/constraints.rs"]
mod tests;
