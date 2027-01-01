//! The Token-2022 extension keys of `mint` and `token`: what `#[derive(Accounts)]` calls to
//! create an account with extensions, and to check those of an existing one. The derive lists the
//! batch steps of a creation itself, so that a program only holds the extensions it writes.

use {
    super::ConstraintTarget,
    crate::{
        extensions::{
            find_mint_entry, find_token_account_entry, initialize_token_metadata_signed,
            token_account_space, update_token_metadata_authority_signed, DefaultAccountState,
            Extension, GroupMemberPointer, GroupPointer, ImmutableOwner, InterestBearingConfig,
            MetadataPointer, MintCloseAuthority, NonTransferable, PausableConfig,
            PermanentDelegate, PermissionedBurnConfig, ScaledUiAmountConfig, TokenGroup,
            TokenMetadataInitializeParams, TransferFeeConfig, TransferHook, EXTENSION_BASE_OFFSET,
            TOKEN_METADATA_EXTENSION_TYPE,
        },
        prelude::{
            Address, CpiHandle, CpiHandleMut, CpiSigner, NaclacError, UncheckedAccount,
            TOKEN_2022_PROGRAM_ID,
        },
        token::{send_batch, BatchSteps, Mint, TokenAccount, MAX_BATCH_METADATA_TEXT_LEN},
        wrappers::{NaclacAccount, ToAddress, ToUncheckedAccount},
    },
    naclac_core::constraint::ConstraintValue,
};

type Checked = core::result::Result<(), NaclacError>;

/// The state new token accounts of a mint start in, for `default_account_state`.
#[derive(Copy, Clone, PartialEq, Eq)]
#[repr(u8)]
pub enum AccountState {
    Initialized = 1,
    Frozen = 2,
}

impl ConstraintValue<AccountState> for &AccountState {
    #[inline(always)]
    fn into_value(self) -> AccountState {
        *self
    }
}

/// Returns `token_program`'s address if it is Token-2022, else `ProgramIdMismatch`.
#[inline(always)]
pub fn token_2022_address(
    token_program: &UncheckedAccount,
) -> core::result::Result<Address, NaclacError> {
    let address = ToAddress::address(token_program);
    if address != TOKEN_2022_PROGRAM_ID {
        return Err(NaclacError::ProgramIdMismatch);
    }
    Ok(address)
}

/// The length of a multisig, which Token-2022 tells apart from other accounts by it alone.
const MULTISIG_LEN: usize = 355;

/// The bytes one entry takes: its type, its length and `Ext`.
pub const fn entry_len<Ext: Extension>() -> usize {
    4 + core::mem::size_of::<Ext>()
}

/// The length Token-2022 gives a mint or token account whose entries take `entries_len` bytes.
/// Initializing a mint fails at any other length.
#[inline(always)]
pub const fn extended_len(entries_len: usize) -> usize {
    let len = EXTENSION_BASE_OFFSET + 1 + entries_len;
    if len == MULTISIG_LEN {
        len + 2
    } else {
        len
    }
}

/// The bytes the metadata entry takes: the update authority, the mint, three text lengths, the
/// texts and the count of additional fields.
#[inline(always)]
pub fn metadata_entry_len(text: &TokenMetadataInitializeParams<'_>) -> usize {
    (4 + 2 * 32 + 3 * 4 + 4) + text.text_len()
}

/// Whether the texts fit the batch step that writes them.
#[inline(always)]
pub fn metadata_fits_batch(text: &TokenMetadataInitializeParams<'_>) -> bool {
    text.text_len() <= MAX_BATCH_METADATA_TEXT_LEN
}

/// Sends the steps that initialize a new account. `token_program` must have been checked by
/// [`token_2022_address`].
#[inline(always)]
pub fn initialize<S: BatchSteps>(
    token_program: UncheckedAccount,
    steps: S,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    send_batch(CpiHandle::new(token_program), &steps, signer_seeds)
}

/// Writes the metadata of an initialized mint in a call of its own, for texts that do not fit a
/// batch step. Without an `update_authority` the metadata is made permanent.
#[inline(always)]
pub fn initialize_metadata(
    token_program: UncheckedAccount,
    mint: UncheckedAccount,
    mint_authority: CpiHandle<'_>,
    update_authority: Option<CpiHandle<'_>>,
    text: TokenMetadataInitializeParams<'_>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    let program = CpiHandle::new(token_program);
    initialize_token_metadata_signed(
        program,
        CpiHandleMut::new(mint),
        update_authority.unwrap_or(mint_authority),
        CpiHandle::new(mint),
        mint_authority,
        text,
        signer_seeds,
    )?;
    if update_authority.is_some() {
        return Ok(());
    }
    update_token_metadata_authority_signed(
        program,
        CpiHandleMut::new(mint),
        mint_authority,
        None,
        signer_seeds,
    )
}

/// The length of a new token account of `mint` whose owner cannot change.
///
/// # Safety
///
/// It may read the mint's data while a wrapper holds that data borrowed, so no reference that can
/// write to it may be live.
#[inline(always)]
pub unsafe fn immutable_owner_space(
    mint: &UncheckedAccount,
) -> core::result::Result<usize, NaclacError> {
    // SAFETY: the caller upholds this function's contract, which is the callee's.
    let data = unsafe { mint.read_held_data() };
    let space = token_account_space(data)?;
    // Token accounts of a non-transferable mint have the entry already.
    if find_mint_entry(data, <NonTransferable as Extension>::TYPE)?.is_some() {
        return Ok(space);
    }
    Ok(space.max(EXTENSION_BASE_OFFSET + 1) + entry_len::<ImmutableOwner>())
}

/// The extensions of an existing mint. Each method is one key of `mint`, and fails with
/// `ConstraintTokenExtension` when the mint does not match the value. An authority or address of
/// `None` is matched by a mint that has none, which one without the extension is as well.
pub struct MintExtensions<'a> {
    /// The mint's data, or `None` for a mint of the classic Token program, which has no
    /// extensions.
    data: Option<&'a [u8]>,
}

/// Runs `checks` on the extensions of `account`. The `mint` constraint must have checked that it
/// is a mint of a token program.
#[inline(always)]
pub fn check_mint<A>(account: &A, checks: impl FnOnce(MintExtensions<'_>) -> Checked) -> Checked
where
    A: ToUncheckedAccount + NaclacAccount + ConstraintTarget<Mint>,
{
    account_data!(account => info, data);
    let is_token_2022 = crate::prelude::Owner::program_owner(&info) == TOKEN_2022_PROGRAM_ID;
    checks(MintExtensions {
        data: is_token_2022.then_some(data),
    })
}

const MISMATCH: Checked = Err(NaclacError::ConstraintTokenExtension);

/// The address at `offset` of the mint's entry `entry_type`, or `None` when the address is unset
/// or there is no such entry.
#[inline(never)]
fn mint_address(
    data: &[u8],
    entry_type: u16,
    offset: usize,
) -> core::result::Result<Option<Address>, NaclacError> {
    let Some(value) = find_mint_entry(data, entry_type)? else {
        return Ok(None);
    };
    let Some(bytes) = value
        .get(offset..)
        .and_then(|rest| rest.first_chunk::<32>())
    else {
        return Err(NaclacError::InvalidAccountDiscriminator);
    };
    if *bytes == [0u8; 32] {
        return Ok(None);
    }
    Ok(Some(Address::new_from_array(*bytes)))
}

macro_rules! address_keys {
    ($($key:ident = $entry_type:expr, $offset:literal;)+) => {
        impl MintExtensions<'_> {
            $(
                #[inline(always)]
                pub fn $key(&self, expected: Option<Address>) -> Checked {
                    self.address($entry_type, $offset, expected)
                }
            )+
        }
    };
}

address_keys! {
    transfer_fee_config_authority = <TransferFeeConfig as Extension>::TYPE, 0;
    transfer_fee_withdraw_withheld_authority = <TransferFeeConfig as Extension>::TYPE, 32;
    close_authority = <MintCloseAuthority as Extension>::TYPE, 0;
    interest_bearing_rate_authority = <InterestBearingConfig as Extension>::TYPE, 0;
    permanent_delegate = <PermanentDelegate as Extension>::TYPE, 0;
    transfer_hook_authority = <TransferHook as Extension>::TYPE, 0;
    transfer_hook_program_id = <TransferHook as Extension>::TYPE, 32;
    metadata_pointer_authority = <MetadataPointer as Extension>::TYPE, 0;
    metadata_pointer_metadata_address = <MetadataPointer as Extension>::TYPE, 32;
    group_pointer_authority = <GroupPointer as Extension>::TYPE, 0;
    group_pointer_group_address = <GroupPointer as Extension>::TYPE, 32;
    group_member_pointer_authority = <GroupMemberPointer as Extension>::TYPE, 0;
    group_member_pointer_member_address = <GroupMemberPointer as Extension>::TYPE, 32;
    scaled_ui_amount_authority = <ScaledUiAmountConfig as Extension>::TYPE, 0;
    pausable = <PausableConfig as Extension>::TYPE, 0;
    permissioned_burn = <PermissionedBurnConfig as Extension>::TYPE, 0;
    metadata_update_authority = TOKEN_METADATA_EXTENSION_TYPE, 0;
    group_update_authority = <TokenGroup as Extension>::TYPE, 0;
}

impl MintExtensions<'_> {
    #[inline(always)]
    fn address(&self, entry_type: u16, offset: usize, expected: Option<Address>) -> Checked {
        let found = match self.data {
            Some(data) => mint_address(data, entry_type, offset)?,
            None => None,
        };
        if found == expected {
            Ok(())
        } else {
            MISMATCH
        }
    }

    fn entry(&self, entry_type: u16) -> core::result::Result<Option<&[u8]>, NaclacError> {
        match self.data {
            Some(data) => find_mint_entry(data, entry_type),
            None => Ok(None),
        }
    }

    /// New accounts of a mint without the extension start initialized.
    pub fn default_account_state(&self, expected: AccountState) -> Checked {
        let state = match self.entry(<DefaultAccountState as Extension>::TYPE)? {
            Some(value) => value.first().copied(),
            None => Some(AccountState::Initialized as u8),
        };
        if state == Some(expected as u8) {
            Ok(())
        } else {
            MISMATCH
        }
    }

    pub fn non_transferable(&self) -> Checked {
        match self.entry(<NonTransferable as Extension>::TYPE)? {
            Some(_) => Ok(()),
            None => MISMATCH,
        }
    }

    /// Fails when the mint has an extension whose type is not in `allowed`.
    pub fn allowed_extensions(&self, allowed: &[u16]) -> Checked {
        let Some(data) = self.data else {
            return Ok(());
        };
        match crate::extensions::first_mint_extension_outside(data, allowed)? {
            None => Ok(()),
            Some(_) => MISMATCH,
        }
    }
}

/// The extensions of an existing token account. Each method is one key of `token`.
pub struct TokenExtensions<'a> {
    /// The account's data, or `None` for an account of the classic Token program.
    data: Option<&'a [u8]>,
}

/// Runs `checks` on the extensions of `account`. The `token` constraint must have checked that it
/// is a token account of a token program.
#[inline(always)]
pub fn check_token<A>(account: &A, checks: impl FnOnce(TokenExtensions<'_>) -> Checked) -> Checked
where
    A: ToUncheckedAccount + NaclacAccount + ConstraintTarget<TokenAccount>,
{
    account_data!(account => info, data);
    let is_token_2022 = crate::prelude::Owner::program_owner(&info) == TOKEN_2022_PROGRAM_ID;
    checks(TokenExtensions {
        data: is_token_2022.then_some(data),
    })
}

impl TokenExtensions<'_> {
    pub fn immutable_owner(&self) -> Checked {
        let entry = match self.data {
            Some(data) => find_token_account_entry(data, <ImmutableOwner as Extension>::TYPE)?,
            None => None,
        };
        match entry {
            Some(_) => Ok(()),
            None => MISMATCH,
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/constraints/extensions.rs"]
mod tests;
