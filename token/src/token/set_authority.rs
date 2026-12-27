//! `SetAuthority`: changes or clears one authority of a mint or token
//! account, signed by the current authority.

#[cfg(not(feature = "pinocchio"))]
use super::invoke::Role;
#[cfg(feature = "pinocchio")]
use pinocchio::instruction::InstructionAccount;
use {
    super::invoke::{invoke, SET_AUTHORITY},
    crate::prelude::{Address, CpiHandle, CpiHandleMut, CpiSigner, Result},
};

#[derive(Copy, Clone, Debug, PartialEq)]
#[repr(u8)]
pub enum AuthorityType {
    MintTokens,
    FreezeAccount,
    AccountOwner,
    CloseAccount,
}

pub(crate) fn set_authority(
    program: CpiHandle<'_>,
    account_or_mint: CpiHandleMut<'_>,
    current_authority: CpiHandle<'_>,
    authority_type: AuthorityType,
    new_authority: Option<&Address>,
) -> Result<()> {
    set_authority_signed(
        program,
        account_or_mint,
        current_authority,
        authority_type,
        new_authority,
        &[],
    )
}

#[inline(never)]
pub(crate) fn set_authority_signed(
    program: CpiHandle<'_>,
    account_or_mint: CpiHandleMut<'_>,
    current_authority: CpiHandle<'_>,
    authority_type: AuthorityType,
    new_authority: Option<&Address>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        let (data, len) = instruction_data(authority_type, new_authority);
        invoke(
            program,
            [
                (CpiHandle::from(account_or_mint), Role::Writable),
                (current_authority, Role::ReadonlySigner),
            ],
            &data[..len],
            signer_seeds,
        )
    }

    #[cfg(feature = "pinocchio")]
    {
        let account_or_mint = CpiHandle::from(account_or_mint);
        let accounts = [
            InstructionAccount::writable(account_or_mint.info.view.address()),
            InstructionAccount::readonly_signer(current_authority.info.view.address()),
        ];
        let handles = [account_or_mint, current_authority];
        match new_authority {
            Some(new_authority) => {
                let new_authority: &[u8] = new_authority.as_ref();
                let mut data = [0u8; 35];
                data[0] = SET_AUTHORITY;
                data[1] = authority_type as u8;
                data[2] = 1;
                data[3..].copy_from_slice(new_authority);
                invoke(&program, &accounts, &handles, &data, signer_seeds)
            }
            None => invoke(
                &program,
                &accounts,
                &handles,
                &[SET_AUTHORITY, authority_type as u8, 0],
                signer_seeds,
            ),
        }
    }
}

/// The instruction data and how many of its 35 bytes are used: 3 when the
/// authority is cleared, 35 when it is set to a new address.
#[cfg(not(feature = "pinocchio"))]
fn instruction_data(
    authority_type: AuthorityType,
    new_authority: Option<&Address>,
) -> ([u8; 35], usize) {
    let mut data = [0u8; 35];
    data[0] = SET_AUTHORITY;
    data[1] = authority_type as u8;
    match new_authority {
        Some(new_authority) => {
            let new_authority: &[u8] = new_authority.as_ref();
            data[2] = 1;
            data[3..].copy_from_slice(new_authority);
            (data, 35)
        }
        None => (data, 3),
    }
}

#[cfg(all(kani, not(feature = "pinocchio")))]
#[path = "../../kani/token/set_authority.rs"]
mod kani_proofs;

#[cfg(all(test, not(feature = "pinocchio")))]
#[path = "../../tests/unit/token/set_authority.rs"]
mod tests;
