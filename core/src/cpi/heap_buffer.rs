//! `CpiHeapBuffer`: CPI instruction data whose length is known only at runtime, and the wincode
//! builders over it.

/// Fixed-capacity zeroed heap CPI buffer. [`Self::bytes`] fails unless the
/// exact allocated length was written without overflow.
pub struct CpiHeapBuffer {
    ptr: core::ptr::NonNull<u8>,
    cap: usize,
    len: usize,
    overflowed: bool,
}

impl CpiHeapBuffer {
    #[inline(always)]
    pub fn with_len(len: usize) -> crate::prelude::Result<Self> {
        if len == 0 {
            return Ok(Self {
                ptr: core::ptr::NonNull::dangling(),
                cap: 0,
                len: 0,
                overflowed: false,
            });
        }
        let layout = core::alloc::Layout::from_size_align(len, 1)
            .map_err(|_| crate::prelude::NaclacError::SerializationFailed)?;
        // SAFETY: `layout` has a non-zero size.
        let raw = unsafe { alloc::alloc::alloc_zeroed(layout) };
        let ptr =
            core::ptr::NonNull::new(raw).ok_or(crate::prelude::NaclacError::SerializationFailed)?;
        Ok(Self {
            ptr,
            cap: len,
            len: 0,
            overflowed: false,
        })
    }

    #[inline(always)]
    fn storage(&mut self) -> &mut [u8] {
        // SAFETY: `ptr` is dangling with `cap == 0` or owns `cap` initialized bytes.
        unsafe { core::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.cap) }
    }

    #[inline(always)]
    pub fn push(&mut self, byte: u8) {
        self.extend_from_slice(&[byte]);
    }

    #[inline(always)]
    pub fn extend_from_slice(&mut self, src: &[u8]) {
        let start = self.len;
        let Some(end) = start.checked_add(src.len()) else {
            self.overflowed = true;
            return;
        };
        let Some(dst) = self.storage().get_mut(start..end) else {
            self.overflowed = true;
            return;
        };
        for (d, s) in dst.iter_mut().zip(src) {
            *d = *s;
        }
        self.len = end;
    }

    /// Passes remaining unwritten bytes to `write` and marks all filled on `Ok`.
    #[inline(always)]
    pub fn fill_rest(
        &mut self,
        write: impl FnOnce(&mut [u8]) -> crate::prelude::Result<()>,
    ) -> crate::prelude::Result<()> {
        let start = self.len;
        let cap = self.cap;
        let rest = self
            .storage()
            .get_mut(start..)
            .ok_or(crate::prelude::NaclacError::SerializationFailed)?;
        write(rest)?;
        self.len = cap;
        Ok(())
    }

    #[inline(always)]
    pub fn bytes(&self) -> crate::prelude::Result<&[u8]> {
        if self.overflowed || self.len != self.cap {
            return Err(crate::prelude::NaclacError::SerializationFailed.into());
        }
        // SAFETY: all `len == cap` bytes are initialized and borrowed through `&self`.
        Ok(unsafe { core::slice::from_raw_parts(self.ptr.as_ptr(), self.len) })
    }
}

impl Drop for CpiHeapBuffer {
    fn drop(&mut self) {
        if self.cap != 0 {
            // SAFETY: allocated in `with_len` with layout `(cap, 1)` and freed once here.
            unsafe {
                alloc::alloc::dealloc(
                    self.ptr.as_ptr(),
                    core::alloc::Layout::from_size_align_unchecked(self.cap, 1),
                );
            }
        }
    }
}

#[cfg(feature = "wincode")]
pub fn wincode_cpi_data<T>(discriminator: &[u8], args: &T) -> crate::prelude::Result<CpiHeapBuffer>
where
    T: crate::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>,
{
    wincode_cpi_data_with_tail(discriminator, args, &[])
}

/// Encodes `discriminator`, wincode `args`, then raw `tail` without a length prefix.
#[cfg(feature = "wincode")]
pub fn wincode_cpi_data_with_tail<T>(
    discriminator: &[u8],
    args: &T,
    tail: &[u8],
) -> crate::prelude::Result<CpiHeapBuffer>
where
    T: crate::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>,
{
    let args_len = crate::wincode::config::serialized_size(args, crate::wincode_config::CONFIG)
        .map_err(|_| crate::prelude::NaclacError::SerializationFailed)?;
    let args_len =
        usize::try_from(args_len).map_err(|_| crate::prelude::NaclacError::SerializationFailed)?;
    let len = discriminator
        .len()
        .checked_add(args_len)
        .and_then(|len| len.checked_add(tail.len()))
        .ok_or(crate::prelude::NaclacError::SerializationFailed)?;
    let mut buf = CpiHeapBuffer::with_len(len)?;
    buf.extend_from_slice(discriminator);
    buf.fill_rest(|rest| {
        if rest.len() != args_len + tail.len() {
            return Err(crate::prelude::NaclacError::SerializationFailed.into());
        }
        let (encoded, raw) = rest.split_at_mut(args_len);
        crate::wincode::config::serialize_into(encoded, args, crate::wincode_config::CONFIG)
            .map_err(|_| crate::prelude::NaclacError::SerializationFailed)?;
        raw.copy_from_slice(tail);
        Ok(())
    })?;
    Ok(buf)
}

#[cfg(test)]
#[path = "../../tests/unit/cpi/heap_buffer.rs"]
mod tests;

#[cfg(all(test, feature = "wincode"))]
#[path = "../../tests/unit/cpi/wincode_data.rs"]
mod wincode_data_tests;
