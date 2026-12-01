use {
    crate::state::{Registry, TypedChild},
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitTypedChild {
    #[account(mut)]
    pub payer: Signer,

    pub registry: Account<Registry>,

    #[account(
        init,
        payer = payer,
        seeds = TypedChild::seeds(registry.bump),
        bump
    )]
    pub typed_child: Account<TypedChild>,

    pub system_program: Program<System>,
}

pub fn init_typed_child(ctx: Context<InitTypedChild>) -> Result {
    let typed_child = &mut ctx.accounts.typed_child;
    typed_child.bump = ctx.bumps.typed_child;
    typed_child.registry_bump = ctx.accounts.registry.bump;
    typed_child.value = 0;
    Ok(())
}
