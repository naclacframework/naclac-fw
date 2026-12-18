//! Treasury benchmark program. Every framework under `bench/treasury` implements the same behaviour.

use anchor_lang::prelude::*;

pub mod errors;
pub mod events;
pub mod instructions;
pub mod state;

use instructions::*;

declare_id!("88888888888888888888888888888888888888888888");

#[program]
pub mod treasury {
    use super::*;

    pub fn create_treasury(
        ctx: &mut Context<CreateTreasury>,
        vault_bump: u8,
        threshold: u8,
    ) -> Result<()> {
        instructions::create_treasury::create_treasury(ctx, vault_bump, threshold)
    }

    pub fn add_member(ctx: &mut Context<AddMember>, member: Address) -> Result<()> {
        instructions::add_member::add_member(ctx, member)
    }

    pub fn remove_member(ctx: &mut Context<RemoveMember>, member: Address) -> Result<()> {
        instructions::remove_member::remove_member(ctx, member)
    }

    pub fn set_status(ctx: &mut Context<SetStatus>, status: u8) -> Result<()> {
        instructions::set_status::set_status(ctx, status)
    }

    pub fn deposit(ctx: &mut Context<Deposit>, amount: u64) -> Result<()> {
        instructions::deposit::deposit(ctx, amount)
    }

    pub fn propose(
        ctx: &mut Context<Propose>,
        id: u64,
        recipient: Address,
        amount: u64,
        deadline: i64,
    ) -> Result<()> {
        instructions::propose::propose(ctx, id, recipient, amount, deadline)
    }

    pub fn approve(ctx: &mut Context<Approve>) -> Result<()> {
        let remaining = ctx.remaining_accounts();
        instructions::approve::approve(&mut ctx.accounts, remaining)
    }

    pub fn execute(ctx: &mut Context<Execute>) -> Result<u64> {
        instructions::execute::execute(ctx)
    }

    pub fn close_proposal(ctx: &mut Context<CloseProposal>) -> Result<()> {
        instructions::close_proposal::close_proposal(ctx)
    }

    pub fn init_note(ctx: &mut Context<InitNote>, id: u64) -> Result<()> {
        instructions::init_note::init_note(ctx, id)
    }

    pub fn resize_note(ctx: &mut Context<ResizeNote>, new_space: u64) -> Result<()> {
        instructions::resize_note::resize_note(ctx, new_space)
    }

    pub fn merge_notes(ctx: &mut Context<MergeNotes>, amount: u64) -> Result<()> {
        instructions::merge_notes::merge_notes(ctx, amount)
    }
}
