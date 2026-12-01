use {
    crate::state::{Registry, TypedEntry},
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitTypedEntry {
    #[account(mut)]
    pub payer: Signer,

    pub registry: Account<Registry>,

    #[account(
        init,
        payer = payer,
        seeds = TypedEntry::seeds(registry.address()),
        bump
    )]
    pub typed_entry: Account<TypedEntry>,

    pub system_program: Program<System>,
}

pub fn init_typed_entry(ctx: Context<InitTypedEntry>) -> Result {
    let typed_entry = &mut ctx.accounts.typed_entry;
    typed_entry.bump = ctx.bumps.typed_entry;
    typed_entry.registry = ctx.accounts.registry.address();
    typed_entry.value = 0;
    Ok(())
}
