use naclac_lang::prelude::*;
use crate::state::Growable;
use crate::constants::SEED_GROWABLE;

#[derive(Accounts)]
#[instruction(new_space: u64)]
pub struct ResizeSeen {
    #[account(mut)]
    pub payer: Signer,

    #[account(
        mut,
        seeds = [SEED_GROWABLE],
        bump,
        realloc = new_space as usize,
        realloc::payer = payer
    )]
    pub growable: Account<Growable>,

    /// SAFETY: only receives lamports.
    #[account(mut)]
    pub receiver: UncheckedAccount,

    pub system_program: Program<System>,
}

/// Fails unless the handler sees `expected_len` bytes, then makes a CPI that is given the payer
/// and not the resized account.
pub fn resize_seen(ctx: Context<ResizeSeen>, _new_space: u64, expected_len: u64) -> Result {
    if ctx.accounts.growable.info.data_len()? as u64 != expected_len {
        return Err(ProgramError::InvalidAccountData);
    }
    ctx.accounts.system_program.transfer(
        SystemTransferAccounts {
            from: &mut ctx.accounts.payer,
            to: &mut ctx.accounts.receiver,
        },
        1_000_000,
    )?;
    Ok(())
}
