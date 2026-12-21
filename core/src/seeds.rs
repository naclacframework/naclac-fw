//! The seed types of a PDA: `ConstSeed` for compile-time derivation, and `SeedPart` and
//! `SeedsFor` for the typed seeds of an `#[account]` or `#[derive(Seeds)]`.

use crate::addr::{address_bytes, Address};

/// Const-eval wrapper turning allowed seed types (integers little-endian) into bytes.
pub struct ConstSeed<T>(pub T);

impl<'a> ConstSeed<&'a [u8]> {
    pub const fn bytes(&self) -> &'a [u8] {
        self.0
    }
}

impl<'a, const N: usize> ConstSeed<&'a [u8; N]> {
    pub const fn bytes(&self) -> &'a [u8] {
        self.0
    }
}

impl<const N: usize> ConstSeed<[u8; N]> {
    pub const fn bytes(&self) -> &[u8] {
        &self.0
    }
}

impl<'a> ConstSeed<&'a str> {
    pub const fn bytes(&self) -> &'a [u8] {
        self.0.as_bytes()
    }
}

impl ConstSeed<u8> {
    pub const fn bytes(&self) -> &[u8] {
        core::slice::from_ref(&self.0)
    }
}

impl ConstSeed<Address> {
    pub const fn bytes(&self) -> &[u8] {
        address_bytes(&self.0)
    }
}

macro_rules! const_seed_integer {
    ($($int:ty),* $(,)?) => {
        $(
            impl ConstSeed<$int> {
                pub const fn bytes(&self) -> [u8; core::mem::size_of::<$int>()] {
                    self.0.to_le_bytes()
                }
            }
        )*
    };
}

const_seed_integer!(u16, u32, u64, u128, i8, i16, i32, i64, i128);

/// Marks `Self::seeds(..)` valid for `Account<A>` / `InterfaceAccount<A>`.
#[diagnostic::on_unimplemented(
    message = "Naclac Error: `{Self}` can't give the seeds of an `Account<{A}>`. Use \
               `{A}::seeds(..)` or a `#[derive(Seeds)]` type.",
    label = "not the seeds of `{A}`"
)]
pub trait SeedsFor<A> {
    const VALID: bool;
}

pub trait SeedPart {
    type Held<'a>: AsRef<[u8]>
    where
        Self: 'a;

    const LEN: usize;

    fn hold(&self) -> Self::Held<'_>;

    /// # Safety
    /// `this` must point to a valid, initialized `Self` for `'a` (may be unaligned).
    unsafe fn borrow_seed_part<'a>(this: *const Self) -> impl AsRef<[u8]> + 'a;
}

macro_rules! integer_seed_part {
    ($($int:ty),* $(,)?) => {
        $(
            impl SeedPart for $int {
                type Held<'a> = [u8; core::mem::size_of::<$int>()]
                where
                    Self: 'a;

                const LEN: usize = core::mem::size_of::<$int>();

                #[inline(always)]
                fn hold(&self) -> Self::Held<'_> {
                    self.to_le_bytes()
                }

                #[inline(always)]
                unsafe fn borrow_seed_part<'a>(this: *const Self) -> impl AsRef<[u8]> + 'a {
                    // SAFETY: `this` is valid per caller; `read_unaligned` reads packed fields.
                    unsafe { this.read_unaligned() }.to_le_bytes()
                }
            }
        )*
    };
}

integer_seed_part!(u8, u16, u32, u64, u128, i8, i16, i32, i64, i128);

impl<const N: usize> SeedPart for [u8; N] {
    type Held<'a>
        = &'a [u8; N]
    where
        Self: 'a;

    const LEN: usize = N;

    #[inline(always)]
    fn hold(&self) -> Self::Held<'_> {
        self
    }

    #[inline(always)]
    unsafe fn borrow_seed_part<'a>(this: *const Self) -> impl AsRef<[u8]> + 'a {
        // SAFETY: caller ensures `this` is valid for `'a`; `[u8; N]` has align 1.
        unsafe { &*this }
    }
}

impl SeedPart for Address {
    type Held<'a>
        = &'a [u8; 32]
    where
        Self: 'a;

    const LEN: usize = 32;

    #[inline(always)]
    fn hold(&self) -> Self::Held<'_> {
        address_bytes(self)
    }

    #[inline(always)]
    unsafe fn borrow_seed_part<'a>(this: *const Self) -> impl AsRef<[u8]> + 'a {
        // SAFETY: caller ensures `this` is valid for `'a`; `Address` has align 1.
        address_bytes(unsafe { &*this })
    }
}

#[cfg(test)]
#[path = "../tests/unit/seeds.rs"]
mod tests;
