use naclac_lang::prelude::*;
use crate::state::Thing;

// `realloc` on an `Option<T>` field: resizes a present account and does nothing for an absent one.
#[derive(Accounts)]
#[instruction(new_space: u64)]
pub struct ReallocOptionalThing {
    #[account(mut)]
    pub payer: Signer,

    #[account(
        mut,
        realloc = new_space as usize,
        realloc::payer = payer
    )]
    pub optional_thing: Option<Account<Thing>>,

    pub system_program: Program<System>,
}

pub fn realloc_optional_thing(_ctx: Context<ReallocOptionalThing>, _new_space: u64) -> Result {
    Ok(())
}
