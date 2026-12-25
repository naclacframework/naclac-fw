//! Treasury benchmark program. Every framework under `bench/treasury` implements the same behaviour.

#![no_std]

use quasar_lang::prelude::*;

pub mod errors;
pub mod events;
pub mod instructions;
pub mod state;

use instructions::*;
use state::Status;

declare_id!("1ydC12qjHawYJbjkRyz4jBwd2MAVYngKCnhT8DBsH8K");

#[cfg(target_os = "solana")]
#[no_mangle]
extern "C" fn abort() -> ! {
    quasar_lang::abort_program()
}

#[program]
mod quasar_treasury {
    use super::*;

    #[instruction(discriminator = [254, 98, 217, 51, 25, 88, 140, 45])]
    pub fn create_treasury(
        ctx: Ctx<CreateTreasury>,
        vault_bump: u8,
        threshold: u8,
    ) -> Result<(), ProgramError> {
        instructions::create_treasury::create_treasury(
            &mut ctx.accounts,
            &ctx.bumps,
            vault_bump,
            threshold,
        )
    }

    #[instruction(discriminator = [13, 116, 123, 130, 126, 198, 57, 34])]
    pub fn add_member(ctx: Ctx<AddMember>, member: Address) -> Result<(), ProgramError> {
        instructions::add_member::add_member(&mut ctx.accounts, member)
    }

    #[instruction(discriminator = [171, 57, 231, 150, 167, 128, 18, 55])]
    pub fn remove_member(ctx: Ctx<RemoveMember>, member: Address) -> Result<(), ProgramError> {
        instructions::remove_member::remove_member(&mut ctx.accounts, member)
    }

    #[instruction(discriminator = [181, 184, 224, 203, 193, 29, 177, 224])]
    pub fn set_status(ctx: Ctx<SetStatus>, status: Status) -> Result<(), ProgramError> {
        instructions::set_status::set_status(&mut ctx.accounts, status)
    }

    #[instruction(discriminator = [242, 35, 198, 137, 82, 225, 242, 182])]
    pub fn deposit(ctx: Ctx<Deposit>, amount: u64) -> Result<(), ProgramError> {
        instructions::deposit::deposit(&mut ctx.accounts, amount)
    }

    #[instruction(discriminator = [93, 253, 82, 168, 118, 33, 102, 90])]
    pub fn propose(
        ctx: Ctx<Propose>,
        id: u64,
        recipient: Address,
        amount: u64,
        deadline: i64,
    ) -> Result<(), ProgramError> {
        instructions::propose::propose(
            &mut ctx.accounts,
            &ctx.bumps,
            id,
            recipient,
            amount,
            deadline,
        )
    }

    #[instruction(discriminator = [69, 74, 217, 36, 115, 117, 97, 76])]
    pub fn approve(ctx: CtxWithRemaining<Approve>) -> Result<(), ProgramError> {
        let signers = ctx.remaining_accounts().parse::<Signer, 5>()?;
        instructions::approve::approve(&mut ctx.accounts, signers)
    }

    #[instruction(discriminator = [130, 221, 242, 154, 13, 193, 189, 29])]
    pub fn execute(ctx: Ctx<Execute>) -> Result<u64, ProgramError> {
        instructions::execute::execute(&mut ctx.accounts, &ctx.bumps)
    }

    #[instruction(discriminator = [213, 178, 139, 19, 50, 191, 82, 245])]
    pub fn close_proposal(ctx: Ctx<CloseProposal>) -> Result<(), ProgramError> {
        instructions::close_proposal::close_proposal(&mut ctx.accounts)
    }

    #[instruction(discriminator = [210, 21, 99, 159, 132, 44, 76, 125])]
    pub fn init_note(ctx: Ctx<InitNote>, id: u64) -> Result<(), ProgramError> {
        instructions::init_note::init_note(&mut ctx.accounts, &ctx.bumps, id)
    }

    #[instruction(discriminator = [144, 107, 128, 182, 103, 49, 187, 31])]
    pub fn resize_note(ctx: Ctx<ResizeNote>, new_space: u64) -> Result<(), ProgramError> {
        instructions::resize_note::resize_note(&mut ctx.accounts, new_space)
    }

    #[instruction(discriminator = [64, 216, 100, 8, 81, 192, 32, 98])]
    pub fn merge_notes(ctx: Ctx<MergeNotes>, amount: u64) -> Result<(), ProgramError> {
        instructions::merge_notes::merge_notes(&mut ctx.accounts, amount)
    }

    #[instruction(discriminator = [85, 138, 35, 209, 197, 61, 254, 115])]
    pub fn migrate_note(ctx: Ctx<MigrateNote>, limit: u64) -> Result<(), ProgramError> {
        instructions::migrate_note::migrate_note(&mut ctx.accounts, limit)
    }
}
