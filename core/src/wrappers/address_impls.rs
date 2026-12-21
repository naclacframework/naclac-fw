//! `ToAddress` and `AsRefByteSlice` for the plain types a seed or an address argument is
//! written with.

#[cfg(feature = "pinocchio")]
use crate::prelude::PinocchioAddress;
use {
    super::{AsRefByteSlice, ToAddress},
    crate::prelude::Address,
};

impl ToAddress for Address {
    fn address(&self) -> Address {
        *self
    }
}

/// Panics unless the slice is exactly 32 bytes.
impl ToAddress for &[u8] {
    fn address(&self) -> Address {
        Address::new_from_array(
            (*self)
                .try_into()
                .unwrap_or_else(|_| panic!("ToAddress: a byte slice must be exactly 32 bytes")),
        )
    }
}

/// Compile-time error for any length other than 32.
impl<const N: usize> ToAddress for [u8; N] {
    #[inline(always)]
    fn address(&self) -> Address {
        const { assert!(N == 32, "ToAddress is implemented only for 32-byte arrays") };
        let mut arr = [0u8; 32];
        // SAFETY: `N == 32` is asserted above; copy avoids bounds-check panic formatting.
        unsafe {
            core::ptr::copy_nonoverlapping(self.as_ptr(), arr.as_mut_ptr(), 32);
        }
        Address::new_from_array(arr)
    }
}

impl<T: ToAddress + ?Sized> ToAddress for &T {
    fn address(&self) -> Address {
        T::address(*self)
    }
}

impl AsRefByteSlice for Address {
    fn as_ref_byte_slice(&self) -> &[u8] {
        self.as_ref()
    }
}

#[cfg(feature = "pinocchio")]
impl AsRefByteSlice for PinocchioAddress {
    fn as_ref_byte_slice(&self) -> &[u8] {
        self.as_ref()
    }
}

impl AsRefByteSlice for [u8] {
    fn as_ref_byte_slice(&self) -> &[u8] {
        self
    }
}

impl<const N: usize> AsRefByteSlice for [u8; N] {
    fn as_ref_byte_slice(&self) -> &[u8] {
        self.as_ref()
    }
}

impl AsRefByteSlice for &str {
    fn as_ref_byte_slice(&self) -> &[u8] {
        self.as_bytes()
    }
}

#[cfg(all(feature = "pinocchio", feature = "bytemuck"))]
impl<const MAX: usize> AsRefByteSlice for crate::wrappers::ZcString<'_, MAX> {
    #[inline(always)]
    fn as_ref_byte_slice(&self) -> &[u8] {
        self.as_bytes()
    }
}

#[cfg(not(feature = "pinocchio"))]
impl AsRefByteSlice for crate::prelude::String {
    #[inline(always)]
    fn as_ref_byte_slice(&self) -> &[u8] {
        self.as_bytes()
    }
}

macro_rules! impl_as_ref_byte_slice {
    ($($t:ty),*) => {
        $(
            impl AsRefByteSlice for $t {
                fn as_ref_byte_slice(&self) -> &[u8] {
                    // SAFETY: `self` is a primitive integer, valid for `size_of::<$t>()` bytes.
                    unsafe {
                        core::slice::from_raw_parts(
                            self as *const $t as *const u8,
                            core::mem::size_of::<$t>(),
                        )
                    }
                }
            }
        )*
    };
}

impl_as_ref_byte_slice!(u8, u16, u32, u64, u128, i8, i16, i32, i64, i128);

impl<T: AsRefByteSlice + ?Sized> AsRefByteSlice for &T {
    fn as_ref_byte_slice(&self) -> &[u8] {
        T::as_ref_byte_slice(*self)
    }
}

#[cfg(kani)]
#[path = "../../kani/wrappers/address_impls.rs"]
mod kani_proofs;
