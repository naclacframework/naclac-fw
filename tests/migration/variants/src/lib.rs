#![no_std]
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

pub mod constants;
pub mod instructions;
pub mod state;

use instructions::*;

#[program]
pub mod migration_prog {
    pub fn upgrade_vault(ctx: Context<UpgradeVault>, fee: u64, times: u8) -> Result {
        upgrade_vault::upgrade_vault(ctx, fee, times)
    }

    pub fn upgrade_optional(ctx: Context<UpgradeOptional>, fee: u64) -> Result {
        upgrade_optional::upgrade_optional(ctx, fee)
    }

    pub fn shrink_vault(ctx: Context<ShrinkVault>) -> Result {
        shrink_vault::shrink_vault(ctx)
    }

    pub fn reorder_vault(ctx: Context<ReorderVault>) -> Result {
        reorder_vault::reorder_vault(ctx)
    }

    pub fn read_vault(ctx: Context<ReadVault>, expected_fee: u64) -> Result {
        read_vault::read_vault(ctx, expected_fee)
    }
}
