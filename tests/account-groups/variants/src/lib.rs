#![no_std]
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

pub mod constants;
pub mod events;
pub mod groups;
pub mod instructions;
pub mod state;

use instructions::*;

#[program]
pub mod account_groups_prog {
    pub fn pay_flat(ctx: Context<PayFlat>, id: u64, amount: u64) -> Result {
        pay_flat::pay_flat(ctx, id, amount)
    }

    pub fn pay_grouped(ctx: Context<PayGrouped>, id: u64, amount: u64) -> Result {
        pay_grouped::pay_grouped(ctx, id, amount)
    }

    pub fn close_receipt(ctx: Context<CloseReceipt>, id: u64) -> Result {
        close_receipt::close_receipt(ctx, id)
    }

    pub fn resize_receipt(ctx: Context<ResizeReceipt>, id: u64, space: u64) -> Result {
        resize_receipt::resize_receipt(ctx, id, space)
    }

    pub fn audit_receipt(ctx: Context<AuditReceipt>, id: u64, expected_rest: u64) -> Result {
        audit_receipt::audit_receipt(ctx, id, expected_rest)
    }

    pub fn announce(ctx: Context<Announce>, id: u64) -> Result {
        announce::announce(ctx, id)
    }

    pub fn read_vault(ctx: Context<ReadVault>, id: u64, expected_balance: u64) -> Result {
        read_vault::read_vault(ctx, id, expected_balance)
    }

    pub fn withdraw_grouped(ctx: Context<WithdrawGrouped>, id: u64, amount: u64) -> Result {
        withdraw::withdraw_grouped(ctx, id, amount)
    }

    pub fn withdraw_direct(ctx: Context<VaultAccess>, id: u64, amount: u64) -> Result {
        withdraw::withdraw_direct(ctx, id, amount)
    }
}
