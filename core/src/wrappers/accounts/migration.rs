//! `Migration<Old, New>`: an account an instruction upgrades from one `#[account]` type to
//! another. The same on every layout; each layout's `Account::replace_with` stores the new value.

#[cfg(feature = "bytemuck")]
use crate::wrappers::NaclacZeroCopy;
#[cfg(not(feature = "pinocchio"))]
use crate::wrappers::ToUncheckedAccounts;
#[cfg(feature = "wincode")]
use crate::{
    prelude::wincode::{SchemaReadOwned, SchemaWrite},
    wincode_config::Config,
    wrappers::Discriminator,
};
#[cfg(feature = "borsh")]
use crate::{
    prelude::{BorshDeserialize, BorshSerialize},
    wrappers::Discriminator,
};
use {
    crate::{
        prelude::{Address, NaclacError, Result, UncheckedAccount},
        wrappers::{
            Account, AsRefByteSlice, CpiHandle, CpiHandleMut, NaclacAccount, Owner, ToAddress,
            ToCpiHandle, ToCpiHandleMut, ToUncheckedAccount,
        },
    },
    core::ops::Deref,
};

/// What `Account<T>` needs of its `T` on the program's layout.
#[cfg(feature = "bytemuck")]
pub trait AccountData: NaclacZeroCopy {}
#[cfg(feature = "bytemuck")]
impl<T: NaclacZeroCopy> AccountData for T {}

/// What `Account<T>` needs of its `T` on the program's layout.
#[cfg(feature = "borsh")]
pub trait AccountData: BorshDeserialize + BorshSerialize + Discriminator {}
#[cfg(feature = "borsh")]
impl<T: BorshDeserialize + BorshSerialize + Discriminator> AccountData for T {}

/// What `Account<T>` needs of its `T` on the program's layout.
#[cfg(feature = "wincode")]
pub trait AccountData:
    SchemaReadOwned<Config, Dst = Self> + SchemaWrite<Config, Src = Self> + Discriminator + Sized
{
}
#[cfg(feature = "wincode")]
impl<T> AccountData for T where
    T: SchemaReadOwned<Config, Dst = T> + SchemaWrite<Config, Src = T> + Discriminator
{
}

/// The stack frame of one SBF function, which has to hold the new value while it is built.
const STACK_FRAME: usize = 4096;

/// True when no account data can start with both discriminators.
const fn distinguishable(left: &[u8], right: &[u8]) -> bool {
    let shorter = if left.len() < right.len() {
        left.len()
    } else {
        right.len()
    };
    let mut position = 0;
    while position < shorter {
        if left[position] != right[position] {
            return true;
        }
        position += 1;
    }
    false
}

enum State<Old: AccountData, New: AccountData> {
    Old(Account<Old>),
    New(Account<New>),
}

/// An account loaded and checked as `Old`, which the handler must turn into `New` with
/// [`migrate`](Migration::migrate). Derefs to `Old` until then.
///
/// `#[derive(Accounts)]` resizes the account with `realloc::payer`, and fails the instruction
/// when the handler returns without having migrated it.
pub struct Migration<Old: AccountData, New: AccountData> {
    state: State<Old, New>,
    index: usize,
}

impl<Old: AccountData, New: AccountData> Migration<Old, New> {
    /// Compile-time checks on the pair of types.
    #[doc(hidden)]
    pub const VALID_TYPES: () = {
        assert!(
            Old::PROGRAM_OWNED && New::PROGRAM_OWNED,
            "Naclac Error: both types of a `Migration` must be `#[account]` types of this \
             program, not accounts another program owns."
        );
        assert!(
            distinguishable(Old::DISCRIMINATOR, New::DISCRIMINATOR),
            "Naclac Error: the two types of a `Migration` need discriminators that differ and \
             don't start with each other, or old and new accounts look the same."
        );
        assert!(
            core::mem::size_of::<New>() < STACK_FRAME,
            "Naclac Error: the new type of this `Migration` does not fit the 4 KB stack, so a \
             handler can't build it. Make the type smaller."
        );
    };

    fn load(info: &UncheckedAccount, index: usize) -> Result<Self> {
        let () = Self::VALID_TYPES;
        Ok(Self {
            state: State::Old(<Account<Old> as NaclacAccount>::try_from_mut(info, index)?),
            index,
        })
    }

    /// Replaces the old value with `value` and returns the account as `New`. A second call fails
    /// with `AccountAlreadyMigrated`.
    ///
    /// On Borsh and Wincode the new value is saved after the handler, as for any `Account`. A
    /// handler that gives the account to another program must first call `exit` on the result, or
    /// the instruction fails with `AccountNotSaved`.
    pub fn migrate(&mut self, value: New) -> Result<&mut Account<New>> {
        let State::Old(old) = &mut self.state else {
            return Err(NaclacError::AccountAlreadyMigrated.err(self.index));
        };
        self.state = State::New(old.replace_with(value, self.index)?);
        match &mut self.state {
            State::New(new) => Ok(new),
            State::Old(_) => Err(NaclacError::AccountNotMigrated.err(self.index)),
        }
    }

    /// Fails unless the account was migrated.
    #[doc(hidden)]
    pub fn check_migrated(&self) -> Result<()> {
        match self.state {
            State::Old(_) => Err(NaclacError::AccountNotMigrated.err(self.index)),
            State::New(_) => Ok(()),
        }
    }

    pub fn sub_lamports(&self, amount: u64) -> Result<()> {
        self.to_unchecked_account().sub_lamports(amount)
    }

    pub fn add_lamports(&self, amount: u64) -> Result<()> {
        self.to_unchecked_account().add_lamports(amount)
    }

    pub fn address(&self) -> Address {
        self.to_unchecked_account().address()
    }
}

#[cold]
#[inline(never)]
fn read_after_migrate() -> ! {
    panic!(
        "Naclac Error: this account is already migrated, so its old fields are gone. Read them \
         before calling `migrate`."
    )
}

/// Fails if an account given to another program still holds an `Old`: the migration was not saved.
#[cfg(not(feature = "bytemuck"))]
#[cold]
#[inline(never)]
fn check_not_old<Old: AccountData>(info: &UncheckedAccount, index: usize) -> Result<()> {
    // SAFETY: nothing below writes to the account.
    if unsafe { info.read_data() }?.starts_with(Old::DISCRIMINATOR) {
        Err(NaclacError::AccountNotSaved.err(index))
    } else {
        Ok(())
    }
}

impl<Old: AccountData, New: AccountData> Deref for Migration<Old, New> {
    type Target = Old;

    /// Panics once the account is migrated.
    #[inline(always)]
    fn deref(&self) -> &Old {
        match &self.state {
            State::Old(old) => old,
            State::New(_) => read_after_migrate(),
        }
    }
}

impl<Old: AccountData, New: AccountData> ToUncheckedAccount for Migration<Old, New> {
    #[inline(always)]
    fn to_unchecked_account(&self) -> UncheckedAccount {
        match &self.state {
            State::Old(old) => old.info,
            State::New(new) => new.info,
        }
    }
}

#[cfg(not(feature = "pinocchio"))]
impl<Old: AccountData, New: AccountData> ToUncheckedAccounts for Migration<Old, New> {
    fn to_unchecked_accounts(&self) -> crate::prelude::Vec<UncheckedAccount> {
        crate::prelude::vec![self.to_unchecked_account()]
    }
}

impl<Old: AccountData, New: AccountData> Owner for Migration<Old, New> {
    #[inline(always)]
    fn program_owner(&self) -> Address {
        Owner::program_owner(&self.to_unchecked_account())
    }
}

impl<Old: AccountData, New: AccountData> ToAddress for Migration<Old, New> {
    #[inline(always)]
    fn address(&self) -> Address {
        self.to_unchecked_account().address()
    }
}

impl<Old: AccountData, New: AccountData> AsRefByteSlice for Migration<Old, New> {
    #[inline(always)]
    fn as_ref_byte_slice(&self) -> &[u8] {
        match &self.state {
            State::Old(old) => old.as_ref_byte_slice(),
            State::New(new) => new.as_ref_byte_slice(),
        }
    }
}

impl<'a, Old: AccountData, New: AccountData> ToCpiHandle<'a> for Migration<Old, New> {
    #[inline(always)]
    fn to_cpi_handle(&'a self) -> CpiHandle<'a> {
        match &self.state {
            State::Old(old) => old.to_cpi_handle(),
            State::New(new) => new.to_cpi_handle(),
        }
    }
}

impl<'a, Old: AccountData, New: AccountData> ToCpiHandleMut<'a> for Migration<Old, New> {
    #[inline(always)]
    fn to_cpi_handle_mut(&'a mut self) -> CpiHandleMut<'a> {
        match &mut self.state {
            State::Old(old) => old.to_cpi_handle_mut(),
            State::New(new) => new.to_cpi_handle_mut(),
        }
    }
}

impl<Old: AccountData, New: AccountData> NaclacAccount for Migration<Old, New> {
    const PROGRAM_OWNED: bool = true;
    const OWNER_VALIDATED: bool = true;
    const CARRIES_DATA: bool = true;
    const MIGRATES: bool = true;

    type Item = Self;

    #[inline(always)]
    fn into_item(self) -> Self {
        self
    }

    #[inline(always)]
    fn try_from(info: &UncheckedAccount, index: usize) -> Result<Self> {
        Self::load(info, index)
    }

    #[inline(always)]
    fn held_data(&self) -> Option<&[u8]> {
        match &self.state {
            State::Old(old) => old.held_data(),
            State::New(new) => new.held_data(),
        }
    }

    #[inline(always)]
    fn stored_bump(&self) -> Option<u8> {
        match &self.state {
            State::Old(old) => NaclacAccount::stored_bump(old),
            State::New(new) => NaclacAccount::stored_bump(new),
        }
    }

    /// Writes only to a migrated account: the old value is about to be replaced.
    #[inline(always)]
    fn store_bump(&mut self, bump: u8) {
        if let State::New(new) = &mut self.state {
            NaclacAccount::store_bump(new, bump);
        }
    }

    #[inline(always)]
    fn exit(&self, program_id: &Address) -> Result<()> {
        let State::New(new) = &self.state else {
            return Err(NaclacError::AccountNotMigrated.err(self.index));
        };
        #[cfg(not(feature = "bytemuck"))]
        if self.program_owner() != *program_id {
            check_not_old::<Old>(&new.info, self.index)?;
        }
        NaclacAccount::exit(new, program_id)
    }
}

#[cfg(kani)]
#[path = "../../../kani/wrappers/migration.rs"]
mod kani_proofs;

#[cfg(test)]
#[path = "../../../tests/unit/wrappers/migration.rs"]
mod tests;
