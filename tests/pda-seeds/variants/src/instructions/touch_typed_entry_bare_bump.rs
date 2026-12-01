use {
    crate::state::{Registry, TypedEntry},
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct TouchTypedEntryBareBump {
    pub registry: Account<Registry>,

    #[account(
        mut,
        seeds = TypedEntry::seeds(registry.address()),
        bump
    )]
    pub typed_entry: Account<TypedEntry>,
}

pub fn touch_typed_entry_bare_bump(ctx: Context<TouchTypedEntryBareBump>) -> Result {
    ctx.accounts.typed_entry.value += 1;
    Ok(())
}
