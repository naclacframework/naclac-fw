//! The length of a new token account: the base account and the extensions Token-2022 requires
//! on every token account of its mint.

use {
    super::{
        tlv::{find_entry, EXTENSION_BASE_OFFSET},
        Extension, ImmutableOwner, NonTransferable, NonTransferableAccount, PausableAccount,
        PausableConfig, TransferFeeAmount, TransferFeeConfig, TransferHook, TransferHookAccount,
    },
    crate::prelude::NaclacError,
};

/// The bytes one TLV entry holding `Ext` takes.
fn tlv_len<Ext: Extension>() -> usize {
    4 + core::mem::size_of::<Ext>()
}

/// The TLV bytes Token-2022 requires on every token account of a mint that has the extension
/// `mint_extension`.
fn required_account_extension_len(mint_extension: u16) -> usize {
    match mint_extension {
        <TransferFeeConfig as Extension>::TYPE => tlv_len::<TransferFeeAmount>(),
        <NonTransferable as Extension>::TYPE => {
            tlv_len::<NonTransferableAccount>() + tlv_len::<ImmutableOwner>()
        }
        <TransferHook as Extension>::TYPE => tlv_len::<TransferHookAccount>(),
        <PausableConfig as Extension>::TYPE => tlv_len::<PausableAccount>(),
        _ => 0,
    }
}

/// The length Token-2022 needs for a new token account of the mint whose data is `mint`.
#[inline(never)]
pub(crate) fn token_account_space(mint: &[u8]) -> core::result::Result<usize, NaclacError> {
    let mut extensions = 0;
    find_entry(mint, 82, 1, |mint_extension| {
        extensions += required_account_extension_len(mint_extension);
        false
    })?;
    Ok(if extensions == 0 {
        EXTENSION_BASE_OFFSET
    } else {
        // The account type byte comes before the TLV entries.
        EXTENSION_BASE_OFFSET + 1 + extensions
    })
}
