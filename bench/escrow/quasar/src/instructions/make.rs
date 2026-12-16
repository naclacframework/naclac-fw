use {
    crate::{
        errors::EscrowError,
        events::EscrowCreated,
        state::{EscrowState, EscrowStateInner},
    },
    quasar_lang::prelude::*,
    quasar_spl::prelude::*,
};

#[derive(Accounts)]
#[instruction(id: u64)]
pub struct Make {
    #[account(mut)]
    pub maker: Signer,

    pub mint_a: Account<Mint>,
    pub mint_b: Account<Mint>,

    #[account(
        init,
        payer = maker,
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
        token(mint = mint_a, authority = maker)
    )]
    pub maker_token_account_a: Account<Token>,

    pub token_program: Program<TokenProgram>,
    pub system_program: Program<SystemProgram>,
}

pub fn make(
    accounts: &mut Make,
    _id: u64,
    amount_a: u64,
    amount_b: u64,
    bumps: &MakeBumps,
) -> Result<(), ProgramError> {
    require!(amount_a > 0 && amount_b > 0, EscrowError::ZeroAmount);

    accounts.escrow_state.set_inner(EscrowStateInner {
        maker: *accounts.maker.address(),
        mint_a: *accounts.mint_a.address(),
        mint_b: *accounts.mint_b.address(),
        amount_a,
        amount_b,
        bump: bumps.escrow_state,
    });

    accounts
        .token_program
        .transfer_checked(
            &accounts.maker_token_account_a,
            &accounts.mint_a,
            &accounts.vault_token_account,
            &accounts.maker,
            amount_a,
            accounts.mint_a.decimals(),
        )
        .invoke()?;

    emit!(EscrowCreated {
        maker: *accounts.maker.address(),
        amount_a,
        amount_b,
    });

    Ok(())
}
