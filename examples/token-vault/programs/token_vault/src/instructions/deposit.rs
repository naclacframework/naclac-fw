use {
    crate::{
        errors::VaultError,
        events::TokenDeposited,
        state::{user_account::UserAccount, vault::Vault},
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
#[instruction(vault_id: u64)]
pub struct Deposit {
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

    #[account(
        init_if_needed,
        payer = payer,
        seeds = UserAccount::seeds(vault_id, payer.address(), mint.address()),
        bump
    )]
    pub user_account: Account<UserAccount>,

    pub token_program: Interface<TokenInterface>,

    pub system_program: Program<System>,
}

pub fn deposit(ctx: Context<Deposit>, vault_id: u64, amount: u64) -> Result {
    require!(amount > 0, VaultError::ZeroAmount);
    require!(
        ctx.accounts
            .mint
            .first_extension_outside(INFORMATIONAL_MINT_EXTENSIONS)?
            .is_none(),
        VaultError::UnsupportedMintExtension
    );

    let decimals = ctx.accounts.mint.decimals();

    ctx.accounts.token_program.transfer_checked(
        TransferCheckedAccounts {
            from: &mut ctx.accounts.user_token_account,
            mint: &ctx.accounts.mint,
            to: &mut ctx.accounts.vault_token_account,
            authority: &ctx.accounts.payer,
        },
        amount,
        decimals,
    )?;

    let user = &mut ctx.accounts.user_account;
    user.balance = user
        .balance
        .checked_add(amount)
        .ok_or(ProgramError::ArithmeticOverflow)?;

    if user.owner == Address::default() {
        user.vault_id = vault_id;
        user.owner = ctx.accounts.payer.address();
        user.mint = ctx.accounts.mint.address();
        user.bump = ctx.bumps.user_account;
    }

    emit!(TokenDeposited {
        user: ctx.accounts.payer.address(),
        amount,
        total_vault_balance: ctx.accounts.vault_token_account.amount() + amount,
    });

    Ok(())
}
