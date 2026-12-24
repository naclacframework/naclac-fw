//! `Remaining<T>`: trailing instruction accounts validated as `T` on access (`get`/`iter`).

use crate::{
    error::NaclacError,
    prelude::{AccountType, Address, LazyRent, ProgramError, Result},
    wrappers::{NaclacAccount, Owner, ToAddress},
};

/// Per-account checks from the field's `#[account(...)]`.
#[derive(Clone, Copy, Default)]
pub struct RemainingRules {
    pub signer: bool,
    pub mutable: bool,
    pub executable: bool,
    pub rent_exempt: bool,
    pub owner: Option<Address>,
    /// Replaces `ConstraintOwner` when an account has another owner.
    pub owner_error: Option<fn() -> ProgramError>,
}

/// Data constraint check run on each loaded item: `(item, declared_accounts, item_slot)`.
pub type ItemCheck<T> = fn(&T, &[AccountType], usize) -> Result<()>;

struct ItemLoader<T> {
    program_id: &'static Address,
    declared: &'static [AccountType],
    mutable: bool,
    owner_checked: bool,
    check: Option<ItemCheck<T>>,
}

impl<T> Clone for ItemLoader<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for ItemLoader<T> {}

pub struct Remaining<T> {
    loader: ItemLoader<T>,
    views: &'static [AccountType],
    first_slot: usize,
}

impl<T> Clone for Remaining<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Remaining<T> {}

impl<T> Remaining<T> {
    /// Checks `views` in order (signer, writable, executable, owner, rent), returning the first
    /// failure with its slot. `rules.mutable` selects `try_from_mut`; `rules.owner` replaces the
    /// default program-owner check; `check` runs on each `get`/`iter` load.
    ///
    /// # Safety
    ///
    /// `program_id`, `declared`, and `views` must remain valid and unmoved until the instruction
    /// ends because they are stored as `'static` references.
    #[inline(always)]
    pub unsafe fn new(
        program_id: &Address,
        declared: &[AccountType],
        views: &[AccountType],
        first_slot: usize,
        rules: RemainingRules,
        check: Option<ItemCheck<T>>,
        rent: &LazyRent,
    ) -> Result<Self> {
        let mut slot = first_slot;
        for view in views {
            if rules.signer && !view.is_signer() {
                return Err(NaclacError::ConstraintSigner.err(slot));
            }
            if rules.mutable && !view.is_writable() {
                return Err(NaclacError::ConstraintMut.err(slot));
            }
            if rules.executable && !view.is_executable() {
                return Err(NaclacError::ConstraintExecutable.err(slot));
            }
            if let Some(owner) = &rules.owner {
                if Owner::program_owner(view) != ToAddress::address(owner) {
                    return Err(match rules.owner_error {
                        Some(error) => error(),
                        None => NaclacError::ConstraintOwner.err(slot),
                    });
                }
            }
            if rules.rent_exempt && view.lamports()? < rent.minimum_balance(view.data_len()?)? {
                return Err(NaclacError::ConstraintRentExempt.err(slot));
            }
            slot = slot.wrapping_add(1);
        }
        Ok(Self {
            loader: ItemLoader {
                program_id: core::mem::transmute::<&Address, &'static Address>(program_id),
                declared: core::mem::transmute::<&[AccountType], &'static [AccountType]>(declared),
                mutable: rules.mutable,
                owner_checked: rules.owner.is_some(),
                check,
            },
            views: core::mem::transmute::<&[AccountType], &'static [AccountType]>(views),
            first_slot,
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

    /// Raw views; only `rules` ran in `new`, while `T` checks and `check` run on `get`/`iter`.
    #[inline(always)]
    pub fn as_slice(&self) -> &'static [AccountType] {
        self.views
    }

    /// Instruction account index of item `index`.
    #[inline(always)]
    pub fn slot(&self, index: usize) -> usize {
        self.first_slot.wrapping_add(index)
    }
}

impl<T: NaclacAccount> Remaining<T> {
    #[inline(always)]
    pub fn get(&self, index: usize) -> Option<Result<T::Item>> {
        let info = self.views.get(index)?;
        Some(self.loader.load(info, self.slot(index)))
    }

    #[inline(always)]
    pub fn iter(&self) -> RemainingIter<T> {
        RemainingIter {
            loader: self.loader,
            views: self.views,
            slot: self.first_slot,
        }
    }
}

impl<T: NaclacAccount> ItemLoader<T> {
    /// Checks `T::PROGRAM_OWNED` (unless `owner_checked`), runs `T::try_from[_mut]`, then `check`.
    #[inline(always)]
    fn load(&self, info: &AccountType, slot: usize) -> Result<T::Item> {
        if !self.owner_checked
            && T::PROGRAM_OWNED
            && Owner::program_owner(info) != ToAddress::address(self.program_id)
        {
            return Err(NaclacError::ConstraintOwner.err(slot));
        }
        let mut item = if self.mutable {
            T::try_from_mut(info, slot)?
        } else {
            T::try_from(info, slot)?
        };
        if let Some(check) = self.check {
            if let Err(error) = check(&item, self.declared, slot) {
                // SAFETY: `item` is not used again.
                unsafe { item.discard() };
                return Err(error);
            }
        }
        Ok(item.into_item())
    }
}

/// Yields `Err` per item that fails to load and continues with the next account.
pub struct RemainingIter<T> {
    loader: ItemLoader<T>,
    views: &'static [AccountType],
    slot: usize,
}

impl<T: NaclacAccount> Iterator for RemainingIter<T> {
    type Item = Result<T::Item>;

    #[inline(always)]
    fn next(&mut self) -> Option<Self::Item> {
        let (info, rest) = self.views.split_first()?;
        let item = self.loader.load(info, self.slot);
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

#[cfg(test)]
#[path = "../../tests/unit/wrappers/remaining.rs"]
mod tests;
