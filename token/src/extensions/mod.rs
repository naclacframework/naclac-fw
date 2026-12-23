//! Token-2022 TLV extension parsing and shared CPI helpers.
//! Both 165-byte `TokenAccount` and 82-byte `Mint` (zero-padded to 165) start their TLV region
//! at byte 165. `read_extension` re-checks Token-2022 ownership because
//! `InterfaceAccount<T>` also accepts the legacy Token program.

use crate::{
    prelude::{
        Address, CpiHandle, CpiSigner, InterfaceAccount, NaclacAccount, NaclacError, Owner, Pod,
        Result, ToUncheckedAccount, Zeroable, TOKEN_2022_PROGRAM_ID,
    },
    token::{Mint, TokenAccount},
    wrappers::ToAddress,
};

/// Rejects any `program` handle other than `TOKEN_2022_PROGRAM_ID`.
pub(crate) fn validate_token_2022_program(program: &CpiHandle<'_>) -> Result<()> {
    if program.address() != TOKEN_2022_PROGRAM_ID {
        return Err(NaclacError::ProgramIdMismatch.into());
    }
    Ok(())
}

pub mod cpi_guard;
pub mod default_account_state;
pub mod group_member_pointer;
pub mod group_pointer;
pub mod immutable_owner;
pub mod interest_bearing_mint;
pub mod memo_transfer;
pub mod metadata_pointer;
pub mod mint_close_authority;
pub mod non_transferable;
pub mod pausable;
pub mod permanent_delegate;
pub mod permissioned_burn;
pub mod scaled_ui_amount;
pub mod token_group;
pub mod token_metadata;
pub mod transfer_fee;
pub mod transfer_hook;

pub use {
    cpi_guard::*, default_account_state::*, group_member_pointer::*, group_pointer::*,
    immutable_owner::*, interest_bearing_mint::*, memo_transfer::*, metadata_pointer::*,
    mint_close_authority::*, non_transferable::*, pausable::*, permanent_delegate::*,
    permissioned_burn::*, scaled_ui_amount::*, token_group::*, token_metadata::*, transfer_fee::*,
    transfer_hook::*,
};

/// Invokes an SPL interface `Instruction` via the active runtime's CPI helper.
#[cfg(not(feature = "pinocchio"))]
pub(crate) fn invoke_interface_instruction(
    ix: &solana_instruction::Instruction,
    accounts: &[crate::prelude::CpiHandle<'_>],
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    crate::cpi::invoke_signed(ix, accounts, signer_seeds)
}

/// Extracts a backend address compatible with SPL interface instruction builders.
#[cfg(not(feature = "pinocchio"))]
pub(crate) fn ix_addr<T: crate::wrappers::ToAddress>(target: &T) -> crate::prelude::Address {
    target.address()
}

#[cfg(feature = "pinocchio")]
pub(crate) fn ix_addr<T: crate::wrappers::ToAddress>(
    target: &T,
) -> crate::prelude::PinocchioAddress {
    *target.address().as_address()
}

/// Same conversion as `ix_addr` for a borrowed `&Address`.
#[cfg(not(feature = "pinocchio"))]
pub(crate) fn ix_addr_ref(addr: &crate::prelude::Address) -> crate::prelude::Address {
    *addr
}

#[cfg(feature = "pinocchio")]
pub(crate) fn ix_addr_ref(addr: &crate::prelude::Address) -> crate::prelude::PinocchioAddress {
    *addr.as_address()
}

#[cfg(feature = "pinocchio")]
pub(crate) fn invoke_interface_instruction(
    ix: &solana_instruction::Instruction,
    accounts: &[crate::prelude::CpiHandle<'_>],
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let ix_accounts: crate::prelude::Vec<::pinocchio::instruction::InstructionAccount<'_>> = ix
        .accounts
        .iter()
        .map(|meta| {
            ::pinocchio::instruction::InstructionAccount::new(
                &meta.pubkey,
                meta.is_writable,
                meta.is_signer,
            )
        })
        .collect();
    let view = ::pinocchio::instruction::InstructionView {
        program_id: &ix.program_id,
        accounts: &ix_accounts,
        data: &ix.data,
    };
    crate::cpi::invoke_signed_pinocchio_handles(&view, accounts, signer_seeds)
}

/// Start of the Token-2022 TLV region for both `TokenAccount` (165) and padded `Mint` (82).
const EXTENSION_BASE_OFFSET: usize = 165;

/// Pod layout marker for a Token-2022 extension (`TYPE` = `ExtensionType`, `ACCOUNT_TYPE`: 1=Mint,
/// 2=TokenAccount). Checking `ACCOUNT_TYPE` prevents cross-kind spoofing.
pub trait Extension: Pod + Zeroable + Copy {
    const TYPE: u16;
    const ACCOUNT_TYPE: u8;
}

/// Finds `Ext::TYPE`'s raw TLV bytes, stopping at `Uninitialized` (type 0).
fn find_extension_bytes<Ext: Extension>(
    data: &[u8],
    base_len: usize,
) -> core::result::Result<&[u8], NaclacError> {
    if data.len() <= EXTENSION_BASE_OFFSET {
        return Err(NaclacError::ConstraintAccountIsNone);
    }
    if data[base_len..EXTENSION_BASE_OFFSET]
        .iter()
        .any(|&b| b != 0)
    {
        return Err(NaclacError::InvalidAccountDiscriminator);
    }
    if data[EXTENSION_BASE_OFFSET] != Ext::ACCOUNT_TYPE {
        return Err(NaclacError::InvalidAccountDiscriminator);
    }

    let tlv = &data[EXTENSION_BASE_OFFSET + 1..];
    let mut offset = 0usize;
    while offset < tlv.len() {
        if tlv.len() < offset + 4 {
            return Err(NaclacError::InvalidAccountDiscriminator);
        }
        let entry_type = u16::from_le_bytes(
            tlv[offset..offset + 2]
                .try_into()
                .unwrap_or_else(|_| panic!("slice length mismatch")),
        );
        if entry_type == 0 {
            return Err(NaclacError::ConstraintAccountIsNone);
        }
        let entry_len = u16::from_le_bytes(
            tlv[offset + 2..offset + 4]
                .try_into()
                .unwrap_or_else(|_| panic!("slice length mismatch")),
        ) as usize;
        let value_start = offset + 4;
        let value_end = value_start
            .checked_add(entry_len)
            .ok_or(NaclacError::InvalidAccountDiscriminator)?;
        if value_end > tlv.len() {
            return Err(NaclacError::InvalidAccountDiscriminator);
        }
        if entry_type == Ext::TYPE {
            return Ok(&tlv[value_start..value_end]);
        }
        offset = value_end;
    }
    Err(NaclacError::ConstraintAccountIsNone)
}

/// Copies out `Ext` after checking its TLV entry is exactly `size_of::<Ext>()` bytes.
fn get_extension<Ext: Extension>(
    data: &[u8],
    base_len: usize,
) -> core::result::Result<Ext, NaclacError> {
    let bytes = find_extension_bytes::<Ext>(data, base_len)?;
    if bytes.len() != core::mem::size_of::<Ext>() {
        return Err(NaclacError::InvalidAccountDiscriminator);
    }
    // SAFETY: `Ext: Pod`, length is `size_of::<Ext>()`; `read_unaligned` handles TLV offsets.
    Ok(unsafe { core::ptr::read_unaligned(bytes.as_ptr() as *const Ext) })
}

/// Runs `read` on `account`'s data, through the wrapper itself when it holds the data's borrow.
fn with_account_data<A: NaclacAccount + ToUncheckedAccount, R>(
    account: &A,
    read: impl FnOnce(&[u8]) -> core::result::Result<R, NaclacError>,
) -> Result<R> {
    if let Some(data) = account.held_data() {
        return read(data).map_err(|e| e.into());
    }
    let info = account.to_unchecked_account();
    // SAFETY: `read` gets only the bytes, so it cannot write to the account.
    let data = unsafe { info.read_data() }?;
    read(data).map_err(|e| e.into())
}

fn read_extension<A: NaclacAccount + ToUncheckedAccount + Owner, Ext: Extension>(
    account: &A,
    base_len: usize,
) -> Result<Ext> {
    // Re-check Token-2022 because `InterfaceAccount<T>` also permits legacy Token accounts.
    if account.program_owner() != TOKEN_2022_PROGRAM_ID {
        return Err(NaclacError::ConstraintOwner.into());
    }
    with_account_data(account, |data| get_extension::<Ext>(data, base_len))
}

/// `ExtensionType::TokenMetadata`; variable-length, so it has no `Extension` impl.
pub const TOKEN_METADATA_EXTENSION_TYPE: u16 = 19;

/// Metadata and group-membership mint extensions that do not alter balances or transfer rules.
pub const INFORMATIONAL_MINT_EXTENSIONS: &[u16] = &[
    <MetadataPointer as Extension>::TYPE,
    TOKEN_METADATA_EXTENSION_TYPE,
    <GroupPointer as Extension>::TYPE,
    <crate::spl_token_group_interface::state::TokenGroup as Extension>::TYPE,
    <GroupMemberPointer as Extension>::TYPE,
    <crate::spl_token_group_interface::state::TokenGroupMember as Extension>::TYPE,
];

/// Returns the first TLV entry type not in `allowed`, or `Err` on a malformed region.
fn first_extension_outside(
    data: &[u8],
    base_len: usize,
    account_type: u8,
    allowed: &[u16],
) -> core::result::Result<Option<u16>, NaclacError> {
    if data.len() <= EXTENSION_BASE_OFFSET {
        return Ok(None);
    }
    if data[base_len..EXTENSION_BASE_OFFSET]
        .iter()
        .any(|&b| b != 0)
    {
        return Err(NaclacError::InvalidAccountDiscriminator);
    }
    if data[EXTENSION_BASE_OFFSET] != account_type {
        return Err(NaclacError::InvalidAccountDiscriminator);
    }

    let tlv = &data[EXTENSION_BASE_OFFSET + 1..];
    let mut offset = 0usize;
    while offset < tlv.len() {
        if tlv.len() < offset + 4 {
            return Err(NaclacError::InvalidAccountDiscriminator);
        }
        let entry_type = u16::from_le_bytes([tlv[offset], tlv[offset + 1]]);
        if entry_type == 0 {
            return Ok(None);
        }
        let entry_len = usize::from(u16::from_le_bytes([tlv[offset + 2], tlv[offset + 3]]));
        let value_end = (offset + 4)
            .checked_add(entry_len)
            .ok_or(NaclacError::InvalidAccountDiscriminator)?;
        if value_end > tlv.len() {
            return Err(NaclacError::InvalidAccountDiscriminator);
        }
        if !allowed.contains(&entry_type) {
            return Ok(Some(entry_type));
        }
        offset = value_end;
    }
    Ok(None)
}

fn read_first_extension_outside<A: NaclacAccount + ToUncheckedAccount + Owner>(
    account: &A,
    base_len: usize,
    account_type: u8,
    allowed: &[u16],
) -> Result<Option<u16>> {
    if account.program_owner() != TOKEN_2022_PROGRAM_ID {
        return Ok(None);
    }
    with_account_data(account, |data| {
        first_extension_outside(data, base_len, account_type, allowed)
    })
}

/// Reads a Token-2022 extension off an already-loaded `InterfaceAccount`.
pub trait TokenInterfaceAccountExtensions {
    fn get_extension<Ext: Extension>(&self) -> Result<Ext>;

    /// First extension type not in `allowed`, or `None` (including legacy Token accounts).
    fn first_extension_outside(&self, allowed: &[u16]) -> Result<Option<u16>>;
}

impl TokenInterfaceAccountExtensions for InterfaceAccount<TokenAccount> {
    fn get_extension<Ext: Extension>(&self) -> Result<Ext> {
        read_extension(self, 165)
    }

    fn first_extension_outside(&self, allowed: &[u16]) -> Result<Option<u16>> {
        read_first_extension_outside(self, 165, 2, allowed)
    }
}

impl TokenInterfaceAccountExtensions for InterfaceAccount<Mint> {
    fn get_extension<Ext: Extension>(&self) -> Result<Ext> {
        read_extension(self, 82)
    }

    fn first_extension_outside(&self, allowed: &[u16]) -> Result<Option<u16>> {
        read_first_extension_outside(self, 82, 1, allowed)
    }
}

/// Little-endian readers safe for unaligned TLV offsets.
fn read_u64(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(
        bytes[offset..offset + 8]
            .try_into()
            .unwrap_or_else(|_| panic!("slice length mismatch")),
    )
}
fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(
        bytes[offset..offset + 2]
            .try_into()
            .unwrap_or_else(|_| panic!("slice length mismatch")),
    )
}
fn read_optional_address(bytes: &[u8], offset: usize) -> Option<Address> {
    let raw: [u8; 32] = bytes[offset..offset + 32]
        .try_into()
        .unwrap_or_else(|_| panic!("slice length mismatch"));
    if raw == [0u8; 32] {
        None
    } else {
        Some(Address::new_from_array(raw))
    }
}
fn ceil_div_u128(numerator: u128, denominator: u128) -> Option<u128> {
    numerator
        .checked_add(denominator)?
        .checked_sub(1)?
        .checked_div(denominator)
}

#[cfg(kani)]
mod kani_proofs {
    use super::*;

    /// `read_u64` never panics when `offset + 8 <= bytes.len()`.
    #[kani::proof]
    fn prove_read_u64_within_contract_never_panics() {
        let bytes: [u8; 16] = kani::any();
        let offset: usize = kani::any();
        // Subtract before comparing so `offset + 8` cannot overflow before `assume`.
        kani::assume(offset <= bytes.len() - 8);
        let _ = read_u64(&bytes, offset);
    }

    #[kani::proof]
    fn prove_read_u16_within_contract_never_panics() {
        let bytes: [u8; 16] = kani::any();
        let offset: usize = kani::any();
        kani::assume(offset <= bytes.len() - 2);
        let _ = read_u16(&bytes, offset);
    }

    /// `ceil_div_u128` never panics, returning `None` on zero divisor or overflow.
    #[kani::proof]
    fn prove_ceil_div_u128_never_panics() {
        let numerator: u128 = kani::any();
        let denominator: u128 = kani::any();
        let _ = ceil_div_u128(numerator, denominator);
    }

    /// `ceil_div_u128` returns the exact mathematical ceiling when it returns `Some`.
    #[kani::proof]
    fn prove_ceil_div_u128_is_true_ceiling() {
        let numerator: u128 = kani::any();
        let denominator: u128 = kani::any();
        kani::assume(denominator > 0);
        kani::assume(denominator < 1_000_000);
        kani::assume(numerator < 1_000_000_000);
        if let Some(result) = ceil_div_u128(numerator, denominator) {
            assert!(
                result * denominator >= numerator,
                "result must be large enough to cover numerator"
            );
            if result > 0 {
                assert!(
                    (result - 1) * denominator < numerator,
                    "result must be the smallest such value, not an overshoot"
                );
            } else {
                assert_eq!(numerator, 0, "result 0 is only correct when numerator is 0");
            }
        }
    }

    /// `find_extension_bytes` never panics for any token-account bytes (`base_len = 165`).
    #[kani::proof]
    #[kani::unwind(8)]
    fn prove_find_extension_bytes_never_panics_token_account() {
        let data: [u8; 182] = kani::any();
        let _ = find_extension_bytes::<TransferFeeAmount>(&data, 165);
    }

    #[kani::proof]
    #[kani::unwind(90)]
    fn prove_find_extension_bytes_never_panics_mint() {
        let data: [u8; 182] = kani::any();
        let _ = find_extension_bytes::<TransferFeeAmount>(&data, 82);
    }

    /// `get_extension` never panics for any token-account bytes (`base_len = 165`).
    #[kani::proof]
    #[kani::unwind(8)]
    fn prove_get_extension_never_panics_token_account() {
        let data: [u8; 182] = kani::any();
        let _ = get_extension::<TransferFeeAmount>(&data, 165);
    }

    #[kani::proof]
    #[kani::unwind(90)]
    fn prove_get_extension_never_panics_mint() {
        let data: [u8; 182] = kani::any();
        let _ = get_extension::<TransferFeeAmount>(&data, 82);
    }

    /// `read_optional_address` never panics when `offset + 32 <= bytes.len()`.
    #[kani::proof]
    fn prove_read_optional_address_within_contract_never_panics() {
        let bytes: [u8; 64] = kani::any();
        let offset: usize = kani::any();
        kani::assume(offset <= bytes.len() - 32);
        let _ = read_optional_address(&bytes, offset);
    }

    /// `read_optional_address` returns `None` iff all 32 bytes are zero.
    #[kani::proof]
    fn prove_read_optional_address_correctness() {
        let bytes: [u8; 32] = kani::any();
        let result = read_optional_address(&bytes, 0);
        if bytes == [0u8; 32] {
            assert!(result.is_none(), "an all-zero window must decode as None");
        } else {
            let got: Option<[u8; 32]> = result.map(|a| a.as_ref().try_into().unwrap());
            assert_eq!(
                got,
                Some(bytes),
                "a non-zero window must decode to exactly those bytes"
            );
        }
    }
}

#[cfg(test)]
mod first_extension_outside_tests {
    use super::{first_extension_outside, EXTENSION_BASE_OFFSET};

    const MINT: u8 = 1;
    const ALLOWED: &[u16] = &[18, 19];

    fn mint_with(entries: &[(u16, usize)]) -> alloc::vec::Vec<u8> {
        let mut data = alloc::vec![0u8; EXTENSION_BASE_OFFSET];
        data.push(MINT);
        for &(entry_type, len) in entries {
            data.extend_from_slice(&entry_type.to_le_bytes());
            data.extend_from_slice(&(len as u16).to_le_bytes());
            data.resize(data.len() + len, 0);
        }
        data
    }

    fn outcome(data: &[u8]) -> Option<Option<u16>> {
        first_extension_outside(data, 82, MINT, ALLOWED).ok()
    }

    #[test]
    fn an_unextended_mint_has_nothing_outside() {
        assert_eq!(outcome(&[0u8; 82]), Some(None));
        assert_eq!(outcome(&[0u8; EXTENSION_BASE_OFFSET]), Some(None));
    }

    #[test]
    fn allowed_entries_only_has_nothing_outside() {
        let data = mint_with(&[(18, 64), (19, 10)]);
        assert_eq!(outcome(&data), Some(None));
    }

    #[test]
    fn reports_the_first_entry_outside_the_allowed_set() {
        let data = mint_with(&[(18, 64), (12, 32), (1, 108)]);
        assert_eq!(outcome(&data), Some(Some(12)));
    }

    #[test]
    fn entries_after_the_uninitialized_marker_are_not_read() {
        let mut data = mint_with(&[(18, 64)]);
        data.extend_from_slice(&[0, 0, 0, 0]);
        data.extend_from_slice(&1u16.to_le_bytes());
        data.extend_from_slice(&0u16.to_le_bytes());
        assert_eq!(outcome(&data), Some(None));
    }

    #[test]
    fn a_malformed_region_is_an_error_not_an_empty_one() {
        let mut padded = mint_with(&[(18, 64)]);
        padded[100] = 1;
        assert_eq!(outcome(&padded), None);

        let mut wrong_type = mint_with(&[(18, 64)]);
        wrong_type[EXTENSION_BASE_OFFSET] = 2;
        assert_eq!(outcome(&wrong_type), None);

        let mut truncated = mint_with(&[(18, 64)]);
        truncated.truncate(truncated.len() - 1);
        assert_eq!(outcome(&truncated), None);

        let mut cut_header = mint_with(&[(18, 64)]);
        cut_header.extend_from_slice(&[12, 0]);
        assert_eq!(outcome(&cut_header), None);
    }
}
