use {
    crate::{errors::EscrowError, events::EscrowExchanged, state::EscrowState},
    quasar_lang::{cpi::Seed, prelude::*},
    quasar_spl::prelude::*,
};

#[derive(Accounts)]
#[instruction(id: u64)]
pub struct Take {
    #[account(mut)]
    pub taker: Signer,

    #[account(mut)]
    pub maker: UncheckedAccount,

    pub mint_a: Account<Mint>,
    pub mint_b: Account<Mint>,

    #[account(
        mut,
        has_one(mint_a) @ EscrowError::InvalidMint,
        has_one(mint_b) @ EscrowError::InvalidMint,
        close(dest = maker),
        address = EscrowState::seeds(maker.address(), id)
    )]
    pub escrow_state: Account<EscrowState>,

    #[account(
        mut,
        token(mint = mint_a, authority = escrow_state)
    )]
    pub vault_token_account: Account<Token>,

    #[account(
        mut,
        token(mint = mint_a, authority = taker)
    )]
    pub taker_token_account_a: Account<Token>,

    #[account(
        mut,
        token(mint = mint_b, authority = taker)
    )]
    pub taker_token_account_b: Account<Token>,

    #[account(
        mut,
        token(mint = mint_b, authority = maker)
    )]
    pub maker_token_account_b: Account<Token>,

    pub token_program: Program<TokenProgram>,
    pub system_program: Program<SystemProgram>,
}

pub fn take(accounts: &mut Take, id: u64, bumps: &TakeBumps) -> Result<(), ProgramError> {
    accounts
        .token_program
        .transfer_checked(
            &accounts.taker_token_account_b,
            &accounts.mint_b,
            &accounts.maker_token_account_b,
            &accounts.taker,
            accounts.escrow_state.amount_b,
            accounts.mint_b.decimals(),
        )
        .invoke()?;

    let bump = [bumps.escrow_state];
    let id_bytes = id.to_le_bytes();
    let seeds = [
        Seed::from(b"escrow" as &[u8]),
        Seed::from(accounts.maker.address().as_ref()),
        Seed::from(id_bytes.as_ref()),
        Seed::from(bump.as_ref()),
    ];

    accounts
        .token_program
        .transfer_checked(
            &accounts.vault_token_account,
            &accounts.mint_a,
            &accounts.taker_token_account_a,
            &accounts.escrow_state,
            accounts.escrow_state.amount_a,
            accounts.mint_a.decimals(),
        )
        .invoke_signed(&seeds)?;

    accounts
        .token_program
        .close_account(
            &accounts.vault_token_account,
            &accounts.maker,
            &accounts.escrow_state,
        )
        .invoke_signed(&seeds)?;

    emit!(EscrowExchanged {
        taker: *accounts.taker.address(),
        amount_a: accounts.escrow_state.amount_a.get(),
        amount_b: accounts.escrow_state.amount_b.get(),
    });

    Ok(())
}
