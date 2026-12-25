//! `Account<T>` (owner-checked typed account) for the borsh layout.

use {
    crate::{
        prelude::{
            Address, BorshDeserialize, BorshSerialize, NaclacError, Result, UncheckedAccount,
        },
        wrappers::{ToAddress, ToUncheckedAccount},
    },
    core::ops::{Deref, DerefMut},
};

/// Borsh-serialized account storing owned `T`; data begins with `T::DISCRIMINATOR`.
pub struct Account<T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator> {
    pub info: UncheckedAccount,
    pub data: T,
    // Private so `Deref` fields on `T` are never shadowed.
    index: usize,
    loaded_len: usize,
}

impl<T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator> Account<T> {
    /// Checks discriminator and deserializes `T`; callers must check owner unless
    /// `T::validate_account` does.
    pub fn try_from(info: &UncheckedAccount, index: usize) -> Result<Self> {
        // SAFETY: decoding only reads the bytes, and copies what it keeps.
        let data = unsafe { info.read_data() }?;
        T::validate_loaded(info, data, index)?;
        let disc_len = T::DISCRIMINATOR.len();
        if data.len() < disc_len {
            return Err(NaclacError::AccountDataTooSmall.err(index));
        }
        if &data[..disc_len] != T::DISCRIMINATOR {
            return Err(NaclacError::InvalidAccountDiscriminator.err(index));
        }

        let mut reader = &data[disc_len..];
        let body_len = reader.len();
        let value = T::deserialize(&mut reader).map_err(|error| {
            crate::wrappers::accounts::discard_error(error);
            NaclacError::DeserializationFailed.err(index)
        })?;
        let loaded_len = body_len - reader.len();

        Ok(Self {
            info: *info,
            data: value,
            index,
            loaded_len,
        })
    }

    /// `try_from` for an account to write to. Fails with `ConstraintMut` if it is read-only.
    #[inline(always)]
    pub fn try_from_mut(info: &UncheckedAccount, index: usize) -> Result<Self> {
        crate::wrappers::accounts::require_writable(info, index)?;
        Self::try_from(info, index)
    }

    /// Runs `f` on the account. This layout holds no borrow of the data between calls, so there
    /// is none to release.
    #[inline(always)]
    pub fn with_borrow_released<R>(&mut self, f: impl FnOnce(&UncheckedAccount) -> R) -> R {
        f(&self.info)
    }

    /// Writes `T::DISCRIMINATOR` and serialized `T` back into account data.
    pub fn exit(&self) -> Result<()> {
        self.write_to(&mut self.info.try_borrow_mut_data()?)
    }

    /// Never inlined, so a program has one serializer per type, which `check_saved` shares.
    #[inline(never)]
    fn write_to(&self, data: &mut [u8]) -> Result<()> {
        if !self.data.within_max_len() {
            return Err(NaclacError::CapacityExceeded.err(self.index));
        }
        let disc_len = T::DISCRIMINATOR.len();
        let (discriminator, mut writer) = data
            .split_at_mut_checked(disc_len)
            .ok_or_else(|| NaclacError::AccountDataTooSmall.err(self.index))?;
        discriminator.copy_from_slice(T::DISCRIMINATOR);
        let body_len = writer.len();
        self.data.serialize(&mut writer).map_err(|error| {
            crate::wrappers::accounts::discard_error(error);
            NaclacError::SerializationFailed.err(self.index)
        })?;
        let written = body_len - writer.len();
        crate::wrappers::accounts::zero_freed_tail(writer, written, self.loaded_len);
        Ok(())
    }

    /// The account with `value` in place of its data, not yet saved. It remembers how far the
    /// stored `T` reaches, so `exit` zeroes what `value` leaves of it.
    pub(in crate::wrappers::accounts) fn replace_with<U>(
        &mut self,
        value: U,
        index: usize,
    ) -> Result<Account<U>>
    where
        U: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator,
    {
        let loaded_end = T::DISCRIMINATOR.len() + self.loaded_len;
        Ok(Account {
            info: self.info,
            data: value,
            index,
            loaded_len: loaded_end.saturating_sub(U::DISCRIMINATOR.len()),
        })
    }
}

impl<T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator> crate::wrappers::Owner
    for Account<T>
{
    fn program_owner(&self) -> Address {
        *self.info.owner
    }
}

impl<T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator> Deref for Account<T> {
    type Target = T;
    fn deref(&self) -> &Self::Target {
        &self.data
    }
}

impl<T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator> DerefMut
    for Account<T>
{
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.data
    }
}

impl<T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator> ToUncheckedAccount
    for Account<T>
{
    fn to_unchecked_account(&self) -> UncheckedAccount {
        self.info
    }
}

impl<T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator>
    crate::wrappers::ToUncheckedAccounts for Account<T>
{
    fn to_unchecked_accounts(&self) -> crate::prelude::Vec<UncheckedAccount> {
        crate::prelude::vec![self.info]
    }
}

impl<T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator> ToAddress
    for Account<T>
{
    fn address(&self) -> Address {
        self.info.address()
    }
}

impl<T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator> Account<T> {
    pub fn sub_lamports(&self, amount: u64) -> Result<()> {
        self.info.sub_lamports(amount)
    }

    pub fn add_lamports(&self, amount: u64) -> Result<()> {
        self.info.add_lamports(amount)
    }

    pub fn address(&self) -> Address {
        self.info.address()
    }
}

impl<'a, T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator>
    crate::wrappers::cpi_handle::ToCpiHandle<'a> for Account<T>
{
    #[inline(always)]
    fn to_cpi_handle(&'a self) -> crate::wrappers::cpi_handle::CpiHandle<'a> {
        crate::wrappers::cpi_handle::ToCpiHandle::to_cpi_handle(&self.info)
    }
}

impl<'a, T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator>
    crate::wrappers::cpi_handle::ToCpiHandleMut<'a> for Account<T>
{
    #[inline(always)]
    fn to_cpi_handle_mut(&'a mut self) -> crate::wrappers::cpi_handle::CpiHandleMut<'a> {
        crate::wrappers::cpi_handle::ToCpiHandleMut::to_cpi_handle_mut(&mut self.info)
    }
}

impl<T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator>
    crate::wrappers::AsRefByteSlice for Account<T>
{
    fn as_ref_byte_slice(&self) -> &[u8] {
        self.info.key.as_ref()
    }
}

impl<T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator>
    crate::wrappers::NaclacAccount for Account<T>
{
    const PROGRAM_OWNED: bool = <T as crate::wrappers::Discriminator>::PROGRAM_OWNED;
    const OWNER_VALIDATED: bool = true;
    const CARRIES_DATA: bool = true;

    #[inline(always)]
    fn stored_bump(&self) -> Option<u8> {
        <T as crate::wrappers::Discriminator>::stored_bump(&self.data)
    }

    #[inline(always)]
    fn store_bump(&mut self, bump: u8) {
        <T as crate::wrappers::Discriminator>::store_bump(&mut self.data, bump)
    }

    type Item = Self;

    #[inline(always)]
    fn into_item(self) -> Self {
        self
    }

    #[inline(always)]
    fn try_from(info: &UncheckedAccount, index: usize) -> Result<Self> {
        Self::try_from(info, index)
    }

    #[inline(always)]
    fn try_from_mut(info: &UncheckedAccount, index: usize) -> Result<Self> {
        Self::try_from(info, index)
    }

    #[inline(always)]
    fn exit(&self, program_id: &crate::prelude::Address) -> Result<()> {
        if *self.info.owner == *program_id {
            self.exit()
        } else if Self::PROGRAM_OWNED {
            crate::wrappers::accounts::check_saved(
                &self.info,
                T::DISCRIMINATOR,
                self.index,
                &|data| self.write_to(data),
            )
        } else {
            Ok(())
        }
    }
}
