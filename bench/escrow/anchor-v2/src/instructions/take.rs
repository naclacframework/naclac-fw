use {
    crate::{errors::EscrowError, events::EscrowExchanged, state::EscrowState},
    anchor_lang::prelude::*,
    anchor_spl::{
        mint::Mint,
        token::{self, TokenAccount, TokenCpiExt},
    },
};

#[derive(Accounts)]
#[instruction(_id: u64)]
pub struct Take {
    #[account(mut)]
    pub taker: Signer,

    #[account(mut)]
    pub maker: UncheckedAccount,

    #[account(address = escrow_state.mint_a @ EscrowError::InvalidMint)]
    pub mint_a: Account<Mint>,

    #[account(address = escrow_state.mint_b @ EscrowError::InvalidMint)]
    pub mint_b: Account<Mint>,

    #[account(
        mut,
        seeds = [b"escrow", maker.address().as_ref(), &_id.to_le_bytes()],
        bump = escrow_state.bump,
        close = maker,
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
        token::authority = taker,
    )]
    pub taker_token_account_a: Account<TokenAccount>,

    #[account(
        mut,
        token::mint = mint_b,
        token::authority = taker,
    )]
    pub taker_token_account_b: Account<TokenAccount>,

    #[account(
        mut,
        token::mint = mint_b,
        token::authority = maker,
    )]
    pub maker_token_account_b: Account<TokenAccount>,

    pub token_program: Program<Token>,
    pub system_program: Program<System>,
}

pub fn take(ctx: &mut Context<Take>, id: u64) -> Result<()> {
    require!(
        ctx.accounts.taker.address() != ctx.accounts.maker.address(),
        ProgramError::InvalidArgument
    );

    let amount_a = ctx.accounts.escrow_state.amount_a.get();
    let amount_b = ctx.accounts.escrow_state.amount_b.get();

    ctx.accounts.token_program.transfer_checked(
        &mut ctx.accounts.taker_token_account_b,
        &ctx.accounts.mint_b,
        &mut ctx.accounts.maker_token_account_b,
        &ctx.accounts.taker,
        &[],
        amount_b,
        ctx.accounts.mint_b.decimals(),
    )?;

    let maker_address = *ctx.accounts.maker.address();
    let id_bytes = id.to_le_bytes();
    let bump = [ctx.accounts.escrow_state.bump];
    let seeds: [&[u8]; 4] = [b"escrow", maker_address.as_ref(), &id_bytes, &bump];
    let signer_seeds = &[&seeds[..]];

    ctx.accounts.token_program.transfer_checked(
        &mut ctx.accounts.vault_token_account,
        &ctx.accounts.mint_a,
        &mut ctx.accounts.taker_token_account_a,
        &ctx.accounts.escrow_state,
        signer_seeds,
        amount_a,
        ctx.accounts.mint_a.decimals(),
    )?;

    ctx.accounts.token_program.close_account(
        &mut ctx.accounts.vault_token_account,
        &mut ctx.accounts.maker,
        &ctx.accounts.escrow_state,
        signer_seeds,
    )?;

    emit!(EscrowExchanged {
        taker: *ctx.accounts.taker.address(),
        amount_a,
        amount_b,
    });

    Ok(())
}
