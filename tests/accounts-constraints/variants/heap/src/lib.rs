#![no_std]
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

pub mod constants;
pub mod errors;
pub mod instructions;
pub mod min_value;
pub mod state;

use instructions::*;

#[program]
pub mod accounts_constraints_borsh {
    pub fn init_vault(ctx: Context<InitVault>) -> Result {
        init_vault::init_vault(ctx)
    }

    pub fn init_if_needed_ledger(ctx: Context<InitIfNeededLedger>, value: u64) -> Result {
        init_if_needed_ledger::init_if_needed_ledger(ctx, value)
    }

    pub fn init_if_needed_keyed(ctx: Context<InitIfNeededKeyed>) -> Result {
        init_if_needed_keyed::init_if_needed_keyed(ctx)
    }

    pub fn init_keyed(ctx: Context<InitKeyed>) -> Result {
        init_keyed::init_keyed(ctx)
    }

    pub fn require_signer(ctx: Context<RequireSigner>) -> Result {
        require_signer::require_signer(ctx)
    }

    pub fn check_owner(ctx: Context<CheckOwner>) -> Result {
        check_owner::check_owner(ctx)
    }

    pub fn check_owner_relational(ctx: Context<CheckOwnerRelational>) -> Result {
        check_owner_relational::check_owner_relational(ctx)
    }

    pub fn check_system_account(ctx: Context<CheckSystemAccount>) -> Result {
        check_system_account::check_system_account(ctx)
    }

    pub fn check_address(ctx: Context<CheckAddress>) -> Result {
        check_address::check_address(ctx)
    }

    pub fn check_address_relational(ctx: Context<CheckAddressRelational>) -> Result {
        check_address_relational::check_address_relational(ctx)
    }

    pub fn check_executable(ctx: Context<CheckExecutable>) -> Result {
        check_executable::check_executable(ctx)
    }

    pub fn touch_mut_vault(ctx: Context<TouchMutVault>) -> Result {
        touch_mut_vault::touch_mut_vault(ctx)
    }

    pub fn check_duplicate_mut(ctx: Context<CheckDuplicateMut>) -> Result {
        check_duplicate_mut::check_duplicate_mut(ctx)
    }

    pub fn related_vault(ctx: Context<RelatedVault>) -> Result {
        related_vault::related_vault(ctx)
    }

    pub fn init_seeded(ctx: Context<InitSeeded>) -> Result {
        init_seeded::init_seeded(ctx)
    }

    pub fn init_note(ctx: Context<InitNote>, name: String) -> Result {
        init_note::init_note(ctx, name)
    }

    pub fn touch_seeded(ctx: Context<TouchSeeded>) -> Result {
        touch_seeded::touch_seeded(ctx)
    }

    pub fn init_typed_seeded(ctx: Context<InitTypedSeeded>) -> Result {
        init_typed_seeded::init_typed_seeded(ctx)
    }

    pub fn touch_typed_seeded(ctx: Context<TouchTypedSeeded>) -> Result {
        touch_typed_seeded::touch_typed_seeded(ctx)
    }

    pub fn check_min_value(ctx: Context<CheckMinValue>) -> Result {
        check_min_value::check_min_value(ctx)
    }

    pub fn check_min_value_unmet(ctx: Context<CheckMinValueUnmet>) -> Result {
        check_min_value_unmet::check_min_value_unmet(ctx)
    }

    pub fn close_vault(ctx: Context<CloseVault>) -> Result {
        close_vault::close_vault(ctx)
    }

    pub fn close_vault_self(ctx: Context<CloseVaultSelf>) -> Result {
        close_vault_self::close_vault_self(ctx)
    }

    pub fn check_rent_exempt(ctx: Context<CheckRentExempt>) -> Result {
        check_rent_exempt::check_rent_exempt(ctx)
    }

    pub fn related_vault_custom_error(ctx: Context<RelatedVaultCustomError>) -> Result {
        related_vault_custom_error::related_vault_custom_error(ctx)
    }

    pub fn check_external_pda(ctx: Context<CheckExternalPda>, bump: u8) -> Result {
        check_external_pda::check_external_pda(ctx, bump)
    }
}
