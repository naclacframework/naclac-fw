//! The accounts that move liquidity into and out of a pool.

use {
    crate::{state::pool_state::PoolState},
    naclac_lang::prelude::*,
};

/// A pool, its mints and vaults, and one user's three token accounts.
#[derive(Accounts)]
pub struct LiquidityAccounts {
    #[account(mut)]
    pub user: Signer,

    #[account(
        mut,
        token_a_mint = token_a_mint,
        token_b_mint = token_b_mint,
        lp_mint = lp_mint,
        vault_a = vault_a,
        vault_b = vault_b,
    )]
    pub pool_state: Account<PoolState>,

    #[account(mint::token_program = token_program_a)]
    pub token_a_mint: InterfaceAccount<Mint>,

    #[account(mint::token_program = token_program_b)]
    pub token_b_mint: InterfaceAccount<Mint>,

    #[account(
        mut,
        token::mint = token_a_mint,
        token::authority = pool_state,
    )]
    pub vault_a: InterfaceAccount<TokenAccount>,

    #[account(
        mut,
        token::mint = token_b_mint,
        token::authority = pool_state,
    )]
    pub vault_b: InterfaceAccount<TokenAccount>,

    #[account(
        mut,
        mint::authority = pool_state,
    )]
    pub lp_mint: Account<Mint>,

    #[account(
        mut,
        token::mint = token_a_mint,
        token::authority = user,
    )]
    pub user_token_a: InterfaceAccount<TokenAccount>,

    #[account(
        mut,
        token::mint = token_b_mint,
        token::authority = user,
    )]
    pub user_token_b: InterfaceAccount<TokenAccount>,

    #[account(
        mut,
        token::mint = lp_mint,
        token::authority = user,
    )]
    pub user_lp: Account<TokenAccount>,

    pub token_program_a: Interface<TokenInterface>,

    /// SAFETY: repeats `token_program_a` when both mints use one token program.
    #[account(dup)]
    pub token_program_b: Interface<TokenInterface>,

    /// SAFETY: repeats a pool mint's token program when that mint is classic Token.
    #[account(dup)]
    pub lp_token_program: Program<Token>,
}
