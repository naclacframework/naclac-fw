use {crate::state::vault::Vault, naclac_lang::prelude::*};

/// The accounts every token transfer between a user and the vault needs.
#[derive(Accounts)]
#[instruction(vault_id: u64)]
pub struct VaultTransfer {
    #[account(mut)]
    pub payer: Signer,

    #[account(mint::token_program = token_program)]
    pub mint: InterfaceAccount<Mint>,

    #[account(
        seeds = Vault::seeds(vault_id),
        bump
    )]
    pub vault_account: Account<Vault>,

    #[account(
        mut,
        token::mint = mint,
        token::authority = vault_account,
        token::token_program = token_program,
    )]
    pub vault_token_account: InterfaceAccount<TokenAccount>,

    #[account(
        mut,
        token::mint = mint,
        token::token_program = token_program,
    )]
    pub user_token_account: InterfaceAccount<TokenAccount>,

    pub token_program: Interface<TokenInterface>,
}

impl VaultTransfer {
    /// Moves `amount` from the user to the vault, signed by the payer.
    pub fn take_from_user(&mut self, amount: u64) -> Result {
        let decimals = self.mint.decimals();
        self.token_program.transfer_checked(
            TransferCheckedAccounts {
                from: &mut self.user_token_account,
                mint: &self.mint,
                to: &mut self.vault_token_account,
                authority: &self.payer,
            },
            amount,
            decimals,
        )
    }

    /// Moves `amount` from the vault to the user, signed by the vault PDA.
    pub fn pay_user(&mut self, amount: u64) -> Result {
        let decimals = self.mint.decimals();
        self.vault_account.with_signer_seeds(|signer_seeds| {
            self.token_program.transfer_checked_signed(
                TransferCheckedAccounts {
                    from: &mut self.vault_token_account,
                    mint: &self.mint,
                    to: &mut self.user_token_account,
                    authority: &self.vault_account,
                },
                amount,
                decimals,
                signer_seeds,
            )
        })
    }
}
