//! Decoding instruction arguments from the instruction data.

mod length_prefixed;
mod pod;

use crate::{error::NaclacError, prelude::NaclacResult};

pub use {
    length_prefixed::{read_length_prefixed_items, LengthPrefixedItem},
    pod::NaclacPod,
};

/// Deserializes a fixed or content-dependent instruction argument at `*offset`.
pub trait NaclacArgs<'a>: Sized {
    fn naclac_deserialize(data: &'a [u8], offset: &mut usize) -> NaclacResult<Self>;
}

impl<'a, T: NaclacPod> NaclacArgs<'a> for T {
    #[inline(always)]
    fn naclac_deserialize(data: &'a [u8], offset: &mut usize) -> NaclacResult<Self> {
        let sz = T::naclac_size();
        if data.len() < *offset + sz {
            return Err(NaclacError::InvalidInstructionData.err(0));
        }
        let val = T::naclac_try_from_bytes(&data[*offset..*offset + sz])
            .ok_or_else(|| NaclacError::InvalidInstructionData.err(0))?;
        *offset += sz;
        Ok(val)
    }
}
