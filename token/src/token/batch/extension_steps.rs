//! The batch steps only Token-2022 has: setting up the extensions of a new mint or token account,
//! and writing a mint's metadata, group and group membership. Their data comes from the same
//! builders as the extension methods.

use {
    super::{
        bytes::Bytes,
        cover::{Cover, Place},
        steps::{impl_step, readonly, signer, whole, writable, StepData},
        BatchSteps,
    },
    crate::{
        cpi::{Covered, CpiList},
        extensions::{
            default_account_state_setup_data, interest_bearing_setup_data,
            mint_close_authority_data, pausable_setup_data, permanent_delegate_data,
            permissioned_burn_setup_data, pointer_setup_data, put_token_metadata_setup,
            scaled_ui_amount_setup_data, token_group_member_data, token_group_setup_data,
            token_metadata_authority_data, transfer_fee::transfer_fee_setup_data,
            with_token_metadata_setup_data, TokenMetadataInitializeParams, GROUP_MEMBER_POINTER,
            GROUP_POINTER, IMMUTABLE_OWNER_DATA, METADATA_POINTER, NON_TRANSFERABLE_DATA,
            TOKEN_METADATA_SETUP_FIXED_LEN, TRANSFER_HOOK,
        },
        prelude::{msg, Address, CpiHandle, CpiHandleMut, CpiSigner, NaclacError, Result},
        token::invoke::{send, Role},
    },
};

/// The most bytes of data one step carries, whose length a batch stores in a `u8`.
const MAX_STEP_DATA_LEN: usize = 255;

/// The most bytes the name, symbol and URI of an [`InitializeTokenMetadataStep`] take together.
pub const MAX_BATCH_METADATA_TEXT_LEN: usize = MAX_STEP_DATA_LEN - TOKEN_METADATA_SETUP_FIXED_LEN;

/// Gives a new mint a transfer fee. Goes before [`InitializeMintStep`](super::InitializeMintStep),
/// as does every step that sets up an extension of a mint.
#[derive(Clone, Copy)]
pub struct InitializeTransferFeeConfigStep<'a> {
    pub mint: &'a CpiHandleMut<'a>,
    pub transfer_fee_config_authority: Option<&'a Address>,
    pub withdraw_withheld_authority: Option<&'a Address>,
    pub transfer_fee_basis_points: u16,
    pub maximum_fee: u64,
}

impl_step!(
    token_2022 InitializeTransferFeeConfigStep,
    [writable mint],
    78,
    |step| transfer_fee_setup_data(
        step.transfer_fee_config_authority,
        step.withdraw_withheld_authority,
        step.transfer_fee_basis_points,
        step.maximum_fee,
    )
);

#[derive(Clone, Copy)]
pub struct InitializeMintCloseAuthorityStep<'a> {
    pub mint: &'a CpiHandleMut<'a>,
    pub close_authority: Option<&'a Address>,
}

impl_step!(
    token_2022 InitializeMintCloseAuthorityStep,
    [writable mint],
    34,
    |step| mint_close_authority_data(step.close_authority)
);

/// `state` is the SPL `AccountState` byte new token accounts of the mint start with.
#[derive(Clone, Copy)]
pub struct InitializeDefaultAccountStateStep<'a> {
    pub mint: &'a CpiHandleMut<'a>,
    pub state: u8,
}

impl_step!(
    token_2022 InitializeDefaultAccountStateStep,
    [writable mint],
    3,
    |step| whole(default_account_state_setup_data(step.state))
);

#[derive(Clone, Copy)]
pub struct InitializeNonTransferableMintStep<'a> {
    pub mint: &'a CpiHandleMut<'a>,
}

impl_step!(
    token_2022 InitializeNonTransferableMintStep,
    [writable mint],
    1,
    |_step| whole(NON_TRANSFERABLE_DATA)
);

#[derive(Clone, Copy)]
pub struct InitializeInterestBearingMintStep<'a> {
    pub mint: &'a CpiHandleMut<'a>,
    pub rate_authority: Option<&'a Address>,
    pub rate: i16,
}

impl_step!(
    token_2022 InitializeInterestBearingMintStep,
    [writable mint],
    36,
    |step| whole(interest_bearing_setup_data(step.rate_authority, step.rate)?)
);

#[derive(Clone, Copy)]
pub struct InitializePermanentDelegateStep<'a> {
    pub mint: &'a CpiHandleMut<'a>,
    pub delegate: &'a Address,
}

impl_step!(
    token_2022 InitializePermanentDelegateStep,
    [writable mint],
    33,
    |step| whole(permanent_delegate_data(step.delegate))
);

#[derive(Clone, Copy)]
pub struct InitializeTransferHookStep<'a> {
    pub mint: &'a CpiHandleMut<'a>,
    pub authority: Option<&'a Address>,
    pub hook_program_id: Option<&'a Address>,
}

impl_step!(
    token_2022 InitializeTransferHookStep,
    [writable mint],
    66,
    |step| {
        let (authority, program) = (step.authority, step.hook_program_id);
        whole(pointer_setup_data(TRANSFER_HOOK, authority, program)?)
    }
);

#[derive(Clone, Copy)]
pub struct InitializeMetadataPointerStep<'a> {
    pub mint: &'a CpiHandleMut<'a>,
    pub authority: Option<&'a Address>,
    pub metadata_address: Option<&'a Address>,
}

impl_step!(
    token_2022 InitializeMetadataPointerStep,
    [writable mint],
    66,
    |step| {
        let (authority, address) = (step.authority, step.metadata_address);
        whole(pointer_setup_data(METADATA_POINTER, authority, address)?)
    }
);

#[derive(Clone, Copy)]
pub struct InitializeGroupPointerStep<'a> {
    pub mint: &'a CpiHandleMut<'a>,
    pub authority: Option<&'a Address>,
    pub group_address: Option<&'a Address>,
}

impl_step!(
    token_2022 InitializeGroupPointerStep,
    [writable mint],
    66,
    |step| {
        let (authority, address) = (step.authority, step.group_address);
        whole(pointer_setup_data(GROUP_POINTER, authority, address)?)
    }
);

#[derive(Clone, Copy)]
pub struct InitializeGroupMemberPointerStep<'a> {
    pub mint: &'a CpiHandleMut<'a>,
    pub authority: Option<&'a Address>,
    pub member_address: Option<&'a Address>,
}

impl_step!(
    token_2022 InitializeGroupMemberPointerStep,
    [writable mint],
    66,
    |step| {
        let (authority, address) = (step.authority, step.member_address);
        whole(pointer_setup_data(GROUP_MEMBER_POINTER, authority, address)?)
    }
);

#[derive(Clone, Copy)]
pub struct InitializeScaledUiAmountConfigStep<'a> {
    pub mint: &'a CpiHandleMut<'a>,
    pub authority: Option<&'a Address>,
    pub multiplier: f64,
}

impl_step!(
    token_2022 InitializeScaledUiAmountConfigStep,
    [writable mint],
    42,
    |step| whole(scaled_ui_amount_setup_data(step.authority, step.multiplier)?)
);

#[derive(Clone, Copy)]
pub struct InitializePausableConfigStep<'a> {
    pub mint: &'a CpiHandleMut<'a>,
    pub authority: &'a Address,
}

impl_step!(
    token_2022 InitializePausableConfigStep,
    [writable mint],
    34,
    |step| whole(pausable_setup_data(step.authority))
);

#[derive(Clone, Copy)]
pub struct InitializePermissionedBurnStep<'a> {
    pub mint: &'a CpiHandleMut<'a>,
    pub authority: &'a Address,
}

impl_step!(
    token_2022 InitializePermissionedBurnStep,
    [writable mint],
    34,
    |step| whole(permissioned_burn_setup_data(step.authority))
);

/// Fixes the owner of a new token account. Goes before
/// [`InitializeAccountStep`](super::InitializeAccountStep).
#[derive(Clone, Copy)]
pub struct InitializeImmutableOwnerStep<'a> {
    pub account: &'a CpiHandleMut<'a>,
}

impl_step!(
    token_2022 InitializeImmutableOwnerStep,
    [writable account],
    1,
    |_step| whole(IMMUTABLE_OWNER_DATA)
);

/// Writes the metadata of a mint into `metadata`, which is the mint itself. Goes after
/// [`InitializeMintStep`](super::InitializeMintStep). It fails with `CpiDataTooLarge` when the
/// three texts take more than [`MAX_BATCH_METADATA_TEXT_LEN`] bytes together; longer ones take a
/// call of `initialize_token_metadata`.
#[derive(Clone, Copy)]
pub struct InitializeTokenMetadataStep<'a> {
    pub metadata: &'a CpiHandleMut<'a>,
    pub update_authority: &'a CpiHandle<'a>,
    pub mint: &'a CpiHandle<'a>,
    pub mint_authority: &'a CpiHandle<'a>,
    pub name: &'a str,
    pub symbol: &'a str,
    pub uri: &'a str,
}

impl StepData for TokenMetadataInitializeParams<'_> {
    #[inline(always)]
    fn write(&self, accounts: u8, bytes: &mut Bytes<'_>) -> Result<()> {
        bytes.extend(&[accounts, metadata_step_len(self)?])?;
        put_token_metadata_setup(bytes, *self)
    }

    fn with_bytes(&self, send: impl FnOnce(&[u8]) -> Result<()>) -> Result<()> {
        metadata_step_len(self)?;
        with_token_metadata_setup_data(*self, send)
    }
}

/// The length of the step's data, or `CpiDataTooLarge` when one step can't carry it.
#[inline(always)]
fn metadata_step_len(params: &TokenMetadataInitializeParams<'_>) -> Result<u8> {
    u8::try_from(params.setup_len()).map_err(|_| NaclacError::CpiDataTooLarge.into())
}

impl_step!(
    token_2022 InitializeTokenMetadataStep,
    [writable metadata, readonly update_authority, readonly mint, signer mint_authority],
    255,
    |step| TokenMetadataInitializeParams {
        name: step.name,
        symbol: step.symbol,
        uri: step.uri,
    }
);

/// Gives the metadata in `metadata` to `new_authority`, or with `None` makes it permanent.
#[derive(Clone, Copy)]
pub struct UpdateTokenMetadataAuthorityStep<'a> {
    pub metadata: &'a CpiHandleMut<'a>,
    pub current_authority: &'a CpiHandle<'a>,
    pub new_authority: Option<&'a Address>,
}

impl_step!(
    token_2022 UpdateTokenMetadataAuthorityStep,
    [writable metadata, signer current_authority],
    40,
    |step| whole(token_metadata_authority_data(step.new_authority)?)
);

/// Makes a mint a group of at most `max_size` mints. `group` is the mint itself. Goes after
/// [`InitializeMintStep`](super::InitializeMintStep).
#[derive(Clone, Copy)]
pub struct InitializeTokenGroupStep<'a> {
    pub group: &'a CpiHandleMut<'a>,
    pub mint: &'a CpiHandle<'a>,
    pub mint_authority: &'a CpiHandle<'a>,
    pub update_authority: Option<&'a Address>,
    pub max_size: u64,
}

impl_step!(
    token_2022 InitializeTokenGroupStep,
    [writable group, readonly mint, signer mint_authority],
    48,
    |step| whole(token_group_setup_data(step.update_authority, step.max_size)?)
);

/// Adds a mint to `group`. `member` is the mint itself. Goes after
/// [`InitializeMintStep`](super::InitializeMintStep).
#[derive(Clone, Copy)]
pub struct InitializeTokenGroupMemberStep<'a> {
    pub member: &'a CpiHandleMut<'a>,
    pub member_mint: &'a CpiHandle<'a>,
    pub member_mint_authority: &'a CpiHandle<'a>,
    pub group: &'a CpiHandleMut<'a>,
    pub group_update_authority: &'a CpiHandle<'a>,
}

impl_step!(
    token_2022 InitializeTokenGroupMemberStep,
    [
        writable member,
        readonly member_mint,
        signer member_mint_authority,
        writable group,
        signer group_update_authority
    ],
    8,
    |_step| whole(token_group_member_data())
);

#[cfg(test)]
#[path = "../../../tests/unit/token/extension_steps.rs"]
mod tests;
