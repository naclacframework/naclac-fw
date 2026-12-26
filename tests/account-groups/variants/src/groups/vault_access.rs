use {crate::state::Vault, naclac_lang::prelude::*};

#[derive(Accounts)]
#[instruction(id: u64)]
pub struct VaultAccess {
    #[account(mut)]
    pub authority: Signer,

    #[account(
        mut,
        authority = authority,
        seeds = Vault::seeds(authority.address(), id),
        bump
    )]
    pub vault: Account<Vault>,
}

impl VaultAccess {
    pub fn withdraw(&mut self, amount: u64) -> Result {
        let balance = self.vault.balance;
        self.vault.balance = balance
            .checked_sub(amount)
            .ok_or(ProgramError::InsufficientFunds)?;
        Ok(())
    }
}
