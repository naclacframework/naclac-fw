#![no_std]
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

pub mod constants;
pub mod instructions;
pub mod state;

use instructions::*;

#[program]
pub mod remaining_lab {
    pub fn init_vault_a(ctx: Context<InitVaultA>) -> Result {
        init_vaults::init_vault_a(ctx)
    }

    pub fn init_vault_b(ctx: Context<InitVaultB>) -> Result {
        init_vaults::init_vault_b(ctx)
    }

    pub fn touch_vaults(ctx: Context<TouchVaults>) -> Result {
        touch::touch_vaults(ctx)
    }

    pub fn touch_vaults_by_hand(ctx: Context<TouchVaultsByHand>) -> Result {
        touch::touch_vaults_by_hand(ctx)
    }

    pub fn touch_strict(ctx: Context<TouchStrict>) -> Result {
        touch::touch_strict(ctx)
    }

    pub fn take_default(ctx: Context<TakeDefault>) -> Result {
        take_lists::take_default(ctx)
    }

    pub fn take_slots(ctx: Context<TakeSlots>) -> Result {
        take_lists::take_slots(ctx)
    }

    pub fn take_max(ctx: Context<TakeMax>) -> Result {
        take_lists::take_max(ctx)
    }

    pub fn check_signer_rule(ctx: Context<CheckSignerRule>) -> Result {
        check_rules::check_signer_rule(ctx)
    }

    pub fn check_executable_rule(ctx: Context<CheckExecutableRule>) -> Result {
        check_rules::check_executable_rule(ctx)
    }

    pub fn check_vault_authority(ctx: Context<CheckVaultAuthority>) -> Result {
        relations::check_vault_authority(ctx)
    }

    pub fn check_first_vault_authority(ctx: Context<CheckFirstVaultAuthority>) -> Result {
        relations::check_first_vault_authority(ctx)
    }

    pub fn check_owner_rent_rules(ctx: Context<CheckOwnerRentRules>) -> Result {
        check_rules::check_owner_rent_rules(ctx)
    }
}
