use {crate::state::Vault, naclac_lang::prelude::*};

/// Takes a group declared later in the same file.
#[derive(Accounts)]
#[instruction(id: u64)]
pub struct ReadVault {
    #[account(group)]
    pub owner: Owner,

    #[account(seeds = Vault::seeds(owner.authority.address(), id), bump)]
    pub vault: Account<Vault>,
}

#[derive(Accounts)]
pub struct Owner {
    pub authority: Signer,
}

/// An Accounts struct with the name of another one, in a module of its own.
pub mod same_name {
    use naclac_lang::prelude::*;

    #[derive(Accounts)]
    pub struct Owner {
        pub authority: Signer,
    }
}

pub fn read_vault(ctx: Context<ReadVault>, _id: u64, expected_balance: u64) -> Result {
    if ctx.accounts.vault.balance != expected_balance {
        return Err(ProgramError::InvalidAccountData);
    }
    Ok(())
}
