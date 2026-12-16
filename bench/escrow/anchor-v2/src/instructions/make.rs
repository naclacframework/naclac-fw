use {
    crate::{errors::EscrowError, events::EscrowCreated, state::EscrowState},
    anchor_lang::prelude::*,
    anchor_spl::{
        mint::Mint,
        token::{self, TokenAccount, TokenCpiExt},
    },
};

#[derive(Accounts)]
#[instruction(_id: u64)]
pub struct Make {
    #[account(mut)]
    pub maker: Signer,

    pub mint_a: Account<Mint>,
    pub mint_b: Account<Mint>,

    #[account(
        init,
        payer = maker,
        seeds = [b"escrow", maker.address().as_ref(), &_id.to_le_bytes()],
        bump
    )]
    pub escrow_state: Account<EscrowState>,

    #[account(
        mut,
        token::mint = mint_a,
        token::authority = escrow_state,
    )]
    pub vault_token_account: Account<TokenAccount>,

    #[account(
        mut,
        token::mint = mint_a,
        token::authority = maker,
    )]
    pub maker_token_account_a: Account<TokenAccount>,

    pub token_program: Program<Token>,
    pub system_program: Program<System>,
}

pub fn make(ctx: &mut Context<Make>, _id: u64, amount_a: u64, amount_b: u64) -> Result<()> {
    require!(amount_a > 0 && amount_b > 0, EscrowError::ZeroAmount);
    require!(
        ctx.accounts.mint_a.address() != ctx.accounts.mint_b.address(),
        EscrowError::InvalidMint
    );

    let escrow = &mut ctx.accounts.escrow_state;
    escrow.maker = *ctx.accounts.maker.address();
    escrow.mint_a = *ctx.accounts.mint_a.address();
    escrow.mint_b = *ctx.accounts.mint_b.address();
    escrow.amount_a = PodU64::from(amount_a);
    escrow.amount_b = PodU64::from(amount_b);
    escrow.bump = ctx.bumps.escrow_state;

    ctx.accounts.token_program.transfer_checked(
        &mut ctx.accounts.maker_token_account_a,
        &ctx.accounts.mint_a,
        &mut ctx.accounts.vault_token_account,
        &ctx.accounts.maker,
        &[],
        amount_a,
        ctx.accounts.mint_a.decimals(),
    )?;

    emit!(EscrowCreated {
        maker: *ctx.accounts.maker.address(),
        amount_a,
        amount_b,
    });

    Ok(())
}
