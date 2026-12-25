//! Treasury benchmark program. Every framework under `bench/treasury` implements the same behaviour.

use anchor_lang::prelude::*;

pub mod errors;
pub mod events;
pub mod instructions;
pub mod state;

use {instructions::*, state::Status};

declare_id!("B7ihZyoXZ1fwAY3TugkiFJ6SXkzJwMuQrxrekBaSmn32");

#[program]
pub mod treasury {
    use super::*;

    pub fn create_treasury(
        ctx: Context<CreateTreasury>,
        vault_bump: u8,
        threshold: u8,
    ) -> Result<()> {
        instructions::create_treasury::create_treasury(ctx, vault_bump, threshold)
    }

    pub fn add_member(ctx: Context<AddMember>, member: Pubkey) -> Result<()> {
        instructions::add_member::add_member(ctx, member)
    }

    pub fn remove_member(ctx: Context<RemoveMember>, member: Pubkey) -> Result<()> {
        instructions::remove_member::remove_member(ctx, member)
    }

    pub fn set_status(ctx: Context<SetStatus>, status: Status) -> Result<()> {
        instructions::set_status::set_status(ctx, status)
    }

    pub fn deposit(ctx: Context<Deposit>, amount: u64) -> Result<()> {
        instructions::deposit::deposit(ctx, amount)
    }

    pub fn propose(
        ctx: Context<Propose>,
        id: u64,
        recipient: Pubkey,
        amount: u64,
        deadline: i64,
    ) -> Result<()> {
        instructions::propose::propose(ctx, id, recipient, amount, deadline)
    }

    pub fn approve(ctx: Context<Approve>) -> Result<()> {
        instructions::approve::approve(ctx)
    }

    pub fn execute(ctx: Context<Execute>) -> Result<u64> {
        instructions::execute::execute(ctx)
    }

    pub fn close_proposal(ctx: Context<CloseProposal>) -> Result<()> {
        instructions::close_proposal::close_proposal(ctx)
    }

    pub fn init_note(ctx: Context<InitNote>, id: u64) -> Result<()> {
        instructions::init_note::init_note(ctx, id)
    }

    pub fn resize_note(ctx: Context<ResizeNote>, new_space: u64) -> Result<()> {
        instructions::resize_note::resize_note(ctx, new_space)
    }

    pub fn merge_notes(ctx: Context<MergeNotes>, amount: u64) -> Result<()> {
        instructions::merge_notes::merge_notes(ctx, amount)
    }

    pub fn migrate_note(ctx: Context<MigrateNote>, limit: u64) -> Result<()> {
        instructions::migrate_note::migrate_note(ctx, limit)
    }
}
