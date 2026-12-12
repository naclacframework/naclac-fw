//! `Remaining<T>`: the accounts of an instruction that follow its declared
//! fields, declared as the last field of a `#[derive(Accounts)]` struct. `T`
//! is any `NaclacAccount` wrapper and decides how each account is read:
//! `UncheckedAccount` accepts it as is, and a wrapper such as `Account<X>`
//! validates it when the handler reaches it.

use {
    crate::{
        error::NaclacError,
        prelude::{AccountType, Address, Result},
        wrappers::{NaclacAccount, Owner, ToAddress},
    },
    core::marker::PhantomData,
};

/// The remaining accounts of an instruction, each read as `T` on access.
pub struct Remaining<T> {
    program_id: &'static Address,
    views: &'static [AccountType],
    first_slot: usize,
    mutable: bool,
    items: PhantomData<fn() -> T>,
}

impl<T> Clone for Remaining<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Remaining<T> {}

impl<T> Remaining<T> {
    /// Wraps the accounts that follow the `first_slot` declared ones. With
    /// `mutable`, an account that is not writable is `ConstraintMut` at its
    /// slot, and items are read through `try_from_mut`.
    ///
    /// # Safety
    ///
    /// `program_id` and `views` must stay valid for the whole instruction, as
    /// the `Context` constructor requires of its accounts.
    #[inline(always)]
    pub unsafe fn new(
        program_id: &Address,
        views: &[AccountType],
        first_slot: usize,
        mutable: bool,
    ) -> Result<Self> {
        if mutable {
            let mut slot = first_slot;
            for view in views {
                if !view.is_writable() {
                    return Err(NaclacError::ConstraintMut.err(slot));
                }
                slot = slot.wrapping_add(1);
            }
        }
        Ok(Self {
            program_id: core::mem::transmute::<&Address, &'static Address>(program_id),
            views: core::mem::transmute::<&[AccountType], &'static [AccountType]>(views),
            first_slot,
            mutable,
            items: PhantomData,
        })
    }

    #[inline(always)]
    pub fn len(&self) -> usize {
        self.views.len()
    }

    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.views.is_empty()
    }

    /// The accounts as they were passed, with no validation.
    #[inline(always)]
    pub fn as_slice(&self) -> &'static [AccountType] {
        self.views
    }

    /// The position in the instruction's account list of item `index`: the
    /// error index an item's own loader is given.
    #[inline(always)]
    pub fn slot(&self, index: usize) -> usize {
        self.first_slot.wrapping_add(index)
    }
}

impl<T: NaclacAccount> Remaining<T> {
    /// Item `index` read as `T`, or `None` past the end.
    #[inline(always)]
    pub fn get(&self, index: usize) -> Option<Result<T>> {
        let info = self.views.get(index)?;
        Some(load::<T>(
            self.program_id,
            info,
            self.slot(index),
            self.mutable,
        ))
    }

    /// Every item in order, each read as `T` when the iterator reaches it.
    #[inline(always)]
    pub fn iter(&self) -> RemainingIter<T> {
        RemainingIter {
            program_id: self.program_id,
            views: self.views,
            slot: self.first_slot,
            mutable: self.mutable,
            items: PhantomData,
        }
    }
}

/// Reads `info` as `T` with the checks a declared field of type `T` gets: the
/// owner check the derive emits when `T::PROGRAM_OWNED`, then `T`'s own
/// `try_from`.
#[inline(always)]
fn load<T: NaclacAccount>(
    program_id: &Address,
    info: &AccountType,
    slot: usize,
    mutable: bool,
) -> Result<T> {
    if T::PROGRAM_OWNED && Owner::program_owner(info) != ToAddress::address(program_id) {
        return Err(NaclacError::ConstraintOwner.err(slot));
    }
    if mutable {
        T::try_from_mut(info, slot)
    } else {
        T::try_from(info, slot)
    }
}

/// The iterator of [`Remaining::iter`]. An item that fails to load is an
/// `Err`, and iteration continues with the next account.
pub struct RemainingIter<T> {
    program_id: &'static Address,
    views: &'static [AccountType],
    slot: usize,
    mutable: bool,
    items: PhantomData<fn() -> T>,
}

impl<T: NaclacAccount> Iterator for RemainingIter<T> {
    type Item = Result<T>;

    #[inline(always)]
    fn next(&mut self) -> Option<Self::Item> {
        let (info, rest) = self.views.split_first()?;
        let item = load::<T>(self.program_id, info, self.slot, self.mutable);
        self.views = rest;
        self.slot = self.slot.wrapping_add(1);
        Some(item)
    }

    #[inline(always)]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.views.len(), Some(self.views.len()))
    }
}

impl<T: NaclacAccount> ExactSizeIterator for RemainingIter<T> {}
