use {crate::state::VaultV2, naclac_lang::prelude::*};

#[derive(Accounts)]
pub struct ReadVault {
    pub authority: Signer,

    #[account(seeds = VaultV2::seeds(authority.address()), bump)]
    pub vault: Account<VaultV2>,
}

pub fn read_vault(ctx: Context<ReadVault>, expected_fee: u64) -> Result {
    if ctx.accounts.vault.fee != expected_fee {
        return Err(ProgramError::InvalidAccountData);
    }
    Ok(())
}
