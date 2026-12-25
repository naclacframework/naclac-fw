//! The account wrappers `Account<T>` and `InterfaceAccount<T>`, each defined once per
//! account-data layout, the helpers those layouts share, and `Migration<Old, New>`.

pub mod account;
#[cfg(feature = "bytemuck")]
mod data_borrow;
pub mod interface_account;
#[cfg(feature = "bytemuck")]
mod loaded;
#[cfg(any(feature = "bytemuck", feature = "borsh", feature = "wincode"))]
mod migration;

#[cfg(feature = "bytemuck")]
use crate::prelude::NaclacError;
#[cfg(any(feature = "bytemuck", feature = "borsh", feature = "wincode"))]
pub use account::Account;
#[cfg(any(feature = "bytemuck", feature = "borsh", feature = "wincode"))]
pub use interface_account::InterfaceAccount;
#[cfg(feature = "bytemuck")]
pub use loaded::{HoldsBorrow, Loaded};
#[cfg(any(feature = "bytemuck", feature = "borsh", feature = "wincode"))]
pub use migration::{AccountData, Migration};

/// Fails with `ConstraintMut` for an account the transaction passed read-only.
#[cfg(any(feature = "bytemuck", feature = "borsh", feature = "wincode"))]
#[inline(always)]
fn require_writable(
    info: &crate::prelude::UncheckedAccount,
    index: usize,
) -> crate::prelude::Result<()> {
    if info.is_writable() {
        Ok(())
    } else {
        Err(crate::prelude::NaclacError::ConstraintMut.err(index))
    }
}

/// Forgets a serializer error on a failing transaction so its destructor stays out of the binary.
#[cfg(feature = "borsh")]
#[inline(always)]
pub(crate) fn discard_error<E>(error: E) {
    core::mem::forget(error);
}

/// The save of an account this program owned when it was loaded and no longer owns, whose data it
/// can't write. Fails if `write` would change that data, as those changes would be lost. An
/// account without its `discriminator` was wiped or closed, so it has nothing to save.
///
/// Takes `write` as `dyn`, so a program has one copy of this and none of its serializers twice.
#[cfg(any(feature = "borsh", feature = "wincode"))]
#[cold]
#[inline(never)]
pub(crate) fn check_saved(
    info: &crate::prelude::UncheckedAccount,
    discriminator: &[u8],
    index: usize,
    write: &dyn Fn(&mut [u8]) -> crate::prelude::Result<()>,
) -> crate::prelude::Result<()> {
    // SAFETY: nothing below writes to the account.
    let stored = unsafe { info.read_data() }?;
    if !stored.starts_with(discriminator) {
        return Ok(());
    }
    let not_saved = crate::prelude::NaclacError::AccountNotSaved.err(index);
    let layout = core::alloc::Layout::for_value(stored);
    if layout.size() == 0 {
        return Ok(());
    }
    // SAFETY: the layout is not empty.
    let copy = unsafe { alloc::alloc::alloc(layout) };
    if copy.is_null() {
        return Err(not_saved);
    }
    // SAFETY: `copy` is a new allocation of `stored.len()` bytes, filled before it is read.
    let saved = unsafe {
        copy.copy_from_nonoverlapping(stored.as_ptr(), stored.len());
        core::slice::from_raw_parts_mut(copy, stored.len())
    };
    write(saved)?;
    if *saved == *stored {
        Ok(())
    } else {
        Err(not_saved)
    }
}

/// Zeroes bytes between `written` and `loaded_len` inside `unwritten` after a shorter write-back.
#[cfg(any(feature = "borsh", feature = "wincode"))]
#[inline(always)]
pub(crate) fn zero_freed_tail(unwritten: &mut [u8], written: usize, loaded_len: usize) {
    let freed = loaded_len.saturating_sub(written).min(unwritten.len());
    if let Some(bytes) = unwritten.get_mut(..freed) {
        bytes.fill(0);
    }
}

/// Zero-copy account loaded past `Self::DISCRIMINATOR`, checked with `PodValidate`.
#[cfg(feature = "bytemuck")]
pub trait NaclacZeroCopy:
    bytemuck::Pod + bytemuck::Zeroable + crate::wrappers::Discriminator + naclac_pod::PodValidate
{
    /// Enforces `align_of::<Self>() == 1`; every byte-to-`Self` cast path must call this first.
    #[inline(always)]
    fn assert_layout() {
        const {
            assert!(
                core::mem::align_of::<Self>() == 1,
                "a zero-copy account must have alignment 1: build it from naclac-pod types and \
                 plain integers in a `#[repr(C, packed)]` struct, which `#[account]` does",
            );
        }
    }

    #[inline(always)]
    fn load(data: &[u8]) -> crate::prelude::Result<&Self> {
        Self::assert_layout();
        let disc = Self::DISCRIMINATOR;
        let disc_len = disc.len();
        let space = core::mem::size_of::<Self>() + disc_len;
        if data.len() < space {
            return Err(NaclacError::AccountDataTooSmall.err(0));
        }
        if &data[..disc_len] != disc {
            return Err(NaclacError::InvalidAccountDiscriminator.err(0));
        }
        // SAFETY: `T: Pod` allows any bit pattern, `assert_layout` proves align 1, and the size
        // check guarantees `size_of::<Self>()` bytes exist at `disc_len`.
        Ok(unsafe { &*(data.as_ptr().add(disc_len) as *const Self) })
    }

    /// Validates stored bytes after `load`; returns `InvalidAccountData` if malformed.
    #[inline(always)]
    fn check_stored(data: &[u8]) -> crate::prelude::Result<()> {
        let disc_len = Self::DISCRIMINATOR.len();
        Self::validate_bytes(&data[disc_len..disc_len + core::mem::size_of::<Self>()])?;
        Ok(())
    }
}

#[cfg(all(test, any(feature = "borsh", feature = "wincode")))]
#[path = "../../../tests/unit/wrappers/max_len.rs"]
mod max_len_tests;
#[cfg(all(test, any(feature = "borsh", feature = "wincode")))]
#[path = "../../../tests/unit/wrappers/save.rs"]
mod save_tests;
