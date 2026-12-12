//! `Remaining<T>`: the accounts of an instruction that follow its declared
//! fields, declared as the last field of a `#[derive(Accounts)]` struct. `T`
//! is any `NaclacAccount` wrapper and decides how each account is read:
//! `UncheckedAccount` accepts it as is, and a wrapper such as `Account<X>`
//! validates it when the handler reaches it.

use {
    crate::{
        error::NaclacError,
        prelude::{AccountType, Address, LazyRent, Result},
        wrappers::{NaclacAccount, Owner, ToAddress},
    },
    core::marker::PhantomData,
};

/// The checks every remaining account must pass, from the field's
/// `#[account(...)]`.
#[derive(Clone, Copy, Default)]
pub struct RemainingRules {
    pub signer: bool,
    pub mutable: bool,
    pub executable: bool,
    pub rent_exempt: bool,
}

/// The remaining accounts of an instruction, each read as `T` on access.
pub struct Remaining<T> {
    program_id: &'static Address,
    views: &'static [AccountType],
    first_slot: usize,
    mutable: bool,
    owner_checked: bool,
    items: PhantomData<fn() -> T>,
}

impl<T> Clone for Remaining<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Remaining<T> {}

impl<T> Remaining<T> {
    /// Wraps the accounts that follow the `first_slot` declared ones, after
    /// checking each against `rules` and, if given, `owner`, in the order a
    /// declared field is checked: signer, writable, executable, owner, rent.
    /// The first failure is returned with that account's slot. Items are read
    /// through `try_from_mut` when `rules.mutable`, and an `owner` replaces the
    /// default program-owner check of a typed item.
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
        rules: RemainingRules,
        owner: Option<Address>,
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
            if let Some(owner) = &owner {
                if Owner::program_owner(view) != ToAddress::address(owner) {
                    return Err(NaclacError::ConstraintOwner.err(slot));
                }
            }
            if rules.rent_exempt && view.lamports()? < rent.minimum_balance(view.data_len()?)? {
                return Err(NaclacError::ConstraintRentExempt.err(slot));
            }
            slot = slot.wrapping_add(1);
        }
        Ok(Self {
            program_id: core::mem::transmute::<&Address, &'static Address>(program_id),
            views: core::mem::transmute::<&[AccountType], &'static [AccountType]>(views),
            first_slot,
            mutable: rules.mutable,
            owner_checked: owner.is_some(),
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
            self.owner_checked,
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
            owner_checked: self.owner_checked,
            items: PhantomData,
        }
    }
}

/// Reads `info` as `T` with the checks a declared field of type `T` gets: the
/// owner check the derive emits when `T::PROGRAM_OWNED` (unless the field's own
/// `owner` already checked it), then `T`'s own `try_from`.
#[inline(always)]
fn load<T: NaclacAccount>(
    program_id: &Address,
    info: &AccountType,
    slot: usize,
    mutable: bool,
    owner_checked: bool,
) -> Result<T> {
    if !owner_checked
        && T::PROGRAM_OWNED
        && Owner::program_owner(info) != ToAddress::address(program_id)
    {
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
    owner_checked: bool,
    items: PhantomData<fn() -> T>,
}

impl<T: NaclacAccount> Iterator for RemainingIter<T> {
    type Item = Result<T>;

    #[inline(always)]
    fn next(&mut self) -> Option<Self::Item> {
        let (info, rest) = self.views.split_first()?;
        let item = load::<T>(
            self.program_id,
            info,
            self.slot,
            self.mutable,
            self.owner_checked,
        );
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
mod tests {
    use {
        super::{Remaining, RemainingRules},
        crate::{
            error::NaclacError,
            prelude::{
                portable_unchecked_account_tests::account_with, Address, LazyRent, ProgramError,
                UncheckedAccount,
            },
        },
    };

    fn first_failure(
        views: &[UncheckedAccount],
        rules: RemainingRules,
        owner: Option<Address>,
    ) -> Option<ProgramError> {
        let program_id = Address::default();
        let rent = LazyRent::default();
        // SAFETY: `views` and `program_id` outlive the call, and the result is dropped.
        unsafe { Remaining::<UncheckedAccount>::new(&program_id, views, 3, rules, owner, &rent) }
            .err()
    }

    fn rules() -> RemainingRules {
        RemainingRules::default()
    }

    #[test]
    fn no_rule_accepts_every_account() {
        let views = [account_with(false, false, false, 1)];
        assert!(first_failure(&views, rules(), None).is_none());
    }

    #[test]
    fn a_signer_rule_names_the_first_account_that_did_not_sign() {
        let views = [
            account_with(true, false, false, 1),
            account_with(false, false, false, 1),
        ];
        let rules = RemainingRules {
            signer: true,
            ..rules()
        };
        assert!(first_failure(&views, rules, None) == Some(NaclacError::ConstraintSigner.err(4)));
    }

    #[test]
    fn a_mut_rule_names_the_first_read_only_account() {
        let views = [
            account_with(false, true, false, 1),
            account_with(false, false, false, 1),
        ];
        let rules = RemainingRules {
            mutable: true,
            ..rules()
        };
        assert!(first_failure(&views, rules, None) == Some(NaclacError::ConstraintMut.err(4)));
    }

    #[test]
    fn an_executable_rule_names_the_first_account_that_is_not() {
        let views = [account_with(false, false, false, 1)];
        let rules = RemainingRules {
            executable: true,
            ..rules()
        };
        assert!(
            first_failure(&views, rules, None) == Some(NaclacError::ConstraintExecutable.err(3))
        );
    }

    #[test]
    fn the_signer_check_comes_before_mut_and_executable() {
        let views = [account_with(false, false, false, 1)];
        let rules = RemainingRules {
            signer: true,
            mutable: true,
            executable: true,
            ..rules()
        };
        assert!(first_failure(&views, rules, None) == Some(NaclacError::ConstraintSigner.err(3)));
    }

    #[test]
    fn an_owner_names_the_first_account_owned_by_someone_else() {
        let owner = Address::new_from_array([7u8; 32]);
        let owned = [account_with(false, false, false, 7)];
        assert!(first_failure(&owned, rules(), Some(owner)).is_none());

        let views = [
            account_with(false, false, false, 7),
            account_with(false, false, false, 8),
        ];
        assert!(
            first_failure(&views, rules(), Some(owner))
                == Some(NaclacError::ConstraintOwner.err(4))
        );
    }
}

#[cfg(test)]
mod list_tests {
    use {
        super::{Remaining, RemainingRules},
        crate::prelude::{
            portable_unchecked_account_tests::account_with, Address, LazyRent, UncheckedAccount,
        },
        alloc::boxed::Box,
    };

    fn list(owners: &[u8]) -> Remaining<UncheckedAccount> {
        let views: &'static [UncheckedAccount] = Box::leak(
            owners
                .iter()
                .map(|owner| account_with(false, false, false, *owner))
                .collect::<crate::prelude::Vec<_>>()
                .into_boxed_slice(),
        );
        let program_id: &'static Address = Box::leak(Box::new(Address::default()));
        // SAFETY: both references were leaked, so they outlive the list.
        unsafe {
            Remaining::new(
                program_id,
                views,
                3,
                RemainingRules::default(),
                None,
                &LazyRent::default(),
            )
        }
        .ok()
        .unwrap()
    }

    fn owner_byte(item: crate::prelude::Result<UncheckedAccount>) -> u8 {
        AsRef::<[u8]>::as_ref(&item.ok().unwrap().owner())[0]
    }

    #[test]
    fn the_length_and_the_raw_accounts_are_what_was_passed() {
        let items = list(&[1, 2, 3]);
        assert!(items.len() == 3 && !items.is_empty());
        assert!(items.as_slice().len() == 3);
        assert!(list(&[]).is_empty());
    }

    #[test]
    fn items_come_back_in_the_order_given() {
        let items = list(&[7, 8, 9]);
        let owners: crate::prelude::Vec<u8> = items.iter().map(owner_byte).collect();
        assert!(owners == [7, 8, 9]);
        assert!(items.iter().len() == 3);
    }

    #[test]
    fn get_returns_one_item_or_none_past_the_end() {
        let items = list(&[7, 8]);
        assert!(owner_byte(items.get(1).unwrap()) == 8);
        assert!(items.get(2).is_none());
    }

    #[test]
    fn an_items_slot_follows_the_declared_accounts() {
        let items = list(&[1, 2, 3]);
        assert!(items.slot(0) == 3 && items.slot(2) == 5);
    }
}
