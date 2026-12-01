use {crate::state::TypedSeeded, naclac_lang::prelude::*};

#[derive(Accounts)]
pub struct InitTypedSeeded {
    #[account(mut)]
    pub payer: Signer,

    pub owner: Signer,

    #[account(
        init,
        payer = payer,
        seeds = TypedSeeded::seeds(owner.address()),
        bump
    )]
    pub typed_seeded: Account<TypedSeeded>,

    pub system_program: Program<System>,
}

pub fn init_typed_seeded(ctx: Context<InitTypedSeeded>) -> Result {
    ctx.accounts.typed_seeded.bump = ctx.bumps.typed_seeded;
    ctx.accounts.typed_seeded.owner = ctx.accounts.owner.address();
    ctx.accounts.typed_seeded.value = 7;
    Ok(())
}
