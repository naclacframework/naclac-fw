//! `undelegate`: the callback the delegation program invokes to hand a
//! committed account back to this program with its final data.

use {
    ephemeral_rollups_pinocchio::instruction::undelegate as restore_account,
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct Undelegate {
    /// SAFETY: recreated and filled from the undelegation buffer by the SDK,
    /// which rejects any buffer that is not the delegation program's canonical
    /// undelegation buffer signing for this exact account.
    #[account(mut)]
    pub delegated_account: UncheckedAccount,

    #[account(mut)]
    pub buffer: Signer,

    #[account(mut)]
    pub payer: Signer,

    pub system_program: Program<System>,
}

/// Recreates the delegated PDA from the seeds in `callback_args` and copies the
/// buffered state into it.
pub fn undelegate(ctx: Context<Undelegate>, callback_args: &[u8]) -> Result {
    let accounts = &*ctx.accounts;
    let mut delegated = accounts.delegated_account.view;

    restore_account(
        &mut delegated,
        ctx.program_id.as_address(),
        &accounts.buffer.to_unchecked_account().view,
        &accounts.payer.to_unchecked_account().view,
        callback_args,
    )
}
