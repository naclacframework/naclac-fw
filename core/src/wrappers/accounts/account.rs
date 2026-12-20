// ===========================================================================
// wrappers/accounts/account.rs — the unified Account<T>
// ===========================================================================

//! `Account<T>` is naclac's one account-wrapper name, with one definition per
//! account-data layout feature; `naclac-core` requires exactly one of them:
//!
//! - `borsh` (Solana runtime only): owns a Borsh-deserialized copy of `T`.
//! - `wincode`: owns a wincode-deserialized copy of `T`.
//! - `bytemuck`: caches a raw pointer directly into the account's own data
//!   buffer (zero-copy).

// ===========================================================================
// Borsh branch — owns a deserialized copy of T
// ===========================================================================

#[cfg(feature = "borsh")]
use crate::prelude::{
    Address, BorshDeserialize, BorshSerialize, NaclacError, Result, UncheckedAccount,
};
#[cfg(feature = "borsh")]
use crate::wrappers::{ToAddress, ToUncheckedAccount};
#[cfg(feature = "borsh")]
use core::ops::{Deref, DerefMut};

/// Wrapper for Borsh-serialized accounts (The "Borsh Aspect").
///
/// This struct is used in standard Solana programs to handle automatic
/// deserialization and serialization of account data using Borsh.
///
/// The account data starts with `T::DISCRIMINATOR` (8 bytes unless the
/// account declares a custom one).
#[cfg(feature = "borsh")]
#[derive(Clone)]
pub struct Account<T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator> {
    pub info: UncheckedAccount,
    pub data: T,
    // Deliberately private — a `pub` field here would sit in the same
    // field-resolution namespace as `T`'s own fields (reached only via
    // `Deref`), so any field of `T` sharing this name would be silently
    // shadowed by this bookkeeping field instead (Rust resolves the outer
    // type's own fields before falling through to `Deref`).
    index: usize,
    loaded_len: usize,
}

#[cfg(feature = "borsh")]
impl<T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator> Account<T> {
    /// Deserializes the account data into the inner type, validating the
    /// discriminator before skipping it. Without this check, two different
    /// `#[account]` types owned by the same program are indistinguishable to
    /// this wrapper — a same-program account of the wrong type would silently
    /// be reinterpreted as `T` via raw Borsh deserialization.
    ///
    /// Does not check the account's owner unless `T::validate_account` does.
    /// A caller outside `#[derive(Accounts)]` must check the owner itself.
    pub fn try_from(info: &UncheckedAccount, index: usize) -> Result<Self> {
        T::validate_account(info, index)?;
        let data = info.try_borrow_data()?;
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
            super::discard_error(error);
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

    /// On the non-pinocchio (Borsh) path, `try_from_mut` is identical to `try_from`.
    /// The discriminator check savings only apply in the pinocchio zero-copy path.
    #[inline(always)]
    pub fn try_from_mut(info: &UncheckedAccount, index: usize) -> Result<Self> {
        Self::try_from(info, index)
    }

    /// Serializes the inner type back into the account data, (re-)writing the
    /// discriminator before it. Re-stamping the discriminator on every
    /// exit keeps this symmetric with `try_from`'s validation and matches the
    /// macro-generated `try_serialize` for `#[account]` Borsh types.
    pub fn exit(&self) -> Result<()> {
        if !self.data.within_max_len() {
            return Err(NaclacError::CapacityExceeded.err(self.index));
        }
        let mut data = self.info.try_borrow_mut_data()?;
        let disc_len = T::DISCRIMINATOR.len();
        let (discriminator, mut writer) = data
            .split_at_mut_checked(disc_len)
            .ok_or_else(|| NaclacError::AccountDataTooSmall.err(self.index))?;
        discriminator.copy_from_slice(T::DISCRIMINATOR);
        let body_len = writer.len();
        self.data.serialize(&mut writer).map_err(|error| {
            super::discard_error(error);
            NaclacError::SerializationFailed.err(self.index)
        })?;
        let written = body_len - writer.len();
        super::zero_freed_tail(writer, written, self.loaded_len);
        Ok(())
    }
}

#[cfg(feature = "borsh")]
impl<T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator> crate::wrappers::Owner
    for Account<T>
{
    fn program_owner(&self) -> Address {
        *self.info.owner
    }
}

#[cfg(feature = "borsh")]
impl<T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator> Deref for Account<T> {
    type Target = T;
    fn deref(&self) -> &Self::Target {
        &self.data
    }
}

#[cfg(feature = "borsh")]
impl<T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator> DerefMut
    for Account<T>
{
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.data
    }
}

#[cfg(feature = "borsh")]
impl<T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator> ToUncheckedAccount
    for Account<T>
{
    fn to_unchecked_account(&self) -> UncheckedAccount {
        self.info
    }
}

#[cfg(feature = "borsh")]
impl<T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator>
    crate::wrappers::ToUncheckedAccounts for Account<T>
{
    fn to_unchecked_accounts(&self) -> crate::prelude::Vec<UncheckedAccount> {
        crate::prelude::vec![self.info]
    }
}

#[cfg(feature = "borsh")]
impl<T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator> ToAddress
    for Account<T>
{
    fn address(&self) -> Address {
        self.info.address()
    }
}

#[cfg(feature = "borsh")]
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

#[cfg(feature = "borsh")]
impl<'a, T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator>
    crate::wrappers::cpi_handle::ToCpiHandle<'a> for Account<T>
{
    #[inline(always)]
    fn to_cpi_handle(&'a self) -> crate::wrappers::cpi_handle::CpiHandle<'a> {
        crate::wrappers::cpi_handle::ToCpiHandle::to_cpi_handle(&self.info)
    }
}

#[cfg(feature = "borsh")]
impl<'a, T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator>
    crate::wrappers::cpi_handle::ToCpiHandleMut<'a> for Account<T>
{
    #[inline(always)]
    fn to_cpi_handle_mut(&'a mut self) -> crate::wrappers::cpi_handle::CpiHandleMut<'a> {
        crate::wrappers::cpi_handle::ToCpiHandleMut::to_cpi_handle_mut(&mut self.info)
    }
}

#[cfg(feature = "borsh")]
impl<T: BorshDeserialize + BorshSerialize + crate::wrappers::Discriminator>
    crate::wrappers::AsRefByteSlice for Account<T>
{
    fn as_ref_byte_slice(&self) -> &[u8] {
        self.info.key.as_ref()
    }
}

#[cfg(feature = "borsh")]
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

    #[inline(always)]
    fn try_from(info: &UncheckedAccount, index: usize) -> Result<Self> {
        Self::try_from(info, index)
    }

    #[inline(always)]
    fn try_from_mut(info: &UncheckedAccount, index: usize) -> Result<Self> {
        Self::try_from_mut(info, index)
    }

    #[inline(always)]
    fn exit(&self, program_id: &crate::prelude::Address) -> Result<()> {
        if *self.info.owner == *program_id {
            self.exit()
        } else {
            Ok(())
        }
    }
}

// ===========================================================================
// Wincode branch — owns a deserialized copy of T
// ===========================================================================

#[cfg(feature = "wincode")]
use crate::prelude::{Address, NaclacError, Result, UncheckedAccount};
#[cfg(feature = "wincode")]
use crate::wrappers::{ToAddress, ToUncheckedAccount};
#[cfg(feature = "wincode")]
use core::ops::{Deref, DerefMut};

#[cfg(feature = "wincode")]
#[derive(Clone)]
pub struct Account<
    T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
        + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
        + crate::wrappers::Discriminator,
> {
    pub info: UncheckedAccount,
    pub data: T,
    index: usize,
    loaded_len: usize,
}

#[cfg(feature = "wincode")]
impl<
        T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
            + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
            + crate::wrappers::Discriminator,
    > Account<T>
{
    /// Does not check the account's owner unless `T::validate_account` does.
    /// A caller outside `#[derive(Accounts)]` must check the owner itself.
    pub fn try_from(info: &UncheckedAccount, index: usize) -> Result<Self> {
        T::validate_account(info, index)?;
        let data = info.try_borrow_data()?;
        let disc_len = T::DISCRIMINATOR.len();
        if data.len() < disc_len {
            return Err(NaclacError::AccountDataTooSmall.err(index));
        }
        if &data[..disc_len] != T::DISCRIMINATOR {
            return Err(NaclacError::InvalidAccountDiscriminator.err(index));
        }

        let mut reader = &data[disc_len..];
        let body_len = reader.len();
        let value = crate::prelude::wincode::config::deserialize_from(
            &mut reader,
            crate::wincode_config::CONFIG,
        )
        .map_err(|_| NaclacError::DeserializationFailed.err(index))?;
        let loaded_len = body_len - reader.len();

        Ok(Self {
            info: *info,
            data: value,
            index,
            loaded_len,
        })
    }

    #[inline(always)]
    pub fn try_from_mut(info: &UncheckedAccount, index: usize) -> Result<Self> {
        Self::try_from(info, index)
    }

    pub fn exit(&self) -> Result<()> {
        if !self.data.within_max_len() {
            return Err(NaclacError::CapacityExceeded.err(self.index));
        }
        let mut data = self.info.try_borrow_mut_data()?;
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
        super::zero_freed_tail(writer, written, self.loaded_len);
        Ok(())
    }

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

#[cfg(feature = "wincode")]
impl<
        T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
            + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
            + crate::wrappers::Discriminator,
    > crate::wrappers::Owner for Account<T>
{
    fn program_owner(&self) -> Address {
        crate::wrappers::Owner::program_owner(&self.info)
    }
}

#[cfg(feature = "wincode")]
impl<
        T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
            + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
            + crate::wrappers::Discriminator,
    > Deref for Account<T>
{
    type Target = T;
    fn deref(&self) -> &Self::Target {
        &self.data
    }
}

#[cfg(feature = "wincode")]
impl<
        T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
            + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
            + crate::wrappers::Discriminator,
    > DerefMut for Account<T>
{
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.data
    }
}

#[cfg(feature = "wincode")]
impl<
        T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
            + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
            + crate::wrappers::Discriminator,
    > ToUncheckedAccount for Account<T>
{
    fn to_unchecked_account(&self) -> UncheckedAccount {
        self.info
    }
}

#[cfg(all(feature = "wincode", not(feature = "pinocchio")))]
impl<
        T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
            + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
            + crate::wrappers::Discriminator,
    > crate::wrappers::ToUncheckedAccounts for Account<T>
{
    fn to_unchecked_accounts(&self) -> crate::prelude::Vec<UncheckedAccount> {
        crate::prelude::vec![self.info]
    }
}

#[cfg(feature = "wincode")]
impl<
        T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
            + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
            + crate::wrappers::Discriminator,
    > ToAddress for Account<T>
{
    fn address(&self) -> Address {
        self.info.address()
    }
}

#[cfg(feature = "wincode")]
impl<
        'a,
        T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
            + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
            + crate::wrappers::Discriminator,
    > crate::wrappers::cpi_handle::ToCpiHandle<'a> for Account<T>
{
    #[inline(always)]
    fn to_cpi_handle(&'a self) -> crate::wrappers::cpi_handle::CpiHandle<'a> {
        crate::wrappers::cpi_handle::ToCpiHandle::to_cpi_handle(&self.info)
    }
}

#[cfg(feature = "wincode")]
impl<
        'a,
        T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
            + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
            + crate::wrappers::Discriminator,
    > crate::wrappers::cpi_handle::ToCpiHandleMut<'a> for Account<T>
{
    #[inline(always)]
    fn to_cpi_handle_mut(&'a mut self) -> crate::wrappers::cpi_handle::CpiHandleMut<'a> {
        crate::wrappers::cpi_handle::ToCpiHandleMut::to_cpi_handle_mut(&mut self.info)
    }
}

#[cfg(feature = "wincode")]
impl<
        T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
            + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
            + crate::wrappers::Discriminator,
    > crate::wrappers::AsRefByteSlice for Account<T>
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

#[cfg(feature = "wincode")]
impl<
        T: crate::prelude::wincode::SchemaReadOwned<crate::wincode_config::Config, Dst = T>
            + crate::prelude::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>
            + crate::wrappers::Discriminator,
    > crate::wrappers::NaclacAccount for Account<T>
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

    #[inline(always)]
    fn try_from(info: &UncheckedAccount, index: usize) -> Result<Self> {
        Self::try_from(info, index)
    }

    #[inline(always)]
    fn try_from_mut(info: &UncheckedAccount, index: usize) -> Result<Self> {
        Self::try_from_mut(info, index)
    }

    #[inline(always)]
    fn exit(&self, program_id: &crate::prelude::Address) -> Result<()> {
        if crate::wrappers::Owner::program_owner(&self.info) == *program_id {
            self.exit()
        } else {
            Ok(())
        }
    }
}

// ===========================================================================
// Zero-copy branch — caches a raw pointer into the account's own buffer
// ===========================================================================
//
// At construction time (`try_from`), we validate the discriminator and size
// ONCE, then cache a raw `*mut T` pointer directly into the account data at
// offset `disc_len`. `Deref`/`DerefMut` then cost exactly one unsafe pointer
// dereference — no size check, no discriminator check, no bytemuck on every
// access. Mirrors Anchor's `Slab<H, HeaderOnly>` design.

#[cfg(feature = "bytemuck")]
use crate::prelude::{Address, NaclacError, UncheckedAccount};
#[cfg(feature = "bytemuck")]
use crate::wrappers::accounts::NaclacZeroCopy;
#[cfg(feature = "bytemuck")]
use crate::wrappers::{Owner, ToUncheckedAccount};
#[cfg(feature = "bytemuck")]
use core::marker::PhantomData;
#[cfg(feature = "bytemuck")]
use core::ops::{Deref, DerefMut};

/// Wrapper for Zero-Copy accounts.
///
/// Stores a cached raw pointer to the typed data `T` inside the account's data buffer
/// (at offset +8, past the discriminator). `Deref`/`DerefMut` cost a single pointer
/// dereference — no per-access validation overhead.
///
/// Mirrors Anchor's `Slab<H, HeaderOnly>` design for binary-size efficiency.
#[cfg(feature = "bytemuck")]
pub struct Account<T: NaclacZeroCopy> {
    /// The underlying account info (needed for owner(), to_unchecked_account(), etc.)
    pub info: UncheckedAccount,
    /// Cached raw pointer into the account's data at offset `disc_len` (past
    /// any discriminator).
    ///
    /// SAFETY invariant: valid for the entire instruction execution lifetime.
    /// The SBF runtime guarantees that account data buffers don't move during an instruction.
    header_ptr: *mut T,
    pub _phantom: PhantomData<T>,
}

// SAFETY: `header_ptr` points into Solana account data. Solana's single-threaded SBF
// execution model means Send/Sync are both safe here.
#[cfg(feature = "bytemuck")]
unsafe impl<T: NaclacZeroCopy + Send> Send for Account<T> {}
#[cfg(feature = "bytemuck")]
unsafe impl<T: NaclacZeroCopy + Sync> Sync for Account<T> {}

// Manual Clone: raw pointers are Copy so cloning the struct is fine.
#[cfg(all(feature = "bytemuck", feature = "pinocchio"))]
impl<T: NaclacZeroCopy> Clone for Account<T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

#[cfg(all(feature = "bytemuck", not(feature = "pinocchio")))]
impl<T: NaclacZeroCopy> Clone for Account<T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        Self {
            info: self.info,
            header_ptr: self.header_ptr,
            _phantom: PhantomData,
        }
    }
}

#[cfg(all(feature = "bytemuck", feature = "pinocchio"))]
impl<T: NaclacZeroCopy> Copy for Account<T> {}

#[cfg(feature = "bytemuck")]
impl<T: NaclacZeroCopy> Account<T> {
    /// Construct from an `UncheckedAccount`, validating the discriminator and size once.
    ///
    /// On success the cached `header_ptr` is set to `data_ptr + disc_len`, pointing
    /// directly at `T` inside the account buffer. All subsequent `Deref`/`DerefMut`
    /// access is a single pointer load with no further checks.
    ///
    /// Does not check the account's owner unless `T::validate_account` does.
    /// A caller outside `#[derive(Accounts)]` must check the owner itself.
    pub fn try_from(info: &UncheckedAccount, index: usize) -> crate::prelude::Result<Self> {
        // Validate discriminator + size, then cache the raw data pointer.
        // Done once at construction; Deref never re-validates.
        T::validate_account(info, index)?;
        let header_ptr: *mut T;
        let disc_len = T::DISCRIMINATOR.len();

        #[cfg(not(feature = "pinocchio"))]
        {
            let data = info.try_borrow_data()?;
            let _: &T =
                T::load(&data).map_err(|_| NaclacError::InvalidAccountDiscriminator.err(index))?;
            T::check_stored(&data)?;
            // SAFETY: The SBF runtime guarantees account data is valid for the entire
            // instruction. The RefCell borrow is dropped after this block, but the
            // underlying pointer remains valid (the runtime does not move account data).
            header_ptr = unsafe { (data.as_ptr() as *mut u8).add(disc_len) as *mut T };
        }

        #[cfg(feature = "pinocchio")]
        {
            let data = info.data();
            let _: &T =
                T::load(data).map_err(|_| NaclacError::InvalidAccountDiscriminator.err(index))?;
            T::check_stored(data)?;
            // SAFETY: `data_ptr()` is valid for the instruction lifetime (SBF guarantee).
            // We derive from the const pointer but cast to *mut for DerefMut; the SBF
            // memory model does not enforce provenance tracking.
            header_ptr = unsafe { info.view.data_ptr().add(disc_len) as *mut T };
        }

        Ok(Self {
            info: *info,
            header_ptr,
            _phantom: PhantomData,
        })
    }

    /// `#[account(mut)]` non-init accounts go through this name for
    /// symmetry with the Borsh branch and with `init` accounts, but it does
    /// not skip validation: nothing about a `mut` field proves the account
    /// data at that slot was ever produced by this program's own `init` for
    /// this exact type — a caller can put any same-owner account in an
    /// unconstrained `mut` slot, which is exactly what the discriminator
    /// check exists to catch. An earlier version of this function skipped
    /// the check on the (false) assumption that it was "verified at init
    /// time"; kept as a thin alias, not a fast path, so the name stays
    /// meaningful at call sites without reintroducing that gap.
    #[inline(always)]
    pub fn try_from_mut(info: &UncheckedAccount, index: usize) -> crate::prelude::Result<Self> {
        Self::try_from(info, index)
    }
}

// ---------------------------------------------------------------------------
// Deref / DerefMut — the hot path.
//
// These are single pointer dereferences. No size check, no discriminator check,
// no bytemuck call. The validation was done once in `try_from`.
// Mirrors Anchor's Slab::deref/deref_mut exactly.
// ---------------------------------------------------------------------------

#[cfg(feature = "bytemuck")]
impl<T: NaclacZeroCopy> Deref for Account<T> {
    type Target = T;

    #[inline(always)]
    fn deref(&self) -> &T {
        // SAFETY: header_ptr was validated at construction time (try_from) and the
        // SBF runtime guarantees account data does not move during instruction execution.
        unsafe { &*self.header_ptr }
    }
}

#[cfg(feature = "bytemuck")]
impl<T: NaclacZeroCopy> DerefMut for Account<T> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: same as Deref. Mutability (is_writable check) is enforced by
        // `#[account(mut)]` in the generated load_and_validate code before this
        // wrapper is ever constructed.
        unsafe { &mut *self.header_ptr }
    }
}

// ---------------------------------------------------------------------------
// Standard trait implementations
// ---------------------------------------------------------------------------

#[cfg(feature = "bytemuck")]
impl<T: NaclacZeroCopy> ToUncheckedAccount for Account<T> {
    #[inline(always)]
    fn to_unchecked_account(&self) -> UncheckedAccount {
        self.info
    }
}

#[cfg(all(feature = "bytemuck", not(feature = "pinocchio")))]
impl<T: NaclacZeroCopy> crate::wrappers::ToUncheckedAccounts for Account<T> {
    fn to_unchecked_accounts(&self) -> crate::prelude::Vec<UncheckedAccount> {
        crate::prelude::vec![self.info]
    }
}

#[cfg(feature = "bytemuck")]
impl<T: NaclacZeroCopy> Owner for Account<T> {
    #[inline(always)]
    fn program_owner(&self) -> Address {
        crate::prelude::Owner::program_owner(&self.info)
    }
}

#[cfg(feature = "bytemuck")]
impl<T: NaclacZeroCopy> crate::wrappers::ToAddress for Account<T> {
    #[inline(always)]
    fn address(&self) -> Address {
        self.info.address()
    }
}

#[cfg(feature = "bytemuck")]
impl<T: NaclacZeroCopy> Account<T> {
    pub fn sub_lamports(&self, amount: u64) -> crate::prelude::Result<()> {
        self.info.sub_lamports(amount)
    }

    pub fn add_lamports(&self, amount: u64) -> crate::prelude::Result<()> {
        self.info.add_lamports(amount)
    }

    pub fn address(&self) -> Address {
        self.info.address()
    }
}

#[cfg(feature = "bytemuck")]
impl<'a, T: NaclacZeroCopy> crate::wrappers::cpi_handle::ToCpiHandle<'a> for Account<T> {
    #[inline(always)]
    fn to_cpi_handle(&'a self) -> crate::wrappers::cpi_handle::CpiHandle<'a> {
        crate::wrappers::cpi_handle::ToCpiHandle::to_cpi_handle(&self.info)
    }
}

#[cfg(feature = "bytemuck")]
impl<'a, T: NaclacZeroCopy> crate::wrappers::cpi_handle::ToCpiHandleMut<'a> for Account<T> {
    #[inline(always)]
    fn to_cpi_handle_mut(&'a mut self) -> crate::wrappers::cpi_handle::CpiHandleMut<'a> {
        crate::wrappers::cpi_handle::ToCpiHandleMut::to_cpi_handle_mut(&mut self.info)
    }
}

#[cfg(feature = "bytemuck")]
impl<T: NaclacZeroCopy> crate::wrappers::AsRefByteSlice for Account<T> {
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

#[cfg(feature = "bytemuck")]
impl<T: NaclacZeroCopy> crate::wrappers::NaclacAccount for Account<T> {
    const PROGRAM_OWNED: bool = <T as crate::wrappers::Discriminator>::PROGRAM_OWNED;
    const OWNER_VALIDATED: bool = true;
    const CARRIES_DATA: bool = true;

    #[inline(always)]
    fn stored_bump(&self) -> Option<u8> {
        <T as crate::wrappers::Discriminator>::stored_bump(self)
    }

    #[inline(always)]
    fn store_bump(&mut self, bump: u8) {
        <T as crate::wrappers::Discriminator>::store_bump(self, bump)
    }

    #[inline(always)]
    fn try_from(info: &UncheckedAccount, index: usize) -> crate::prelude::Result<Self> {
        Self::try_from(info, index)
    }

    #[inline(always)]
    fn try_from_mut(info: &UncheckedAccount, index: usize) -> crate::prelude::Result<Self> {
        Self::try_from_mut(info, index)
    }
}
