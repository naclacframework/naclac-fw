//! `Reallocate`: grows an initialized token account so that more extensions fit, with `payer`
//! covering the added rent. Token-2022 cannot do this for a mint.

use {
    super::Token2022Program,
    crate::prelude::{CpiHandle, CpiHandleMut, CpiSigner, NaclacError, Result},
};

#[cfg(feature = "pinocchio")]
use pinocchio::instruction::InstructionAccount;

#[cfg(not(feature = "pinocchio"))]
use crate::cpi::CpiAccount;

const REALLOCATE: u8 = 29;

/// Room for the discriminator and one of each `AccountExtensionType`.
const MAX_DATA_LEN: usize = 1 + 2 * 4;

/// The token account extensions that can be added after the account is initialized. Each value
/// is Token-2022's `ExtensionType` number.
#[derive(Copy, Clone, Debug, PartialEq)]
#[repr(u16)]
pub enum AccountExtensionType {
    ConfidentialTransferAccount = 5,
    MemoTransfer = 8,
    /// Token-2022 only lets the owner enable the guard from a top-level instruction.
    CpiGuard = 11,
    ConfidentialTransferFeeAmount = 17,
}

/// `[29]`, then each type as a little-endian `u16`, and how many bytes are used. Fails on more
/// than four types.
fn instruction_data(
    extension_types: &[AccountExtensionType],
) -> Result<([u8; MAX_DATA_LEN], usize)> {
    let mut data = [0u8; MAX_DATA_LEN];
    data[0] = REALLOCATE;
    let mut len = 1;
    for &extension_type in extension_types {
        let Some(slot) = data.get_mut(len..len + 2) else {
            return Err(NaclacError::InvalidInstructionData.into());
        };
        slot.copy_from_slice(&(extension_type as u16).to_le_bytes());
        len += 2;
    }
    Ok((data, len))
}

#[inline(never)]
fn send_reallocate(
    program: CpiHandle<'_>,
    account: CpiHandleMut<'_>,
    payer: CpiHandleMut<'_>,
    system_program: CpiHandle<'_>,
    owner: CpiHandle<'_>,
    extension_types: &[AccountExtensionType],
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let (data, len) = instruction_data(extension_types)?;
    let account = CpiHandle::from(account);
    let payer = CpiHandle::from(payer);

    #[cfg(not(feature = "pinocchio"))]
    {
        let accounts = [
            CpiAccount {
                handle: account,
                is_signer: false,
                is_writable: true,
            },
            CpiAccount {
                handle: payer,
                is_signer: true,
                is_writable: true,
            },
            CpiAccount {
                handle: system_program,
                is_signer: false,
                is_writable: false,
            },
            CpiAccount {
                handle: owner,
                is_signer: true,
                is_writable: false,
            },
        ];
        crate::cpi::invoke_signed_paired(program, &accounts, &data[..len], signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        let accounts = [
            InstructionAccount::writable(account.info.view.address()),
            InstructionAccount::writable_signer(payer.info.view.address()),
            InstructionAccount::readonly(system_program.info.view.address()),
            InstructionAccount::readonly_signer(owner.info.view.address()),
        ];
        let handles = [account, payer, system_program, owner];
        crate::cpi::invoke_signed_pinocchio_paired_array(
            &program,
            &accounts,
            &handles,
            &data[..len],
            signer_seeds,
        )
    }
}

pub trait ReallocateCpi: Token2022Program {
    /// Grows `account` to fit `extension_types` as well as what it has, and does nothing if it
    /// is already large enough. `payer` pays the added rent and `owner`, the account's owner,
    /// signs. Each extension still has to be enabled afterwards.
    fn reallocate(
        &self,
        account: CpiHandleMut<'_>,
        payer: CpiHandleMut<'_>,
        system_program: CpiHandle<'_>,
        owner: CpiHandle<'_>,
        extension_types: &[AccountExtensionType],
    ) -> Result<()> {
        send_reallocate(
            self.token_2022_handle()?,
            account,
            payer,
            system_program,
            owner,
            extension_types,
            &[],
        )
    }

    fn reallocate_signed(
        &self,
        account: CpiHandleMut<'_>,
        payer: CpiHandleMut<'_>,
        system_program: CpiHandle<'_>,
        owner: CpiHandle<'_>,
        extension_types: &[AccountExtensionType],
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        send_reallocate(
            self.token_2022_handle()?,
            account,
            payer,
            system_program,
            owner,
            extension_types,
            signer_seeds,
        )
    }
}

impl<P: Token2022Program> ReallocateCpi for P {}

#[cfg(all(kani, not(feature = "pinocchio")))]
#[path = "../../kani/extensions/reallocate.rs"]
mod kani_proofs;

#[cfg(all(test, not(feature = "pinocchio")))]
#[path = "../../tests/unit/extensions/reallocate.rs"]
mod tests;
