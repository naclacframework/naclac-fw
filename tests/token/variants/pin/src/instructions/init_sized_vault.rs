//! A token account created through `token::` for a mint the caller brings, which may carry
//! extensions that make each of its token accounts longer.

use naclac_lang::prelude::*;

#[derive(Accounts)]
pub struct InitSizedVault {
    #[account(mut)]
    pub payer: Signer,

    /// `mut` so that a zero-copy program holds the mint's data while the vault is sized.
    #[account(mut)]
    pub mint: InterfaceAccount<Mint>,

    #[account(
        init,
        payer = payer,
        seeds = [b"sized_vault", mint.address().as_ref()],
        bump,
        token::mint = mint,
        token::authority = payer,
        token::token_program = token_program,
    )]
    pub sized_vault: InterfaceAccount<TokenAccount>,

    pub token_program: Interface<TokenInterface>,
    pub system_program: Program<System>,
}

pub fn init_sized_vault(_ctx: Context<InitSizedVault>) -> Result {
    Ok(())
}
