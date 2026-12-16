use {
    crate::{errors::EscrowError, events::EscrowCancelled, state::EscrowState},
    anchor_lang::prelude::*,
    anchor_spl::token::{self, CloseAccount, Mint, Token, TokenAccount, TransferChecked},
};

#[derive(Accounts)]
#[instruction(id: u64)]
pub struct Cancel<'info> {
    #[account(mut)]
    pub maker: Signer<'info>,

    pub mint_a: Account<'info, Mint>,

    #[account(
        mut,
        seeds = [b"escrow", maker.key().as_ref(), &id.to_le_bytes()],
        bump = escrow_state.bump,
        close = maker,
        has_one = mint_a @ EscrowError::InvalidMint,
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
        token::authority = maker,
    )]
    pub maker_token_account_a: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

pub fn cancel(ctx: Context<Cancel>, id: u64) -> Result<()> {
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
                to: ctx.accounts.maker_token_account_a.to_account_info(),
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

    emit!(EscrowCancelled {
        maker: ctx.accounts.maker.key(),
        amount_a: ctx.accounts.escrow_state.amount_a,
    });

    Ok(())
}
