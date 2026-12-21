//! `NaclacPod`: how a fixed-size value is read from instruction-argument bytes, with the
//! implementations for the primitive, `Option`, array and zero-copy types.

use crate::addr::Address;
#[cfg(feature = "bytemuck")]
use crate::prelude::{decode_validated, Bool, FixedString, FixedVec, PodValidate};

pub trait NaclacPod: Sized {
    /// True when every `size_of::<Self>()` byte pattern is valid and matches `naclac_size()`.
    const RAW_BYTES: bool = false;

    fn naclac_from_bytes(data: &[u8]) -> Self;
    fn naclac_size() -> usize;

    /// Returns `None` on invalid byte patterns instead of panicking.
    #[inline(always)]
    fn naclac_try_from_bytes(data: &[u8]) -> Option<Self> {
        Some(Self::naclac_from_bytes(data))
    }
}

#[macro_export]
macro_rules! impl_naclac_pod {
    ($($t:ty),*) => {
        $(
            impl $crate::prelude::NaclacPod for $t {
                const RAW_BYTES: bool = true;

                #[inline(always)]
                fn naclac_from_bytes(data: &[u8]) -> Self {
                    // SAFETY: caller provides valid bytes of `naclac_size()`; unaligned read.
                    unsafe { core::ptr::read_unaligned(data.as_ptr() as *const Self) }
                }
                #[inline(always)]
                fn naclac_size() -> usize {
                    core::mem::size_of::<$t>()
                }
            }
        )*
    };
}
pub use impl_naclac_pod;

impl<T: NaclacPod> NaclacPod for Option<T> {
    #[inline(always)]
    fn naclac_from_bytes(data: &[u8]) -> Self {
        match data[0] {
            0 => None,
            1 => Some(T::naclac_from_bytes(&data[1..1 + T::naclac_size()])),
            _ => panic!("Option tag must be 0 or 1"),
        }
    }
    #[inline(always)]
    fn naclac_try_from_bytes(data: &[u8]) -> Option<Self> {
        match data[0] {
            0 => Some(None),
            1 => T::naclac_try_from_bytes(&data[1..1 + T::naclac_size()]).map(Some),
            _ => None,
        }
    }
    #[inline(always)]
    fn naclac_size() -> usize {
        1 + T::naclac_size()
    }
}

impl_naclac_pod!(u8, u16, u32, u64, u128, i8, i16, i32, i64, i128, Address);

#[cfg(feature = "bytemuck")]
impl NaclacPod for Bool {
    #[inline(always)]
    fn naclac_from_bytes(data: &[u8]) -> Self {
        decode_validated(data).expect("Bool byte must be 0 or 1")
    }

    #[inline(always)]
    fn naclac_try_from_bytes(data: &[u8]) -> Option<Self> {
        decode_validated(data)
    }

    #[inline(always)]
    fn naclac_size() -> usize {
        core::mem::size_of::<Self>()
    }
}

#[cfg(feature = "bytemuck")]
impl<T: bytemuck::Pod + PodValidate, const N: usize> NaclacPod for FixedVec<T, N> {
    #[inline(always)]
    fn naclac_from_bytes(data: &[u8]) -> Self {
        decode_validated(data).expect("FixedVec bytes failed validation")
    }

    #[inline(always)]
    fn naclac_try_from_bytes(data: &[u8]) -> Option<Self> {
        decode_validated(data)
    }

    #[inline(always)]
    fn naclac_size() -> usize {
        core::mem::size_of::<Self>()
    }
}

#[cfg(feature = "bytemuck")]
impl<const N: usize> NaclacPod for FixedString<N> {
    #[inline(always)]
    fn naclac_from_bytes(data: &[u8]) -> Self {
        decode_validated(data).expect("FixedString bytes failed validation")
    }

    #[inline(always)]
    fn naclac_try_from_bytes(data: &[u8]) -> Option<Self> {
        decode_validated(data)
    }

    #[inline(always)]
    fn naclac_size() -> usize {
        core::mem::size_of::<Self>()
    }
}

impl<T: NaclacPod, const N: usize> NaclacPod for [T; N] {
    const RAW_BYTES: bool = T::RAW_BYTES;

    #[inline(always)]
    fn naclac_from_bytes(data: &[u8]) -> Self {
        if T::RAW_BYTES {
            // SAFETY: `T::RAW_BYTES` guarantees valid bit patterns matching `naclac_size()`.
            return unsafe { core::ptr::read_unaligned(data.as_ptr() as *const Self) };
        }
        let size = T::naclac_size();
        core::array::from_fn(|index| T::naclac_from_bytes(&data[index * size..(index + 1) * size]))
    }

    #[inline(always)]
    fn naclac_try_from_bytes(data: &[u8]) -> Option<Self> {
        if !T::RAW_BYTES {
            let size = T::naclac_size();
            for index in 0..N {
                T::naclac_try_from_bytes(&data[index * size..(index + 1) * size])?;
            }
        }
        Some(Self::naclac_from_bytes(data))
    }

    #[inline(always)]
    fn naclac_size() -> usize {
        N * T::naclac_size()
    }
}
