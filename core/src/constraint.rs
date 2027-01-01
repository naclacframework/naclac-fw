//! Traits for external `#[account(ns::key = value)]` constraints. Called
//! after loading and core checks, so plugins can only add checks.

use crate::{
    cpi::CpiSigner,
    error::NaclacError,
    prelude::{Address, CpiHandle, UncheckedAccount},
    wrappers::{ToAddress, ToUncheckedAccount},
};

pub trait AccountConstraint<A> {
    type Args<'a>;

    fn check(account: &A, args: &Self::Args<'_>) -> core::result::Result<(), NaclacError>;
}

/// Constraint that also creates the account via the system program for `init`
/// / `init_if_needed`, using `space` and `owner`, then calling `initialize`.
pub trait AccountConstraintInit<A>: AccountConstraint<A> {
    /// The length the account is created with.
    ///
    /// # Safety
    ///
    /// It may read another account's data while a wrapper holds that data borrowed, so no
    /// reference that can write to an account in `args` may be live.
    unsafe fn space(args: &Self::Args<'_>) -> core::result::Result<usize, NaclacError>;

    fn owner(args: &Self::Args<'_>) -> core::result::Result<Address, NaclacError>;

    /// Initializes the created account; CPI errors keep their codes, own errors use `index`.
    fn initialize(
        account: &UncheckedAccount,
        index: usize,
        args: &Self::Args<'_>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> crate::prelude::Result<()>;
}

/// Inputs passed to [`AccountConstraintCreate::create`] after empty and
/// system-program checks have already run.
pub struct ConstraintCreation<'a> {
    pub account: UncheckedAccount,
    pub index: usize,
    pub payer: UncheckedAccount,
    pub system_program: UncheckedAccount,
    pub idempotent: bool,
    pub extra_accounts: Option<&'a [CpiHandle<'a>]>,
    /// Payer PDA signer seeds (empty if not a PDA); passed only with `extra_accounts`.
    pub payer_signer_seeds: &'a [CpiSigner<'a, 'a>],
}

/// Constraint whose called program creates the account itself.
pub trait AccountConstraintCreate<A>: AccountConstraint<A> {
    /// Creates the account; CPI errors keep their codes, own errors use `creation.index`.
    fn create(
        args: &Self::Args<'_>,
        creation: ConstraintCreation<'_>,
    ) -> crate::prelude::Result<()>;
}

/// Converts a written constraint key value (by ref) into its `Args` field type
/// without implicit cross-type coercion.
pub trait ConstraintValue<T> {
    fn into_value(self) -> T;
}

impl<A: ToAddress + ?Sized> ConstraintValue<Address> for &A {
    #[inline(always)]
    fn into_value(self) -> Address {
        self.address()
    }
}

/// An account or address where the key also takes `None`, which means nobody.
impl<A: ToAddress + ?Sized> ConstraintValue<Option<Address>> for &A {
    #[inline(always)]
    fn into_value(self) -> Option<Address> {
        Some(self.address())
    }
}

impl ConstraintValue<Option<Address>> for &Option<Address> {
    #[inline(always)]
    fn into_value(self) -> Option<Address> {
        *self
    }
}

impl<'a> ConstraintValue<&'a str> for &&'a str {
    #[inline(always)]
    fn into_value(self) -> &'a str {
        let &text = self;
        text
    }
}

impl<'a> ConstraintValue<&'a str> for &'a crate::prelude::String {
    #[inline(always)]
    fn into_value(self) -> &'a str {
        self
    }
}

#[cfg(feature = "bytemuck")]
impl<'a, const MAX: usize> ConstraintValue<&'a str> for &'a crate::wrappers::ZcString<'_, MAX> {
    #[inline(always)]
    fn into_value(self) -> &'a str {
        self
    }
}

impl<'a> ConstraintValue<&'a [u16]> for &&'a [u16] {
    #[inline(always)]
    fn into_value(self) -> &'a [u16] {
        let &types = self;
        types
    }
}

impl<'a, const N: usize> ConstraintValue<&'a [u16]> for &'a [u16; N] {
    #[inline(always)]
    fn into_value(self) -> &'a [u16] {
        self
    }
}

impl<A: ToUncheckedAccount + ?Sized> ConstraintValue<UncheckedAccount> for &A {
    #[inline(always)]
    fn into_value(self) -> UncheckedAccount {
        self.to_unchecked_account()
    }
}

macro_rules! copied_constraint_values {
    ($($t:ty),*) => {
        $(
            impl ConstraintValue<$t> for &$t {
                #[inline(always)]
                fn into_value(self) -> $t {
                    *self
                }
            }
        )*
    };
}

copied_constraint_values!(u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize, bool);
copied_constraint_values!(f64);

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum ConstraintPhase {
    Check,
    Init,
}

#[derive(Copy, Clone)]
pub enum ConstraintRule {
    Requires {
        key: &'static str,
        needs: &'static str,
        message: &'static str,
    },
    InitRequires {
        key: &'static str,
        needs: &'static str,
        message: &'static str,
    },
    AnyOf {
        keys: &'static [&'static str],
        message: &'static str,
    },
}

pub struct ConstraintRules {
    pub rules: &'static [ConstraintRule],
}

const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

const fn contains(given: &[&str], key: &str) -> bool {
    let mut i = 0;
    while i < given.len() {
        if same(given[i], key) {
            return true;
        }
        i += 1;
    }
    false
}

impl ConstraintRules {
    /// Panics at const-eval with the violated rule's message.
    pub const fn check(&self, given: &[&str], phase: ConstraintPhase) {
        let mut i = 0;
        while i < self.rules.len() {
            match self.rules[i] {
                ConstraintRule::Requires {
                    key,
                    needs,
                    message,
                } => {
                    if contains(given, key) && !contains(given, needs) {
                        panic!("{}", message);
                    }
                }
                ConstraintRule::InitRequires {
                    key,
                    needs,
                    message,
                } => {
                    let init = matches!(phase, ConstraintPhase::Init);
                    if init && contains(given, key) && !contains(given, needs) {
                        panic!("{}", message);
                    }
                }
                ConstraintRule::AnyOf { keys, message } => {
                    let mut found = false;
                    let mut j = 0;
                    while j < keys.len() {
                        if contains(given, keys[j]) {
                            found = true;
                        }
                        j += 1;
                    }
                    if !found {
                        panic!("{}", message);
                    }
                }
            }
            i += 1;
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/constraint.rs"]
mod tests;
