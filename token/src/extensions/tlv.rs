//! The TLV region of Token-2022 accounts: the entry walker, `Extension` and the little-endian
//! readers of the values. Both a 165-byte `TokenAccount` and an 82-byte `Mint` (zero-padded to
//! 165) start the region at byte 165.

use crate::prelude::{Address, NaclacError, Pod, Zeroable};

/// Start of the Token-2022 TLV region for both `TokenAccount` (165) and padded `Mint` (82).
pub(crate) const EXTENSION_BASE_OFFSET: usize = 165;

/// Pod layout marker for a Token-2022 extension (`TYPE` = `ExtensionType`, `ACCOUNT_TYPE`: 1=Mint,
/// 2=TokenAccount). Checking `ACCOUNT_TYPE` prevents cross-kind spoofing.
pub trait Extension: Pod + Zeroable + Copy {
    const TYPE: u16;
    const ACCOUNT_TYPE: u8;
}

/// Returns the first TLV entry whose type `stop` accepts, as `(type, value)`, in stored order,
/// or `Err` on a malformed region. The entries end where Token-2022 ends them: at type 0
/// (`Uninitialized`), or where too few bytes remain to hold a type.
pub(super) fn find_entry(
    data: &[u8],
    base_len: usize,
    account_type: u8,
    mut stop: impl FnMut(u16) -> bool,
) -> core::result::Result<Option<(u16, &[u8])>, NaclacError> {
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

    let mut rest = &data[EXTENSION_BASE_OFFSET + 1..];
    while let Some((&entry_type, after_type)) = rest.split_first_chunk::<2>() {
        let entry_type = u16::from_le_bytes(entry_type);
        if entry_type == 0 {
            break;
        }
        let Some((&entry_len, after_len)) = after_type.split_first_chunk::<2>() else {
            return Err(NaclacError::InvalidAccountDiscriminator);
        };
        let entry_len = usize::from(u16::from_le_bytes(entry_len));
        if entry_len > after_len.len() {
            return Err(NaclacError::InvalidAccountDiscriminator);
        }
        let (value, next) = after_len.split_at(entry_len);
        if stop(entry_type) {
            return Ok(Some((entry_type, value)));
        }
        rest = next;
    }
    Ok(None)
}

/// The value of a mint's entry `entry_type`.
#[inline(never)]
pub(crate) fn find_mint_entry(
    data: &[u8],
    entry_type: u16,
) -> core::result::Result<Option<&[u8]>, NaclacError> {
    let found = find_entry(data, 82, 1, |found| found == entry_type)?;
    Ok(found.map(|(_, value)| value))
}

/// The value of a token account's entry `entry_type`.
#[inline(never)]
pub(crate) fn find_token_account_entry(
    data: &[u8],
    entry_type: u16,
) -> core::result::Result<Option<&[u8]>, NaclacError> {
    let found = find_entry(data, EXTENSION_BASE_OFFSET, 2, |found| found == entry_type)?;
    Ok(found.map(|(_, value)| value))
}

/// Finds `Ext::TYPE`'s raw TLV bytes.
pub(super) fn find_extension_bytes<Ext: Extension>(
    data: &[u8],
    base_len: usize,
) -> core::result::Result<&[u8], NaclacError> {
    let found = find_entry(data, base_len, Ext::ACCOUNT_TYPE, |entry_type| {
        entry_type == Ext::TYPE
    })?;
    let Some((_, value)) = found else {
        return Err(NaclacError::ConstraintAccountIsNone);
    };
    Ok(value)
}

/// Copies out `Ext` after checking its TLV entry is exactly `size_of::<Ext>()` bytes.
pub(super) fn get_extension<Ext: Extension>(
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

/// Little-endian readers safe for unaligned TLV offsets.
pub(super) fn read_u64(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(
        bytes[offset..offset + 8]
            .try_into()
            .unwrap_or_else(|_| panic!("slice length mismatch")),
    )
}
pub(super) fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(
        bytes[offset..offset + 2]
            .try_into()
            .unwrap_or_else(|_| panic!("slice length mismatch")),
    )
}
fn address_bytes(bytes: &[u8], offset: usize) -> [u8; 32] {
    bytes[offset..offset + 32]
        .try_into()
        .unwrap_or_else(|_| panic!("slice length mismatch"))
}
pub(super) fn read_address(bytes: &[u8], offset: usize) -> Address {
    Address::new_from_array(address_bytes(bytes, offset))
}
pub(super) fn read_optional_address(bytes: &[u8], offset: usize) -> Option<Address> {
    let raw = address_bytes(bytes, offset);
    if raw == [0u8; 32] {
        None
    } else {
        Some(Address::new_from_array(raw))
    }
}
