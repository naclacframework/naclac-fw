//! `DataBuf`: bytes built at run time, on the stack when they fit and on the heap otherwise,
//! and the functions that pass instruction data and event frames built this way to a closure.

use {
    crate::prelude::{Result, Vec},
    core::mem::MaybeUninit,
};

/// Stack room for CPI instruction data and event frames of a length not known when compiling.
pub const STACK_DATA_LEN: usize = 3072;

/// The longest stack room that may be part of the calling function's own frame.
#[cfg(any(feature = "borsh", feature = "wincode"))]
pub(crate) const INLINE_DATA_LEN: usize = 1024;

/// Bytes appended one after another: on the stack while they number at most `N`, and all of
/// them on the heap above that. Only the bytes appended are ever written.
pub struct DataBuf<const N: usize> {
    stack: [MaybeUninit<u8>; N],
    stack_len: usize,
    /// Every byte once they no longer fit `stack`, and empty before that.
    heap: Vec<u8>,
}

impl<const N: usize> DataBuf<N> {
    #[inline(always)]
    pub const fn new() -> Self {
        Self {
            stack: [const { MaybeUninit::uninit() }; N],
            stack_len: 0,
            heap: Vec::new(),
        }
    }

    #[inline(always)]
    pub fn push(&mut self, byte: u8) {
        self.extend_from_slice(&[byte]);
    }

    #[inline(always)]
    pub fn extend_from_slice(&mut self, src: &[u8]) {
        // `stack_len` is at most `N`.
        if !self.heap.is_empty() || src.len() > N.wrapping_sub(self.stack_len) {
            return self.extend_heap(src);
        }
        // SAFETY: `src` fits between `stack_len` and `N`, and cannot overlap `stack`, which is
        // borrowed mutably.
        unsafe {
            core::ptr::copy_nonoverlapping(
                src.as_ptr(),
                self.stack.as_mut_ptr().cast::<u8>().add(self.stack_len),
                src.len(),
            );
        }
        self.stack_len = self.stack_len.wrapping_add(src.len());
    }

    #[cold]
    #[inline(never)]
    fn extend_heap(&mut self, src: &[u8]) {
        if self.heap.is_empty() {
            let mut heap = Vec::with_capacity(self.stack_len.saturating_add(src.len()));
            heap.extend_from_slice(self.as_slice());
            self.heap = heap;
        }
        self.heap.extend_from_slice(src);
    }

    #[inline(always)]
    pub fn as_slice(&self) -> &[u8] {
        if !self.heap.is_empty() {
            return &self.heap;
        }
        // SAFETY: `stack_len` only advances over written bytes.
        unsafe { core::slice::from_raw_parts(self.stack.as_ptr().cast(), self.stack_len) }
    }

    /// Appends the Borsh encoding of `value`.
    #[cfg(feature = "borsh")]
    #[inline(always)]
    pub fn write_borsh<T: crate::borsh::BorshSerialize>(&mut self, value: &T) -> Result<()> {
        value
            .serialize(self)
            .map_err(|_| crate::error::NaclacError::SerializationFailed.into())
    }

    /// Appends the wincode encoding of `value`.
    #[cfg(feature = "wincode")]
    #[inline(always)]
    pub fn write_wincode<T>(&mut self, value: &T) -> Result<()>
    where
        T: crate::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>,
    {
        crate::wincode::config::serialize_into(self, value, crate::wincode_config::CONFIG)
            .map_err(|_| crate::error::NaclacError::SerializationFailed.into())
    }
}

impl<const N: usize> Default for DataBuf<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "borsh")]
impl<const N: usize> crate::borsh::io::Write for DataBuf<N> {
    #[inline(always)]
    fn write(&mut self, src: &[u8]) -> crate::borsh::io::Result<usize> {
        self.extend_from_slice(src);
        Ok(src.len())
    }

    #[inline(always)]
    fn write_all(&mut self, src: &[u8]) -> crate::borsh::io::Result<()> {
        self.extend_from_slice(src);
        Ok(())
    }

    #[inline(always)]
    fn flush(&mut self) -> crate::borsh::io::Result<()> {
        Ok(())
    }
}

#[cfg(feature = "wincode")]
impl<const N: usize> crate::wincode::io::Writer for DataBuf<N> {
    #[inline(always)]
    fn write(&mut self, src: &[u8]) -> crate::wincode::io::WriteResult<()> {
        self.extend_from_slice(src);
        Ok(())
    }
}

/// Has `write` fill a [`DataBuf`] and passes its bytes to `send`, in a stack frame of its own.
#[inline(never)]
pub fn with_data<const N: usize, R>(
    write: impl FnOnce(&mut DataBuf<N>) -> Result<()>,
    send: impl FnOnce(&[u8]) -> Result<R>,
) -> Result<R> {
    let mut data = DataBuf::new();
    write(&mut data)?;
    send(data.as_slice())
}

/// The length of every `T`'s wincode encoding, or `None` if it depends on the value.
#[cfg(feature = "wincode")]
const fn fixed_wincode_len<T>() -> Option<usize>
where
    T: crate::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>,
{
    match <T as crate::wincode::SchemaWrite<crate::wincode_config::Config>>::TYPE_META {
        crate::wincode::TypeMeta::Static { size, .. } => Some(size),
        _ => None,
    }
}

/// The stack room for `prefix` bytes then the wincode encoding of a `T`: exactly enough for a
/// fixed-size `T` that fits [`STACK_DATA_LEN`], and [`STACK_DATA_LEN`] for any other type.
#[cfg(feature = "wincode")]
pub const fn wincode_stack_len<T>(prefix: usize) -> usize
where
    T: crate::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>,
{
    match fixed_wincode_len::<T>() {
        Some(size) if size <= STACK_DATA_LEN.saturating_sub(prefix) => size.saturating_add(prefix),
        _ => STACK_DATA_LEN,
    }
}

/// True when a `T` always fits `room` bytes, and `room` may be in the caller's own frame.
#[cfg(feature = "wincode")]
const fn is_inline<T>(room: usize) -> bool
where
    T: crate::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>,
{
    match fixed_wincode_len::<T>() {
        Some(size) => size <= room && room <= INLINE_DATA_LEN,
        None => false,
    }
}

/// Passes `tag`, `discriminator`, then the wincode encoding of `value`, to `send` as one slice.
/// `N` is the [`wincode_stack_len`] of `T` and the two prefixes. It fails if the prefixes do
/// not fit in `N` beside a fixed-size `T`.
#[cfg(feature = "wincode")]
#[inline(always)]
pub fn with_wincode_data<const N: usize, T, R>(
    tag: &[u8],
    discriminator: &[u8],
    value: &T,
    send: impl FnOnce(&[u8]) -> Result<R>,
) -> Result<R>
where
    T: crate::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>,
{
    if const { is_inline::<T>(N) } {
        let mut slots = [const { MaybeUninit::<u8>::uninit() }; N];
        let left = write_wincode_parts(&mut slots, tag, discriminator, value)
            .map_err(|_| crate::error::NaclacError::SerializationFailed)?;
        let len = N.wrapping_sub(left);
        // SAFETY: the parts were written in order from the first slot, leaving the last `left`.
        let data = unsafe { core::slice::from_raw_parts(slots.as_ptr().cast::<u8>(), len) };
        return send(data);
    }
    with_data::<N, R>(
        |data| {
            data.extend_from_slice(tag);
            data.extend_from_slice(discriminator);
            data.write_wincode(value)
        },
        send,
    )
}

/// Writes the parts from the first of `slots` on, and returns how many slots are left.
#[cfg(feature = "wincode")]
#[inline(always)]
fn write_wincode_parts<T>(
    mut slots: &mut [MaybeUninit<u8>],
    tag: &[u8],
    discriminator: &[u8],
    value: &T,
) -> crate::wincode::WriteResult<usize>
where
    T: crate::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>,
{
    use crate::wincode::io::Writer;

    slots.write(tag)?;
    slots.write(discriminator)?;
    crate::wincode::config::serialize_into(&mut slots, value, crate::wincode_config::CONFIG)?;
    Ok(slots.len())
}

#[cfg(test)]
#[path = "../../tests/unit/cpi/stack_data.rs"]
mod tests;
