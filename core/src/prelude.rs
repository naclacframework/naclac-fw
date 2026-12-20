// ===========================================================================
// prelude.rs — Naclac unified prelude
//
// Feature routing:
//   default ("solana")       → solana_program backend — NO borsh by default
//   "solana" + "borsh"       → solana_program + borsh serialization (Account<T>, #[account])
//   "zero-copy"              → Account<T> zero-copy branch, zero-copy events via bytemuck::Pod
//   "pinocchio"              → pinocchio backend (no_std, no lifetimes, zero-copy)
//
// The two backends are mutually exclusive. Enabling "pinocchio" hides every
// solana_program symbol and replaces it with the pinocchio equivalents.
// ===========================================================================

#[cfg(feature = "pinocchio")]
pub use crate::cpi::{invoke_signed_pinocchio, invoke_signed_pinocchio_unchecked};
pub use {
    crate::{
        context::{
            Bumps, Context, EventCpiAccounts, EventCpiAuthority, EventCpiTag, LoadableAccounts,
            ValidationResult,
        },
        cpi::{self, AccountMeta, CpiSigner, SignerSeeds, ToAccountMetas},
    },
    naclac_derive::*,
};

// --- Wrappers: common types (shared by both backends) ---
pub use crate::constraint::{
    AccountConstraint, AccountConstraintCreate, AccountConstraintInit, ConstraintCreation,
    ConstraintPhase, ConstraintRule, ConstraintRules, ConstraintValue,
};
pub use crate::error::NaclacError;

// These traits/types exist in wrappers for BOTH Solana and Pinocchio backends
#[cfg(any(feature = "bytemuck", feature = "borsh", feature = "wincode"))]
pub use crate::wrappers::{Account, InterfaceAccount};
pub use crate::wrappers::{
    AsRefByteSlice, AssociatedToken, CpiHandle, CpiHandleMut, Discriminator, Id, Ids, Interface,
    ItemCheck, MaxLen1, MaxLen2, MaxLen3, NaclacAccount, Owner, Program, Remaining, RemainingIter,
    RemainingRules, SerializedBounds, Signer, System, ToAddress, ToCpiHandle, ToCpiHandleMut,
    ToUncheckedAccount, Token, Token2022, TokenInterface, ValidateInterfaceLayout,
};

// The zero-copy layout's plain-data types, from `naclac-pod`; they exist only
// with the `bytemuck` feature.
#[cfg(feature = "bytemuck")]
pub use crate::wrappers::{
    decode_pod, decode_validated, encode_pod, Bool, BoolField, FixedString, FixedVec, FixedVecIter,
    NaclacZeroCopy, Opt, PodError, PodValidate, Unaligned, ZcCodec, ZcEnum, ZcEnumKind, ZcField,
    ZcStorage, ZcString, ZcVec, ZcVecIter,
};

pub use crate::system_program::{CreateAccountAccounts, SystemTransferAccounts};

pub use crate::realloc::{resize_with_rent, LazyRent};

/// Maximum number of accounts the pinocchio-backend CPI helpers
/// (`cpi::invoke_pinocchio`/`invoke_signed_pinocchio_handles`/
/// `invoke_signed_pinocchio` and their `_unchecked` counterparts) will
/// accept in one call — a stack-allocated array bound. Exceeding it is a
/// hard error, not a silent truncation.
pub const MAX_CPI_ACCOUNTS: usize = 32;

/// `true` if `fixed + extra` (a CPI call's fixed accounts plus a
/// caller-supplied `remaining_accounts` count) both fits in a `usize` and
/// is `<= max` — the shared, checked form of the `fixed + extra > max`
/// pattern several pinocchio-backend CPI builders use to size their
/// stack-allocated account arrays before writing into them (e.g.
/// `naclac-metadata`'s `execute.rs::execute_signed`). Returns `false` on
/// overflow rather than panicking or wrapping, so a caller never mistakes
/// an overflowed sum for a small, in-bounds one.
pub const fn cpi_account_count_fits(fixed: usize, extra: usize, max: usize) -> bool {
    match fixed.checked_add(extra) {
        Some(total) => total <= max,
        None => false,
    }
}

#[cfg(kani)]
mod cpi_account_count_kani_proofs {
    use super::*;

    /// Proves `cpi_account_count_fits` never panics for any input
    /// (including values that would overflow `fixed + extra`) and is
    /// correct: it returns `true` exactly when the real, non-overflowing
    /// sum is `<= max`, and `false` whenever the addition would overflow —
    /// never silently treating an overflowed sum as small and in-bounds.
    #[kani::proof]
    fn prove_cpi_account_count_fits_never_panics_and_is_correct() {
        let fixed: usize = kani::any();
        let extra: usize = kani::any();
        let max: usize = kani::any();

        let result = cpi_account_count_fits(fixed, extra, max);
        match fixed.checked_add(extra) {
            Some(total) => assert_eq!(result, total <= max),
            None => assert!(
                !result,
                "an overflowing sum must never be reported as fitting"
            ),
        }
    }
}

// `ToUncheckedAccounts` is implemented for both branches of `Account<T>`/
// `InterfaceAccount<T>` — only absent under pinocchio, where the trait
// itself has no `to_unchecked_accounts` method to begin with.
#[cfg(not(feature = "pinocchio"))]
pub use crate::wrappers::ToUncheckedAccounts;

// Pinocchio-only: AccountView is already exported from the pinocchio block below (line ~159)
// Do NOT re-export it from wrappers here — that creates a circular private import

pub use alloc::vec;
pub use {
    alloc::{
        boxed::Box,
        format,
        string::{String, ToString},
        vec::Vec,
    },
    core::fmt,
};

#[cfg(feature = "borsh")]
pub use borsh::io;

// --- Bytemuck (zero-copy layout) ---
#[cfg(feature = "bytemuck")]
pub use crate::bytemuck::{self, Pod, Zeroable};

// ===========================================================================
// SOLANA-PROGRAM BACKEND  (feature = "solana")
// ===========================================================================
#[cfg(not(feature = "pinocchio"))]
pub use crate::cpi::sdk::{invoke, invoke_signed};
#[cfg(not(feature = "pinocchio"))]
pub use solana_clock::Clock;
#[cfg(not(feature = "pinocchio"))]
pub use solana_program_error::{ProgramError, ProgramResult};

#[cfg(not(feature = "pinocchio"))]
pub fn sol_log_data(data: &[&[u8]]) {
    #[cfg(target_os = "solana")]
    unsafe {
        solana_define_syscall::definitions::sol_log_data(
            data as *const _ as *const u8,
            data.len() as u64,
        );
    }
    #[cfg(not(target_os = "solana"))]
    {
        let _ = data;
        // No-op for off-chain tests in solana backend
    }
}
#[cfg(not(feature = "pinocchio"))]
pub use solana_get_sysvar::GetSysvar as Sysvar;
#[cfg(not(feature = "pinocchio"))]
pub use solana_rent::Rent;
#[macro_export]
macro_rules! solana_declare_id {
    ($id:expr) => {
        pub const ID: $crate::solana_address::Address = $crate::solana_address::address!($id);
    };
}
#[cfg(not(feature = "pinocchio"))]
pub use solana_system_interface::program::ID as SYSTEM_PROGRAM_ID;

#[cfg(not(feature = "pinocchio"))]
pub use solana_instruction;
#[cfg(not(feature = "pinocchio"))]
pub use solana_msg;

#[cfg(not(feature = "pinocchio"))]
pub type NaclacResult<T = (), E = solana_program_error::ProgramError> = core::result::Result<T, E>;
#[cfg(not(feature = "pinocchio"))]
pub use NaclacResult as Result;

#[cfg(not(feature = "pinocchio"))]
pub use solana_address;
#[cfg(not(feature = "pinocchio"))]
pub use solana_address::Address;

// --- OFFICIAL PROGRAM IDS ---
#[cfg(not(feature = "pinocchio"))]
pub const ASSOCIATED_TOKEN_PROGRAM_ID: Address =
    solana_address::address!("ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL");
#[cfg(not(feature = "pinocchio"))]
pub const TOKEN_PROGRAM_ID: Address =
    solana_address::address!("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");
#[cfg(not(feature = "pinocchio"))]
pub const TOKEN_2022_PROGRAM_ID: Address =
    solana_address::address!("TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb");
#[cfg(not(feature = "pinocchio"))]
pub const RENT_SYSVAR_ID: Address =
    solana_address::address!("SysvarRent111111111111111111111111111111111");

#[cfg(feature = "borsh")]
pub use crate::borsh;

#[cfg(feature = "wincode")]
pub use crate::wincode;
#[cfg(feature = "wincode")]
pub use crate::wincode_config;

#[cfg(not(feature = "pinocchio"))]
pub use crate::base58;
#[cfg(not(feature = "pinocchio"))]
pub use crate::system_program;
#[cfg(not(feature = "pinocchio"))]
#[cfg(not(feature = "pinocchio"))]
pub use solana_system_interface;

/// One input account in the SDK's `solana_account_info::AccountInfo` layout,
/// which CPI and SDK interop read directly, so the field order must stay
/// identical to it. The entrypoint's account list is made of these; programs
/// reach them through the [`UncheckedAccount`] handle.
#[cfg(not(feature = "pinocchio"))]
#[derive(Clone)]
#[repr(C)]
pub struct UncheckedAccountData {
    pub key: &'static Address,
    pub lamports: alloc::rc::Rc<core::cell::RefCell<&'static mut u64>>,
    pub data: alloc::rc::Rc<core::cell::RefCell<&'static mut [u8]>>,
    pub owner: &'static Address,
    pub _unused: u64,
    pub is_signer: bool,
    pub is_writable: bool,
    pub executable: bool,
}

/// A `Copy` handle to one of the program's input accounts, the standard
/// Solana backend's counterpart of pinocchio's `AccountView`. Copying it never
/// touches the `Rc`s inside [`UncheckedAccountData`], which it dereferences to.
/// The `'static` reference is only sound because the entrypoint's account list
/// is never freed while the program runs.
#[cfg(not(feature = "pinocchio"))]
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct UncheckedAccount(pub(crate) &'static UncheckedAccountData);

#[cfg(not(feature = "pinocchio"))]
impl core::ops::Deref for UncheckedAccount {
    type Target = UncheckedAccountData;
    #[inline(always)]
    fn deref(&self) -> &UncheckedAccountData {
        self.0
    }
}

#[cfg(not(feature = "pinocchio"))]
impl UncheckedAccount {
    #[inline(always)]
    pub fn from_data(data: &'static UncheckedAccountData) -> Self {
        Self(data)
    }

    /// The account in the SDK's own `AccountInfo` layout.
    #[inline(always)]
    pub fn data_ref(&self) -> &'static UncheckedAccountData {
        self.0
    }
}

/// Handles for `accounts`, in order, in a buffer that is never freed.
/// Allocates only when `accounts` is non-empty.
#[cfg(not(feature = "pinocchio"))]
#[doc(hidden)]
#[inline(never)]
pub fn account_handles(accounts: &'static [UncheckedAccountData]) -> &'static [UncheckedAccount] {
    accounts
        .iter()
        .map(UncheckedAccount::from_data)
        .collect::<crate::prelude::Vec<UncheckedAccount>>()
        .leak()
}

#[cfg(not(feature = "pinocchio"))]
impl UncheckedAccount {
    #[inline(always)]
    pub fn is_signer(&self) -> bool {
        self.0.is_signer
    }

    #[inline(always)]
    pub fn is_writable(&self) -> bool {
        self.0.is_writable
    }

    #[inline(always)]
    pub fn is_executable(&self) -> bool {
        self.0.executable
    }

    #[inline(always)]
    pub fn owner(&self) -> Address {
        *self.0.owner
    }

    /// Whether the account's data is empty. Fails with `AccountBorrowFailed`
    /// while the data is mutably borrowed. Must stay an inherent method: the
    /// SDK method of the same name, reached through `Deref`, panics instead.
    pub fn data_is_empty(&self) -> Result<bool> {
        Ok(self.try_borrow_data()?.is_empty())
    }

    /// The length of the account's data. Fails with `AccountBorrowFailed`
    /// while the data is mutably borrowed. Must stay an inherent method for the
    /// same reason as `data_is_empty`.
    pub fn data_len(&self) -> Result<usize> {
        Ok(self.try_borrow_data()?.len())
    }

    pub fn try_borrow_data(
        &self,
    ) -> Result<core::cell::Ref<'_, [u8]>, solana_program_error::ProgramError> {
        self.data
            .try_borrow()
            .map(|r| core::cell::Ref::map(r, |d| &**d))
            .map_err(|_| crate::error::NaclacError::AccountBorrowFailed.err(0))
    }

    pub fn try_borrow_mut_data(
        &self,
    ) -> Result<core::cell::RefMut<'_, [u8]>, solana_program_error::ProgramError> {
        self.data
            .try_borrow_mut()
            .map(|r| core::cell::RefMut::map(r, |d| &mut **d))
            .map_err(|_| crate::error::NaclacError::AccountBorrowFailed.err(0))
    }

    /// # Safety
    ///
    /// This function transmutes the lifetime-erased `UncheckedAccount` back to a specific lifetime `'info`.
    /// The caller must ensure that the lifetime `'info` is valid for the lifetime-erased representation.
    #[inline(always)]
    pub unsafe fn to_lifetime<'info>(&self) -> solana_account_info::AccountInfo<'info> {
        core::mem::transmute::<UncheckedAccountData, solana_account_info::AccountInfo<'info>>(
            self.0.clone(),
        )
    }

    pub fn sub_lamports(&self, amount: u64) -> Result<()> {
        let mut lamports = self
            .lamports
            .try_borrow_mut()
            .map_err(|_| crate::error::NaclacError::AccountBorrowFailed.err(0))?;
        **lamports = lamports
            .checked_sub(amount)
            .ok_or(crate::error::NaclacError::InsufficientFunds.err(0))?;
        Ok(())
    }

    pub fn add_lamports(&self, amount: u64) -> Result<()> {
        let mut lamports = self
            .lamports
            .try_borrow_mut()
            .map_err(|_| crate::error::NaclacError::AccountBorrowFailed.err(0))?;
        **lamports = lamports
            .checked_add(amount)
            .ok_or(crate::error::NaclacError::ArithmeticOverflow.err(0))?;
        Ok(())
    }

    /// The account's lamports. Fails with `AccountBorrowFailed` while they are
    /// mutably borrowed. Must stay an inherent method: the SDK method of the
    /// same name, reached through `Deref`, panics instead.
    pub fn lamports(&self) -> Result<u64> {
        self.lamports
            .try_borrow()
            .map(|lamports| **lamports)
            .map_err(|_| crate::error::NaclacError::AccountBorrowFailed.err(0))
    }

    pub fn assign(&self, new_owner: &Address) {
        unsafe {
            let solana_info = self.to_lifetime();
            solana_info.assign(core::mem::transmute::<&Address, &solana_address::Address>(
                new_owner,
            ));
        }
    }

    pub fn address(&self) -> Address {
        *self.key
    }

    /// Resize the account's data, delegating to the real
    /// `solana_account_info::AccountInfo::resize` (an inherent
    /// `&self` method backed by unsafe raw-pointer manipulation into
    /// runtime memory) via the same `to_lifetime()` cast already used by
    /// `assign()` above.
    pub fn resize(&self, new_len: usize) -> Result<()> {
        unsafe { self.to_lifetime().resize(new_len) }
            .map_err(|_| crate::error::NaclacError::InvalidRealloc.err(0))
    }
}

#[cfg(feature = "borsh")]
pub use crate::borsh::{BorshDeserialize, BorshSerialize};

#[cfg(feature = "wincode")]
pub use wincode_derive::{SchemaRead, SchemaWrite};

/// Helper: get unix timestamp from the Clock sysvar (solana_program only)
#[inline(always)]
#[cfg(not(feature = "pinocchio"))]
pub fn unix_timestamp() -> Result<i64> {
    <Clock as Sysvar>::get().map(|c| c.unix_timestamp)
}

/// Helper: get unix timestamp from the Clock sysvar (pinocchio only)
#[inline(always)]
#[cfg(feature = "pinocchio")]
pub fn unix_timestamp() -> Result<i64> {
    Ok(Clock::get()?.unix_timestamp)
}

// ===========================================================================
// PINOCCHIO BACKEND  (feature = "pinocchio")
// ===========================================================================
#[cfg(feature = "pinocchio")]
pub extern crate pinocchio;

#[cfg(feature = "pinocchio")]
pub use pinocchio::{
    error::ProgramError,
    instruction,
    sysvars::{clock::Clock, rent::Rent, Sysvar},
    Address as PinocchioAddress, ProgramResult,
};

#[cfg(feature = "pinocchio")]
use pinocchio::AccountView;

pub use crate::cursor::{
    account_count_error, account_header_check, default_lookup_slots, lookup_slots_with,
    max_lookup_slots, mut_mask_set_bit, AccountBitvec, DuplicateSlots, MAX_ACCOUNT_ENTRIES,
};
#[cfg(feature = "pinocchio")]
pub use crate::cursor::{parse_ix_context, AccountCursor};

/// Converts an instruction's result into the value the entrypoint returns to
/// the runtime. Inlined into each dispatch arm so a successful arm returns
/// `SUCCESS` directly; every error shares one out-of-line conversion.
#[cfg(feature = "pinocchio")]
#[doc(hidden)]
#[inline(always)]
pub fn program_result_to_u64(result: ProgramResult) -> u64 {
    match result {
        Ok(()) => pinocchio::SUCCESS,
        Err(error) => program_error_to_u64(error),
    }
}

#[cfg(feature = "pinocchio")]
#[cold]
#[inline(never)]
fn program_error_to_u64(error: ProgramError) -> u64 {
    error.into()
}

#[cfg(feature = "pinocchio")]
#[cfg_attr(feature = "wincode", derive(wincode::SchemaWrite, wincode::SchemaRead))]
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[repr(transparent)]
pub struct Address(pub [u8; 32]);

#[cfg(feature = "pinocchio")]
impl From<PinocchioAddress> for Address {
    #[inline(always)]
    fn from(address: PinocchioAddress) -> Self {
        // SAFETY: PinocchioAddress is [u8; 32], same as Address([u8; 32]).
        // ptr::copy_nonoverlapping of exactly 32 bytes lets LLVM inline
        // 4 × u64 register stores instead of emitting a sol_memcpy_ call.
        unsafe { core::mem::transmute(address) }
    }
}

#[cfg(all(feature = "pinocchio", feature = "idl-build"))]
impl naclac_idl::idl_type::NaclacIdlType for Address {
    fn idl_type() -> naclac_idl::idl_type::IdlJson {
        naclac_idl::idl_type::public_key()
    }

    fn idl_value(&self) -> alloc::string::String {
        crate::base58::encode_address_to_string(&self.0)
    }
}

#[cfg(all(feature = "pinocchio", feature = "bytemuck"))]
unsafe impl bytemuck::Zeroable for Address {}
#[cfg(all(feature = "pinocchio", feature = "bytemuck"))]
unsafe impl bytemuck::Pod for Address {}
#[cfg(all(feature = "pinocchio", feature = "bytemuck"))]
unsafe impl bytemuck::ZeroableInOption for Address {}
#[cfg(all(feature = "pinocchio", feature = "bytemuck"))]
unsafe impl bytemuck::PodInOption for Address {}
#[cfg(feature = "pinocchio")]
const _: () = assert!(core::mem::align_of::<Address>() == 1);
// SAFETY: asserted just above.
#[cfg(all(feature = "pinocchio", feature = "bytemuck"))]
unsafe impl naclac_pod::Unaligned for Address {}
#[cfg(all(feature = "pinocchio", feature = "bytemuck"))]
impl naclac_pod::PodValidate for Address {
    const TRIVIAL: bool = true;

    fn validate_bytes(_: &[u8]) -> core::result::Result<(), naclac_pod::PodError> {
        Ok(())
    }
}
#[cfg(all(feature = "pinocchio", feature = "bytemuck"))]
impl naclac_pod::ZcCodec for Address {
    const SIZE: usize = 32;

    fn encode(&self, out: &mut [u8]) {
        if let Some(target) = out.get_mut(..32) {
            target.copy_from_slice(&self.0);
        }
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        Some(Self(bytes.get(..32)?.try_into().ok()?))
    }
}

/// Real Solana protocol limit on the number of seeds a PDA derivation may
/// use (`solana_address::MAX_SEEDS`) — mirrored here, not invented,
/// since `derive_program_address` below needs a fixed-size scratch buffer
/// (no heap allocation, so it works under pinocchio's `no_std`).
pub const MAX_PDA_SEEDS: usize = 16;

/// The longest a single PDA seed may be, in bytes.
pub const MAX_PDA_SEED_LEN: usize = 32;

#[cfg(not(feature = "pinocchio"))]
const fn address_bytes(address: &Address) -> &[u8; 32] {
    address.as_array()
}

#[cfg(feature = "pinocchio")]
const fn address_bytes(address: &Address) -> &[u8; 32] {
    &address.0
}

#[cfg(not(feature = "pinocchio"))]
const fn address_from_bytes(bytes: [u8; 32]) -> Address {
    Address::new_from_array(bytes)
}

#[cfg(feature = "pinocchio")]
const fn address_from_bytes(bytes: [u8; 32]) -> Address {
    Address(bytes)
}

/// The canonical PDA of `seeds` under `program_id`, evaluated while the
/// compiler computes a `const` item. Returns the same `(address, bump)` as
/// `Address::find_program_address`. Evaluation is slow, so use it only to
/// initialise a `const`. A `const` that passes `MAX_PDA_SEEDS` or more seeds
/// (the bump is one more) or a seed longer than `MAX_PDA_SEED_LEN` bytes fails
/// to compile.
pub const fn find_program_address_const(seeds: &[&[u8]], program_id: &Address) -> (Address, u8) {
    assert!(
        seeds.len() < MAX_PDA_SEEDS,
        "a PDA takes at most 15 seeds besides the bump"
    );
    let mut index = 0;
    while index < seeds.len() {
        assert!(
            seeds[index].len() <= MAX_PDA_SEED_LEN,
            "a PDA seed is at most 32 bytes"
        );
        index += 1;
    }
    let (address, bump) =
        const_crypto::ed25519::derive_program_address(seeds, address_bytes(program_id));
    (address_from_bytes(address), bump)
}

/// A seed value's bytes inside a `const` initializer: `&ConstSeed(SEED).bytes()`.
/// `bytes` exists for the types a seed is written with (`&[u8]`, `&[u8; N]`,
/// `[u8; N]`, `&str`, `Address` and every integer, little-endian), so a value
/// of another type fails to compile and no case is guessed. It returns either a
/// slice or an owned array, so the caller takes a reference to the result.
pub struct ConstSeed<T>(pub T);

impl<'a> ConstSeed<&'a [u8]> {
    pub const fn bytes(&self) -> &'a [u8] {
        self.0
    }
}

impl<'a, const N: usize> ConstSeed<&'a [u8; N]> {
    pub const fn bytes(&self) -> &'a [u8] {
        self.0
    }
}

impl<const N: usize> ConstSeed<[u8; N]> {
    pub const fn bytes(&self) -> &[u8] {
        &self.0
    }
}

impl<'a> ConstSeed<&'a str> {
    pub const fn bytes(&self) -> &'a [u8] {
        self.0.as_bytes()
    }
}

impl ConstSeed<u8> {
    pub const fn bytes(&self) -> &[u8] {
        core::slice::from_ref(&self.0)
    }
}

impl ConstSeed<Address> {
    pub const fn bytes(&self) -> &[u8] {
        address_bytes(&self.0)
    }
}

macro_rules! const_seed_integer {
    ($($int:ty),* $(,)?) => {
        $(
            impl ConstSeed<$int> {
                pub const fn bytes(&self) -> [u8; core::mem::size_of::<$int>()] {
                    self.0.to_le_bytes()
                }
            }
        )*
    };
}

const_seed_integer!(u16, u32, u64, u128, i8, i16, i32, i64, i128);

/// Marks `Self` as a type whose `seeds(..)` may be written on a field that
/// holds an `Account<A>` or `InterfaceAccount<A>`: `#[account]` with
/// `#[seeds]` implements it for itself only, and `#[derive(Seeds)]` for every
/// `A`. `#[derive(Accounts)]` evaluates `VALID` for such a field, so naming
/// the seeds of another account type fails to compile; nothing of it exists at
/// runtime.
#[diagnostic::on_unimplemented(
    message = "Naclac Error: `{Self}` can't give the seeds of an `Account<{A}>`. Use `{A}::seeds(..)` or a `#[derive(Seeds)]` type.",
    label = "not the seeds of `{A}`"
)]
pub trait SeedsFor<A> {
    const VALID: bool;
}

/// A field value used as one PDA seed by an `#[account]` with `#[seeds(..)]`.
/// Integers are little-endian; `Address` and `[u8; N]` are themselves.
pub trait SeedPart {
    /// What a seed set keeps of one value: a reference to the value's own
    /// bytes for an `Address` or `[u8; N]`, the little-endian bytes for an
    /// integer.
    type Held<'a>: AsRef<[u8]>
    where
        Self: 'a;

    /// The length of the seed bytes; one PDA seed may be at most
    /// `MAX_PDA_SEED_LEN`.
    const LEN: usize;

    fn hold(&self) -> Self::Held<'_>;

    /// The seed bytes of the value at `this`: borrowed from it when the
    /// value's own bytes are the seed (`Address`, `[u8; N]`), read out
    /// little-endian otherwise. `this` may be a field of a packed struct.
    ///
    /// # Safety
    ///
    /// `this` must point to a valid, initialised `Self` that stays alive and
    /// unmodified for `'a`. It need not be aligned, so it may come from
    /// `core::ptr::addr_of!` on a packed field.
    unsafe fn borrow_seed_part<'a>(this: *const Self) -> impl AsRef<[u8]> + 'a;
}

macro_rules! integer_seed_part {
    ($($int:ty),* $(,)?) => {
        $(
            impl SeedPart for $int {
                type Held<'a> = [u8; core::mem::size_of::<$int>()]
                where
                    Self: 'a;

                const LEN: usize = core::mem::size_of::<$int>();

                #[inline(always)]
                fn hold(&self) -> Self::Held<'_> {
                    self.to_le_bytes()
                }

                #[inline(always)]
                unsafe fn borrow_seed_part<'a>(this: *const Self) -> impl AsRef<[u8]> + 'a {
                    // SAFETY: the caller guarantees `this` points to a valid
                    // value; `read_unaligned` places no alignment demand.
                    unsafe { this.read_unaligned() }.to_le_bytes()
                }
            }
        )*
    };
}

integer_seed_part!(u8, u16, u32, u64, u128, i8, i16, i32, i64, i128);

impl<const N: usize> SeedPart for [u8; N] {
    type Held<'a>
        = &'a [u8; N]
    where
        Self: 'a;

    const LEN: usize = N;

    #[inline(always)]
    fn hold(&self) -> Self::Held<'_> {
        self
    }

    #[inline(always)]
    unsafe fn borrow_seed_part<'a>(this: *const Self) -> impl AsRef<[u8]> + 'a {
        // SAFETY: the caller guarantees `this` points to a valid array that
        // lives for `'a`; a byte array has alignment 1, so any address is
        // aligned for it.
        unsafe { &*this }
    }
}

impl SeedPart for Address {
    type Held<'a>
        = &'a [u8; 32]
    where
        Self: 'a;

    const LEN: usize = 32;

    #[inline(always)]
    fn hold(&self) -> Self::Held<'_> {
        address_bytes(self)
    }

    #[inline(always)]
    unsafe fn borrow_seed_part<'a>(this: *const Self) -> impl AsRef<[u8]> + 'a {
        // SAFETY: the caller guarantees `this` points to a valid `Address`
        // that lives for `'a`; an address is 32 bytes with alignment 1, so
        // any address is aligned for it.
        address_bytes(unsafe { &*this })
    }
}

#[cfg(test)]
mod seed_part_tests {
    use super::{Address, SeedPart};

    #[test]
    fn integers_are_little_endian_and_arrays_and_addresses_are_themselves() {
        fn bytes_of<T: SeedPart>(value: &T, expected: &[u8]) -> bool {
            AsRef::<[u8]>::as_ref(&value.hold()) == expected
        }
        assert!(bytes_of(&7u8, &[7]));
        assert!(bytes_of(&0x0102u16, &[2, 1]));
        assert!(bytes_of(&42u64, &42u64.to_le_bytes()));
        assert!(bytes_of(&-2i32, &(-2i32).to_le_bytes()));
        assert!(bytes_of(&[1u8, 2, 3], &[1, 2, 3]));
        assert!(bytes_of(&Address::default(), &[0u8; 32]));
    }

    #[repr(C, packed)]
    struct Packed {
        tag: u8,
        id: u64,
        key: [u8; 16],
        owner: Address,
    }

    #[test]
    fn a_packed_field_is_borrowed_or_read_out_without_a_reference_to_it() {
        let packed = Packed {
            tag: 9,
            id: 0x0102_0304_0506_0708,
            key: [5; 16],
            owner: Address::default(),
        };
        // SAFETY: each pointer comes from `addr_of!` on a field of `packed`,
        // which outlives every use below.
        unsafe {
            let id = <u64 as SeedPart>::borrow_seed_part(core::ptr::addr_of!(packed.id));
            assert!(id.as_ref() == 0x0102_0304_0506_0708u64.to_le_bytes());
            let tag = <u8 as SeedPart>::borrow_seed_part(core::ptr::addr_of!(packed.tag));
            assert!(tag.as_ref() == [9]);
            let key = <[u8; 16] as SeedPart>::borrow_seed_part(core::ptr::addr_of!(packed.key));
            assert!(key.as_ref() == [5u8; 16]);
            let owner = <Address as SeedPart>::borrow_seed_part(core::ptr::addr_of!(packed.owner));
            assert!(owner.as_ref() == [0u8; 32]);
        }
    }
}

/// `FloatProbe::<T>::IS_FLOAT` is true exactly when `T` is `f32` or `f64`,
/// under any name, an alias included. Read it with [`NotFloat`] in scope: the
/// inherent constant of `FloatProbe<f32>` and `FloatProbe<f64>` shadows the
/// trait's `false` for every other concrete type.
pub struct FloatProbe<T: ?Sized>(core::marker::PhantomData<T>);

/// The `false` default of [`FloatProbe::IS_FLOAT`].
pub trait NotFloat {
    const IS_FLOAT: bool = false;
}

impl<T: ?Sized> NotFloat for FloatProbe<T> {}

impl FloatProbe<f32> {
    pub const IS_FLOAT: bool = true;
}

impl FloatProbe<f64> {
    pub const IS_FLOAT: bool = true;
}

#[cfg(test)]
mod float_probe_tests {
    use super::{FloatProbe, NotFloat as _};

    type Price = f64;

    #[test]
    fn only_floats_are_floats_under_any_name() {
        const {
            assert!(FloatProbe::<f32>::IS_FLOAT);
            assert!(FloatProbe::<Price>::IS_FLOAT);
            assert!(!FloatProbe::<u64>::IS_FLOAT);
            assert!(!FloatProbe::<[f64; 2]>::IS_FLOAT);
        }
    }
}

#[cfg(all(test, not(feature = "pinocchio")))]
mod borrowed_account_tests {
    use {
        super::*,
        alloc::{boxed::Box, rc::Rc},
        core::cell::RefCell,
    };

    fn account(lamports: u64, data: &[u8]) -> UncheckedAccount {
        let data: &'static mut [u8] = Box::leak(data.to_vec().into_boxed_slice());
        UncheckedAccount::from_data(Box::leak(Box::new(UncheckedAccountData {
            key: Box::leak(Box::new(Address::default())),
            lamports: Rc::new(RefCell::new(Box::leak(Box::new(lamports)))),
            data: Rc::new(RefCell::new(data)),
            owner: Box::leak(Box::new(Address::default())),
            _unused: 0,
            is_signer: false,
            is_writable: true,
            executable: false,
        })))
    }

    #[test]
    fn an_unborrowed_account_reads_succeed() {
        let info = account(7, &[1, 2, 3]);
        assert!(info.lamports() == Ok(7));
        assert!(info.data_len() == Ok(3));
        assert!(info.data_is_empty() == Ok(false));
        assert!(account(0, &[]).data_is_empty() == Ok(true));
    }

    #[test]
    fn a_mutable_borrow_makes_the_reads_fail_instead_of_panicking() {
        let info = account(7, &[1, 2, 3]);
        let _data = info.data.borrow_mut();
        let _lamports = info.lamports.borrow_mut();
        assert!(info.lamports().is_err());
        assert!(info.data_len().is_err());
        assert!(info.data_is_empty().is_err());
    }
}

#[cfg(test)]
pub(crate) mod portable_unchecked_account_tests {
    use {super::UncheckedAccount, alloc::boxed::Box};

    fn account() -> UncheckedAccount {
        account_with(true, false, true, 9)
    }

    #[cfg(not(feature = "pinocchio"))]
    pub(crate) fn account_with(
        signer: bool,
        writable: bool,
        executable: bool,
        owner: u8,
    ) -> UncheckedAccount {
        use {
            super::{Address, UncheckedAccountData},
            alloc::rc::Rc,
            core::cell::RefCell,
        };

        let data: &'static mut [u8] = Box::leak([1u8, 2, 3].to_vec().into_boxed_slice());
        UncheckedAccount::from_data(Box::leak(Box::new(UncheckedAccountData {
            key: Box::leak(Box::new(Address::new_from_array([5u8; 32]))),
            lamports: Rc::new(RefCell::new(Box::leak(Box::new(42u64)))),
            data: Rc::new(RefCell::new(data)),
            owner: Box::leak(Box::new(Address::new_from_array([owner; 32]))),
            _unused: 0,
            is_signer: signer,
            is_writable: writable,
            executable,
        })))
    }

    #[cfg(feature = "pinocchio")]
    pub(crate) fn account_with(
        signer: bool,
        writable: bool,
        executable: bool,
        owner: u8,
    ) -> UncheckedAccount {
        use pinocchio::account::{AccountView, RuntimeAccount};

        let words: &'static mut [u64; 16] = Box::leak(Box::new([0u64; 16]));
        // SAFETY: `words` is 128 bytes, 8-aligned, and nothing else uses it.
        let bytes = unsafe { core::slice::from_raw_parts_mut(words.as_mut_ptr() as *mut u8, 128) };
        bytes[..4].copy_from_slice(&[0xFF, signer as u8, writable as u8, executable as u8]);
        bytes[8..40].fill(5);
        bytes[40..72].fill(owner);
        bytes[72..80].copy_from_slice(&42u64.to_le_bytes());
        bytes[80..88].copy_from_slice(&3u64.to_le_bytes());
        bytes[88..91].copy_from_slice(&[1, 2, 3]);
        UncheckedAccount {
            // SAFETY: the buffer above is laid out as a `RuntimeAccount`.
            view: unsafe { AccountView::new_unchecked(words.as_mut_ptr() as *mut RuntimeAccount) },
        }
    }

    #[test]
    fn both_runtimes_answer_the_same_calls_the_same_way() {
        let info = account();
        assert!(info.is_signer());
        assert!(!info.is_writable());
        assert!(info.is_executable());
        assert!(info.lamports() == Ok(42));
        assert!(info.data_len() == Ok(3));
        assert!(info.data_is_empty() == Ok(false));
        assert!(info.try_borrow_data().unwrap()[..] == [1u8, 2, 3]);
        let address = info.address();
        assert!(AsRef::<[u8]>::as_ref(&address) == [5u8; 32]);
        let owner = info.owner();
        assert!(AsRef::<[u8]>::as_ref(&owner) == [9u8; 32]);
    }
}

#[cfg(all(test, not(feature = "pinocchio")))]
mod find_program_address_const_tests {
    use super::{find_program_address_const, Address, ConstSeed};

    const PROGRAM: Address = Address::new_from_array([7u8; 32]);
    const OTHER_PROGRAM: Address = Address::new_from_array([201u8; 32]);
    const ONE_SEED: (Address, u8) = find_program_address_const(&[b"vault"], &PROGRAM);
    const MIXED_SEEDS: (Address, u8) = find_program_address_const(
        &[
            b"config",
            ConstSeed([1u8, 2, 3, 4]).bytes(),
            ConstSeed("name").bytes(),
            ConstSeed(b'x').bytes(),
            ConstSeed(OTHER_PROGRAM).bytes(),
        ],
        &PROGRAM,
    );
    const NO_SEEDS: (Address, u8) = find_program_address_const(&[], &OTHER_PROGRAM);
    const REFERENCED_SEEDS: (Address, u8) = find_program_address_const(
        &[
            ConstSeed("config").bytes(),
            &ConstSeed(7u64).bytes(),
            &ConstSeed(-2i32).bytes(),
            ConstSeed(9u8).bytes(),
            ConstSeed(OTHER_PROGRAM).bytes(),
        ],
        &PROGRAM,
    );

    #[test]
    fn integer_seeds_are_little_endian_and_match_the_host_derivation() {
        assert!(
            REFERENCED_SEEDS
                == Address::find_program_address(
                    &[
                        b"config",
                        &7u64.to_le_bytes(),
                        &(-2i32).to_le_bytes(),
                        &[9u8],
                        OTHER_PROGRAM.as_ref(),
                    ],
                    &PROGRAM,
                )
        );
    }

    #[test]
    fn matches_the_host_derivation() {
        assert!(ONE_SEED == Address::find_program_address(&[b"vault"], &PROGRAM));
        assert!(
            MIXED_SEEDS
                == Address::find_program_address(
                    &[
                        b"config",
                        &[1u8, 2, 3, 4],
                        b"name",
                        b"x",
                        OTHER_PROGRAM.as_ref(),
                    ],
                    &PROGRAM,
                )
        );
        assert!(NO_SEEDS == Address::find_program_address(&[], &OTHER_PROGRAM));
    }
}

/// Writes `seeds` followed by `bump_slice`, `program_id`'s bytes, and the
/// `"ProgramDerivedAddress"` domain tag into the front of `scratch`, and
/// returns exactly that written prefix: the hash input for one PDA
/// derivation. Shared by every PDA-hashing function in this module. Slots past
/// the returned prefix are never written, so `scratch` may start
/// uninitialized. Caller must ensure `seeds.len() < MAX_PDA_SEEDS` (every
/// caller `assert!`s this immediately before calling).
fn build_pda_hash_inputs<'a, 's>(
    scratch: &'s mut [core::mem::MaybeUninit<&'a [u8]>; MAX_PDA_SEEDS + 3],
    seeds: &[&'a [u8]],
    bump_slice: &'a [u8],
    program_id: &'a Address,
) -> &'s [&'a [u8]] {
    let mut n = 0;
    for seed in seeds {
        scratch[n].write(*seed);
        n += 1;
    }
    scratch[n].write(bump_slice);
    n += 1;
    scratch[n].write(program_id.as_ref());
    n += 1;
    scratch[n].write(b"ProgramDerivedAddress");
    n += 1;
    // SAFETY: slots `0..n` were each written above, and `MaybeUninit<T>` has
    // the same layout as `T`.
    unsafe { core::slice::from_raw_parts(scratch.as_ptr() as *const &'a [u8], n) }
}

/// Derives a PDA address for arbitrary `seeds` under `program_id` at the
/// given `bump`, via a single hash with no curve check
/// (`create_program_address`-equivalent minus the on-curve rejection), so the
/// caller must already know `bump` and must not rely on this alone to prove
/// the result is off-curve. The one shared implementation behind the
/// `#[account(seeds = [...], bump = ...)]` constraint naclac-derive generates
/// and `associated_token::derive_ata_address`. Also what hand-written
/// instruction code uses to verify an arbitrary `UncheckedAccount` (e.g. one of
/// a `Remaining<UncheckedAccount>` field) against an expected PDA, which no declarative
/// `#[account(...)]` constraint can reach.
///
/// Panics if `seeds.len() >= MAX_PDA_SEEDS`: with the bump that makes more
/// than the `MAX_PDA_SEEDS` the runtime's `create_program_address` accepts.
#[inline(always)]
pub fn derive_program_address(seeds: &[&[u8]], bump: u8, program_id: &Address) -> Address {
    assert!(
        seeds.len() < MAX_PDA_SEEDS,
        "derive_program_address: a PDA takes at most 15 seeds besides the bump"
    );

    let bump_arr = [bump];
    let mut scratch = [core::mem::MaybeUninit::<&[u8]>::uninit(); MAX_PDA_SEEDS + 3];
    let inputs = build_pda_hash_inputs(&mut scratch, seeds, &bump_arr[..], program_id);
    Address::new_from_array(pda_hash(inputs))
}

/// SHA-256 over the concatenation of `inputs`: the raw PDA hash, before any
/// curve check. Shared by every PDA-hashing function in this module.
#[inline(always)]
fn pda_hash(inputs: &[&[u8]]) -> [u8; 32] {
    #[cfg(not(feature = "pinocchio"))]
    {
        solana_sha256_hasher::hashv(inputs).to_bytes()
    }

    #[cfg(feature = "pinocchio")]
    {
        let mut out = core::mem::MaybeUninit::<[u8; 32]>::uninit();
        // SAFETY: `sol_sha256` reads `inputs` as an array of `(ptr, len)`
        // pairs, which is `&[u8]`'s layout on SBF, and every element outlives
        // the call. On return it has written all 32 bytes of `out`; on failure
        // the runtime aborts the program rather than returning.
        unsafe {
            solana_define_syscall::definitions::sol_sha256(
                inputs.as_ptr() as *const u8,
                inputs.len() as u64,
                out.as_mut_ptr().cast::<u8>(),
            );
            out.assume_init()
        }
    }
}

/// The 32 bytes of an address as four native-endian words.
#[inline(always)]
fn address_words(bytes: [u8; 32]) -> [u64; 4] {
    // SAFETY: both types are 32 bytes, and every bit pattern is a valid `[u64; 4]`.
    unsafe { core::mem::transmute::<[u8; 32], [u64; 4]>(bytes) }
}

/// Whether the PDA hash of `inputs` equals `expected`, where `expected` is
/// the 32-byte address reinterpreted as four native-endian words. Compares
/// word by word, stopping at the first mismatch; not constant-time, so only
/// for public data such as addresses.
#[inline(always)]
fn pda_hash_matches(inputs: &[&[u8]], expected: &[u64; 4]) -> bool {
    #[cfg(not(feature = "pinocchio"))]
    {
        let hash: [u64; 4] = address_words(pda_hash(inputs));
        hash == *expected
    }

    #[cfg(feature = "pinocchio")]
    {
        let mut out = core::mem::MaybeUninit::<[u64; 4]>::uninit();
        let words = out.as_mut_ptr().cast::<u64>();
        // SAFETY: as in `pda_hash`; `out` is 32 bytes and 8-byte aligned, and
        // `sol_sha256` initializes all of it before the reads below. The
        // volatile reads keep each word compare a separate branch instead of
        // letting LLVM merge the four compares into branch-free boolean code.
        unsafe {
            solana_define_syscall::definitions::sol_sha256(
                inputs.as_ptr() as *const u8,
                inputs.len() as u64,
                words.cast::<u8>(),
            );
            core::ptr::read_volatile(words) == expected[0]
                && core::ptr::read_volatile(words.add(1)) == expected[1]
                && core::ptr::read_volatile(words.add(2)) == expected[2]
                && core::ptr::read_volatile(words.add(3)) == expected[3]
        }
    }
}

#[cfg(all(test, not(feature = "pinocchio")))]
mod pda_hash_matches_tests {
    use super::{address_words, pda_hash, pda_hash_matches};

    fn words(bytes: [u8; 32]) -> [u64; 4] {
        address_words(bytes)
    }

    #[test]
    fn address_words_are_the_native_endian_words_of_the_bytes() {
        let mut bytes = [0u8; 32];
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = (index as u8).wrapping_mul(37).wrapping_add(11);
        }
        let expected = core::array::from_fn(|word| {
            let mut chunk = [0u8; 8];
            chunk.copy_from_slice(&bytes[word * 8..word * 8 + 8]);
            u64::from_ne_bytes(chunk)
        });
        assert_eq!(address_words(bytes), expected);
    }

    #[test]
    fn matches_its_own_hash() {
        let inputs: [&[u8]; 2] = [b"seed", &[7]];
        assert!(pda_hash_matches(&inputs, &words(pda_hash(&inputs))));
    }

    #[test]
    fn a_difference_in_any_byte_is_detected() {
        let inputs: [&[u8]; 2] = [b"seed", &[7]];
        let hash = pda_hash(&inputs);
        for i in 0..32 {
            let mut other = hash;
            other[i] ^= 1;
            assert!(!pda_hash_matches(&inputs, &words(other)));
        }
    }
}

/// Finds the canonical off-curve PDA for `seeds` under `program_id`, the same
/// answer real `find_program_address` would give, via `sol_sha256` +
/// `sol_curve_validate_point` called directly rather than the native
/// `sol_try_find_program_address` syscall — Quasar's `based_try_find_program_address`
/// and Anchor v2's `find_and_verify_program_address` both use this same pair
/// of primitives instead of the all-in-one native syscall because it measures
/// cheaper per attempt (naclac's own bench: ~1,530 CU/attempt via the native
/// syscall vs ~550 CU/attempt via this pair, on the pinocchio backend).
///
/// Unlike `derive_program_address` above (which only checks a caller-supplied
/// bump for self-consistency), this performs the real, bounded 256-iteration
/// search naclac otherwise bans on-chain — the one place naclac still needs
/// it: establishing that a fresh PDA under dynamic (non-literal) seeds is
/// canonical at the moment it's created, since no compile-time precomputation
/// is possible for seeds that aren't known until runtime.
///
/// Panics if `seeds.len() >= MAX_PDA_SEEDS`, matching `derive_program_address`.
/// Returns `NaclacError::ConstraintSeeds` in the cryptographically
/// unreachable case where no bump in 0..=255 lands off-curve.
///
/// Returns the derived address. To check an address already in hand, use
/// [`verify_canonical_address`], which runs the same search without returning
/// a copy of it.
pub fn find_program_address(seeds: &[&[u8]], program_id: &Address) -> Result<(Address, u8)> {
    match search_canonical(seeds, program_id) {
        Some((hash, bump)) => Ok((Address::new_from_array(hash), bump)),
        None => Err(NaclacError::ConstraintSeeds.into()),
    }
}

/// The bump of `expected` when `expected` is the canonical off-curve PDA of
/// `seeds` under `program_id`, and `None` for any other address, including a
/// PDA at a lower bump. The same search as [`find_program_address`], with the
/// derived address compared against `expected` in place instead of returned.
///
/// Use it for an address that nothing else proves this program created: an
/// account that may not exist yet, or whose owner is not validated. For an
/// existing account with a validated owner, `find_bump_for_address` is enough.
///
/// Panics if `seeds.len() >= MAX_PDA_SEEDS`.
pub fn verify_canonical_address(
    seeds: &[&[u8]],
    program_id: &Address,
    expected: &Address,
) -> Option<u8> {
    let (hash, bump) = search_canonical(seeds, program_id)?;
    (address_words(hash) == address_words(expected.to_bytes())).then_some(bump)
}

/// The search behind [`find_program_address`] and [`verify_canonical_address`]:
/// the 32 bytes and the bump of the canonical off-curve PDA of `seeds` under
/// `program_id`, or `None` in the cryptographically unreachable case where no
/// bump in 0..=255 lands off-curve. Panics if `seeds.len() >= MAX_PDA_SEEDS`.
#[inline(always)]
fn search_canonical(seeds: &[&[u8]], program_id: &Address) -> Option<([u8; 32], u8)> {
    assert!(
        seeds.len() < MAX_PDA_SEEDS,
        "canonical PDA search: a PDA takes at most 15 seeds besides the bump"
    );

    let mut bump_arr = [255u8];
    // Raw-pointer-derived slice, not `&bump_arr[..]`: the loop below mutates
    // `bump_arr` on every iteration while `scratch[bump_idx]` still holds a
    // reference into it from the previous iteration, which a safe `&[u8]`
    // borrow can't express (the borrow checker can't prove per-element array
    // liveness precisely enough here) — Quasar's `based_try_find_program_address`
    // hits the same wall and resolves it the same way.
    //
    // SAFETY: `bump_ptr` stays valid for `bump_arr`'s lifetime (both are
    // function-local and `bump_arr` is never moved). The slice this produces
    // is only ever read by the syscalls below as a raw `(ptr, len)` pair —
    // never through a real Rust reference — so mutating the byte behind it
    // between iterations via `bump_ptr.write` is not a live-reference aliasing
    // violation, just sequential, single-threaded byte reuse.
    let bump_ptr = bump_arr.as_mut_ptr();
    let bump_slice: &[u8] = unsafe { core::slice::from_raw_parts(bump_ptr, 1) };

    let mut scratch = [core::mem::MaybeUninit::<&[u8]>::uninit(); MAX_PDA_SEEDS + 3];
    let inputs = build_pda_hash_inputs(&mut scratch, seeds, bump_slice, program_id);

    const CURVE25519_EDWARDS: u64 = 0;
    let mut bump: i16 = 255;
    while bump >= 0 {
        // SAFETY: same invariant as `bump_slice`'s construction above —
        // `scratch[bump_idx]` already points at this exact byte; writing
        // through the raw pointer changes what the next syscall call reads
        // without needing to re-borrow or re-store the slice.
        unsafe { bump_ptr.write(bump as u8) };

        let hash_bytes = pda_hash(inputs);

        #[cfg(not(feature = "pinocchio"))]
        // SAFETY: `sol_curve_validate_point` is a native Solana SBF syscall;
        // `hash_bytes` is a valid 32-byte buffer for the duration of the call.
        // Returns 0 if the point is a valid curve point (on-curve, invalid
        // PDA), non-zero if off-curve (valid PDA) — same convention Quasar
        // and Anchor v2's own usage of this syscall document.
        let off_curve = unsafe {
            solana_define_syscall::definitions::sol_curve_validate_point(
                CURVE25519_EDWARDS,
                hash_bytes.as_ptr(),
                core::ptr::null_mut(),
            ) != 0
        };

        #[cfg(feature = "pinocchio")]
        // SAFETY: same syscall and convention as the non-pinocchio branch above.
        let off_curve = unsafe {
            solana_define_syscall::definitions::sol_curve_validate_point(
                CURVE25519_EDWARDS,
                hash_bytes.as_ptr(),
                core::ptr::null_mut(),
            ) != 0
        };

        if off_curve {
            return Some((hash_bytes, bump as u8));
        }
        bump -= 1;
    }

    None
}

/// Returns the first bump, searching 255 down to 0, for which `seeds` plus
/// that bump derive `expected` under `program_id`, or `None` if no bump does.
/// One hash per candidate and no curve check, so it is only sound when
/// `expected` is the address of an account that already exists and is owned
/// by a program other than the System Program: such an account can only have
/// been created by a program signing for that address, which the runtime only
/// permits at a valid off-curve PDA. Never call it for an account that may not
/// exist yet, or whose owner has not been validated.
///
/// Panics if `seeds.len() >= MAX_PDA_SEEDS`, matching `derive_program_address`.
#[inline(always)]
pub fn find_bump_for_address(
    seeds: &[&[u8]],
    program_id: &Address,
    expected: &Address,
) -> Option<u8> {
    assert!(
        seeds.len() < MAX_PDA_SEEDS,
        "find_bump_for_address: a PDA takes at most 15 seeds besides the bump"
    );

    let expected_words: [u64; 4] = address_words(expected.to_bytes());

    let mut bump_arr = [255u8];
    // SAFETY: same invariant as `find_program_address`'s `bump_slice`: the
    // slice is only read by the hash syscall as a raw `(ptr, len)` pair, so
    // rewriting the byte behind it between iterations aliases no live reference.
    let bump_ptr = bump_arr.as_mut_ptr();
    let bump_slice: &[u8] = unsafe { core::slice::from_raw_parts(bump_ptr, 1) };

    let mut scratch = [core::mem::MaybeUninit::<&[u8]>::uninit(); MAX_PDA_SEEDS + 3];
    let inputs = build_pda_hash_inputs(&mut scratch, seeds, bump_slice, program_id);

    let mut bump: i16 = 255;
    while bump >= 0 {
        // SAFETY: see `bump_slice` above.
        unsafe { bump_ptr.write(bump as u8) };

        if pda_hash_matches(inputs, &expected_words) {
            return Some(bump as u8);
        }
        bump -= 1;
    }

    None
}

#[cfg(kani)]
mod pda_kani_proofs {
    use super::*;

    /// Proves `build_pda_hash_inputs` never panics for any `seeds.len() <=
    /// MAX_PDA_SEEDS` and returns exactly `seeds.len() + 3` slots (every
    /// seed, plus bump/program_id/domain-tag) in the documented order — a
    /// wrong index or dropped element would silently derive the wrong PDA for
    /// every account in the framework. Every returned slot is a direct
    /// reference passthrough, so `core::ptr::eq` on each slot proves the same
    /// reference landed in the right place. Reading any returned slot also
    /// proves it was initialized, since the buffer starts uninitialized.
    #[kani::proof]
    fn prove_build_pda_hash_inputs_within_limit_is_correct() {
        let s0: [u8; 4] = kani::any();
        let s1: [u8; 4] = kani::any();
        let seeds: [&[u8]; 2] = [&s0, &s1];
        let bump_arr = [kani::any::<u8>()];
        let program_id_bytes: [u8; 32] = kani::any();
        let program_id = Address::new_from_array(program_id_bytes);

        let mut scratch = [core::mem::MaybeUninit::<&[u8]>::uninit(); MAX_PDA_SEEDS + 3];
        let inputs = build_pda_hash_inputs(&mut scratch, &seeds, &bump_arr[..], &program_id);

        assert_eq!(
            inputs.len(),
            seeds.len() + 3,
            "must hold every seed plus bump/program_id/domain-tag"
        );
        assert!(core::ptr::eq(inputs[0].as_ptr(), s0.as_ptr()) && inputs[0].len() == s0.len());
        assert!(core::ptr::eq(inputs[1].as_ptr(), s1.as_ptr()) && inputs[1].len() == s1.len());
        assert!(
            core::ptr::eq(inputs[2].as_ptr(), bump_arr.as_ptr())
                && inputs[2].len() == bump_arr.len()
        );
        let program_id_ref = program_id.as_ref();
        assert!(
            core::ptr::eq(inputs[3].as_ptr(), program_id_ref.as_ptr())
                && inputs[3].len() == program_id_ref.len()
        );
        assert!(inputs[4].len() == b"ProgramDerivedAddress".len());
    }

    /// Proves the slot index this function builds up (seeds + 3 fixed
    /// entries) never exceeds the `MAX_PDA_SEEDS + 3`-sized scratch buffer,
    /// for the full real range of `seeds.len()` (0..=16), not just the 2-seed
    /// case the correctness proof above uses for tractability.
    #[kani::proof]
    #[kani::unwind(20)]
    fn prove_build_pda_hash_inputs_never_overflows_scratch_at_max_seeds() {
        let seed_bytes: [u8; 1] = kani::any();
        let seed: &[u8] = &seed_bytes;
        let num_seeds: usize = kani::any();
        kani::assume(num_seeds <= MAX_PDA_SEEDS);
        let seeds_storage = [seed; MAX_PDA_SEEDS];
        let seeds = &seeds_storage[..num_seeds];

        let bump_arr = [0u8];
        let program_id = Address::new_from_array([0u8; 32]);
        let mut scratch = [core::mem::MaybeUninit::<&[u8]>::uninit(); MAX_PDA_SEEDS + 3];
        let inputs = build_pda_hash_inputs(&mut scratch, seeds, &bump_arr[..], &program_id);
        assert!(inputs.len() == num_seeds + 3);
    }

    /// **Cannot pass as written — kept as documented evidence of a genuine
    /// Kani tooling limitation, not a bug to fix or a slow proof to wait
    /// out.** Attempting to exercise `derive_program_address`'s real
    /// `solana_hash::hashv` call hits `TerminatorKind::InlineAsm is
    /// not currently supported by Kani` inside
    /// `std::arch::x86_64::__cpuid_count` — the `sha2` crate this depends on
    /// does runtime CPU-feature detection via literal `cpuid` inline
    /// assembly (to pick hardware-accelerated vs. software SHA), and Kani's
    /// MIR-to-GOTO translator cannot model inline assembly on any target,
    /// regardless of time or compute budget. Unlike the `u128`-arithmetic
    /// proofs elsewhere in this audit (genuinely slow, but CI can finish
    /// them given enough time), raising CI compute does not help here —
    /// this is the same class of hard wall `find_program_address` already
    /// hits via its `sol_curve_validate_point` syscall dependency, just
    /// reached through a different path. The provable subset of this
    /// function's own logic is `build_pda_hash_inputs` above, which is
    /// already fully proven; the hash call itself is third-party crate
    /// behavior outside naclac's own code to verify.
    #[kani::proof]
    #[kani::unwind(80)]
    fn prove_derive_program_address_never_panics() {
        let s0: [u8; 4] = kani::any();
        let seeds: [&[u8]; 1] = [&s0];
        let bump: u8 = kani::any();
        let program_id_bytes: [u8; 32] = kani::any();
        let program_id = Address::new_from_array(program_id_bytes);
        let _ = derive_program_address(&seeds, bump, &program_id);
    }

    // `find_program_address` has no end-to-end proof here, deliberately:
    // every code path through it calls `sol_curve_validate_point`, a native
    // Solana syscall declared `extern "C"` with no body — Kani cannot
    // execute a foreign function it has no implementation for, so any
    // harness that actually reaches that call fails with "not currently
    // supported by Kani" regardless of how much time or CI budget is spent
    // on it. This is a hard tooling limitation, not a resource/speed
    // problem like the `u128`/hash cases above. The provable subset of this
    // function's own logic (the scratch-buffer construction) is exactly
    // `build_pda_hash_inputs`, already proven above since both functions
    // share it.
}

/// Trait for Naclac-compatible POD types (including Option<T> support)
pub trait NaclacPod: Sized {
    /// `true` only when every pattern of `size_of::<Self>()` bytes is a valid
    /// value and `naclac_size() == size_of::<Self>()`. An array of such a type
    /// is then read with one unaligned copy instead of element by element.
    const RAW_BYTES: bool = false;

    fn naclac_from_bytes(data: &[u8]) -> Self;
    fn naclac_size() -> usize;

    /// Like [`Self::naclac_from_bytes`], but `None` for bytes that are not a
    /// valid value (an unknown enum tag, an `Option` tag other than 0/1)
    /// instead of panicking. Every instruction-argument reader uses this one.
    /// Types whose every byte pattern is valid keep the default.
    #[inline(always)]
    fn naclac_try_from_bytes(data: &[u8]) -> Option<Self> {
        Some(Self::naclac_from_bytes(data))
    }
}

#[macro_export]
macro_rules! impl_naclac_pod {
    ($($t:ty),*) => {
        $(
            impl $crate::prelude::NaclacPod for $t {
                const RAW_BYTES: bool = true;

                #[inline(always)]
                fn naclac_from_bytes(data: &[u8]) -> Self {
                    // SAFETY: We expect the data to be the correct size and valid for the type.
                    // We use read_unaligned to avoid alignment issues in zero-copy buffers.
                    unsafe { core::ptr::read_unaligned(data.as_ptr() as *const Self) }
                }
                #[inline(always)]
                fn naclac_size() -> usize {
                    core::mem::size_of::<$t>()
                }
            }
        )*
    };
}
pub use impl_naclac_pod;

impl<T: NaclacPod> NaclacPod for Option<T> {
    #[inline(always)]
    fn naclac_from_bytes(data: &[u8]) -> Self {
        match data[0] {
            0 => None,
            1 => Some(T::naclac_from_bytes(&data[1..1 + T::naclac_size()])),
            _ => panic!("Option tag must be 0 or 1"),
        }
    }
    #[inline(always)]
    fn naclac_try_from_bytes(data: &[u8]) -> Option<Self> {
        match data[0] {
            0 => Some(None),
            1 => T::naclac_try_from_bytes(&data[1..1 + T::naclac_size()]).map(Some),
            _ => None,
        }
    }
    #[inline(always)]
    fn naclac_size() -> usize {
        1 + T::naclac_size()
    }
}

impl_naclac_pod!(u8, u16, u32, u64, u128, i8, i16, i32, i64, i128, Address);

#[cfg(feature = "bytemuck")]
impl NaclacPod for Bool {
    #[inline(always)]
    fn naclac_from_bytes(data: &[u8]) -> Self {
        decode_validated(data).expect("Bool byte must be 0 or 1")
    }

    #[inline(always)]
    fn naclac_try_from_bytes(data: &[u8]) -> Option<Self> {
        decode_validated(data)
    }

    #[inline(always)]
    fn naclac_size() -> usize {
        core::mem::size_of::<Self>()
    }
}

#[cfg(feature = "bytemuck")]
impl<T: bytemuck::Pod + PodValidate, const N: usize> NaclacPod for FixedVec<T, N> {
    #[inline(always)]
    fn naclac_from_bytes(data: &[u8]) -> Self {
        decode_validated(data).expect("FixedVec bytes failed validation")
    }

    #[inline(always)]
    fn naclac_try_from_bytes(data: &[u8]) -> Option<Self> {
        decode_validated(data)
    }

    #[inline(always)]
    fn naclac_size() -> usize {
        core::mem::size_of::<Self>()
    }
}

#[cfg(feature = "bytemuck")]
impl<const N: usize> NaclacPod for FixedString<N> {
    #[inline(always)]
    fn naclac_from_bytes(data: &[u8]) -> Self {
        decode_validated(data).expect("FixedString bytes failed validation")
    }

    #[inline(always)]
    fn naclac_try_from_bytes(data: &[u8]) -> Option<Self> {
        decode_validated(data)
    }

    #[inline(always)]
    fn naclac_size() -> usize {
        core::mem::size_of::<Self>()
    }
}

/// A fixed array of any `NaclacPod` element, encoded as its elements in order
/// with no length prefix, the same bytes Borsh and Wincode use. Each element is
/// validated as a lone argument of its type would be.
impl<T: NaclacPod, const N: usize> NaclacPod for [T; N] {
    const RAW_BYTES: bool = T::RAW_BYTES;

    #[inline(always)]
    fn naclac_from_bytes(data: &[u8]) -> Self {
        if T::RAW_BYTES {
            // SAFETY: `T::RAW_BYTES` guarantees every byte pattern is a valid
            // `T` and `T::naclac_size() == size_of::<T>()`, so `[T; N]` is
            // exactly `naclac_size()` bytes, which the caller provides.
            // `read_unaligned` avoids alignment requirements in zero-copy
            // instruction-data buffers.
            return unsafe { core::ptr::read_unaligned(data.as_ptr() as *const Self) };
        }
        let size = T::naclac_size();
        core::array::from_fn(|index| T::naclac_from_bytes(&data[index * size..(index + 1) * size]))
    }

    #[inline(always)]
    fn naclac_try_from_bytes(data: &[u8]) -> Option<Self> {
        if !T::RAW_BYTES {
            let size = T::naclac_size();
            for index in 0..N {
                T::naclac_try_from_bytes(&data[index * size..(index + 1) * size])?;
            }
        }
        Some(Self::naclac_from_bytes(data))
    }

    #[inline(always)]
    fn naclac_size() -> usize {
        N * T::naclac_size()
    }
}

/// Deserializes an instruction argument from `data` starting at `*offset`,
/// advancing `*offset` past the consumed bytes. Unlike `NaclacPod` (fixed
/// size, known without reading the buffer), this also covers argument types
/// whose encoded length depends on their own content — namely an
/// `#[instruction_args]`-grouped struct containing a `ZcString`/`ZcVec`
/// field, whose macro-generated impl parses its fields one at a time instead
/// of implementing `NaclacPod` (a length-prefixed dynamic field can never be
/// read via a single raw `size_of`-based byte cast). `program.rs`'s
/// instruction dispatch calls this uniformly for every non-collection
/// instruction argument, fixed- or dynamic-size alike.
pub trait NaclacArgs<'a>: Sized {
    fn naclac_deserialize(data: &'a [u8], offset: &mut usize) -> NaclacResult<Self>;
}

impl<'a, T: NaclacPod> NaclacArgs<'a> for T {
    #[inline(always)]
    fn naclac_deserialize(data: &'a [u8], offset: &mut usize) -> NaclacResult<Self> {
        let sz = T::naclac_size();
        if data.len() < *offset + sz {
            return Err(NaclacError::InvalidInstructionData.err(0));
        }
        let val = T::naclac_try_from_bytes(&data[*offset..*offset + sz])
            .ok_or_else(|| NaclacError::InvalidInstructionData.err(0))?;
        *offset += sz;
        Ok(val)
    }
}

/// An element of a heap `Vec<Vec<u8>>` or `Vec<String>` instruction argument:
/// built from the bytes that follow its own u32 length.
pub trait LengthPrefixedItem: Sized {
    fn from_prefixed_bytes(bytes: &[u8]) -> NaclacResult<Self>;
}

impl LengthPrefixedItem for Vec<u8> {
    fn from_prefixed_bytes(bytes: &[u8]) -> NaclacResult<Self> {
        Ok(bytes.to_vec())
    }
}

impl LengthPrefixedItem for String {
    fn from_prefixed_bytes(bytes: &[u8]) -> NaclacResult<Self> {
        String::from_utf8(bytes.to_vec()).map_err(|_| NaclacError::InvalidInstructionData.err(0))
    }
}

/// Reads `count` items of a heap `Vec<Vec<u8>>` or `Vec<String>` argument from
/// `data` at `*offset`, each as a u32 LE byte length followed by that many
/// bytes, advancing `*offset` past all of them. The argument's own prefix is
/// the element count, since the elements have no fixed size.
pub fn read_length_prefixed_items<T: LengthPrefixedItem>(
    data: &[u8],
    offset: &mut usize,
    count: usize,
) -> NaclacResult<Vec<T>> {
    // Every item takes at least its 4-byte length, so a larger count cannot be
    // satisfied by the remaining bytes; this also bounds the allocation below.
    if count > data.len().saturating_sub(*offset) / 4 {
        return Err(NaclacError::InvalidInstructionData.err(0));
    }
    let mut items = Vec::with_capacity(count);
    for _ in 0..count {
        let len_end = *offset + 4;
        if data.len() < len_end {
            return Err(NaclacError::InvalidInstructionData.err(0));
        }
        let mut len_bytes = [0u8; 4];
        len_bytes.copy_from_slice(&data[*offset..len_end]);
        let len = u32::from_le_bytes(len_bytes) as usize;
        let item_end = len_end
            .checked_add(len)
            .ok_or_else(|| NaclacError::InvalidInstructionData.err(0))?;
        if data.len() < item_end {
            return Err(NaclacError::InvalidInstructionData.err(0));
        }
        items.push(T::from_prefixed_bytes(&data[len_end..item_end])?);
        *offset = item_end;
    }
    Ok(items)
}

#[cfg(feature = "pinocchio")]
impl core::ops::Deref for Address {
    type Target = [u8; 32];
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[cfg(feature = "pinocchio")]
impl core::fmt::Debug for Address {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Address(")?;
        for byte in self.0.iter() {
            write!(f, "{:02x}", byte)?;
        }
        write!(f, ")")
    }
}

#[cfg(feature = "pinocchio")]
impl Address {
    pub const fn new_from_array(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// For compatibility with Solana-style code expecting .to_bytes()
    pub fn to_bytes(&self) -> [u8; 32] {
        self.0
    }

    /// Convert from a pinocchio `Address`.
    /// SAFETY: `Address` is `#[repr(transparent)]` over `[u8; 32]`.
    #[inline(always)]
    pub fn from_address(addr: &PinocchioAddress) -> Self {
        // SAFETY: Address is #[repr(transparent)] over [u8; 32].
        // We use a pointer read here to ensure no alignment issues during the cast.
        Self(unsafe { *(addr as *const PinocchioAddress as *const [u8; 32]) })
    }

    /// Borrow a pinocchio `Address` as this `Address`, without copying it.
    #[inline(always)]
    pub fn from_address_ref(addr: &PinocchioAddress) -> &Self {
        // SAFETY: both types are `#[repr(transparent)]` over `[u8; 32]`
        // (alignment 1), so the reference cast preserves layout and validity.
        unsafe { &*(addr as *const PinocchioAddress as *const Self) }
    }

    /// Borrow as a pinocchio `Address` reference.
    /// SAFETY: `Address` is `#[repr(transparent)]` over `[u8; 32]`.
    #[inline(always)]
    pub fn as_address(&self) -> &PinocchioAddress {
        // SAFETY: Address is #[repr(transparent)] over [u8; 32], representing a 32-byte account address.
        unsafe { &*(self.0.as_ptr() as *const PinocchioAddress) }
    }
}

#[cfg(feature = "pinocchio")]
impl AsRef<[u8]> for Address {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

// SYSTEM_PROGRAM_ID is all zeros — system program address
#[cfg(feature = "pinocchio")]
// SAFETY: pinocchio_system::ID is an `Address` (a transparent [u8; 32] wrapper) which is memory-identical to our `Address`.
pub const SYSTEM_PROGRAM_ID: Address = unsafe { core::mem::transmute(pinocchio_system::ID) };

#[cfg(feature = "pinocchio")]
pub use pinocchio_system;

#[cfg(feature = "pinocchio")]
pub struct RefMut<'a> {
    slice: &'a mut [u8],
}

#[cfg(feature = "pinocchio")]
impl<'a> core::ops::Deref for RefMut<'a> {
    type Target = [u8];
    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        self.slice
    }
}

#[cfg(feature = "pinocchio")]
impl<'a> core::ops::DerefMut for RefMut<'a> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.slice
    }
}

#[cfg(feature = "pinocchio")]
#[derive(Copy, Clone)]
#[repr(transparent)]
pub struct UncheckedAccount {
    pub view: AccountView,
}

#[cfg(feature = "pinocchio")]
impl core::ops::Deref for UncheckedAccount {
    type Target = AccountView;
    fn deref(&self) -> &Self::Target {
        &self.view
    }
}

#[cfg(feature = "pinocchio")]
impl UncheckedAccount {
    pub fn data_is_empty(&self) -> Result<bool> {
        Ok(self.view.data_len() == 0)
    }

    pub fn data_len(&self) -> Result<usize> {
        Ok(self.view.data_len())
    }

    pub fn data(&self) -> &[u8] {
        // SAFETY: The AccountView provides a valid data pointer and length from the Solana runtime.
        unsafe { core::slice::from_raw_parts(self.view.data_ptr(), self.view.data_len()) }
    }

    pub fn owner(&self) -> Address {
        Address::from_address(self.view.owner())
    }

    pub fn lamports(&self) -> Result<u64> {
        Ok(self.view.lamports())
    }

    pub fn is_signer(&self) -> bool {
        self.view.is_signer()
    }

    pub fn is_writable(&self) -> bool {
        self.view.is_writable()
    }

    pub fn is_executable(&self) -> bool {
        self.view.executable()
    }

    pub fn try_borrow_data(&self) -> Result<&[u8]> {
        Ok(self.data())
    }

    pub fn try_borrow_mut_data(&self) -> Result<RefMut<'_>> {
        let view = self.view;
        // SAFETY: The AccountView provides a valid mutable data pointer and length from the Solana runtime.
        let slice =
            unsafe { core::slice::from_raw_parts_mut(view.data_ptr() as *mut u8, view.data_len()) };
        Ok(RefMut { slice })
    }

    pub fn sub_lamports(&self, amount: u64) -> Result<()> {
        let mut view = self.view;
        let new_lamports = view
            .lamports()
            .checked_sub(amount)
            .ok_or(crate::error::NaclacError::InsufficientFunds.err(0))?;
        view.set_lamports(new_lamports);
        Ok(())
    }

    pub fn add_lamports(&self, amount: u64) -> Result<()> {
        let mut view = self.view;
        let new_lamports = view
            .lamports()
            .checked_add(amount)
            .ok_or(crate::error::NaclacError::ArithmeticOverflow.err(0))?;
        view.set_lamports(new_lamports);
        Ok(())
    }

    /// Resize the account's data. `AccountView` is `Copy` (it's just a raw
    /// pointer into runtime memory — see `sub_lamports`/`add_lamports`
    /// above for the same copy-then-mutate pattern), so calling the
    /// `&mut self` `Resize::resize` on a local copy still mutates the real
    /// underlying account.
    pub fn resize(&self, new_len: usize) -> Result<()> {
        let mut view = self.view;
        pinocchio::Resize::resize(&mut view, new_len)
            .map_err(|_| crate::error::NaclacError::InvalidRealloc.err(0))
    }

    pub fn address(&self) -> Address {
        Address::from_address(self.view.address())
    }
}

#[cfg(feature = "pinocchio")]
pub type NaclacResult<T = (), E = pinocchio::error::ProgramError> = core::result::Result<T, E>;
#[cfg(feature = "pinocchio")]
pub use NaclacResult as Result;

/// Generic instruction-return-data serialization for `#[instruction]` handlers
/// declared `-> Result<T>`. `#[program]`'s dispatcher calls `to_return_data()`
/// on `Ok(value)` and passes the bytes to `set_return_data` automatically —
/// handlers never call `set_return_data` themselves. An `Option<T>` outer
/// wrapper (e.g. a handler that may or may not have anything to return) is
/// detected at macro-expansion time in `naclac-derive`, not via a blanket
/// trait impl here, since a blanket `impl<T: Pod> for T` and a blanket
/// `impl<T: NaclacReturnData> for Option<T>` are rejected by Rust's coherence
/// checker as potentially overlapping.
#[cfg(feature = "bytemuck")]
pub trait NaclacReturnData {
    fn to_return_data(&self) -> Vec<u8>;
}

#[cfg(feature = "bytemuck")]
impl<T: crate::bytemuck::Pod> NaclacReturnData for T {
    fn to_return_data(&self) -> Vec<u8> {
        crate::bytemuck::bytes_of(self).to_vec()
    }
}

#[cfg(feature = "borsh")]
pub trait NaclacReturnData {
    fn to_return_data(&self) -> Vec<u8>;
}

#[cfg(feature = "borsh")]
impl<T: crate::borsh::BorshSerialize> NaclacReturnData for T {
    fn to_return_data(&self) -> Vec<u8> {
        let mut buf = Vec::new();
        T::serialize(self, &mut buf).unwrap_or_else(|_| panic!("return data serialization failed"));
        buf
    }
}

#[cfg(feature = "wincode")]
pub trait NaclacReturnData {
    fn to_return_data(&self) -> Vec<u8>;
}

#[cfg(feature = "wincode")]
impl<T: crate::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>> NaclacReturnData
    for T
{
    fn to_return_data(&self) -> Vec<u8> {
        let size = crate::wincode::config::serialized_size(self, crate::wincode_config::CONFIG)
            .unwrap_or_else(|_| panic!("return data serialization failed"));
        let mut buf = Vec::with_capacity(size as usize);
        crate::wincode::config::serialize_into(&mut buf, self, crate::wincode_config::CONFIG)
            .unwrap_or_else(|_| panic!("return data serialization failed"));
        buf
    }
}

#[cfg(feature = "pinocchio")]
pub fn next_unchecked_account<'a, I: Iterator<Item = &'a UncheckedAccount>>(
    iter: &mut I,
) -> core::result::Result<&'a UncheckedAccount, pinocchio::error::ProgramError> {
    iter.next()
        .ok_or(crate::error::NaclacError::NotEnoughAccountKeys.err(0))
}

#[cfg(not(feature = "pinocchio"))]
pub fn next_unchecked_account<'a, I: Iterator<Item = &'a UncheckedAccount>>(
    iter: &mut I,
) -> core::result::Result<&'a UncheckedAccount, solana_program_error::ProgramError> {
    iter.next()
        .ok_or(crate::error::NaclacError::NotEnoughAccountKeys.err(0))
}

#[cfg(feature = "pinocchio")]
pub fn sol_log_data(data: &[&[u8]]) {
    #[cfg(any(target_os = "solana", target_arch = "bpf"))]
    // SAFETY: sol_log_data is a native Solana SBF syscall. The runtime guarantees it handles pointer boundaries securely.
    unsafe {
        solana_define_syscall::definitions::sol_log_data(
            data.as_ptr() as *const u8,
            data.len() as u64,
        );
    }
    #[cfg(not(any(target_os = "solana", target_arch = "bpf")))]
    let _ = data;
}

/// Logs `Program consumption: N units remaining`. Calling it before and after
/// an operation and subtracting the two logged values gives that operation's
/// cost plus the cost of the second call; an empty pair of calls measures that
/// extra cost so it can be subtracted.
#[cfg(any(feature = "solana", feature = "pinocchio"))]
pub fn sol_log_compute_units() {
    #[cfg(any(target_os = "solana", target_arch = "bpf"))]
    unsafe {
        solana_define_syscall::definitions::sol_log_compute_units_();
    }
    #[cfg(not(any(target_os = "solana", target_arch = "bpf")))]
    {
        // No-op on non-Solana targets
    }
}

// --- OFFICIAL PROGRAM IDS (PINOCCHIO) ---
#[cfg(feature = "pinocchio")]
pub const TOKEN_PROGRAM_ID: Address = unsafe {
    core::mem::transmute(pinocchio::address::address!(
        "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA"
    ))
};
#[cfg(feature = "pinocchio")]
pub const TOKEN_2022_PROGRAM_ID: Address = unsafe {
    core::mem::transmute(pinocchio::address::address!(
        "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb"
    ))
};
#[cfg(feature = "pinocchio")]
pub const ASSOCIATED_TOKEN_PROGRAM_ID: Address = unsafe {
    core::mem::transmute(pinocchio::address::address!(
        "ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL"
    ))
};
#[cfg(feature = "pinocchio")]
pub const RENT_SYSVAR_ID: Address = unsafe {
    core::mem::transmute(pinocchio::address::address!(
        "SysvarRent111111111111111111111111111111111"
    ))
};

#[cfg(not(feature = "pinocchio"))]
pub type AccountType = UncheckedAccount;

#[cfg(feature = "pinocchio")]
pub type AccountType = UncheckedAccount;

/// Makes `msg!` available through `use naclac_lang::prelude::*` on every
/// backend: the pinocchio logger, the no-op macro below, or (Solana backend
/// with `debug-mode`) the real `solana_msg::msg!`.
#[cfg(any(feature = "pinocchio", not(feature = "debug-mode")))]
pub use crate::msg;
#[cfg(all(not(feature = "pinocchio"), feature = "debug-mode"))]
pub use solana_msg::msg;

/// Pinocchio logging — bridges Naclac's `msg!` API to pinocchio_log's Logger.
/// Uses a 128-byte stack-allocated buffer. For longer messages use Logger directly.
#[cfg(feature = "pinocchio")]
#[macro_export]
macro_rules! msg {
    ($msg:expr) => {{
        let mut logger = $crate::pinocchio_log::logger::Logger::<128>::default();
        logger.append($msg);
        logger.log();
    }};
}

/// `msg!` for non-pinocchio, non-debug builds: logs nothing, and compiles to
/// nothing, but still type-checks its arguments exactly as the logging version
/// does, so an argument that only the logging build rejects (a reference to a
/// packed field, say) fails in every build and not only under `debug-mode`.
#[cfg(all(not(feature = "pinocchio"), not(feature = "debug-mode")))]
#[macro_export]
macro_rules! msg {
    ($msg:expr) => {{
        if false {
            let _: &str = $msg;
        }
    }};
    ($($arg:tt)*) => {{
        if false {
            let _ = $crate::prelude::format!($($arg)*);
        }
    }};
}

#[cfg(feature = "pinocchio")]
pub use crate::system_program;

#[cfg(feature = "pinocchio")]
pub use crate::base58;

// ===========================================================================
// Shared macros (both backends)
// ===========================================================================

/// Concise condition checking that returns a ProgramError.
/// Usage: `require!(condition, MyError::SomeVariant)`
#[macro_export]
macro_rules! require {
    ($cond:expr, $err:expr $(,)?) => {
        if !($cond) {
            return Err(($err).into());
        }
    };
}

pub use crate::event::EventCpiPayload;
pub use crate::{address, declare_id, emit, emit_cpi, require};

/// Declares the program's static ID constant.
///
/// - Solana backend: delegates to `solana_declare_id!`
/// - Pinocchio backend: creates a `pub const ID: Address` using pinocchio's
///   compile-time address parsing.
///
/// On both, the address must be the canonical base58 encoding of exactly 32
/// bytes; anything else is a compile error.
#[macro_export]
macro_rules! declare_id {
    ($id:expr) => {
        #[cfg(feature = "solana")]
        $crate::solana_declare_id!($id);

        #[cfg(not(feature = "solana"))]
        pub const ID: $crate::prelude::Address =
            unsafe { core::mem::transmute($crate::pinocchio::address::address!($id)) };
        #[cfg(not(feature = "solana"))]
        pub fn id() -> $crate::prelude::Address {
            ID
        }

        const _: () = $crate::address_literal::assert_program_address($id);
    };
}

/// Parses a base58 address literal into a `$crate::prelude::Address` constant,
/// usable anywhere (not just a crate's own program ID, unlike `declare_id!`).
/// Resolves the same Pinocchio-vs-Solana backend split `declare_id!` does
/// internally, so callers never need to know `pinocchio::address::address!`
/// returns a different (structurally identical) `Address` type that needs an
/// explicit conversion.
#[macro_export]
macro_rules! address {
    ($id:expr) => {{
        #[cfg(feature = "solana")]
        {
            $crate::solana_address::address!($id)
        }
        #[cfg(not(feature = "solana"))]
        {
            let __addr: $crate::prelude::Address =
                unsafe { core::mem::transmute($crate::pinocchio::address::address!($id)) };
            __addr
        }
    }};
}
