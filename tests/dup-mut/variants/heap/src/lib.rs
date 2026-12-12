#![no_std]
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

pub mod constants;
pub mod instructions;
pub mod state;

use instructions::*;

#[program]
pub mod dup_mut {
    pub fn init_vault_a(ctx: Context<InitVaultA>) -> Result {
        init_vault_a::init_vault_a(ctx)
    }

    pub fn init_vault_b(ctx: Context<InitVaultB>) -> Result {
        init_vault_b::init_vault_b(ctx)
    }

    pub fn touch_pair_no_alias(ctx: Context<TouchPairNoAlias>) -> Result {
        touch_pair_no_alias::touch_pair_no_alias(ctx)
    }

    pub fn touch_pair_with_alias(ctx: Context<TouchPairWithAlias>) -> Result {
        touch_pair_with_alias::touch_pair_with_alias(ctx)
    }

    pub fn init_vault_c(ctx: Context<InitVaultC>) -> Result {
        init_vault_c::init_vault_c(ctx)
    }

    pub fn touch_triple_partial_alias(ctx: Context<TouchTriplePartialAlias>) -> Result {
        touch_triple_partial_alias::touch_triple_partial_alias(ctx)
    }

    pub fn touch_boxed_vault(ctx: Context<TouchBoxedVault>) -> Result {
        touch_boxed_vault::touch_boxed_vault(ctx)
    }

    pub fn check_read_only_dup(ctx: Context<CheckReadOnlyDup>) -> Result {
        check_read_only_dup::check_read_only_dup(ctx)
    }

    pub fn check_remaining_owner_rent(ctx: Context<CheckRemainingOwnerRent>) -> Result {
        check_remaining_owner_rent::check_remaining_owner_rent(ctx)
    }

    pub fn check_remaining_rules(ctx: Context<CheckRemainingRules>) -> Result {
        check_remaining_rules::check_remaining_rules(ctx)
    }

    pub fn touch_remaining_vaults(ctx: Context<TouchRemainingVaults>) -> Result {
        touch_remaining_vaults::touch_remaining_vaults(ctx)
    }
}
