use {crate::state::vault::Vault, naclac_lang::prelude::*};

#[derive(Accounts)]
#[instruction(vault_id: u64)]
pub struct Initialize {
    #[account(mut)]
    pub payer: Signer,

    #[account(
        init,
        payer = payer,
        seeds = Vault::seeds(vault_id),
        bump
    )]
    pub vault_account: Account<Vault>,

    pub system_program: Program<System>,
}

pub fn initialize(ctx: Context<Initialize>, vault_id: u64) -> Result {
    let vault = &mut ctx.accounts.vault_account;

    vault.vault_id = vault_id;
    vault.bump = ctx.bumps.vault_account;

    Ok(())
}
