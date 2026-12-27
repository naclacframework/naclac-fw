use naclac_lang::prelude::*;

#[derive(Accounts)]
#[instruction(ata_bump: u8)]
pub struct CheckAtaConstraints {
    pub mint: Account<Mint>,

    /// SAFETY: only used as the ATA's `authority` for constraint
    /// verification below; never read or deserialized.
    pub owner: UncheckedAccount,

    #[account(
        associated_token::mint = mint,
        associated_token::authority = owner,
        associated_token::bump = ata_bump,
    )]
    pub associated_token: Account<TokenAccount>,

    pub token_program: Program<Token>,
}

pub fn check_ata_constraints(_ctx: Context<CheckAtaConstraints>, _ata_bump: u8) -> Result {
    Ok(())
}
