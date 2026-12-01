use {crate::state::TypedSeeded, naclac_lang::prelude::*};

#[derive(Accounts)]
pub struct TouchTypedSeeded {
    pub owner: Signer,

    #[account(
        mut,
        seeds = TypedSeeded::seeds(owner.address()),
        bump = typed_seeded.bump
    )]
    pub typed_seeded: Account<TypedSeeded>,
}

pub fn touch_typed_seeded(ctx: Context<TouchTypedSeeded>) -> Result {
    ctx.accounts.typed_seeded.value += 1;
    Ok(())
}
