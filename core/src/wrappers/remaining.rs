//! `Remaining<T>`: the accounts of an instruction that follow its declared
//! fields, declared as the last field of a `#[derive(Accounts)]` struct. `T`
//! is any `NaclacAccount` wrapper and decides how each account is read:
//! `UncheckedAccount` accepts it as is, and a wrapper such as `Account<X>`
//! validates it when the handler reaches it.

use crate::{
    error::NaclacError,
    prelude::{AccountType, Address, LazyRent, Result},
    wrappers::{NaclacAccount, Owner, ToAddress},
};

/// The checks every remaining account must pass, from the field's
/// `#[account(...)]`.
#[derive(Clone, Copy, Default)]
pub struct RemainingRules {
    pub signer: bool,
    pub mutable: bool,
    pub executable: bool,
    pub rent_exempt: bool,
    pub owner: Option<Address>,
}

/// The checks of a field's data constraints, run on each item once it is read
/// as `T`: the item, the instruction's declared accounts by slot, and the
/// item's slot.
pub type ItemCheck<T> = fn(&T, &[AccountType], usize) -> Result<()>;

/// What reading one item as `T` needs.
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

/// The remaining accounts of an instruction, each read as `T` on access.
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
    /// Wraps the accounts that follow the `first_slot` declared ones, after
    /// checking each against `rules`, in the order a declared field is
    /// checked: signer, writable, executable, owner, rent. The first failure
    /// is returned with that account's slot. Items are read through
    /// `try_from_mut` when `rules.mutable`, and `rules.owner` replaces the
    /// default program-owner check of a typed item. `check` runs on every item
    /// `get` and `iter` read, with `declared` as its accounts.
    ///
    /// # Safety
    ///
    /// `program_id`, `declared` and `views` must stay valid for the whole
    /// instruction, as the `Context` constructor requires of its accounts.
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
                    return Err(NaclacError::ConstraintOwner.err(slot));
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

    /// The accounts as they were passed. Only the rules `new` checks have run
    /// on them; `T`'s own validation and the field's data constraints run
    /// only on the items `get` and `iter` read.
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
        Some(self.loader.load(info, self.slot(index)))
    }

    /// Every item in order, each read as `T` when the iterator reaches it.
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
    /// Reads `info` as `T` with the checks a declared field of type `T` gets:
    /// the owner check the derive emits when `T::PROGRAM_OWNED` (unless the
    /// field's own `owner` already checked it), `T`'s own `try_from`, then the
    /// field's data constraints.
    #[inline(always)]
    fn load(&self, info: &AccountType, slot: usize) -> Result<T> {
        if !self.owner_checked
            && T::PROGRAM_OWNED
            && Owner::program_owner(info) != ToAddress::address(self.program_id)
        {
            return Err(NaclacError::ConstraintOwner.err(slot));
        }
        let item = if self.mutable {
            T::try_from_mut(info, slot)?
        } else {
            T::try_from(info, slot)?
        };
        if let Some(check) = self.check {
            check(&item, self.declared, slot)?;
        }
        Ok(item)
    }
}

/// The iterator of [`Remaining::iter`]. An item that fails to load is an
/// `Err`, and iteration continues with the next account.
pub struct RemainingIter<T> {
    loader: ItemLoader<T>,
    views: &'static [AccountType],
    slot: usize,
}

impl<T: NaclacAccount> Iterator for RemainingIter<T> {
    type Item = Result<T>;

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
        let rules = RemainingRules { owner, ..rules };
        // SAFETY: `views` and `program_id` outlive the call, and the result is dropped.
        unsafe {
            Remaining::<UncheckedAccount>::new(&program_id, &[], views, 3, rules, None, &rent)
        }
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
        super::{ItemCheck, Remaining, RemainingRules},
        crate::{
            error::NaclacError,
            prelude::{
                portable_unchecked_account_tests::account_with, AccountType, Address, LazyRent,
                ProgramError, Result, UncheckedAccount,
            },
            wrappers::Owner,
        },
        alloc::boxed::Box,
    };

    fn leaked(owners: &[u8]) -> &'static [UncheckedAccount] {
        Box::leak(
            owners
                .iter()
                .map(|owner| account_with(false, false, false, *owner))
                .collect::<crate::prelude::Vec<_>>()
                .into_boxed_slice(),
        )
    }

    fn checked_list(
        declared: &[u8],
        owners: &[u8],
        check: Option<ItemCheck<UncheckedAccount>>,
    ) -> Remaining<UncheckedAccount> {
        let program_id: &'static Address = Box::leak(Box::new(Address::default()));
        let declared = leaked(declared);
        // SAFETY: every reference was leaked, so it outlives the list.
        unsafe {
            Remaining::new(
                program_id,
                declared,
                leaked(owners),
                declared.len(),
                RemainingRules::default(),
                check,
                &LazyRent::default(),
            )
        }
        .ok()
        .unwrap()
    }

    fn list(owners: &[u8]) -> Remaining<UncheckedAccount> {
        checked_list(&[1, 2, 3], owners, None)
    }

    /// Accepts an item owned by the same program as the first declared account.
    fn same_owner_as_first(
        item: &UncheckedAccount,
        declared: &[AccountType],
        slot: usize,
    ) -> Result<()> {
        if Owner::program_owner(item) == Owner::program_owner(&declared[0]) {
            Ok(())
        } else {
            Err(NaclacError::Unauthorized.err(slot))
        }
    }

    fn failure(item: Option<Result<UncheckedAccount>>) -> Option<ProgramError> {
        item.unwrap().err()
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

    #[test]
    fn the_item_check_sees_the_declared_accounts_and_fails_at_the_items_slot() {
        let items = checked_list(&[7, 1], &[7, 8, 7], Some(same_owner_as_first));
        assert!(failure(items.get(0)).is_none());
        assert!(failure(items.get(1)) == Some(NaclacError::Unauthorized.err(3)));
        assert!(failure(items.get(2)).is_none());
    }

    #[test]
    fn iter_runs_the_item_check_on_each_item_and_continues_past_a_failure() {
        let items = checked_list(&[7], &[8, 7], Some(same_owner_as_first));
        let results: crate::prelude::Vec<Option<ProgramError>> =
            items.iter().map(|item| item.err()).collect();
        assert!(results == [Some(NaclacError::Unauthorized.err(1)), None]);
    }

    #[test]
    fn the_raw_view_skips_the_item_check() {
        let items = checked_list(&[7], &[8], Some(same_owner_as_first));
        assert!(items.as_slice().len() == 1);
        assert!(failure(items.get(0)).is_some());
    }
}
