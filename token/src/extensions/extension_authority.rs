//! `SetAuthority` for the authorities Token-2022 extensions add to a mint. They are apart from
//! `AuthorityType` so that only a `Token2022Program` can be given one.

use {
    super::Token2022Program,
    crate::{
        prelude::{Address, CpiHandle, CpiHandleMut, CpiSigner, Result},
        token::send_set_authority,
    },
};

/// The extension authorities of a mint. Each value is the instruction's authority type byte.
#[derive(Copy, Clone, Debug, PartialEq)]
#[repr(u8)]
pub enum ExtensionAuthorityType {
    TransferFeeConfig = 4,
    WithheldWithdraw = 5,
    CloseMint = 6,
    InterestRate = 7,
    PermanentDelegate = 8,
    ConfidentialTransferMint = 9,
    TransferHookProgramId = 10,
    ConfidentialTransferFeeConfig = 11,
    MetadataPointer = 12,
    GroupPointer = 13,
    GroupMemberPointer = 14,
    ScaledUiAmount = 15,
    Pause = 16,
    PermissionedBurn = 17,
}

pub trait ExtensionAuthorityCpi: Token2022Program {
    /// Gives `authority_type` of `mint` to `new_authority`, or with `None` removes it for good.
    /// Signed by the current authority. Token-2022 rejects the zero address, and a mint that
    /// lacks the extension.
    fn set_extension_authority(
        &self,
        mint: CpiHandleMut<'_>,
        current_authority: CpiHandle<'_>,
        authority_type: ExtensionAuthorityType,
        new_authority: Option<&Address>,
    ) -> Result<()> {
        send_set_authority(
            self.token_2022_handle()?,
            mint,
            current_authority,
            authority_type as u8,
            new_authority,
            &[],
        )
    }

    fn set_extension_authority_signed(
        &self,
        mint: CpiHandleMut<'_>,
        current_authority: CpiHandle<'_>,
        authority_type: ExtensionAuthorityType,
        new_authority: Option<&Address>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        send_set_authority(
            self.token_2022_handle()?,
            mint,
            current_authority,
            authority_type as u8,
            new_authority,
            signer_seeds,
        )
    }
}

impl<P: Token2022Program> ExtensionAuthorityCpi for P {}
