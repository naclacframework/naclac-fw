//! Treasury benchmark program. Every framework under `bench/treasury` implements the same behaviour.

#![no_std]

use {instructions::*, naclac_lang::prelude::*, state::Status};

declare_id!("2RwdRpkAspLvMXSs2me1BnbHWLerUuvR9i11TuUfT8XF");

pub mod errors;
pub mod events;
pub mod instructions;
pub mod state;

#[program]
pub mod treasury_wincode_pinocchio {
    pub fn create_treasury(ctx: Context<CreateTreasury>, vault_bump: u8, threshold: u8) -> Result {
        create_treasury::create_treasury(ctx, vault_bump, threshold)
    }

    pub fn add_member(ctx: Context<AddMember>, member: Address) -> Result {
        add_member::add_member(ctx, member)
    }

    pub fn remove_member(ctx: Context<RemoveMember>, member: Address) -> Result {
        remove_member::remove_member(ctx, member)
    }

    pub fn set_status(ctx: Context<SetStatus>, status: Status) -> Result {
        set_status::set_status(ctx, status)
    }

    pub fn deposit(ctx: Context<Deposit>, amount: u64) -> Result {
        deposit::deposit(ctx, amount)
    }

    pub fn propose(
        ctx: Context<Propose>,
        id: u64,
        recipient: Address,
        amount: u64,
        deadline: i64,
    ) -> Result {
        propose::propose(ctx, id, recipient, amount, deadline)
    }

    pub fn approve(ctx: Context<Approve>) -> Result {
        approve::approve(ctx)
    }

    pub fn execute(ctx: Context<Execute>) -> Result<u64> {
        execute::execute(ctx)
    }

    pub fn close_proposal(ctx: Context<CloseProposal>) -> Result {
        close_proposal::close_proposal(ctx)
    }

    pub fn init_note(ctx: Context<InitNote>, id: u64) -> Result {
        init_note::init_note(ctx, id)
    }

    pub fn resize_note(ctx: Context<ResizeNote>, new_space: u64) -> Result {
        resize_note::resize_note(ctx, new_space)
    }

    pub fn merge_notes(ctx: Context<MergeNotes>, amount: u64) -> Result {
        merge_notes::merge_notes(ctx, amount)
    }

    pub fn migrate_note(ctx: Context<MigrateNote>, limit: u64) -> Result {
        migrate_note::migrate_note(ctx, limit)
    }
}
