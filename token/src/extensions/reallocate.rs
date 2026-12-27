//! `Reallocate`: grows an initialized token account so that more extensions fit, with `payer`
//! covering the added rent. Token-2022 cannot do this for a mint.

use {
    super::{instruction::send_as, Token2022Program},
    crate::{
        prelude::{CpiHandle, CpiHandleMut, CpiSigner, NaclacError, Result},
        token::invoke::Role,
    },
};

const REALLOCATE: u8 = 29;

/// The roles of `[account, payer, system program, owner]`.
pub(crate) const REALLOCATE_ROLES: [Role; 4] = [
    Role::Writable,
    Role::WritableSigner,
    Role::Readonly,
    Role::ReadonlySigner,
];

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
pub(crate) fn reallocate_data(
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
    let (data, len) = reallocate_data(extension_types)?;
    send_as(
        program,
        [account.into(), payer.into(), system_program, owner],
        REALLOCATE_ROLES,
        &data[..len],
        signer_seeds,
    )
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

#[cfg(kani)]
#[path = "../../kani/extensions/reallocate.rs"]
mod kani_proofs;

#[cfg(test)]
#[path = "../../tests/unit/extensions/reallocate.rs"]
mod tests;
