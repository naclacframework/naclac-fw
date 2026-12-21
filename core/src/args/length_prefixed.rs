//! Reading the heap `Vec<Vec<u8>>` and `Vec<String>` instruction arguments, whose items each
//! carry their own length.

use crate::{
    error::NaclacError,
    prelude::{NaclacResult, String, Vec},
};

pub trait LengthPrefixedItem: Sized {
    fn from_prefixed_bytes(bytes: &[u8]) -> NaclacResult<Self>;
}

impl LengthPrefixedItem for Vec<u8> {
    fn from_prefixed_bytes(bytes: &[u8]) -> NaclacResult<Self> {
        Ok(bytes.to_vec())
    }
}

impl LengthPrefixedItem for String {
    fn from_prefixed_bytes(bytes: &[u8]) -> NaclacResult<Self> {
        String::from_utf8(bytes.to_vec()).map_err(|_| NaclacError::InvalidInstructionData.err(0))
    }
}

/// Reads `count` u32-LE length-prefixed items from `data` starting at `*offset`.
pub fn read_length_prefixed_items<T: LengthPrefixedItem>(
    data: &[u8],
    offset: &mut usize,
    count: usize,
) -> NaclacResult<Vec<T>> {
    // Bounds the allocation below since each item takes at least 4 bytes.
    if count > data.len().saturating_sub(*offset) / 4 {
        return Err(NaclacError::InvalidInstructionData.err(0));
    }
    let mut items = Vec::with_capacity(count);
    for _ in 0..count {
        let len_end = *offset + 4;
        if data.len() < len_end {
            return Err(NaclacError::InvalidInstructionData.err(0));
        }
        let mut len_bytes = [0u8; 4];
        len_bytes.copy_from_slice(&data[*offset..len_end]);
        let len = u32::from_le_bytes(len_bytes) as usize;
        let item_end = len_end
            .checked_add(len)
            .ok_or_else(|| NaclacError::InvalidInstructionData.err(0))?;
        if data.len() < item_end {
            return Err(NaclacError::InvalidInstructionData.err(0));
        }
        items.push(T::from_prefixed_bytes(&data[len_end..item_end])?);
        *offset = item_end;
    }
    Ok(items)
}
