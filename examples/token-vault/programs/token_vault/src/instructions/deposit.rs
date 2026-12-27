use {
    crate::{
        errors::VaultError,
        events::TokenDeposited,
        groups::VaultTransfer,
        state::{user_account::UserAccount, vault::Vault},
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
#[instruction(vault_id: u64)]
pub struct Deposit {
    #[account(group)]
    pub transfer: VaultTransfer,

    #[account(
        init_if_needed,
        payer = transfer.payer,
        seeds = UserAccount::seeds(vault_id, transfer.payer.address(), transfer.mint.address()),
        bump
    )]
    pub user_account: Account<UserAccount>,

    pub system_program: Program<System>,
}

pub fn deposit(ctx: Context<Deposit>, vault_id: u64, amount: u64) -> Result {
    require!(amount > 0, VaultError::ZeroAmount);
    let transfer = &mut ctx.accounts.transfer;
    require!(
        transfer
            .mint
            .first_extension_outside(INFORMATIONAL_MINT_EXTENSIONS)?
            .is_none(),
        VaultError::UnsupportedMintExtension
    );

    transfer.take_from_user(amount)?;

    let user = &mut ctx.accounts.user_account;
    user.balance = user
        .balance
        .checked_add(amount)
        .ok_or(ProgramError::ArithmeticOverflow)?;

    if user.owner == Address::default() {
        user.vault_id = vault_id;
        user.owner = transfer.payer.address();
        user.mint = transfer.mint.address();
        user.bump = ctx.bumps.user_account;
    }

    emit!(TokenDeposited {
        user: transfer.payer.address(),
        amount,
        total_vault_balance: transfer.vault_token_account.amount(),
    });

    Ok(())
}
