use {
    crate::{errors::EscrowError, events::EscrowExchanged, state::escrow_state::EscrowState},
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
#[instruction(id: u64)]
pub struct Take {
    #[account(mut)]
    pub taker: Signer,

    /// SAFETY: Verified through `escrow_state` PDA seed derivation; receives rent on close.
    #[account(mut)]
    pub maker: UncheckedAccount,

    pub mint_a: Account<Mint>,
    pub mint_b: Account<Mint>,

    #[account(
        mut,
        seeds = EscrowState::seeds(maker.address(), id),
        bump = escrow_state.bump,
        close = maker,
        mint_a = mint_a @ EscrowError::InvalidMint,
        mint_b = mint_b @ EscrowError::InvalidMint,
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

pub fn take(ctx: Context<Take>, id: u64) -> Result {

    ctx.accounts
        .with_escrow_state_signer(id, ctx.bumps.escrow_state, |accounts, signer| {
            let amount_a = accounts.escrow_state.amount_a;
            let amount_b = accounts.escrow_state.amount_b;
            let decimals_a = accounts.mint_a.decimals();
            let decimals_b = accounts.mint_b.decimals();
            let cpi = accounts.cpi_handles();
            
            cpi.token_program.batch_signed(
                (
                    TransferCheckedStep {
                        from: &cpi.taker_token_account_b,
                        mint: &cpi.mint_b,
                        to: &cpi.maker_token_account_b,
                        authority: &cpi.taker,
                        amount: amount_b,
                        decimals: decimals_b,
                    },
                    TransferCheckedStep {
                        from: &cpi.vault_token_account,
                        mint: &cpi.mint_a,
                        to: &cpi.taker_token_account_a,
                        authority: &cpi.escrow_state,
                        amount: amount_a,
                        decimals: decimals_a,
                    },
                    CloseAccountStep {
                        account: &cpi.vault_token_account,
                        destination: &cpi.maker,
                        authority: &cpi.escrow_state,
                    },
                ),
                signer,
            )
        })?;

    emit!(EscrowExchanged {
        taker: ctx.accounts.taker.address(),
        amount_a: ctx.accounts.escrow_state.amount_a,
        amount_b: ctx.accounts.escrow_state.amount_b,
    });

    Ok(())
}
