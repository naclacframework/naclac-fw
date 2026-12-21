//! Maximum Borsh/Wincode serialized sizes and `#[max_len]` bounds checks used by `#[account]`
//! for `SPACE` and write-back validation. `Vec` and `String` omit `SerializedBounds` so size
//! limits must come from `#[max_len(N)]`; unknown sizes fail to compile.

use crate::prelude::Address;

#[diagnostic::on_unimplemented(
    message = "Naclac Error: `{Self}` has no known maximum serialized size",
    label = "no maximum size for this type",
    note = "a `Vec` or `String` field needs `#[max_len(N)]` on the field, and a custom type \
            needs `#[defined_type]`"
)]
pub trait SerializedBounds {
    const MAX_SIZE: usize;

    /// False when a nested `Vec` or `String` exceeds its declared `#[max_len]`.
    fn within_bounds(&self) -> bool;
}

macro_rules! fixed_size {
    ($($ty:ty => $size:expr),* $(,)?) => {
        $(
            impl SerializedBounds for $ty {
                const MAX_SIZE: usize = $size;

                #[inline(always)]
                fn within_bounds(&self) -> bool {
                    true
                }
            }
        )*
    };
}

fixed_size!(
    u8 => 1, i8 => 1, bool => 1,
    u16 => 2, i16 => 2,
    u32 => 4, i32 => 4, f32 => 4,
    u64 => 8, i64 => 8, f64 => 8,
    u128 => 16, i128 => 16,
);

impl SerializedBounds for Address {
    const MAX_SIZE: usize = 32;

    #[inline(always)]
    fn within_bounds(&self) -> bool {
        true
    }
}

impl<T: SerializedBounds, const N: usize> SerializedBounds for [T; N] {
    const MAX_SIZE: usize = N * T::MAX_SIZE;

    #[inline(always)]
    fn within_bounds(&self) -> bool {
        self.iter().all(SerializedBounds::within_bounds)
    }
}

impl<T: SerializedBounds> SerializedBounds for Option<T> {
    const MAX_SIZE: usize = 1 + T::MAX_SIZE;

    #[inline(always)]
    fn within_bounds(&self) -> bool {
        match self {
            Some(value) => value.within_bounds(),
            None => true,
        }
    }
}

/// One-level `#[max_len(A)]` bound for types `naclac-syn` cannot inspect (e.g., aliases).
/// Sizes and checks must match `naclac-syn`'s bounds generator for `String`, `Vec`, and `Option`.
#[diagnostic::on_unimplemented(
    message = "Naclac Error: this `#[max_len]` has more limits than the field has `Vec` or \
               `String` levels to apply them to (`{Self}`)",
    label = "this type takes fewer `#[max_len]` limits"
)]
pub trait MaxLen1<const A: usize> {
    const MAX_SIZE: usize;
    fn within_limits(&self) -> bool;
}

/// [`MaxLen1`] for two levels: `A` for the outer `Vec`, `B` for its elements.
#[diagnostic::on_unimplemented(
    message = "Naclac Error: this `#[max_len]` has more limits than the field has `Vec` or \
               `String` levels to apply them to (`{Self}`)",
    label = "this type takes fewer `#[max_len]` limits"
)]
pub trait MaxLen2<const A: usize, const B: usize> {
    const MAX_SIZE: usize;
    fn within_limits(&self) -> bool;
}

/// [`MaxLen1`] for three levels, outermost first.
#[diagnostic::on_unimplemented(
    message = "Naclac Error: this `#[max_len]` has more limits than the field has `Vec` or \
               `String` levels to apply them to (`{Self}`)",
    label = "this type takes fewer `#[max_len]` limits"
)]
pub trait MaxLen3<const A: usize, const B: usize, const C: usize> {
    const MAX_SIZE: usize;
    fn within_limits(&self) -> bool;
}

impl<const A: usize> MaxLen1<A> for alloc::string::String {
    const MAX_SIZE: usize = 4 + A;

    #[inline(always)]
    fn within_limits(&self) -> bool {
        self.len() <= A
    }
}

impl<T: SerializedBounds, const A: usize> MaxLen1<A> for alloc::vec::Vec<T> {
    const MAX_SIZE: usize = 4 + A * T::MAX_SIZE;

    #[inline(always)]
    fn within_limits(&self) -> bool {
        self.len() <= A && self.iter().all(SerializedBounds::within_bounds)
    }
}

impl<T: MaxLen1<A>, const A: usize> MaxLen1<A> for Option<T> {
    const MAX_SIZE: usize = 1 + T::MAX_SIZE;

    #[inline(always)]
    fn within_limits(&self) -> bool {
        match self {
            Some(value) => value.within_limits(),
            None => true,
        }
    }
}

impl<T: MaxLen1<B>, const A: usize, const B: usize> MaxLen2<A, B> for alloc::vec::Vec<T> {
    const MAX_SIZE: usize = 4 + A * <T as MaxLen1<B>>::MAX_SIZE;

    #[inline(always)]
    fn within_limits(&self) -> bool {
        self.len() <= A && self.iter().all(MaxLen1::within_limits)
    }
}

impl<T: MaxLen2<A, B>, const A: usize, const B: usize> MaxLen2<A, B> for Option<T> {
    const MAX_SIZE: usize = 1 + T::MAX_SIZE;

    #[inline(always)]
    fn within_limits(&self) -> bool {
        match self {
            Some(value) => value.within_limits(),
            None => true,
        }
    }
}

impl<T: MaxLen2<B, C>, const A: usize, const B: usize, const C: usize> MaxLen3<A, B, C>
    for alloc::vec::Vec<T>
{
    const MAX_SIZE: usize = 4 + A * <T as MaxLen2<B, C>>::MAX_SIZE;

    #[inline(always)]
    fn within_limits(&self) -> bool {
        self.len() <= A && self.iter().all(MaxLen2::within_limits)
    }
}

impl<T: MaxLen3<A, B, C>, const A: usize, const B: usize, const C: usize> MaxLen3<A, B, C>
    for Option<T>
{
    const MAX_SIZE: usize = 1 + T::MAX_SIZE;

    #[inline(always)]
    fn within_limits(&self) -> bool {
        match self {
            Some(value) => value.within_limits(),
            None => true,
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/wrappers/serialized_bounds.rs"]
mod tests;
