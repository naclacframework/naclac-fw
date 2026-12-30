//! `InitializeAccount3`: initializes a token account that is already
//! allocated and owned by the token program.

#[cfg(not(feature = "pinocchio"))]
use super::invoke::Role;
#[cfg(feature = "pinocchio")]
use pinocchio::instruction::InstructionAccount;
use {
    super::invoke::{invoke, INITIALIZE_ACCOUNT3},
    crate::{
        prelude::{Address, CpiHandle, CpiHandleMut, Result},
        wrappers::ToAddress,
    },
};

pub(crate) fn initialize_account(
    program: CpiHandle<'_>,
    account: CpiHandleMut<'_>,
    mint: CpiHandle<'_>,
    authority: CpiHandle<'_>,
) -> Result<()> {
    let authority = ToAddress::address(&authority.info);
    initialize_account_with_owner(program, account, mint, &authority)
}

/// `InitializeAccount3`: the token account's owner is only written into the
/// instruction data, so it is given as an address, not an account. No account
/// signs, so it takes no signer seeds.
#[inline(never)]
pub(crate) fn initialize_account_with_owner(
    program: CpiHandle<'_>,
    account: CpiHandleMut<'_>,
    mint: CpiHandle<'_>,
    owner: &Address,
) -> Result<()> {
    let data = initialize_account_data(owner);

    #[cfg(not(feature = "pinocchio"))]
    {
        invoke(
            program,
            [
                (CpiHandle::from(account), Role::Writable),
                (mint, Role::Readonly),
            ],
            &data,
            &[],
        )
    }

    #[cfg(feature = "pinocchio")]
    {
        let account = CpiHandle::from(account);
        let accounts = [
            InstructionAccount::writable(account.info.view.address()),
            InstructionAccount::readonly(mint.info.view.address()),
        ];
        invoke(&program, &accounts, &[account, mint], &data, &[])
    }
}

/// `[INITIALIZE_ACCOUNT3, owner]`.
pub(crate) fn initialize_account_data(owner: &Address) -> [u8; 33] {
    let mut data = [0u8; 33];
    data[0] = INITIALIZE_ACCOUNT3;
    let owner: &[u8] = owner.as_ref();
    data[1..].copy_from_slice(owner);
    data
}

#[cfg(kani)]
#[path = "../../kani/token/initialize_account.rs"]
mod kani_proofs;

#[cfg(test)]
#[path = "../../tests/unit/token/initialize_account.rs"]
mod tests;
