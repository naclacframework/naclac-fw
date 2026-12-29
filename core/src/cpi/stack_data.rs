//! `with_data`: bytes whose length is known only at run time, on the stack when they fit and
//! on the heap otherwise.

use {
    crate::{
        error::NaclacError,
        prelude::{Result, Vec},
    },
    core::mem::MaybeUninit,
};

/// Stack room for CPI instruction data and event frames of a length not known when compiling.
pub const STACK_DATA_LEN: usize = 3072;

/// Writes into exactly as many bytes as were asked for. Writing past them, or leaving any
/// unwritten, is an error.
pub struct DataWriter<'a> {
    slots: &'a mut [MaybeUninit<u8>],
    len: usize,
    overflowed: bool,
}

impl<'a> DataWriter<'a> {
    #[inline(always)]
    fn new(slots: &'a mut [MaybeUninit<u8>]) -> Self {
        Self {
            slots,
            len: 0,
            overflowed: false,
        }
    }

    #[inline(always)]
    pub fn push(&mut self, byte: u8) {
        self.extend_from_slice(&[byte]);
    }

    #[inline(always)]
    pub fn extend_from_slice(&mut self, src: &[u8]) {
        let end = self.len.checked_add(src.len());
        let Some((end, slots)) =
            end.and_then(|end| Some((end, self.slots.get_mut(self.len..end)?)))
        else {
            self.overflowed = true;
            return;
        };
        for (slot, byte) in slots.iter_mut().zip(src) {
            slot.write(*byte);
        }
        self.len = end;
    }

    /// Passes the next `len` bytes, zeroed, to `write`.
    #[inline(always)]
    pub fn fill(&mut self, len: usize, write: impl FnOnce(&mut [u8]) -> Result<()>) -> Result<()> {
        let end = self.len.checked_add(len);
        let (end, slots) = end
            .and_then(|end| Some((end, self.slots.get_mut(self.len..end)?)))
            .ok_or(NaclacError::SerializationFailed)?;
        for slot in slots.iter_mut() {
            slot.write(0);
        }
        // SAFETY: every byte of `slots` was just written.
        let bytes = unsafe {
            core::slice::from_raw_parts_mut(slots.as_mut_ptr().cast::<u8>(), slots.len())
        };
        write(bytes)?;
        self.len = end;
        Ok(())
    }

    /// Writes the Borsh encoding of `value`, which is `len` bytes.
    #[cfg(feature = "borsh")]
    #[inline(always)]
    pub fn write_borsh<T: crate::borsh::BorshSerialize>(
        &mut self,
        value: &T,
        len: usize,
    ) -> Result<()> {
        self.fill(len, |bytes| {
            crate::borsh::to_writer(bytes, value)
                .map_err(|_| NaclacError::SerializationFailed.into())
        })
    }

    /// Writes the wincode encoding of `value`, which is `len` bytes.
    #[cfg(feature = "wincode")]
    #[inline(always)]
    pub fn write_wincode<T>(&mut self, value: &T, len: usize) -> Result<()>
    where
        T: crate::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>,
    {
        self.fill(len, |bytes| {
            crate::wincode::config::serialize_into(bytes, value, crate::wincode_config::CONFIG)
                .map_err(|_| NaclacError::SerializationFailed.into())
        })
    }

    #[inline(always)]
    fn finish(self) -> Result<&'a [u8]> {
        if self.overflowed || self.len != self.slots.len() {
            return Err(NaclacError::SerializationFailed.into());
        }
        // SAFETY: `len` only advances over written bytes, and it equals the slice's length.
        Ok(unsafe { core::slice::from_raw_parts(self.slots.as_ptr().cast::<u8>(), self.len) })
    }
}

/// Has `write` fill `len` bytes and passes them to `send`. The bytes are on the stack when
/// `len` is at most `N`, and on the heap otherwise.
#[inline(never)]
pub fn with_data<const N: usize, R>(
    len: usize,
    write: impl FnOnce(&mut DataWriter<'_>) -> Result<()>,
    send: impl FnOnce(&[u8]) -> Result<R>,
) -> Result<R> {
    let mut stack = [const { MaybeUninit::<u8>::uninit() }; N];
    let mut heap: Vec<u8> = Vec::new();
    let slots = match stack.get_mut(..len) {
        Some(slots) => slots,
        None => {
            heap.reserve_exact(len);
            heap.spare_capacity_mut()
                .get_mut(..len)
                .ok_or(NaclacError::SerializationFailed)?
        }
    };
    let mut writer = DataWriter::new(slots);
    write(&mut writer)?;
    send(writer.finish()?)
}

/// The length of the Borsh encoding of `value`.
#[cfg(feature = "borsh")]
#[inline(always)]
pub fn borsh_len<T: crate::borsh::BorshSerialize>(value: &T) -> Result<usize> {
    crate::borsh::object_length(value).map_err(|_| NaclacError::SerializationFailed.into())
}

/// The length of the wincode encoding of `value`.
#[cfg(feature = "wincode")]
#[inline(always)]
pub fn wincode_len<T>(value: &T) -> Result<usize>
where
    T: crate::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>,
{
    crate::wincode::config::serialized_size(value, crate::wincode_config::CONFIG)
        .ok()
        .and_then(|len| usize::try_from(len).ok())
        .ok_or_else(|| NaclacError::SerializationFailed.into())
}

/// The stack room for `prefix` bytes then the wincode encoding of a `T`: exactly enough for a
/// fixed-size `T` that fits [`STACK_DATA_LEN`], and [`STACK_DATA_LEN`] for any other type.
#[cfg(feature = "wincode")]
pub const fn wincode_stack_len<T>(prefix: usize) -> usize
where
    T: crate::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>,
{
    match <T as crate::wincode::SchemaWrite<crate::wincode_config::Config>>::TYPE_META {
        crate::wincode::TypeMeta::Static { size, .. }
            if size <= STACK_DATA_LEN.saturating_sub(prefix) =>
        {
            size.saturating_add(prefix)
        }
        _ => STACK_DATA_LEN,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/cpi/stack_data.rs"]
mod tests;
