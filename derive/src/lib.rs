//! Procedural macros for the Naclac framework. Entry points only; each
//! forwards to its module.
//!
//! Layout (`bytemuck`, `wincode`, or `borsh`) is independent of runtime
//! (`solana` or `pinocchio`), except `borsh` is `solana`-only.

extern crate proc_macro;

mod account;
mod accounts;
mod common;
mod constant;
mod constraint_args;
mod defined_type;
mod emit;
mod error_code;
mod event;
mod event_cpi;
mod instruction_args;
mod pod_struct_checks;
mod program;
mod serialized_bounds;
mod type_classify;
mod zc_enum;

use proc_macro::TokenStream;

/// Defines an on-chain account struct (`#[repr(C, packed)]` `Pod` for
/// `bytemuck`, or `borsh`/`wincode` derives). Accepts optional
/// `discriminator = <int | [ints]>` (1 to 8 bytes) and `#[seeds(PREFIX, ..)]`
/// with optional `, bump = field` for `Account::seeds(..)` and
/// `with_signer_seeds`.
#[proc_macro_attribute]
pub fn account(attr: TokenStream, item: TokenStream) -> TokenStream {
    account::expand(attr, item)
}

/// Program entrypoint and instruction dispatcher. Layout comes from the crate's
/// feature flags. IDL docs are read only from handlers inside this module.
/// `ZcVec<T, N>` / `ZcString<N>` enforce element/byte caps before dispatch.
#[proc_macro_attribute]
pub fn program(attr: TokenStream, item: TokenStream) -> TokenStream {
    if let Some(err) = common::diagnostics::reject_nonempty_attr(&attr, "program") {
        return err;
    }
    program::expand(attr, item)
}

/// Generates custom error codes `offset + discriminant` (default `offset = 6000`).
/// Codes must be unique across the crate.
#[proc_macro_attribute]
pub fn error_code(attr: TokenStream, item: TokenStream) -> TokenStream {
    error_code::expand(attr, item)
}

/// Defines an event struct. In `bytemuck`, `emit` logs the discriminator and
/// struct bytes via `sol_log_data` without allocating.
#[proc_macro_attribute]
pub fn event(attr: TokenStream, item: TokenStream) -> TokenStream {
    event::expand(attr, item)
}

/// Injects `event_authority` and `program` for `emit_cpi!()`. Must be placed
/// above `#[derive(Accounts)]` so the derive sees the injected fields.
#[proc_macro_attribute]
pub fn event_cpi(attr: TokenStream, item: TokenStream) -> TokenStream {
    event_cpi::expand(attr, item)
}

/// Logs an event with `sol_log_data`. Struct literals start from `Default` and
/// assign written fields through `.into()`. Evaluates to the event.
#[proc_macro]
pub fn emit(input: TokenStream) -> TokenStream {
    emit::expand_emit(input)
}

/// Emits an event via signed self-CPI using the handler's `ctx` variable.
/// Requires `#[event_cpi]` on the accounts struct. Evaluates to the event.
#[proc_macro]
pub fn emit_cpi(input: TokenStream) -> TokenStream {
    emit::expand_emit_cpi(input)
}

/// Marks a `const` for IDL registration under `idl-build`; leaves the item intact.
#[proc_macro_attribute]
pub fn constant(attr: TokenStream, item: TokenStream) -> TokenStream {
    constant::expand(attr, item)
}

/// Adds setters for a constraint plugin's `Args` struct. Every field must be
/// `Option<..>`.
#[proc_macro_attribute]
pub fn constraint_args(attr: TokenStream, item: TokenStream) -> TokenStream {
    constraint_args::expand(attr, item)
}

/// Derives `Type::seeds(..)` and `__naclac_const_pda` from `#[seeds(..)]` for a
/// PDA that holds no program data. Signed CPIs call `seeds(..).signer_seeds(&bump)`.
#[proc_macro_derive(Seeds, attributes(seeds))]
pub fn derive_seeds(item: TokenStream) -> TokenStream {
    account::expand_seeds_derive(item)
}

/// Derives validation, loading, CPI metas, and `with_<field>_signer` helpers
/// (for `seeds = T::seeds(..)` fields) on an Accounts struct.
#[proc_macro_derive(Accounts, attributes(account, instruction, __naclac_event_cpi))]
pub fn derive_accounts(item: TokenStream) -> TokenStream {
    accounts::expand_derive_accounts(item)
}

/// Expands an Accounts struct with `#[account(group)]` fields. Called only by the macros
/// `#[derive(Accounts)]` emits.
#[doc(hidden)]
#[proc_macro]
pub fn __accounts_with_groups(input: TokenStream) -> TokenStream {
    accounts::expand_with_groups(input)
}

/// Derives per-layout serialization for a standalone struct or enum (`Pod` /
/// `ZcCodec` in `bytemuck`; native derives in `borsh` and `wincode`).
///
/// Enums encode tag plus active variant fields and validate the tag in
/// `ZcCodec` because arbitrary bytes are not valid enum discriminants.
#[proc_macro_attribute]
pub fn defined_type(attr: TokenStream, item: TokenStream) -> TokenStream {
    defined_type::expand(attr, item)
}

/// Groups instruction arguments into one struct (`repr(C, packed)` `Pod` or
/// `NaclacArgs` in `bytemuck`; `Clone` plus layout derives in `borsh`/`wincode`).
#[proc_macro_attribute]
pub fn instruction_args(attr: TokenStream, item: TokenStream) -> TokenStream {
    instruction_args::expand(attr, item)
}
