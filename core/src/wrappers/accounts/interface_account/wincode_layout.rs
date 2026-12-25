//! `InterfaceAccount<T>` (typed account accepting any of several owners) for the wincode layout.

use {
    crate::{
        prelude::{Address, NaclacError, Result, UncheckedAccount},
        wrappers::{ToAddress, ToUncheckedAccount},
    },
    core::ops::{Deref, DerefMut},
};

pub struct InterfaceAccount<
    T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
        + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
        + crate::wrappers::Discriminator,
> {
    pub info: UncheckedAccount,
    pub data: T,
    index: usize,
    loaded_len: usize,
}

impl<
        T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
            + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
            + crate::wrappers::Discriminator
            + crate::wrappers::ValidateInterfaceLayout,
    > InterfaceAccount<T>
{
    pub fn try_from(info: &UncheckedAccount, index: usize) -> Result<Self> {
        super::owner_check::check_interface_owner::<T>(info).map_err(|e| e.err(index))?;
        // SAFETY: decoding only reads the bytes, and copies what it keeps.
        let raw = unsafe { info.read_data() }?;
        let disc_len = T::DISCRIMINATOR.len();
        if raw.len() < disc_len {
            return Err(NaclacError::AccountDataTooSmall.err(index));
        }
        if &raw[..disc_len] != T::DISCRIMINATOR {
            return Err(NaclacError::InvalidAccountDiscriminator.err(index));
        }
        T::validate_interface_layout(&raw[disc_len..]).map_err(|e| e.err(index))?;

        let mut reader = &raw[disc_len..];
        let body_len = reader.len();
        let data = crate::prelude::wincode::config::deserialize_from(
            &mut reader,
            crate::wincode_config::CONFIG,
        )
        .map_err(|_| NaclacError::DeserializationFailed.err(index))?;
        let loaded_len = body_len - reader.len();

        Ok(Self {
            info: *info,
            data,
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

    pub fn reload(&mut self) -> Result<()> {
        super::owner_check::check_interface_owner::<T>(&self.info)
            .map_err(|e| e.err(self.index))?;
        // SAFETY: decoding only reads the bytes, and copies what it keeps.
        let raw = unsafe { self.info.read_data() }?;
        let disc_len = T::DISCRIMINATOR.len();
        if raw.len() < disc_len {
            return Err(NaclacError::AccountDataTooSmall.err(self.index));
        }
        if &raw[..disc_len] != T::DISCRIMINATOR {
            return Err(NaclacError::InvalidAccountDiscriminator.err(self.index));
        }
        T::validate_interface_layout(&raw[disc_len..]).map_err(|e| e.err(self.index))?;

        let mut reader = &raw[disc_len..];
        let body_len = reader.len();
        self.data = crate::prelude::wincode::config::deserialize_from(
            &mut reader,
            crate::wincode_config::CONFIG,
        )
        .map_err(|_| NaclacError::DeserializationFailed.err(self.index))?;
        self.loaded_len = body_len - reader.len();
        Ok(())
    }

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
        crate::prelude::wincode::config::serialize_into(
            &mut writer,
            &self.data,
            crate::wincode_config::CONFIG,
        )
        .map_err(|_| NaclacError::SerializationFailed.err(self.index))?;
        let written = body_len - writer.len();
        crate::wrappers::accounts::zero_freed_tail(writer, written, self.loaded_len);
        Ok(())
    }
}

impl<
        T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
            + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
            + crate::wrappers::Discriminator,
    > crate::wrappers::Owner for InterfaceAccount<T>
{
    fn program_owner(&self) -> Address {
        crate::wrappers::Owner::program_owner(&self.info)
    }
}

impl<
        T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
            + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
            + crate::wrappers::Discriminator,
    > Deref for InterfaceAccount<T>
{
    type Target = T;
    fn deref(&self) -> &Self::Target {
        &self.data
    }
}

impl<
        T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
            + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
            + crate::wrappers::Discriminator,
    > DerefMut for InterfaceAccount<T>
{
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.data
    }
}

impl<
        T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
            + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
            + crate::wrappers::Discriminator,
    > ToUncheckedAccount for InterfaceAccount<T>
{
    fn to_unchecked_account(&self) -> UncheckedAccount {
        self.info
    }
}

#[cfg(not(feature = "pinocchio"))]
impl<
        T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
            + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
            + crate::wrappers::Discriminator,
    > crate::wrappers::ToUncheckedAccounts for InterfaceAccount<T>
{
    fn to_unchecked_accounts(&self) -> crate::prelude::Vec<UncheckedAccount> {
        crate::prelude::vec![self.info]
    }
}

impl<
        T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
            + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
            + crate::wrappers::Discriminator,
    > ToAddress for InterfaceAccount<T>
{
    fn address(&self) -> Address {
        self.info.address()
    }
}

impl<
        T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
            + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
            + crate::wrappers::Discriminator,
    > InterfaceAccount<T>
{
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

impl<
        'a,
        T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
            + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
            + crate::wrappers::Discriminator,
    > crate::wrappers::cpi_handle::ToCpiHandle<'a> for InterfaceAccount<T>
{
    #[inline(always)]
    fn to_cpi_handle(&'a self) -> crate::wrappers::cpi_handle::CpiHandle<'a> {
        crate::wrappers::cpi_handle::ToCpiHandle::to_cpi_handle(&self.info)
    }
}

impl<
        'a,
        T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
            + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
            + crate::wrappers::Discriminator,
    > crate::wrappers::cpi_handle::ToCpiHandleMut<'a> for InterfaceAccount<T>
{
    #[inline(always)]
    fn to_cpi_handle_mut(&'a mut self) -> crate::wrappers::cpi_handle::CpiHandleMut<'a> {
        crate::wrappers::cpi_handle::ToCpiHandleMut::to_cpi_handle_mut(&mut self.info)
    }
}

impl<
        T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
            + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
            + crate::wrappers::Discriminator,
    > crate::wrappers::AsRefByteSlice for InterfaceAccount<T>
{
    fn as_ref_byte_slice(&self) -> &[u8] {
        #[cfg(feature = "pinocchio")]
        {
            self.info.view.address().as_ref()
        }
        #[cfg(not(feature = "pinocchio"))]
        {
            self.info.key.as_ref()
        }
    }
}

impl<
        T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
            + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
            + crate::wrappers::Discriminator
            + crate::wrappers::ValidateInterfaceLayout,
    > crate::wrappers::NaclacAccount for InterfaceAccount<T>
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
        if crate::wrappers::Owner::program_owner(&self.info) == *program_id {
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
