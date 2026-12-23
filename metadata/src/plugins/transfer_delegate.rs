// ===========================================================================
// plugins/transfer_delegate.rs — the `TransferDelegate` plugin
// ===========================================================================

//! `TransferDelegate` — attaches to an `Asset`, letting its plugin
//! authority transfer the asset independent of its owner. Real layout
//! verified against `mpl-core`'s `generated::types::TransferDelegate`: an
//! empty struct (Borsh encodes it as zero bytes) — presence/absence of the
//! plugin itself is the only state.

use crate::{
    plugin_registry::{find_plugin_offset, plugin_type},
    prelude::*,
};

/// Attaches `TransferDelegate` to an `Asset` via `add_plugin`.
pub fn attach_transfer_delegate_signed(
    program: CpiHandle<'_>,
    accounts: AddAssetPluginAccounts<'_>,
    signer_seeds: &[crate::prelude::CpiSigner<'_, '_>],
) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        let data = [2u8, plugin_type::TRANSFER_DELEGATE, 0u8];
        add_asset_plugin_signed(program, accounts, &data, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        let mut data = crate::fixed_buf::FixedBuf::<3>::new();
        data.push(2u8); // AddPluginV1 discriminator
        data.push(plugin_type::TRANSFER_DELEGATE);
        data.push(0u8); // init_authority: None
        add_asset_plugin_signed_pinocchio(program, accounts, data.as_slice(), signer_seeds)
    }
}

/// `true` if an `Asset` has a `TransferDelegate` plugin attached. Callable
/// identically on both backends.
#[cfg(not(feature = "pinocchio"))]
pub fn asset_has_transfer_delegate(info: &UncheckedAccount) -> Result<bool> {
    if Owner::program_owner(info) != crate::ID {
        return Err(NaclacError::ConstraintOwner.into());
    }
    let solana_info = unsafe { info.to_lifetime() };
    let data = solana_info
        .try_borrow_data()
        .map_err(|_| NaclacError::AccountBorrowFailed.err(0))?;
    let asset_view = crate::asset::AssetView::from_bytes(&data)?;
    let Some(plugin_header_offset) = asset_view.plugin_header_offset() else {
        return Ok(false);
    };
    Ok(find_plugin_offset(&data, plugin_header_offset, plugin_type::TRANSFER_DELEGATE)?.is_some())
}

/// `true` if an `Asset` has a `TransferDelegate` plugin attached. Callable
/// identically on both backends.
#[cfg(feature = "pinocchio")]
pub fn asset_has_transfer_delegate(info: &UncheckedAccount) -> Result<bool> {
    let account = crate::core_data::CoreData::borrow(info)?;
    let asset_view = crate::asset::AssetView::try_from(&account)?;
    let Some(plugin_header_offset) = asset_view.plugin_header_offset() else {
        return Ok(false);
    };
    let data = account.bytes();
    Ok(find_plugin_offset(data, plugin_header_offset, plugin_type::TRANSFER_DELEGATE)?.is_some())
}
