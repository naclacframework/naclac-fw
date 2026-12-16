use {
    crate::{errors::EscrowError, events::EscrowExchanged, state::EscrowState},
    anchor_lang::prelude::*,
    anchor_spl::token::{self, CloseAccount, Mint, Token, TokenAccount, TransferChecked},
};

#[derive(Accounts)]
#[instruction(id: u64)]
pub struct Take<'info> {
    #[account(mut)]
    pub taker: Signer<'info>,

    /// CHECK: Verified through the `escrow_state` PDA seeds; receives the rent on close.
    #[account(mut)]
    pub maker: UncheckedAccount<'info>,

    pub mint_a: Account<'info, Mint>,
    pub mint_b: Account<'info, Mint>,

    #[account(
        mut,
        seeds = [b"escrow", maker.key().as_ref(), &id.to_le_bytes()],
        bump = escrow_state.bump,
        close = maker,
        has_one = mint_a @ EscrowError::InvalidMint,
        has_one = mint_b @ EscrowError::InvalidMint,
    )]
    pub escrow_state: Account<'info, EscrowState>,

    #[account(
        mut,
        token::mint = mint_a,
        token::authority = escrow_state,
    )]
    pub vault_token_account: Account<'info, TokenAccount>,

    #[account(
        mut,
        token::mint = mint_a,
        token::authority = taker,
    )]
    pub taker_token_account_a: Account<'info, TokenAccount>,

    #[account(
        mut,
        token::mint = mint_b,
        token::authority = taker,
    )]
    pub taker_token_account_b: Account<'info, TokenAccount>,

    #[account(
        mut,
        token::mint = mint_b,
        token::authority = maker,
    )]
    pub maker_token_account_b: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

pub fn take(ctx: Context<Take>, id: u64) -> Result<()> {
    require_keys_neq!(
        ctx.accounts.taker.key(),
        ctx.accounts.maker.key(),
        anchor_lang::error::ErrorCode::ConstraintDuplicateMutableAccount
    );

    token::transfer_checked(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            TransferChecked {
                from: ctx.accounts.taker_token_account_b.to_account_info(),
                mint: ctx.accounts.mint_b.to_account_info(),
                to: ctx.accounts.maker_token_account_b.to_account_info(),
                authority: ctx.accounts.taker.to_account_info(),
            },
        ),
        ctx.accounts.escrow_state.amount_b,
        ctx.accounts.mint_b.decimals,
    )?;

    let maker_key = ctx.accounts.maker.key();
    let id_bytes = id.to_le_bytes();
    let bump = [ctx.accounts.escrow_state.bump];
    let seeds: &[&[u8]] = &[b"escrow", maker_key.as_ref(), &id_bytes, &bump];
    let signer_seeds = &[seeds];

    token::transfer_checked(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            TransferChecked {
                from: ctx.accounts.vault_token_account.to_account_info(),
                mint: ctx.accounts.mint_a.to_account_info(),
                to: ctx.accounts.taker_token_account_a.to_account_info(),
                authority: ctx.accounts.escrow_state.to_account_info(),
            },
            signer_seeds,
        ),
        ctx.accounts.escrow_state.amount_a,
        ctx.accounts.mint_a.decimals,
    )?;

    token::close_account(CpiContext::new_with_signer(
        ctx.accounts.token_program.to_account_info(),
        CloseAccount {
            account: ctx.accounts.vault_token_account.to_account_info(),
            destination: ctx.accounts.maker.to_account_info(),
            authority: ctx.accounts.escrow_state.to_account_info(),
        },
        signer_seeds,
    ))?;

    emit!(EscrowExchanged {
        taker: ctx.accounts.taker.key(),
        amount_a: ctx.accounts.escrow_state.amount_a,
        amount_b: ctx.accounts.escrow_state.amount_b,
    });

    Ok(())
}
