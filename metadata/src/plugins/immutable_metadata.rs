// ===========================================================================
// plugins/immutable_metadata.rs — the `ImmutableMetadata` plugin
// ===========================================================================

//! `ImmutableMetadata` — freezes `name`/`uri` against future `update_v2`
//! calls. Real layout verified against `mpl-core`'s
//! `generated::types::ImmutableMetadata`: an empty struct (Borsh encodes it
//! as zero bytes). Provided for both `Asset` and `Collection` since nothing
//! in the real crate's generated code pins it to one level.

use crate::{
    plugin_registry::{find_plugin_offset, plugin_type},
    prelude::*,
};

/// Attaches `ImmutableMetadata` to an `Asset` via `add_plugin`.
pub fn attach_immutable_metadata_signed(
    program: CpiHandle<'_>,
    accounts: AddAssetPluginAccounts<'_>,
    signer_seeds: &[crate::prelude::CpiSigner<'_, '_>],
) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        let data = [2u8, plugin_type::IMMUTABLE_METADATA, 0u8];
        add_asset_plugin_signed(program, accounts, &data, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        let mut data = crate::fixed_buf::FixedBuf::<3>::new();
        data.push(2u8); // AddPluginV1 discriminator
        data.push(plugin_type::IMMUTABLE_METADATA);
        data.push(0u8); // init_authority: None
        add_asset_plugin_signed_pinocchio(program, accounts, data.as_slice(), signer_seeds)
    }
}

/// Attaches `ImmutableMetadata` to a `Collection` via `add_collection_plugin`.
pub fn attach_collection_immutable_metadata_signed(
    program: CpiHandle<'_>,
    accounts: AddCollectionPluginAccounts<'_>,
    signer_seeds: &[crate::prelude::CpiSigner<'_, '_>],
) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        let data = [3u8, plugin_type::IMMUTABLE_METADATA, 0u8];
        add_collection_plugin_signed(program, accounts, &data, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        let mut data = crate::fixed_buf::FixedBuf::<3>::new();
        data.push(3u8); // AddCollectionPluginV1 discriminator
        data.push(plugin_type::IMMUTABLE_METADATA);
        data.push(0u8); // init_authority: None
        add_collection_plugin_signed_pinocchio(program, accounts, data.as_slice(), signer_seeds)
    }
}

/// `true` if an `Asset` has an `ImmutableMetadata` plugin attached.
/// Callable identically on both backends.
#[cfg(not(feature = "pinocchio"))]
pub fn asset_has_immutable_metadata(info: &UncheckedAccount) -> Result<bool> {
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
    Ok(find_plugin_offset(&data, plugin_header_offset, plugin_type::IMMUTABLE_METADATA)?.is_some())
}

/// `true` if a `Collection` has an `ImmutableMetadata` plugin attached.
/// Callable identically on both backends.
#[cfg(not(feature = "pinocchio"))]
pub fn collection_has_immutable_metadata(info: &UncheckedAccount) -> Result<bool> {
    if Owner::program_owner(info) != crate::ID {
        return Err(NaclacError::ConstraintOwner.into());
    }
    let solana_info = unsafe { info.to_lifetime() };
    let data = solana_info
        .try_borrow_data()
        .map_err(|_| NaclacError::AccountBorrowFailed.err(0))?;
    let collection_view = crate::collection::CollectionView::from_bytes(&data)?;
    let Some(plugin_header_offset) = collection_view.plugin_header_offset() else {
        return Ok(false);
    };
    Ok(find_plugin_offset(&data, plugin_header_offset, plugin_type::IMMUTABLE_METADATA)?.is_some())
}

/// `true` if an `Asset` has an `ImmutableMetadata` plugin attached.
/// Callable identically on both backends.
#[cfg(feature = "pinocchio")]
pub fn asset_has_immutable_metadata(info: &UncheckedAccount) -> Result<bool> {
    let account = crate::core_data::CoreData::borrow(info)?;
    let asset_view = crate::asset::AssetView::try_from(&account)?;
    let Some(plugin_header_offset) = asset_view.plugin_header_offset() else {
        return Ok(false);
    };
    let data = account.bytes();
    Ok(find_plugin_offset(data, plugin_header_offset, plugin_type::IMMUTABLE_METADATA)?.is_some())
}

/// `true` if a `Collection` has an `ImmutableMetadata` plugin attached.
/// Callable identically on both backends.
#[cfg(feature = "pinocchio")]
pub fn collection_has_immutable_metadata(info: &UncheckedAccount) -> Result<bool> {
    let account = crate::core_data::CoreData::borrow(info)?;
    let collection_view = crate::collection::CollectionView::try_from(&account)?;
    let Some(plugin_header_offset) = collection_view.plugin_header_offset() else {
        return Ok(false);
    };
    let data = account.bytes();
    Ok(find_plugin_offset(data, plugin_header_offset, plugin_type::IMMUTABLE_METADATA)?.is_some())
}
